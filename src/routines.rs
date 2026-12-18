//! Saved steps: after a brain did a request well in an app, the steps that
//! worked are kept, so the same request in the same app is done next time with
//! no brain. A readable file the user may read, change or delete.
//!
//! Only keys, clicks by name, opening a website or an app, and waiting are
//! kept. Typed or pasted text never is: a request that typed is not saved.
//! Each step is kept as the brain's own `steps` tool takes it, so a replay is
//! read and checked exactly like a brain's request, and every safety rule
//! runs again.

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};

use serde_json::{Value, json};

use crate::{instant::direct, settings, system::System};

const FILE: &str = "saved-steps.json";
/// Most routines kept. The oldest goes first.
const KEPT_AT_MOST: usize = 100;
/// Most steps in one routine.
pub const STEPS_AT_MOST: usize = 30;
/// What a saved step may do.
const ALLOWED: [&str; 5] = ["keys", "click", "website", "app", "wait"];

/// The steps that did one request in one app.
#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    /// The app in front when it began, in small letters.
    pub app: String,
    /// The request's words, in small letters.
    pub request: String,
    /// Each as the `steps` tool takes it.
    pub steps: Vec<Value>,
}

/// The request's words, as a routine is found by them.
pub fn key(request: &str) -> String {
    let words = direct::plain_words(request);
    let start = usize::from(words.first().is_some_and(|w| w == "mikuda"));
    words[start..].join(" ")
}

/// Whether a step may be saved and replayed.
pub fn allowed(step: &Value) -> bool {
    let Some(object) = step.as_object() else {
        return false;
    };
    let what = object.get("action").and_then(Value::as_str);
    what.is_some_and(|what| ALLOWED.contains(&what))
        // A click is found by its name, never at a place.
        && !object.contains_key("x")
        && !object.contains_key("y")
        && !object.contains_key("text")
}

impl Routine {
    fn to_json(&self) -> Value {
        json!({"app": self.app, "request": self.request, "steps": self.steps})
    }

    fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| value.get(name)?.as_str().map(str::to_lowercase);
        let steps = value.get("steps")?.as_array()?.clone();
        let fine = !steps.is_empty() && steps.len() <= STEPS_AT_MOST && steps.iter().all(allowed);
        if !fine {
            return None;
        }
        Some(Self {
            app: text("app")?,
            request: key(&text("request")?),
            steps,
        })
    }
}

/// All saved routines, and their file.
pub struct Routines {
    file: Option<PathBuf>,
    list: Mutex<Vec<Routine>>,
}

impl Routines {
    /// With the saved ones, if the system has a place for them. A file that
    /// cannot be read counts as empty; a routine that breaks the rules is left
    /// out.
    pub fn new(system: &dyn System) -> Self {
        let file = system.data_folder().map(|folder| folder.join(FILE));
        let list = file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| value.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(Routine::from_json)
            .collect();
        Self {
            file,
            list: Mutex::new(list),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Routine>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, list: &[Routine]) {
        let Some(file) = &self.file else { return };
        let all: Vec<Value> = list.iter().map(Routine::to_json).collect();
        let text = serde_json::to_string_pretty(&all).unwrap_or_default();
        // Not saved only means it is not there next time.
        let _ = settings::write_safely(file, &text);
    }

    /// The routine for this request in this app.
    pub fn find(&self, app: &str, request: &str) -> Option<Routine> {
        let (app, request) = (app.to_lowercase(), key(request));
        self.lock()
            .iter()
            .find(|routine| routine.app == app && routine.request == request)
            .cloned()
    }

    /// Keep it, in place of an older one for the same request and app. False
    /// if it breaks the rules.
    pub fn keep(&self, app: &str, request: &str, steps: Vec<Value>) -> bool {
        let routine = Routine {
            app: app.to_lowercase(),
            request: key(request),
            steps,
        };
        let fine = !routine.request.is_empty()
            && !routine.steps.is_empty()
            && routine.steps.len() <= STEPS_AT_MOST
            && routine.steps.iter().all(allowed);
        if !fine {
            return false;
        }
        let mut list = self.lock();
        list.retain(|old| !(old.app == routine.app && old.request == routine.request));
        list.push(routine);
        if list.len() > KEPT_AT_MOST {
            list.remove(0);
        }
        self.save(&list);
        true
    }

    /// It did not work any more: the app may have changed.
    pub fn drop_one(&self, app: &str, request: &str) {
        let (app, request) = (app.to_lowercase(), key(request));
        let mut list = self.lock();
        list.retain(|old| !(old.app == app && old.request == request));
        self.save(&list);
    }

    /// None kept, for a test.
    #[cfg(test)]
    pub fn none() -> Self {
        Self {
            file: None,
            list: Mutex::default(),
        }
    }

    /// All of them, oldest first.
    pub fn all(&self) -> Vec<Routine> {
        self.lock().clone()
    }

    pub fn count(&self) -> usize {
        self.lock().len()
    }

    /// Forget them all. Gives how many there were.
    pub fn clear(&self) -> usize {
        let mut list = self.lock();
        let count = list.len();
        list.clear();
        self.save(&list);
        count
    }
}

/// "Forget the saved steps" and the like, as the whole request.
pub fn forget_all(request: &str) -> bool {
    matches!(
        key(request).as_str(),
        "forget saved steps"
            | "forget the saved steps"
            | "forget all saved steps"
            | "delete saved steps"
            | "delete the saved steps"
            | "delete all saved steps"
            | "forget routines"
            | "forget the routines"
            | "delete routines"
            | "delete the routines"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn folder() -> (tempfile::TempDir, Pretend) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_path_buf());
        (dir, desk)
    }

