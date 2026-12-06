use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=dialog.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=../art/banner.bmp");
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("dialog.o");
    let compiler = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let status = Command::new(compiler)
        .args(["--codepage", "65001", "-i", "dialog.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .expect("install MinGW-w64 windres");
    assert!(status.success(), "dialog resources");
    println!("cargo:rustc-link-arg={}", obj.display());
}
