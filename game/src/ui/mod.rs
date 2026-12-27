//! 画面。状態を読んでセルに書くだけで、状態は変えない。
pub mod boot;
mod brief;
mod cockpit;
mod gauges;
mod hangar;
mod review;
mod shop;
pub use shop::way;
mod title;
mod view;
use crate::{app::*, i18n::{self, tr}, keys, session::Session};
use si_game::{mech::*, score, Lv};
use si_render::{pal::*, sw, Canvas, Rgb};

pub const MIN: (usize, usize) = (180, 50);
/// 標準の配置に足りない画面では、優先度の低い計器を [P] で切り替える
fn compact(cv: &Canvas) -> bool { cv.w < 240 || cv.h < 60 }
fn lap(s: f64) -> String { t!("{0}:{1}", ((s / 60.0) as i32), format!("{:05.2}", s % 60.0)) }
fn clock(s: f64) -> String { let s = s.max(0.0) as i32; t!("{0}:{1}", (s / 60), format!("{:02}", s % 60)) }
fn yen(v: i32) -> String { let a = v.abs(); let s = if a >= 1000 { t!("{0},{1}", (a / 1000), format!("{:03}", a % 1000)) } else { a.to_string() }; t!("{0}{1}", (if v < 0 { "-" } else { "+" }), s) }
fn num(v: i32) -> String { if v >= 1000 { format!("{},{:03}", v / 1000, v % 1000) } else { v.to_string() } }
fn deg(a: f64) -> f64 { a.to_degrees().rem_euclid(360.0) }
fn lvc(l: Lv) -> Rgb { match l { Lv::Info => DIM, Lv::Good => GREEN, Lv::Caution => CAUTION, Lv::Warn => WARN, Lv::Radio => TEXT } }
fn heat(v: f64, warn: f64, max: f64) -> Rgb { if v >= max { WARN } else if v >= warn { CAUTION } else { GREEN } }
fn pcol(p: f64) -> Rgb { if p > 0.20 { WARN } else if p > 0.03 { CAUTION } else { GREEN } }
fn pct(p: f64) -> String { let v = p * 100.0; if v > 0.0 && v < 10.0 { format!("{v:3.1}") } else { format!("{v:3.0}") } }
fn right(cv: &mut Canvas, x: i32, y: i32, s: &str, c: Rgb) { let s = tr(s); cv.put(x - sw(s) as i32, y, s, c, None); }
/// 表示幅 w に収まる所で切り、省略記号を付ける
fn clip(s: &str, w: usize) -> String {
    if sw(s) <= w { return s.into(); }
    let mut o = String::new();
    for c in s.chars() { if sw(&o) + si_render::cw(c) + 1 > w { break; } o.push(c); }
    o + "…"
}
/// 転倒率の表示。計算できていない値は --% と出す
fn risk(p: Option<f64>) -> (String, Rgb) { p.map_or(("--".into(), DIM), |p| (pct(p), pcol(p))) }
/// 桁数で折り返す。空白のある言語では単語の切れ目で折る
fn fold(s: &str, w: usize) -> Vec<String> {
    let (mut out, mut cur) = (vec![], String::new());
    for c in s.chars() {
        if sw(&cur) + si_render::cw(c) > w {
            let k = cur.rfind(' ').filter(|k| *k > cur.len() / 2).map_or(cur.len(), |k| k + 1);
            let rest = cur.split_off(k);
            out.push(cur.trim_end().to_string());
            cur = rest;
        }
        if !(cur.is_empty() && c == ' ') { cur.push(c); }
    }
    out.push(cur);
    out
}
/// 3行の大型数字(3×5の升目を半ブロックで描く)
fn big(cv: &mut Canvas, x: i32, y: i32, s: &str, c: Rgb) -> i32 {
    let g = |ch: char| -> [u8; 5] {
        match ch {
            '0' => [7, 5, 5, 5, 7], '1' => [2, 6, 2, 2, 7], '2' => [7, 1, 7, 4, 7], '3' => [7, 1, 7, 1, 7], '4' => [5, 5, 7, 1, 1],
            '5' => [7, 4, 7, 1, 7], '6' => [7, 4, 7, 5, 7], '7' => [7, 1, 1, 1, 1], '8' => [7, 5, 7, 5, 7], '9' => [7, 5, 7, 1, 7],
            '.' => [0, 0, 0, 0, 2], '-' => [0, 0, 7, 0, 0], '%' => [5, 1, 2, 4, 5], _ => [0; 5],
        }
    };
    let mut cx = x;
    for r in 0..3 { cv.cover(x, y + r, s.len() as i32 * 4 - 1); }
    for ch in s.chars() {
        let m = g(ch);
        for r in 0..3 {
            for k in 0..3 {
                let a = m[r * 2] >> (2 - k) & 1 == 1;
                let b = r < 2 && m[r * 2 + 1] >> (2 - k) & 1 == 1;
                let t = match (a, b) { (true, true) => "█", (true, false) => "▀", (false, true) => "▄", _ => " " };
                if t != " " { cv.put(cx + k as i32, y + r as i32, t, c, None); }
            }
        }
        cx += if ch == '.' { 3 } else { 4 };
    }
    cx
}
fn center(cv: &mut Canvas, y: i32, s: &str, c: Rgb, bg: Option<Rgb>) { let s = tr(s); cv.put((cv.w as i32 - sw(s) as i32) / 2, y, s, c, bg); }