    fn steps() -> Vec<Value> {
        vec![
            json!({"action": "keys", "keys": "Ctrl+Shift+E"}),
            json!({"action": "click", "name": "Export", "expect": "Export As"}),
        ]
    }

    #[test]
    fn kept_found_by_app_and_words_and_there_after_a_restart() {
        let (_dir, desk) = folder();
        let routines = Routines::new(&desk);
        assert!(routines.keep("Photoshop", "Mikuda, export this as PNG!", steps()));
        let found = routines.find("photoshop", "export this as png").unwrap();
        assert_eq!(found.steps, steps());
        assert!(routines.find("figma", "export this as png").is_none());
        assert!(routines.find("photoshop", "export this as jpg").is_none());
        // Read again, as after a restart.
        let again = Routines::new(&desk);
        assert_eq!(again.find("photoshop", "export this as png"), Some(found));
        // The same request again replaces it.
        assert!(again.keep("photoshop", "export this as png", steps()[..1].to_vec()));
        assert_eq!(
            again
                .find("photoshop", "export this as png")
                .unwrap()
                .steps
                .len(),
            1
        );
        again.drop_one("photoshop", "export this as png");
        assert!(again.find("photoshop", "export this as png").is_none());
    }

    #[test]
    fn typed_text_and_places_are_never_kept() {
        let (_dir, desk) = folder();
        let routines = Routines::new(&desk);
        for bad in [
            json!({"action": "type", "text": "my password"}),
            json!({"action": "paste", "text": "private"}),
            json!({"action": "click", "x": 0.5, "y": 0.5, "name": "Save"}),
            json!({"action": "drag", "name": "x"}),
            json!("keys"),
        ] {
            let mut list = steps();
            list.push(bad.clone());
            assert!(!routines.keep("notepad", "save it", list), "{bad}");
        }
        assert!(!routines.keep("notepad", "save it", Vec::new()));
        assert!(!routines.keep("notepad", "save it", vec![steps()[0].clone(); 31]));
        // A file changed by hand is read by the same rules.
        let file = desk.world().folder.clone().unwrap().join(FILE);
        std::fs::write(
            &file,
            json!([
                {"app": "notepad", "request": "a", "steps": [{"action": "type", "text": "x"}]},
                {"app": "notepad", "request": "b", "steps": [{"action": "keys", "keys": "Ctrl+S"}]},
                "nonsense",
            ])
            .to_string(),
        )
        .unwrap();
        let read = Routines::new(&desk);
        assert!(read.find("notepad", "a").is_none());
        assert!(read.find("notepad", "b").is_some());
        assert_eq!(read.clear(), 1);
        assert!(Routines::new(&desk).find("notepad", "b").is_none());
    }

    #[test]
    fn only_a_whole_request_forgets_them() {
        assert!(forget_all("Forget the saved steps."));
        assert!(forget_all("Mikuda, delete routines"));
        assert!(!forget_all("forget that"));
        assert!(!forget_all(
            "forget the saved steps for photoshop and open it"
        ));
    }
}
