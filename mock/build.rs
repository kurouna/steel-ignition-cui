//! lang/*.txt を全部取り込む。言語を足す時は、ファイルを1つ置くだけでよい。
use std::{env, fs, path::Path};
fn main() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("lang");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut f: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
    f.sort();
    let mut s = String::from("pub static FILES: &[(&str, &str)] = &[\n");
    for p in f {
        println!("cargo:rerun-if-changed={}", p.display());
        s += &format!("({:?}, include_str!({:?})),\n", p.file_stem().unwrap().to_str().unwrap(), p.to_str().unwrap());
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("lang.rs"), s + "];\n").unwrap();
}