pub fn draw(cv: &mut Canvas, a: &App) {
    cv.lookup = Some(i18n::lookup);
    cv.fill(0, 0, cv.w as i32, cv.h as i32, BG);
    let (w, h) = (cv.w as i32, cv.h as i32);
    if cv.w < MIN.0 || cv.h < MIN.1 {
        let l = ["DISPLAY AREA TOO SMALL", "", &t!("現在 {0} x {1} 桁    必要 {2} x {3} 桁以上    標準 280 x 72 桁", w, h, MIN.0, MIN.1), "",
            "F11 で全画面にし、Ctrl + マイナス(またはCtrl+ホイール)で文字を小さくしてください。", "1920x1080なら約12pt(標準の配置は約9pt)が目安です。大きさを変えると自動で始まります。", "", "Ctrl+C で終了"];
        for (i, s) in l.iter().enumerate() { let s = tr(s); cv.put(((w - sw(s) as i32) / 2).max(0), h / 2 - 4 + i as i32, s, if i == 0 { CAUTION } else { TEXT }, None); }
        return;
    }
    match (&a.scene, &a.play) {
        (Scene::Play(c), Some(s)) => cockpit::draw(cv, a, c, s),
        (Scene::Review { peek }, Some(s)) => review::draw(cv, a, s, *peek),
        (Scene::Hangar(h), _) => hangar::draw(cv, a, h),
        (Scene::Boot(n), _) => boot::draw(cv, a, *n),
        (Scene::Shop(s), _) => shop::draw(cv, a, s),
        _ => title::draw(cv, a),
    }
    if let Some(n) = a.lesson() { cockpit::lesson(cv, a, n); }
    match a.overlay {
        Overlay::Help => help(cv),
        Overlay::Ime => notice(cv, "日本語入力がONです。半角/全角キーでOFFにしてください(停止中)"),
        Overlay::Pause { sos } => pause(cv, a, sos),
        Overlay::Setup(row) => setup(cv, a, row),
        Overlay::Paste => paste(cv, a),
        Overlay::Brief => { if let Some(s) = &a.play { brief::brief(cv, s); } if let Some((_, s)) = &a.notice { notice(cv, s); } }
        Overlay::None => if let Some((_, s)) = &a.notice { notice(cv, s); },
    }
}
fn notice(cv: &mut Canvas, s: &str) {
    let s = tr(s);
    let w = sw(s) as i32 + 8;
    let (x, y) = ((cv.w as i32 - w) / 2, cv.h as i32 / 2 - 2);
    cv.panel(x, y, w, 5, "SYSTEM", CAUTION);
    cv.put(x + 4, y + 2, s, TEXT, None);
}
/// 停止中の選択肢。いまできることだけを並べる
fn pause(cv: &mut Canvas, a: &App, sos: bool) {
    let live = matches!(a.scene, Scene::Play(_));
    let keep = a.can_park();
    let mut v: Vec<(&str, &str)> = vec![("Esc", if live { "操縦に戻る" } else { "戻る" })];
    if live && !a.play.as_ref().is_some_and(|s| s.contract()) { v.push(("R", "同じ条件でやり直す")); }
    if live && a.can_abandon() { v.push(if sos { ("Enter", "救難信号を出して退く(未帰還になる)") } else { ("U", "救難信号を出す(未帰還になる)") }); }
    v.push(("O", "設定"));
    v.push(("M", if keep { "中断してタイトルへ(続きから再開できる)" } else { "タイトルへ" }));
    v.push(("Q", if keep { "中断して終了(続きから再開できる)" } else { "終了" }));
    let w = v.iter().map(|q| sw(tr(q.1))).max().unwrap() as i32 + 16;
    let h = v.len() as i32 * 2 + 3;
    let (x, y) = ((cv.w as i32 - w) / 2, (cv.h as i32 - h) / 2);
    cv.panel(x, y, w, h, "PAUSE  停止中", CAUTION);
    for (i, (k, s)) in v.iter().enumerate() { let yy = y + 2 + i as i32 * 2; cv.put(x + 4, yy, &t!("[{0}]", k), CMD, None); cv.put(x + 12, yy, s, if sos && *k == "Enter" { WARN } else { TEXT }, None); }
}
fn onoff(b: bool) -> &'static str { if b { "ON" } else { "OFF" } }
/// 設定。どれも次に起動した時まで覚えている
fn setup(cv: &mut Canvas, a: &App, row: usize) {
    let v = [("言語", i18n::langs()[i18n::current()].name.as_str(), "表示の言語"), ("音", onoff(!a.profile.mute), "効果音。操縦中も [M] で切り替えられる"), ("次の一手", onoff(!a.profile.quiet), "いま押すとよいキーを照準の下に出す。危ない時は時間も遅くなる")];
    let w = 104.min(cv.w as i32 - 8);
    let h = v.len() as i32 * 2 + 6;
    let (x, y) = ((cv.w as i32 - w) / 2, (cv.h as i32 - h) / 2);
    cv.panel(x, y, w, h, "SETUP  設定", CMD);
    for (i, (n, s, why)) in v.iter().enumerate() {
        let (yy, on) = (y + 2 + i as i32 * 2, i == row);
        cv.put(x + 2, yy, if on { "▶" } else { " " }, CMD, None);
        cv.put(x + 4, yy, n, if on { TEXT } else { DIM }, None);
        cv.put(x + 18, yy, &format!("◀ {s} ▶"), if on { CMD } else { DIM }, None);
        cv.put(x + 34, yy, why, DIM, None);
    }
    cv.put(x + 4, y + h - 3, "[↑][↓] 選ぶ   [←][→] 変える   [Esc] 戻る", DIM, None);
}
/// リプレイコードを貼る欄。長いので、最後の数十字と文字数だけを出す
fn paste(cv: &mut Canvas, a: &App) {
    let w = 104.min(cv.w as i32 - 8);
    let (x, y) = ((cv.w as i32 - w) / 2, cv.h as i32 / 2 - 6);
    cv.panel(x, y, w, 12, "REPLAY  コードを貼る", CMD);
    cv.put(x + 4, y + 2, "Ctrl+V か右クリックで貼り付ける。前後に文章が付いたままでよい。", TEXT, None);
    // 端末ごとに幅の違う字を枠に出さない
    let s: Vec<char> = a.paste.chars().map(|c| if c.is_ascii_graphic() { c } else { ' ' }).collect();
    let room = w as usize - 14;
    let k = cv.put(x + 4, y + 4, "> ", GREEN, None);
    let k = cv.put(k, y + 4, &s[s.len().saturating_sub(room)..].iter().collect::<String>(), CMD, None);
    cv.put(k, y + 4, "█", GREEN, None);
    let k = cv.put(x + 4, y + 6, &t!("{0}字", s.len()), DIM, None);
    if let Some(e) = a.trouble { cv.put(k + 3, y + 6, e, WARN, None); }
    cv.put(x + 4, y + 8, "見るだけなので、自分の記録は変わらない。", DIM, None);
    cv.put(x + 4, y + 9, "[Enter] 再生   [Esc] 戻る", DIM, None);
}
fn header(cv: &mut Canvas, a: &App, mode: &str) {
    let w = cv.w as i32;
    cv.fill(0, 0, w, 1, Rgb(0x0C, 0x20, 0x16));
    let x = cv.put(0, 0, " STEEL IGNITION ", BG, Some(GREEN));
    let play = a.play.as_ref().filter(|_| matches!(a.scene, Scene::Play(_) | Scene::Review { .. }));
    match play {
        Some(s) => { cv.put(x + 1, 0, &t!("KRG-7 カガリ  {0}t   {1} {2}   {3}{4}", format!("{:.1}", s.run.mech.weight()), s.run.m.id, s.run.m.name, mode, (if a.slowed() || s.focus > 0.0 { "   x0.25" } else { "" })), TEXT, None); }
        None => { cv.put(x + 1, 0, &t!("KRG-7 カガリ   {0}", mode), TEXT, None); }
    }
    let Some(s) = play else { return };
    // 計時。区間を通るたびに、自分の記録との差を出す
    if !s.run.calm && w > 190 {
        let mut o = t!("TIME {0}", (lap(s.run.clock)));
        let mut c = TEXT;
        if let Some((i, d)) = s.delta().filter(|_| !s.run.over()) { o += &t!("  区間{0} {1}", i, format!("{:+.2}", d)); c = if d <= 0.0 { GREEN } else { CAUTION }; }
        else if let Some(r) = &s.rival { o += &t!("  自己ベスト {0}", (lap(r.time))); }
        cv.put(w / 2 - 14, 0, &o, c, None);
    }
    if !matches!(a.scene, Scene::Play(_)) && !a.opts.diag { return; }
    // CPUの使い道。端末側の計測値は [F9] で切り替える
    let (n, f) = (&a.meter, &s.ahead);
    let o = if a.opts.diag { format!("FORESIGHT {:3.0}ms  SIM {:4.1}ms  DRAW {:3.1}ms  {:3.0}kB/f  {:2.0}fps ", f.ms, n.sim_ms, n.draw_ms, n.bytes as f64 / 1000.0, n.fps) } else { t!("先読み {0}通り x {1}/秒 ", (f.keep().map_or("--".into(), |q| q.n.to_string())), format!("{:.0}", (1000.0 / f.ms.max(1.0)).min(30.0))) };
    right(cv, w, 0, &o, DIM);
}
/// 操作一覧。中身はキーの表そのもの
fn help(cv: &mut Canvas) {
    let read: [(&str, &str); 6] = [("×  ●", "重心とバランス点。●へ足を置けば止まれる"), ("○  □", "足が届く限界と足裏。水色は次の着地点"), ("─", "これから1歩ぶんの重心の動き"), ("◇", "踏ん張った時の足場。[B] の間だけ出る"), ("◆ ◇ ▣", "地図: 見えている敵、見失った敵、回収船"), ("水色 橙", "先読みの線: 中央の見通し、下位5%の見通し")];
    let k: Vec<&keys::Row> = keys::DRIVE.iter().collect();
    let down: Vec<&keys::Row> = keys::DOWN.iter().filter(|r| !k.iter().any(|q| q.keys == r.keys)).collect();
    let (w, h) = (82, (k.len() + down.len()) as i32 + 17);
    let (x, y) = ((cv.w as i32 - w) / 2, (cv.h as i32 - h) / 2);
    cv.dim_except(&[], 0.6);
    cv.panel(x, y, w, h, "HELP  操作", CMD);
    let mut yy = y + 1;
    let mut row = |cv: &mut Canvas, a: &str, b: &str| { cv.put(x + 3, yy, a, CMD, None); cv.put(x + 17, yy, b, TEXT, None); yy += 1; };
    for r in &k { row(cv, r.keys, r.help); }
    cv.put(x + 3, y + 2 + k.len() as i32, "転倒したら", DIM, None);
    yy = y + 3 + k.len() as i32;
    let mut row = |cv: &mut Canvas, a: &str, b: &str| { cv.put(x + 3, yy, a, CMD, None); cv.put(x + 17, yy, b, TEXT, None); yy += 1; };
    for r in &down { row(cv, r.keys, r.help); }
    let yy = y + 4 + (k.len() + down.len()) as i32;
    cv.put(x + 3, yy, "計器の見方", DIM, None);
    for (i, (a, b)) in read.iter().enumerate() { cv.put(x + 3, yy + 1 + i as i32, a, CMD, None); cv.put(x + 17, yy + 1 + i as i32, b, TEXT, None); }
    cv.put(x + 3, y + h - 5, "迷ったら画面の下の FORESIGHT。赤ければ減速か踏ん張り。", CAUTION, None);
    cv.put(x + 3, y + h - 3, "開いている間は時間が止まる。何かキーを押すと戻る", DIM, None);
}

// 訳の拾い出しはこの印より前だけを読むので、必ず末尾に置く
#[cfg(test)]
mod tests;
