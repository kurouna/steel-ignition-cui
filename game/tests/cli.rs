//! 出来上がった実行ファイルを、端末なしで外から動かす。
use std::process::*;

fn run(args: &[&str], save: Option<&std::path::Path>) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_steel-ignition"));
    c.args(args).stdin(Stdio::null()).env_remove("STEEL_IGNITION_SAVE");
    if let Some(p) = save { c.env("STEEL_IGNITION_SAVE", p); }
    c.output().unwrap()
}
#[test]
fn flags_answer_and_unknown_ones_fail() {
    let v = run(&["--version"], None);
    assert!(v.status.success() && String::from_utf8_lossy(&v.stdout).contains(env!("CARGO_PKG_VERSION")));
    assert!(run(&["--help"], None).status.success());
    let bad = run(&["--moon"], None);
    assert!(!bad.status.success() && String::from_utf8_lossy(&bad.stderr).contains("--shot"));
}
/// 途中の先読みを粗くしても、写る1枚は細かい
#[test]
fn a_shot_is_quick_on_the_way_and_sharp_at_the_end() {
    for n in ["16", "256"] {
        let o = run(&["--shot", "--lang", "en", "--paths", n, "--keys", r"~~~~~~\n\nwww.."], None);
        let s = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && s.contains("1024 runs x4"), "{s}");
    }
    assert!(!run(&["--shot", "--paths", "x"], None).status.success());
}
/// 撮影は、記録を読んでも書かない
#[test]
fn a_shot_reads_but_never_writes_records() {
    let d = std::env::temp_dir().join(format!("si-cli-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("profile.txt");
    let text = format!("steel-ignition 2\nlang=en\ntrained=1\nscore=r{},MSN01,4321,3000,321,1000,0,40.00,1\n", si_game::score::RULES);
    std::fs::write(&p, &text).unwrap();
    let o = run(&["--shot", "--lang", "en", "--keys", "l"], Some(&p));
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success() && s.contains("4,321") && s.lines().count() == 72, "{s}");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
    std::fs::remove_dir_all(&d).unwrap();
}
