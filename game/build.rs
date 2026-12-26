//! lang/*.txt を全部取り込む。言語を足す時は、ファイルを1つ置くだけでよい。
//! 試験用に、日本語の原文が書かれたソースの一覧も作る。
use std::{env, fs, path::{Path, PathBuf}};

fn walk(d: &Path, out: &mut Vec<PathBuf>) {
    let mut v: Vec<_> = fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
    v.sort();
    for p in v { if p.is_dir() { walk(&p, out); } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().unwrap() != "tests.rs" { out.push(p); } }
}
fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = root.join("lang");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut f: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
    f.sort();
    let mut s = String::from("pub static FILES: &[(&str, &str)] = &[\n");
    for p in f {
        println!("cargo:rerun-if-changed={}", p.display());
        s += &format!("({:?}, include_str!({:?})),\n", p.file_stem().unwrap().to_str().unwrap(), p.to_str().unwrap());
    }
    s += "];\n#[cfg(test)]\npub static SOURCES: &[&str] = &[\n";
    let mut v = vec![];
    for d in ["src", "../crates/si-game/src", "../crates/si-sim/src"] { println!("cargo:rerun-if-changed={}", root.join(d).display()); walk(&root.join(d), &mut v); }
    for p in v { s += &format!("include_str!({:?}),\n", p.to_str().unwrap()); }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("lang.rs"), s + "];\n").unwrap();
}
