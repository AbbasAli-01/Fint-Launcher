//! Embeds App_Icon.ico as resource ID 1 in the executable on Windows.
//! The icon asset stays inside this project.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=App_Icon.ico");
        println!("cargo:rerun-if-changed=App_Icon.rc");
        let Some(rc) = find_rc() else {
            println!("cargo:warning=Windows SDK rc.exe not found; building without an app icon");
            return;
        };
        let resource =
            PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("app_icon.res");
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("App_Icon.rc");
        let status = Command::new(rc)
            .args(["/nologo", "/fo"])
            .arg(&resource)
            .arg(&script)
            .status()
            .expect("could not run Windows SDK rc.exe");
        if !status.success() {
            panic!("Windows SDK rc.exe failed to compile App_Icon.rc");
        }
        println!("cargo:rustc-link-arg={}", resource.display());
    }
}

#[cfg(windows)]
fn find_rc() -> Option<PathBuf> {
    let program_files = std::env::var("ProgramFiles(x86)")
        .or_else(|_| std::env::var("PROGRAMFILES"))
        .ok()?;
    let bins = PathBuf::from(program_files).join("Windows Kits\\10\\bin");
    let mut best: Option<(String, PathBuf)> = None;
    for entry in std::fs::read_dir(bins).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let candidate = entry.path().join("x64").join("rc.exe");
        if candidate.is_file() && best.as_ref().map_or(true, |(version, _)| name > *version) {
            best = Some((name, candidate));
        }
    }
    best.map(|(_, path)| path)
}
