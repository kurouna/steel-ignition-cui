//! 設定と記録。1行1項目の文字ファイルに残す。
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Save {
    /// 利用者が選んだ言語。空なら OS に合わせる
    pub lang: String,
    pub trained: bool,
    pub best: i32,
    /// 任務と区分ごとの最短時間
    pub runs: Vec<Run>,
    /// 任務ごとの最高得点
    pub scores: Vec<Score>,
}
/// 任務の最高得点。parts は 帰還, 残り時間, 収支, 転倒
#[derive(Clone, Debug, PartialEq)]
pub struct Score { pub code: String, pub points: i32, pub parts: [i32; 4], pub time: f64, pub clean: bool }
/// 1つの記録。splits は道のりの 1/4, 2/4, 3/4 の通過時刻
#[derive(Clone, Debug, PartialEq)]
pub struct Run { pub code: String, pub class: usize, pub time: f64, pub splits: [f64; 3] }
fn path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STEEL_IGNITION_SAVE") { return Some(p.into()); }
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("XDG_CONFIG_HOME")).map(PathBuf::from).or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".config"))).ok()?;
    Some(base.join("steel-ignition").join("save.txt"))
}
impl Save {
    pub fn parse(s: &str) -> Save {
        let mut v = Save::default();
        for l in s.lines() {
            match l.split_once('=') {
                Some(("lang", x)) => v.lang = x.trim().into(),
                Some(("trained", x)) => v.trained = x.trim() == "1",
                Some(("best", x)) => v.best = x.trim().parse().unwrap_or(0),
                Some(("run", x)) => {
                    let f: Vec<&str> = x.trim().split(',').collect();
                    let n = |i: usize| f.get(i).and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite() && *v >= 0.0);
                    if let (Some(c), Some(k), Some(t), Some(a), Some(b), Some(d)) = (f.first(), n(1), n(2), n(3), n(4), n(5)) { v.runs.push(Run { code: c.to_string(), class: (k as usize).min(1), time: t, splits: [a, b, d] }); }
                }
                Some(("score", x)) => {
                    let f: Vec<&str> = x.trim().split(',').collect();
                    let n = |i: usize| f.get(i).and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite());
                    if let (Some(c), Some(p), Some(a), Some(b), Some(d), Some(e), Some(t), Some(k)) = (f.first(), n(1), n(2), n(3), n(4), n(5), n(6), n(7)) { v.scores.push(Score { code: c.to_string(), points: p as i32, parts: [a as i32, b as i32, d as i32, e as i32], time: t, clean: k == 1.0 }); }
                }
                _ => {}
            }
        }
        v
    }
    pub fn text(&self) -> String {
        let mut s = format!("lang={}\ntrained={}\nbest={}\n", self.lang, self.trained as u8, self.best);
        for r in &self.runs { s += &format!("run={},{},{:.2},{:.2},{:.2},{:.2}\n", r.code, r.class, r.time, r.splits[0], r.splits[1], r.splits[2]); }
        for r in &self.scores { s += &format!("score={},{},{},{},{},{},{:.2},{}\n", r.code, r.points, r.parts[0], r.parts[1], r.parts[2], r.parts[3], r.time, r.clean as u8); }
        s
    }
    pub fn score(&self, code: &str) -> Option<&Score> { self.scores.iter().find(|r| r.code == code) }
    /// 固定任務とランダム任務の最高
    pub fn top(&self, random: bool) -> Option<&Score> { self.scores.iter().filter(|r| r.code.starts_with('#') == random).max_by_key(|r| r.points) }
    pub fn rate(&mut self, n: Score) -> bool {
        if self.score(&n.code).is_some_and(|r| r.points >= n.points) { return false; }
        self.scores.retain(|r| r.code != n.code);
        self.scores.push(n);
        true
    }
    pub fn run(&self, code: &str, class: usize) -> Option<&Run> { self.runs.iter().find(|r| r.code == code && r.class == class) }
    /// 速ければ書き換える。更新したら真
    pub fn record(&mut self, n: Run) -> bool {
        if self.run(&n.code, n.class).is_some_and(|r| r.time <= n.time) { return false; }
        self.runs.retain(|r| !(r.code == n.code && r.class == n.class));
        self.runs.push(n);
        // ランダム任務の記録は新しい40件まで
        while self.runs.iter().filter(|r| r.code.starts_with('#')).count() > 40 { let i = self.runs.iter().position(|r| r.code.starts_with('#')).unwrap(); self.runs.remove(i); }
        true
    }
    pub fn load() -> Save { path().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| Save::parse(&s)).unwrap_or_default() }
    pub fn store(&self) {
        // 試験と撮影では、利用者の記録に触らない
        if cfg!(test) || std::env::args().any(|a| a == "--shot") { return; }
        let Some(p) = path() else { return };
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(p, self.text());
    }
}

/// 文字をクリップボードへ送る。成否を返す
pub fn copy(s: &str) -> bool {
    #[cfg(windows)]
    {
        use std::io::Write;
        use std::process::*;
        let Ok(mut c) = Command::new("clip.exe").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
        let mut b = vec![0xFF, 0xFE];
        for u in s.replace('\n', "\r\n").encode_utf16() { b.extend(u.to_le_bytes()); }
        if let Some(mut i) = c.stdin.take() { let _ = i.write_all(&b); }
        c.wait().map(|x| x.success()).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        // 端末に頼む(OSC 52)。対応の有無は端末から返らない
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut o = String::new();
        for c in s.as_bytes().chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 { o.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
        }
        print!("\x1b]52;c;{o}\x07");
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_round_trips() {
        let s = Save { lang: "ko".into(), trained: true, best: 4820, runs: vec![Run { code: "MSN07".into(), class: 1, time: 41.25, splits: [9.5, 20.0, 30.75] }], scores: vec![Score { code: "MSN04".into(), points: 5180, parts: [3000, 1180, 1000, 0], time: 81.5, clean: true }] };
        assert_eq!(Save::parse(&s.text()), s);
        assert_eq!(Save::parse("garbage\nbest=x\nrun=MSN01,0,abc\nrun=MSN01,0,NaN,1,1,1"), Save::default());
        let mut s = s;
        assert!(!s.record(Run { code: "MSN07".into(), class: 1, time: 50.0, splits: [0.0; 3] }), "遅い記録で上書きしない");
        assert!(s.record(Run { code: "MSN07".into(), class: 1, time: 40.0, splits: [0.0; 3] }) && s.runs.len() == 1);
    }
}
