// Compiles the application icon into the executable.
//
// The GNU toolchain has no resource compiler of its own, so windres turns
// the .ico into a COFF object that is handed to the linker. A missing
// windres only costs the icon, so it is reported as a warning instead of
// failing the build.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Resource id 1 is the one Windows picks up for the application icon.
const ICON_RESOURCE_ID: u32 = 1;

pub fn embed_icon(icon: &Path) {
    println!("cargo:rerun-if-changed={}", icon.display());

    if !icon.is_file() {
        println!(
            "cargo:warning={} was not found: the executable is built without an icon",
            icon.display()
        );
        return;
    }

    let Some(windres) = windres() else {
        println!("cargo:warning=windres was not found: the executable is built without an icon");
        return;
    };

    // windres reads the script from its working directory, which keeps the
    // resource name free of path separators that would need escaping.
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is not set"));
    let icon_copy = out_dir.join("memreduct.ico");
    if let Err(error) = std::fs::copy(icon, &icon_copy) {
        println!("cargo:warning=could not copy the icon ({error}): the executable is built without an icon");
        return;
    }

    let script = out_dir.join("icon.rc");
    let object = out_dir.join("icon.res");
    let contents = format!("{ICON_RESOURCE_ID} ICON \"memreduct.ico\"\n");
    if let Err(error) = std::fs::write(&script, contents) {
        println!("cargo:warning=could not write icon.rc ({error}): the executable is built without an icon");
        return;
    }

    let status = Command::new(&windres)
        .current_dir(&out_dir)
        .arg("-i")
        .arg("icon.rc")
        .arg("-o")
        .arg("icon.res")
        .arg("-O")
        .arg("coff")
        .status();

    match status {
        Ok(status) if status.success() => {}
        Ok(status) => {
            println!(
                "cargo:warning=windres failed with {status}: the executable is built without an icon"
            );
            return;
        }
        Err(error) => {
            println!(
                "cargo:warning=could not run windres ({error}): the executable is built without an icon"
            );
            return;
        }
    }

    println!("cargo:rustc-link-arg-bins={}", object.display());
}

fn windres() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("WINDRES") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }

    let executable = if cfg!(windows) { "windres.exe" } else { "windres" };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(executable))
        .find(|candidate| candidate.is_file())
}