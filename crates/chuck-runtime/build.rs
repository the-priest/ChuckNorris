//! The skills Chuck comes with (`skills/<name>/…` in the project) go into the program itself.

use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() { files(&p, out) } else { out.push(p) }
    }
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../skills");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut t = String::from("&[\n");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("SKILL.md").is_file()).collect();
    dirs.sort();
    for d in dirs {
        let mut all = vec![];
        files(&d, &mut all);
        t.push_str(&format!("    ({:?}, &[", d.file_name().unwrap().to_string_lossy()));
        for f in all {
            println!("cargo:rerun-if-changed={}", f.display());
            t.push_str(&format!("({:?}, include_str!({:?})), ", f.strip_prefix(&d).unwrap().to_string_lossy(), f.canonicalize().unwrap()));
        }
        t.push_str("]),\n");
    }
    t.push_str("]\n");
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("built_in.rs"), t).unwrap();
}
