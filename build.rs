//! Puts Glimpse's icon into the Windows program, and WebView2's loader beside
//! it for the app window.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    println!("cargo:rerun-if-changed=assets/mikuda.rc");
    println!("cargo:rerun-if-changed=assets/mikuda.ico");
    println!("cargo:rerun-if-env-changed=WINDRES_PREPROCESSOR");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default());
    let object = out.join("icon.o");
    let mut windres = Command::new("windres");
    if let Some(preprocessor) = env::var_os("WINDRES_PREPROCESSOR") {
        windres.arg("--preprocessor").arg(preprocessor);
    }
    let made = windres
        .args(["-I", "assets", "assets/mikuda.rc", "-O", "coff", "-o"])
        .arg(&object)
        .status();
    if made.is_ok_and(|status| status.success()) {
        println!("cargo:rustc-link-arg-bins={}", object.display());
    } else {
        // The program works without it.
        println!("cargo:warning=windres was not found, so the program has no icon");
    }
    loader(&out);
}

/// WebView2Loader.dll comes with the webview2-com-sys library. Mikuda loads
/// it from beside the program; without it the window is Edge.
fn loader(out: &Path) {
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => return,
    };
    let home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".cargo")));
    let found = home
        .map(|home| home.join("registry").join("src"))
        .and_then(|src| fs::read_dir(src).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|index| {
            index
                .path()
                .join("webview2-com-sys-0.39.1")
                .join(arch)
                .join("WebView2Loader.dll")
        })
        .find(|file| file.is_file());
    // OUT_DIR is inside target/<profile>/build.
    let program = out
        .ancestors()
        .find(|folder| folder.file_name().is_some_and(|name| name == "build"))
        .and_then(Path::parent);
    match (found, program) {
        (Some(file), Some(program)) => {
            println!("cargo:rerun-if-changed={}", file.display());
            if fs::copy(&file, program.join("WebView2Loader.dll")).is_err() {
                println!("cargo:warning=WebView2Loader.dll could not be copied");
            }
        }
        _ => println!("cargo:warning=WebView2Loader.dll was not found, so the window is Edge"),
    }
}
