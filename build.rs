use std::{env, path::PathBuf, process::Command};

fn main() {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let target = env::var("CARGO_CFG_TARGET_OS").expect("Cargo target OS");
    if target == "windows" {
        windows_resources(dir);
        return;
    }
    if target != "macos" {
        return;
    }
    let obj = dir.join("effects.o");
    println!("cargo:rerun-if-changed=src/effects.m");
    let compiled = Command::new("xcrun")
        .args(["clang", "-fobjc-arc", "-O2", "-c", "src/effects.m", "-o"])
        .arg(&obj)
        .status()
        .expect("Xcode clang");
    assert!(compiled.success(), "NSSound bridge");
    println!("cargo:rustc-link-arg-bin=iron-harbor={}", obj.display());
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=Foundation");
}

// Resource 1 is the default application icon loaded by GPUI's Windows backend.
// Use the same SDK directory as the GPUI shader build on a native MSVC host.
fn windows_resources(dir: PathBuf) {
    println!("cargo:rerun-if-changed=windows/app.rc");
    println!("cargo:rerun-if-changed=windows/IronHarbor.ico");
    println!("cargo:rerun-if-changed=windows/app.manifest");
    println!("cargo:rerun-if-env-changed=GPUI_FXC_PATH");
    let exe = env::var_os("GPUI_FXC_PATH")
        .map(PathBuf::from)
        .map(|p| p.with_file_name("rc.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("rc.exe"));
    let res = dir.join("ironharbor.res");
    let status = Command::new(exe)
        .args(["/nologo", "/c65001", "/fo"])
        .arg(&res)
        .arg("windows/app.rc")
        .status()
        .expect("Install the Windows SDK and run scripts/windows.ps1");
    assert!(status.success(), "Windows resource compiler failed");
    println!("cargo:rustc-link-arg-bin=iron-harbor={}", res.display());
    println!("cargo:rustc-link-arg-bin=iron-harbor=/MANIFEST:NO");
}
