//! What Windows wants to find in a program: its picture, and that it knows long names and sharp screens. (Only where
//! the tool for it is: tools/windows/build.sh.)

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../tools/windows/chuck.rc");
    println!("cargo:rerun-if-changed=../../tools/windows/chuck.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        return;
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo says where")).join("chuck-res.o");
    if Command::new("windres").args(["-i", "../../tools/windows/chuck.rc", "-O", "coff", "-o"]).arg(&out).status().is_ok_and(|s| s.success()) {
        println!("cargo:rustc-link-arg-bins={}", out.display());
    }
}
