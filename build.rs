//! Puts Mikuda's icon into the Windows program.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/mikuda.rc");
    println!("cargo:rerun-if-changed=assets/mikuda.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default()).join("icon.o");
    let made = Command::new("windres")
        .args(["-I", "assets", "assets/mikuda.rc", "-O", "coff", "-o"])
        .arg(&object)
        .status();
    if made.is_ok_and(|status| status.success()) {
        println!("cargo:rustc-link-arg-bins={}", object.display());
    } else {
        // The program works without it.
        println!("cargo:warning=windres was not found, so the program has no icon");
    }
}
