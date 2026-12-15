use std::{env, path::PathBuf, process::Command};

fn main() {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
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
