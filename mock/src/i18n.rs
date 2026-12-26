//! 表示文の翻訳。原文(日本語)をそのまま鍵にし、lang/<言語>.txt の訳を引く。
//! 訳が無い文は原文のまま出す。原文の `|` から後ろは、同じ語を訳し分けるための覚え書きで、画面には出ない。
use std::collections::HashMap;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/lang.rs"));

pub struct Lang { pub code: &'static str, pub name: String, map: HashMap<String, String> }
// 表示も操作も主スレッドだけで行う。スレッドごとに持つので、試験は全言語を同時に回せる
thread_local! { static CUR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

pub fn langs() -> &'static [Lang] {
    static L: OnceLock<Vec<Lang>> = OnceLock::new();
    L.get_or_init(|| {
        let mut v = vec![Lang { code: "ja", name: "日本語".into(), map: HashMap::new() }];
        for (code, text) in FILES { v.push(parse(code, text)); }
        v
    })
}
/// 形式: `@name=表示名`、続けて `> 原文` と `< 訳` の2行を並べる。`#` は注釈
fn parse(code: &'static str, text: &str) -> Lang {
    let mut l = Lang { code, name: code.into(), map: HashMap::new() };
    let mut key: Option<String> = None;
    for s in text.lines() {
        if let Some(n) = s.strip_prefix("@name=") { l.name = n.trim().into(); }
        else if let Some(k) = s.strip_prefix("> ") { key = Some(k.replace("\\n", "\n")); }
        else if let (Some(v), Some(k)) = (s.strip_prefix("< "), key.take()) { l.map.insert(k, v.replace("\\n", "\n")); }
    }
    l
}
pub fn current() -> usize { CUR.get() }
pub fn set(i: usize) { CUR.set(i % langs().len()); }
/// 地域名(ja-JP など)に合う言語。対応していない言語なら英語
pub fn find(locale: &str) -> usize {
    let p = locale.split(['-', '_', '.']).next().unwrap_or("").to_lowercase();
    let at = |c: &str| langs().iter().position(|l| l.code == c);
    at(&p).or_else(|| at("en")).unwrap_or(0)
}

/// 原文(日本語)を含むか
pub fn native(s: &str) -> bool { s.chars().any(|c| matches!(c, '\u{3041}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}')) }
/// 画面へ書く直前の翻訳。訳が無ければ None
pub fn lookup(s: &str) -> Option<&str> {
    // ほとんどの文字列は数字や罫線なので、先に篩い落とす
    if !s.bytes().any(|b| (0xE3..=0xE9).contains(&b)) { return None; }
    langs()[current()].map.get(s).map(|x| x.as_str()).or_else(|| s.split_once('|').filter(|x| native(x.0)).map(|x| x.0))
}
pub fn tr(s: &str) -> &str { lookup(s).unwrap_or(s) }
/// 訳文の {0} {1} … に値を入れる。値そのものも訳す(部位名など)
pub fn fill(key: &str, args: &[String]) -> String {
    let t = tr(key);
    let mut o = String::with_capacity(t.len() + 16);
    let mut it = t.split('{');
    o += it.next().unwrap_or("");
    for p in it {
        match p.split_once('}').and_then(|(n, r)| n.parse::<usize>().ok().and_then(|n| args.get(n)).map(|a| (a, r))) {
            Some((a, r)) => { o += tr(a); o += r; }
            None => { o.push('{'); o += p; }
        }
    }
    o
}
#[macro_export]
macro_rules! t {
    ($k:expr $(, $a:expr)* $(,)?) => { $crate::i18n::fill($k, &[$($a.to_string()),*]) };
}

/// OS の表示言語
#[cfg(windows)]
pub fn system_locale() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
        fn LCIDToLocaleName(id: u32, name: *mut u16, n: i32, flags: u32) -> i32;
    }
    let mut b = [0u16; 85];
    // SAFETY: b の長さを渡しており、返り値は書いた文字数(終端込み)
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, b.as_mut_ptr(), b.len() as i32, 0) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}
#[cfg(not(windows))]
pub fn system_locale() -> String { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|s| !s.is_empty()).unwrap_or_default() }

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::BTreeSet;
    const SRC: [&str; 5] = [include_str!("game.rs"), include_str!("ui.rs"), include_str!("main.rs"), include_str!("mission.rs"), include_str!("../../crates/si-sim/src/lidar.rs")];
    /// ソースに書かれた日本語の文字列。注釈は除く
    pub fn keys() -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for src in SRC {
            let src = src.split("#[cfg(test)]\nmod tests").next().unwrap();
            let mut it = src.chars().peekable();
            let mut prev = ' ';
            while let Some(c) = it.next() {
                if c == '/' && it.peek() == Some(&'/') { for c in it.by_ref() { if c == '\n' { break; } } }
                else if c == '\'' && it.clone().nth(1) == Some('\'') { it.next(); it.next(); }
                else if c == '\'' && it.peek() == Some(&'\\') { it.next(); it.next(); it.next(); }
                else if c == '"' && prev != '\\' {
                    let mut s = String::new();
                    while let Some(c) = it.next() { match c { '"' => break, '\\' => match it.next() { Some('n') => s.push('\n'), Some(x) => s.push(x), None => {} }, c => s.push(c) } }
                    if native(&s) && s != "日本語" { out.insert(s); }
                }
                prev = c;
            }
        }
        out
    }
    /// 原文にだけ現れ、その言語の訳には一度も出ない漢字
    pub fn alien(code: &str) -> Vec<char> {
        let l = langs().iter().find(|l| l.code == code).unwrap();
        let own: BTreeSet<char> = l.map.values().flat_map(|s| s.chars()).collect();
        keys().iter().flat_map(|s| s.chars().collect::<Vec<_>>()).filter(|c| matches!(c, '\u{4E00}'..='\u{9FFF}') && !own.contains(c)).collect::<BTreeSet<_>>().into_iter().collect()
    }
    fn holes(s: &str) -> BTreeSet<String> { s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|x| x.0.to_string()).collect() }
    /// 全言語に全文の訳があり、値の差し込み口も揃っていること
    #[test]
    fn every_text_is_translated() {
        let keys = keys();
        assert!(keys.len() > 300, "原文の拾い出しが壊れている: {}", keys.len());
        let mut bad = vec![];
        for l in &langs()[1..] {
            for k in &keys {
                match l.map.get(k) {
                    None => bad.push(format!("{}: 訳なし  {}", l.code, k.replace('\n', "\\n"))),
                    Some(v) if holes(v) != holes(k) => bad.push(format!("{}: 差し込み口が違う  {k}  /  {v}", l.code)),
                    Some(v) if v.chars().any(|c| matches!(c, '\u{3041}'..='\u{30FA}')) => bad.push(format!("{}: 日本語が残っている  {v}", l.code)),
                    _ => {}
                }
            }
            for k in l.map.keys() { if !keys.contains(k) { bad.push(format!("{}: 使われていない訳  {k}", l.code)); } }
        }
        assert!(bad.is_empty(), "{}件\n{}", bad.len(), bad.join("\n"));
    }
    #[test]
    fn locale_picks_language() {
        for (s, c) in [("ja-JP", "ja"), ("en-GB", "en"), ("zh-CN", "zh"), ("zh_TW.UTF-8", "zh"), ("ko-KR", "ko"), ("fr-FR", "en"), ("", "en")] { assert_eq!(langs()[find(s)].code, c, "{s}"); }
    }
}
