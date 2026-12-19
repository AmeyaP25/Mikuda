use super::*;
use crate::pretend::Pretend;

fn query(words: &[&str], kind: Kind, newest: bool) -> Query {
    Query {
        words: words.iter().map(|word| word.to_string()).collect(),
        kind,
        newest,
    }
}

#[test]
fn only_requests_that_mean_files_are_read() {
    for (said, want) in [
        ("find my cv", query(&["cv"], Kind::Any, false)),
        ("where is my cv", query(&["cv"], Kind::Any, false)),
        (
            "hey mikuda find the file budget 2026",
            query(&["budget", "2026"], Kind::Any, false),
        ),
        (
            "find photos of my cat",
            query(&["cat"], Kind::Picture, false),
        ),
        ("find my last photo", query(&[], Kind::Picture, true)),
        (
            "locate the invoice pdf",
            query(&["invoice"], Kind::Pdf, false),
        ),
        (
            "find budget.xlsx",
            query(&["budget.xlsx"], Kind::Any, false),
        ),
        ("search my pc for tax", query(&["tax"], Kind::Any, false)),
        (
            "where is the folder mikuda",
            query(&["mikuda"], Kind::Folder, false),
        ),
    ] {
        assert_eq!(asked(said), Some(want), "{said}");
    }
    for said in [
        "find cats",
        "search for cats",
        "where is the mouse",
        "find my",
        "find the file",
        "open my cv",
        "find my phone charger cable box red one",
        "what is my cv",
    ] {
        assert_eq!(asked(said), None, "{said}");
    }
}

#[test]
fn the_list_leaves_out_hidden_heavy_and_system_folders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for folder in [
        "Documents/Work",
        "Documents/.git",
        "Code/node_modules/lib",
        "Code/target",
        "Code/src/windows",
        "UE_5.4/Engine",
        "Windows/System32",
        "guarded/inside",
    ] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    for file in [
        "Documents/Work/cv.docx",
        "Documents/.git/cv-copy.txt",
        "Code/node_modules/lib/cv.js",
        "Code/target/CACHEDIR.TAG",
        "Code/target/cv.bin",
        "Code/src/windows/cv.rs",
        "UE_5.4/Engine/cv.uasset",
        "Windows/System32/cv.dll",
        "guarded/inside/cv.txt",
    ] {
        fs::write(root.join(file), "x").unwrap();
    }
    let list = make_all(&[root.to_owned()], &[root.join("guarded")], &|| false);
    let mut names: Vec<String> = list
        .items
        .iter()
        .filter(|item| !item.is_folder)
        .map(|item| list.name(item).to_string())
        .collect();
    names.sort();
    assert_eq!(names, vec!["cv.docx", "cv.rs"]);

    let stopped = make_all(&[root.to_owned()], &[], &|| true);
    assert!(stopped.items.is_empty());
}

fn finder_with(root: &Path) -> (Finder, Pretend) {
    let desk = Pretend::new();
    desk.world().search_folders = vec![root.to_owned()];
    desk.world().calendar = 5_000;
    let finder = Finder::default();
    finder.refresh(&desk, &|| false);
    (finder, desk)
}

#[test]
fn the_best_name_comes_first_and_gone_files_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("Old")).unwrap();
    for file in [
        "my cv old draft.docx",
        "cv.pdf",
        "Old/cv.docx",
        "oldcvs.txt",
        "cat.jpg",
        "cat notes.txt",
    ] {
        fs::write(root.join(file), "x").unwrap();
    }
    assert_eq!(
        Finder::default().search(&query(&["cv"], Kind::Any, false)),
        Searched::NotYet
    );
    let (finder, desk) = finder_with(root);
    let Searched::Found(found) = finder.search(&query(&["cv"], Kind::Any, false)) else {
        panic!("the list was made");
    };
    let names: Vec<_> = found
        .iter()
        .map(|found| {
            found
                .path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(names[0] == "cv.pdf" || names[0] == "cv.docx", "{names:?}");
    assert!(names.contains(&"my cv old draft.docx".to_string()));
    assert!(
        names.contains(&"oldcvs.txt".to_string()),
        "inside a word, last"
    );
    assert_eq!(names.last().unwrap(), "oldcvs.txt");

    let pictures = finder.search(&query(&["cat"], Kind::Picture, false));
    assert_eq!(
        pictures,
        Searched::Found(vec![Found {
            path: root.join("cat.jpg"),
            folder: false,
        }])
    );
    let folders = finder.search(&query(&["old"], Kind::Folder, false));
    assert_eq!(
        folders,
        Searched::Found(vec![Found {
            path: root.join("Old"),
            folder: true,
        }])
    );

    fs::remove_file(root.join("cat.jpg")).unwrap();
    assert_eq!(
        finder.search(&query(&["cat"], Kind::Picture, false)),
        Searched::Found(Vec::new())
    );
    assert!(!finder.stale(5_000 + 60));
    assert!(finder.stale(5_000 + FRESH));
    drop(desk);
}

#[test]
fn several_folders_are_joined_in_order_and_names_match_any_case() {
    let (home, drive) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(home.path().join("Budget 2026.XLSX"), "x").unwrap();
    fs::write(drive.path().join("budget old.xlsx"), "x").unwrap();
    fs::write(drive.path().join("গান.mp3"), "x").unwrap();
    let list = make_all(
        &[home.path().to_owned(), drive.path().to_owned()],
        &[],
        &|| false,
    );
    let names: Vec<&str> = list.items.iter().map(|item| list.name(item)).collect();
    assert_eq!(names[0], "Budget 2026.XLSX", "the first folder comes first");
    assert_eq!(names.len(), 3);
    assert!(has("Budget 2026.XLSX", "budget"));
    assert!(has("গান.mp3", "গান"));
    assert!(!has("Budget", "budgets"));
    assert!(Kind::Document.fits("Budget 2026.XLSX", false));
    assert!(!Kind::Document.fits("Budget", true));
}
