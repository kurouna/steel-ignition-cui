//! 画面。状態を読んでセルに書くだけで、状態は変えない。
use crate::{game::*, i18n::{self, tr}, mission::*};
use si_render::{math::hash, pal::*, sw, Canvas, Cell, Dots, Rgb, View};
use si_sim::{balance::*, plant::*};

pub const MIN: (usize, usize) = (180, 50);
/// 標準の配置に足りない画面では、優先度の低い計器を [P] で切り替える
fn compact(cv: &Canvas) -> bool { cv.w < 240 || cv.h < 60 }
fn lap(s: f64) -> String { t!("{0}:{1}", ((s / 60.0) as i32), format!("{:05.2}", s % 60.0)) }
fn clock(s: f64) -> String { let s = s.max(0.0) as i32; t!("{0}:{1}", (s / 60), format!("{:02}", s % 60)) }
fn yen(v: i32) -> String { let a = v.abs(); let s = if a >= 1000 { t!("{0},{1}", (a / 1000), format!("{:03}", a % 1000)) } else { a.to_string() }; t!("{0}{1}", (if v < 0 { "-" } else { "+" }), s) }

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

/// 3行の大型数字(3×5の升目を半ブロックで描く)
/// 桁数で折り返す。空白のある言語では単語の切れ目で折る
fn wrap(s: &str, w: usize) -> Vec<String> {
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
fn big(cv: &mut Canvas, x: i32, y: i32, s: &str, c: Rgb) -> i32 {
    let g = |ch: char| -> [u8; 5] {
        match ch {
            '0' => [7, 5, 5, 5, 7], '1' => [2, 6, 2, 2, 7], '2' => [7, 1, 7, 4, 7], '3' => [7, 1, 7, 1, 7], '4' => [5, 5, 7, 1, 1],
            '5' => [7, 4, 7, 1, 7], '6' => [7, 4, 7, 5, 7], '7' => [7, 1, 1, 1, 1], '8' => [7, 5, 7, 5, 7], '9' => [7, 5, 7, 1, 7],
            '.' => [0, 0, 0, 0, 2], '-' => [0, 0, 7, 0, 0], '%' => [5, 1, 2, 4, 5], _ => [0; 5],
        }
    };
    let mut cx = x;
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

pub fn draw(cv: &mut Canvas, g: &Game) {
    cv.lookup = Some(i18n::lookup);
    cv.fill(0, 0, cv.w as i32, cv.h as i32, BG);
    let (w, h) = (cv.w as i32, cv.h as i32);
    if cv.w < MIN.0 || cv.h < MIN.1 {
        let l = ["DISPLAY AREA TOO SMALL", "", &t!("現在 {0} x {1} 桁    必要 {2} x {3} 桁以上    標準 280 x 72 桁", w, h, MIN.0, MIN.1), "",
            "F11 で全画面にし、Ctrl + マイナス(またはCtrl+ホイール)で文字を小さくしてください。", "1920x1080なら約12pt(標準の配置は約9pt)が目安です。大きさを変えると自動で始まります。", "", "Ctrl+C で終了"];
        for (i, s) in l.iter().enumerate() { let s = tr(s); cv.put(((w - sw(s) as i32) / 2).max(0), h / 2 - 4 + i as i32, s, if i == 0 { CAUTION } else { TEXT }, None); }
        return;
    }
    match g.screen { Screen::Title => title(cv, g), Screen::Boot => boot(cv, g), Screen::Hangar => hangar(cv, g), Screen::Cockpit => cockpit(cv, g), Screen::Review => review(cv, g), Screen::Repair => repair(cv, g) }
    if let (Some(n), Screen::Cockpit) = (g.tut, g.screen) { lesson(cv, g, n); }
    if g.help { help(cv); }
    if let Some((_, s)) = &g.notice { notice(cv, s); }
    if g.ime { notice(cv, "日本語入力がONです。半角/全角キーでOFFにしてください(停止中)"); }
    else if g.paused { notice(cv, "PAUSE   [Esc] 再開   [M] タイトルへ   [Q] 終了"); }
}
fn notice(cv: &mut Canvas, s: &str) {
    let s = tr(s);
    let w = sw(s) as i32 + 8;
    let (x, y) = ((cv.w as i32 - w) / 2, cv.h as i32 / 2 - 2);
    cv.panel(x, y, w, 5, "SYSTEM", CAUTION);
    cv.put(x + 4, y + 2, s, TEXT, None);
}
fn header(cv: &mut Canvas, g: &Game, mode: &str) {
    let w = cv.w as i32;
    cv.fill(0, 0, w, 1, Rgb(0x0C, 0x20, 0x16));
    let x = cv.put(0, 0, " STEEL IGNITION ", BG, Some(GREEN));
    cv.put(x + 1, 0, &t!("KRG-7 篝  {0}t   {1} {2}   {3}{4}", format!("{:.1}", g.weight()), g.m.label(), g.m.name, mode, (if g.slowed() { "   x0.25" } else { "" })), TEXT, None);
    // 計時。区間を通るたびに、自分の記録との差を出す
    if g.drill && w > 190 {
        let mut s = t!("TIME {0}", (lap(g.clock)));
        let mut c = TEXT;
        if let Some((i, d)) = g.delta().filter(|_| g.screen == Screen::Cockpit) { s += &t!("  区間{0} {1}", i, format!("{:+.2}", d)); c = if d <= 0.0 { GREEN } else { CAUTION }; }
        else if let Some(r) = g.rival() { s += &t!("  自己ベスト {0}", (lap(r.time))); }
        cv.put(w / 2 - 14, 0, &s, c, None);
    }
    // CPUの使い道。端末側の計測値は [F9] で切り替える
    let s = if g.diag { format!("FORESIGHT {:3.0}ms  SIM {:4.1}ms  DRAW {:3.1}ms  {:3.0}kB/f  {:2.0}fps ", g.fan_ms, g.sim_ms, g.draw_ms, g.bytes as f64 / 1000.0, g.fps) } else { t!("先読み {0}通り x {1}/秒 ", g.paths(), format!("{:.0}", g.fan_rate())) };
    right(cv, w, 0, &s, DIM);
}

// ───────────────────────── タイトルと訓練 ─────────────────────────

const LOGO: [&str; 5] = ["███████ ████████ ███████ ███████ ██          ██  ██████  ███    ██ ██ ████████ ██  ██████  ███    ██",
    "██         ██    ██      ██      ██          ██ ██       ████   ██ ██    ██    ██ ██    ██ ████   ██",
    "███████    ██    █████   █████   ██          ██ ██   ███ ██ ██  ██ ██    ██    ██ ██    ██ ██ ██  ██",
    "     ██    ██    ██      ██      ██          ██ ██    ██ ██  ██ ██ ██    ██    ██ ██    ██ ██  ██ ██",
    "███████    ██    ███████ ███████ ███████     ██  ██████  ██   ████ ██    ██    ██  ██████  ██   ████"];
fn logo(cv: &mut Canvas, y: i32) {
    let x = (cv.w as i32 - 102) / 2;
    for (i, l) in LOGO.iter().enumerate() { cv.put(x, y + i as i32, l, GREEN.mix(Rgb(0x10, 0x60, 0x40), i as f32 * 0.16), None); }
}
fn center(cv: &mut Canvas, y: i32, s: &str, c: Rgb, bg: Option<Rgb>) { let s = tr(s); cv.put((cv.w as i32 - sw(s) as i32) / 2, y, s, c, bg); }

/// (項目, 説明, 場面番号。9 は終了)
pub const MENU: [(&str, &str, usize); 11] = [("操作訓練", "約3分で、歩く・撃つ・起きるを覚える", 8), ("契約 灰浜の三本", "帰路3本。直す場所を選んで続ける", 15), ("全行程 灰浜第三埠頭", "整備から始めて、容器を持ち帰る", 2),
    ("帰路 灰浜第三埠頭", "", 10), ("帰路 霧の操車場", "", 11), ("帰路 強風の高架", "", 12), ("帰路 封鎖線の突破", "", 13), ("ランダム任務", "", 14),
    ("転倒の例を見る", "なぜ倒れ、どうすれば防げたか", 4), ("帰還の例を見る", "帰り着いた記録とスコア", 7), ("終了", "", 9)];
/// 3桁ごとに区切る
fn num(v: i32) -> String { if v >= 1000 { format!("{},{:03}", v / 1000, v % 1000) } else { v.to_string() } }
/// 記録が無い行に薄く出す目安(評価B)
const PAR: i32 = 3200;

fn title(cv: &mut Canvas, g: &Game) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    let top = ((h - 44) / 2).max(1);
    logo(cv, top);
    center(cv, top + 6, "窓のない操縦席で、24トンの二足機を、自分の脚で帰らせる。", TEXT, None);
    // 筐体の最上段にあたる帯。選ばなくても、いつも見える
    let top_of = |r: bool| g.save.top(r).map_or("----- -".to_string(), |s| format!("{} {} {}", s.code, num(s.points), rank_of(s.points)));
    let hi = [("HI-SCORE", String::new()), ("契約", "----- -".into()), ("任務", top_of(false)), ("ランダム任務", top_of(true))];
    let tw: i32 = hi.iter().map(|(a, b)| (sw(tr(a)) + sw(b)) as i32 + 5).sum::<i32>() - 4;
    let mut x = (w - tw) / 2;
    for (i, (a, b)) in hi.iter().enumerate() { x = cv.put(x, top + 8, a, if i == 0 { CAUTION } else { DIM }, None) + 1; x = cv.put(x, top + 8, b, if b.starts_with('-') { DIM } else { TEXT }, None) + 4 - (i == 0) as i32; }
    let bw = 104;
    let (x, y) = ((w - bw) / 2, top + 10);
    let n = MENU.len() as i32;
    cv.panel(x, y, bw, n * 2 + 1, "MENU", GREEN);
    for (i, (n, s, k)) in MENU.iter().enumerate() {
        let yy = y + 1 + i as i32 * 2;
        let on = i == g.menu;
        let s = match k { 10..=13 => MISSIONS[k - 10].hint.to_string(), 14 => t!("◀ #{0} ▶  番号ごとに条件が変わる", format!("{:05}", g.seed)), _ => s.to_string() };
        cv.put(x + 3, yy, &t!("{0} {1} ", (if on { "▶" } else { " " }), n), if on { BG } else { TEXT }, if on { Some(GREEN) } else { None });
        // 右端に自己最高を並べる
        let has = (10..=15).contains(k);
        cv.put(x + 32, yy, &clip(tr(&s), if has { 48 } else { 68 }), if on { TEXT } else { DIM }, None);
        if !has { continue; }
        match g.save.score(&code_of(g, *k)) {
            Some(r) => { right(cv, x + bw - 2, yy, &format!("{} {} {:>7} {}", rank_of(r.points), num(r.points), lap(r.time), if r.clean { "◆" } else { " " }), if on { CMD } else { GREEN }); }
            None => right(cv, x + bw - 2, yy, &t!("目安 {0}  -:--.--  ", num(if *k == 15 { 11_000 } else { PAR })), FRAME),
        }
    }
    // 選んでいる行の詳細
    let y = y + n * 2 + 1;
    let k = MENU[g.menu].2;
    cv.panel(x, y, bw, 7, "RECORD", CMD);
    let code = code_of(g, k);
    if (10..=14).contains(&k) {
        if k == 14 { cv.put(x + 3, y + 1, "[←][→] 番号を変える   [R] 引き直す   最初の番号は日替わりで、全員同じ", DIM, None); }
        else { let m = MISSIONS[k - 10]; cv.put(x + 3, y + 1, &t!("期限 {0}   距離 {1}m   敵 {2}   突風 {3}m/s²   発煙弾 {4}", (clock(m.tide)), format!("{:.0}", m.dist), m.foes, format!("{:.2}", m.gust), m.smoke), TEXT, None); }
        if let Some(r) = g.save.score(&code) {
            // 内訳。最も取りこぼした所だけ明るくする
            let full = [3000, 1600, 1300, 0];
            let worst = (0..4).max_by_key(|i| full[*i] - r.parts[*i]).unwrap();
            let mut xx = x + 3;
            for (i, n) in ["帰還", "残り時間", "収支", "転倒"].iter().enumerate() { let c = if i == worst { CAUTION } else { DIM }; xx = cv.put(xx, y + 2, n, c, None) + 1; xx = cv.put(xx, y + 2, &if full[i] > 0 { format!("{}/{}", num(r.parts[i]), num(full[i])) } else { r.parts[i].to_string() }, c, None) + 3; }
            match to_next(r.points) { Some((c, n)) => { cv.put(x + 3, y + 3, &t!("{0} まで あと {1}点", c, num(n)), CMD, None); } None => { cv.put(x + 3, y + 3, "評価S 達成。残るのは時間だけ", CMD, None); } }
        } else { cv.put(x + 3, y + 2, "未挑戦。帰還すると、ここに記録が残る", TEXT, None); }
        for (i, (c, s)) in [(1, "完全帰還"), (0, "制限なし")].iter().enumerate() {
            let r = g.save.run(&code, *c).map_or("-:--.--".to_string(), |r| lap(r.time));
            cv.put(x + 3 + i as i32 * 30, y + 4, s, DIM, None);
            cv.put(x + 18 + i as i32 * 30, y + 4, &r, CMD, None);
        }
        cv.put(x + 3, y + 5, "◆ 完全帰還 = 荷物あり・転倒なし・投棄なし", DIM, None);
    } else if k == 15 {
        cv.put(x + 3, y + 1, "修理予算 1,840 で始める。期限内に帰るたびに +600、未帰還は回収費 -1,200", TEXT, None);
        for i in 0..3 { cv.put(x + 3, y + 2 + i, &t!("{0}. ----- -", (i + 1)), DIM, None); }
    } else { cv.put(x + 3, y + 3, if g.save.scores.is_empty() { "まず訓練(約3分)。帰還すると、ここに記録が残る" } else { "右端の数字が自己最高。◆ は荷物あり・転倒なし・投棄なし" }, DIM, None); }
    // 言語名はそれぞれの言語で書く
    let l = i18n::langs();
    let tw: i32 = l.iter().map(|l| sw(&l.name) as i32 + 4).sum::<i32>() + 16;
    let mut lx = cv.put((w - tw) / 2, y + 8, "[L] LANGUAGE  ", CMD, None);
    for (i, l) in l.iter().enumerate() { let on = i == i18n::current(); lx = cv.put(lx, y + 8, &format!(" {} ", l.name), if on { BG } else { DIM }, if on { Some(CMD) } else { None }) + 2; }
    center(cv, y + 10, "[↑][↓] 選ぶ   [Enter] 決定   [H] 操作一覧   [Esc] 停止", CMD, None);
}
fn code_of(g: &Game, k: usize) -> String { match k { 10..=13 => MISSIONS[k - 10].code.into(), 14 => format!("#{:05}", g.seed), _ => "CON".into() } }

// ───────────────────────── 修理 ─────────────────────────

/// (部位, 現在, 修理後, 価格)。モックでは1本目を終えた例を固定で見せる
const FIX: [(&str, &str, &str, i32); 8] = [("右膝 応急処置", "72%", "85%", 300), ("右膝 シリンダ交換", "72%", "100%", 780), ("左膝 応急処置", "70%", "83%", 300), ("左膝 シリンダ交換", "70%", "100%", 780),
    ("B系 配管", "漏れ", "正常", 240), ("頭部センサ", "欠落 25%", "欠落 5%", 220), ("姿勢計 1基", "2/3基", "3/3基", 300), ("120mm砲 再装着", "なし", "あり", 900)];
const FUND: i32 = 2440;
fn spent(g: &Game) -> i32 { (0..8).filter(|i| g.fix[*i]).map(|i| FIX[i].3).sum() }
/// 同じ膝の応急と交換は、どちらか一方だけ
pub fn toggle_fix(g: &mut Game) {
    let i = g.fix_row;
    let keep = g.fix;
    g.fix[i] ^= true;
    if i < 4 && g.fix[i] { g.fix[i ^ 1] = false; }
    if spent(g) > FUND { g.fix = keep; g.tell("修理予算が足りない"); }
}
fn repair(cv: &mut Canvas, g: &Game) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, g, "REPAIR");
    // 広い画面でも、表の左右が離れないよう幅を抑えて中央に置く
    let tw = (w - 2).min(178);
    let (x0, y0) = ((w - tw) / 2, ((h - 34) / 3).max(2));
    let lw = tw * 54 / 100;
    let ph = 32.min(h - 6);
    cv.panel(x0, y0, lw, ph, "REPAIR  どこを直すか", GREEN);
    cv.put(x0 + 3, y0 + 2, "部位", DIM, None);
    right(cv, x0 + lw * 56 / 100, y0 + 2, "いま", DIM);
    cv.put(x0 + lw * 56 / 100 + 5, y0 + 2, "修理後", DIM, None);
    right(cv, x0 + lw - 2, y0 + 2, "価格", DIM);
    for (i, (n, a, b, c)) in FIX.iter().enumerate() {
        let y = y0 + 4 + i as i32 * 2;
        let (on, sel) = (g.fix[i], i == g.fix_row);
        cv.put(x0 + 1, y, if sel { "▶" } else { " " }, CMD, None);
        cv.put(x0 + 3, y, if on { "[■]" } else { "[ ]" }, if on { CMD } else { DIM }, None);
        cv.put(x0 + 7, y, n, if on || sel { TEXT } else { DIM }, None);
        right(cv, x0 + lw * 56 / 100, y, a, CAUTION);
        cv.put(x0 + lw * 56 / 100 + 2, y, "→", DIM, None);
        cv.put(x0 + lw * 56 / 100 + 5, y, b, if on { GREEN } else { DIM }, None);
        right(cv, x0 + lw - 2, y, &num(*c), if on { CMD } else { DIM });
    }
    let y = y0 + 21;
    let s = spent(g);
    cv.put(x0 + 3, y, "修理予算", TEXT, None);
    right(cv, x0 + lw - 2, y, &format!("{} → {}", num(FUND), num(FUND - s)), if s > 0 { CMD } else { TEXT });
    cv.bar(x0 + 3, y + 1, lw - 6, (FUND - s) as f32 / FUND as f32, GREEN, None);
    for (i, s) in ["残した予算は、そのまま契約の得点になる。", "直さない損傷は、次の任務へ持ち越す。"].iter().enumerate() { cv.put(x0 + 3, y + 3 + i as i32, s, DIM, None); }
    // 右: 行き先と、直した場合の見通し
    let (x, rw) = (x0 + lw, tw - lw);
    cv.panel(x, y0, rw, 12, "NEXT  次の任務", CMD);
    for (i, m) in [MISSIONS[1], MISSIONS[2]].iter().enumerate() {
        let on = i == g.leg;
        let yy = y0 + 2 + i as i32 * 4;
        cv.put(x + 2, yy, &t!("{0} {1} {2} ", (if on { "▶" } else { " " }), m.code, m.name), if on { BG } else { DIM }, if on { Some(GREEN) } else { None });
        cv.put(x + 4, yy + 1, m.hint, if on { TEXT } else { DIM }, None);
        cv.put(x + 4, yy + 2, &t!("期限 {0}  突風 {1}  敵 {2}", (clock(m.tide)), format!("{:.2}", m.gust), m.foes), DIM, None);
    }
    cv.put(x + 2, y0 + 10, "[←][→] 行き先を変える   3本目は MSN10 封鎖線の突破", DIM, None);
    cv.panel(x, y0 + 12, rw, ph - 12, "FORESIGHT  容器を抱えた時の転倒率", CMD);
    let m = MISSIONS[1 + g.leg];
    let knee = [if g.fix[3] { 1.0 } else if g.fix[2] { 0.83 } else { 0.70 }, if g.fix[1] { 1.0 } else if g.fix[0] { 0.85 } else { 0.72 }];
    right(cv, x + rw - 16, y0 + 14, "修理前", DIM);
    right(cv, x + rw - 3, y0 + 14, "修理後", DIM);
    for (i, (k, hit)) in [(3usize, false), (4, false), (3, true), (4, true)].iter().enumerate() {
        let yy = y0 + 16 + i as i32 * 2;
        cv.put(x + 3, yy, &t!("{0} {1}{2}", (GEARS[*k].0), format!("{:.1} m/s", GEARS[*k].1), (if *hit { " で被弾" } else { "" })), TEXT, None);
        let shot = hit.then_some(si_sim::foresight::Shot { delay: 0.1, impulse: [HIT / si_sim::foresight::RECOIL_LEVER, 0.0], count: 1, interval: 1.0, spread: 0.7, braced: false });
        let p = |knee| { let e = Env { knee, gust: m.gust, mu: m.mu, load: 1.075, shift: [-0.11, 0.06], ..Env::default() }; let c = Cmd { speed: GEARS[*k].1, ..Cmd::default() }; let mut s = State::new([0.0; 2], 0.0); let mut r = si_sim::Rng::new(5); let ok = Env { knee: [1.0; 2], ..e }; for _ in 0..600 { s.step(0.01, &c, &ok, &mut r); } si_sim::foresight::predict(&s, &c, &e, shot, 128, 3).p() };
        // 漏れたままなら、隔離して力が85%に落ちた状態で比べる
        let leak = |on: bool| if on { 1.0 } else { 0.85 };
        for (q, xx) in [(p([0.70, 0.72 * leak(false)]), x + rw - 16), (p([knee[0], knee[1] * leak(g.fix[4])]), x + rw - 3)] { right(cv, xx, yy, &t!("{0}%", pct(q)), pcol(q)); }
    }
    cv.put(x + 3, y0 + 25, "漏れた系統は、隔離した力(85%)で計算", DIM, None);
    cv.put(1, h - 1, "↑↓ 選ぶ   Space 直す/やめる   ←→ 行き先   Enter 出撃   Esc 停止", DIM, None);
}

/// (見出し, やること, キー, なぜ, 明るく残す計器)
pub const TUT: [(&str, &str, &str, &str, &[&str]); 7] = [
    ("歩く", "速度を「巡航」まで上げる", "[W] を2回", "速さは段で指示する。押し続けなくてよい。機体は遅れて付いてくる", &["DRIVE", "MACHINE"]),
    ("止まる", "停止を指示して、止まりきるまで待つ", "[X]", "24トンはすぐには止まれない。止まるにも数歩かかる", &["DRIVE", "BALANCE"]),
    ("先読みを見る", "「強行」まで上げ、赤くなったらすぐ「巡航」へ戻す", "[W] を2回 → 赤くなったら [S] を2回", "先読みは5秒先に倒れる確率。赤くなったら、まだ間に合う", &["DRIVE", "FORESIGHT"]),
    ("構えて撃つ", "敵へ向き、踏ん張り、構えが完成したら撃つ", "[T] → [B] → [Space]", "砲の反動は機体を倒す。「今撃つ」と「踏張って撃つ」を見比べる", &["FORESIGHT", "FWD SENSOR", "DRIVE"]),
    ("隠れる", "灯火を消し、「露見」が下がるのを見る", "[L]", "熱・灯火・測距・動きで見つかる。何かを切れば、何かを失う", &["MISSION", "POWER", "THERMAL"]),
    ("起き上がる", "上になった側の腕と脚で起こす", "[F] → [J] を3回 → [K] → [Space]", "転倒は終わりではない。ただし修理費と時間を失う", &["RECOVERY", "MACHINE"]),
    ("訓練終了", "先読みを見て、急ぐか、止まるか、撃つかを決める", "[Enter] 整備場へ", "撃破は目的ではない。壊れても、自分の脚で帰れば成功", &["FORESIGHT", "MISSION", "FWD SENSOR"])];

fn lesson(cv: &mut Canvas, g: &Game, n: usize) {
    let (t, todo, key, why, focus) = TUT[n];
    let view = cv.panels.iter().find(|p| p.0.starts_with("FWD SENSOR")).map_or([0, 0, cv.w as i32, cv.h as i32], |p| p.1);
    let keep: Vec<[i32; 4]> = cv.panels.iter().filter(|p| focus.iter().any(|f| p.0.starts_with(f))).map(|p| p.1).collect();
    cv.dim_except(&keep, 0.72);
    let w = 82.min(view[2] - 2);
    let (x, y) = (view[0] + (view[2] - w) / 2, if g.down() { view[1] + view[3] - 2 } else { view[1] + view[3] - 10 });
    cv.panel(x, y, w, 9, &t!("訓練 {0}/{1}  {2}", (n + 1), TUT.len(), t), CMD);
    cv.put(x + 3, y + 2, todo, TEXT, None);
    cv.put(x + 3, y + 4, &t!(" {0} ", key), BG, Some(CMD));
    cv.put(x + 3, y + 6, why, DIM, None);
    right(cv, x + w - 2, y + 8, " [N] 次へ飛ばす   [Esc][M] タイトルへ ", DIM);
}

fn help(cv: &mut Canvas) {
    let k: [(&str, &str); 23] = [("W / S", "速度段を上げる / 下げる"), ("X", "停止"), ("A / D", "機体の方位"), ("Q / E", "胴体の向き"), ("T / Z", "敵へ向く / 別の敵を狙う"), ("B", "踏ん張る。射線に沿って足を開く"), ("Space", "発射"), ("1 2 3", "主砲 / 機関砲 / 発煙弾"),
        ("F", "強測距。6秒よく当たるが、見つかる"), ("J", "投棄。軽くなる代わりに何かを失う"), ("L", "灯火の点灯 / 消灯"), ("I", "漏れた油圧系を隔離する"), ("O", "切って浮いた電力を脚へ回す"),
        ("Tab", "狙う部位を変える"), ("R", "放熱器の開閉。閉じると見つかりにくい"), ("V / G", "センサ切替 / 点の描き方"), ("P", "計器の切替(小さい画面)"), (":", "命令を打つ。打つ間は時間が遅くなる"), ("K", "艀に着いたら膝をつく"), ("Y", "検証画面で結果カードをコピー"), ("F6", "同じ任務をやり直す"), ("F9", "端末の計測値"), ("Esc", "停止")];
    let read: [(&str, &str); 4] = [("×  ●", "重心と捕捉点。●へ足を置けば止まれる"), ("○  □", "足が届く限界と足裏。水色は次の着地点"), ("─", "これから1歩ぶんの重心の動き"), ("◇", "踏ん張った時の足場。[B] の間だけ出る")];
    let (w, h) = (78, k.len() as i32 + 14);
    let (x, y) = ((cv.w as i32 - w) / 2, (cv.h as i32 - h) / 2);
    cv.dim_except(&[], 0.6);
    cv.panel(x, y, w, h, "HELP  操作", CMD);
    for (i, (a, b)) in k.iter().enumerate() { cv.put(x + 3, y + 2 + i as i32, a, CMD, None); cv.put(x + 13, y + 2 + i as i32, b, TEXT, None); }
    let yy = y + 3 + k.len() as i32;
    cv.put(x + 3, yy, "BALANCE の見方", DIM, None);
    for (i, (a, b)) in read.iter().enumerate() { cv.put(x + 3, yy + 1 + i as i32, a, CMD, None); cv.put(x + 13, yy + 1 + i as i32, b, TEXT, None); }
    cv.put(x + 3, y + h - 4, "迷ったら左下の「先読み」。赤ければ減速か踏ん張り。", CAUTION, None);
    cv.put(x + 3, y + h - 2, "何かキーを押すと戻る", DIM, None);
}

// ───────────────────────── 操縦席 ─────────────────────────

fn cockpit(cv: &mut Canvas, g: &Game) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, g, ["COMBAT", "RECOVERY"][g.down() as usize]);
    let small = compact(cv);
    let (lw, rw, bh) = if small { (44, 44, 18) } else { (44, 50, 20) };
    let cw = w - lw - rw;
    let vh = h - 1 - bh - 3;
    view(cv, g, lw, 1, cw, vh);
    // 下段: 先読み | 平衡 | 戦術図。平衡は照準の真下
    let by = 1 + vh;
    let side = if small { 38 } else { ((cw - 66) / 2).max(38) };
    let mid = if small { cw - side } else { cw - side * 2 };
    foresight(cv, g, lw, by, side, bh);
    balance(cv, g, lw + side, by, mid, bh);
    let full = h - 4;
    drive(cv, g, 0, 1, lw, 15);
    legs(cv, g, 0, 16, lw, 12);
    status(cv, g, 0, 28, lw, 12);
    fire_control(cv, g, w - rw, 1, rw, 21);
    weapons(cv, g, w - rw, 22, rw, 7);
    if small {
        let (x, y, r) = (w - rw, 29, full - 28);
        match g.page {
            0 => { mission(cv, g, x, y, rw, 8); thermal(cv, g, x, y + 8, rw, r - 8); }
            1 => { power(cv, g, x, y, rw, 11); hydraulics(cv, g, x, y + 11, rw, r - 11); }
            _ => tactical(cv, g, x, y, rw, r),
        }
        log(cv, g, 0, 40, lw, full - 39);
    } else {
        tactical(cv, g, lw + side + mid, by, side, bh);
        mission(cv, g, 0, 40, lw, 8);
        log(cv, g, 0, 48, lw, full - 47);
        power(cv, g, w - rw, 29, rw, 11);
        thermal(cv, g, w - rw, 40, rw, 10);
        hydraulics(cv, g, w - rw, 50, rw, full - 49);
    }
    // 無線・命令行・キー
    let y = h - 3;
    if let Some(l) = g.log.iter().rev().find(|l| l.lv == Lv::Radio) { cv.put(1, y, &t!("{0}> {1}", l.sys, l.msg), TEXT, None); }
    cv.put(1, h - 2, &t!("CMD> {0}", (if g.reply.is_empty() { "[:] で命令入力。例: iso b / rad open / stance brace" } else { &g.reply })), if g.reply.is_empty() { FRAME } else { CMD }, None);
    if g.down() {
        let (_, up) = sides(g);
        cv.put(1, h - 1, &t!("F 武器格納   J {0}腕を接地(3回)   K {1}脚を引き寄せる   Space 起立   : 命令   F5 事後検証   Esc 停止", up, up), DIM, None);
    } else {
        cv.put(1, h - 1, "W/S 速度段  A/D 方位  X 停止  B 踏ん張り  T 敵へ向く  Space 発射  1-3 武装  F 強測距  J 投棄  L 灯火  I 隔離  R 放熱器  O 脚へ電力  V センサ  P 計器  H 操作一覧", DIM, None);
    }
    cmdline(cv, g, lw + cw / 2, 1 + vh / 2 + 5);
    drops(cv, g, lw + cw / 2, 1 + vh / 2 + 5);
}
/// 倒れた側と、上になった側
fn sides(g: &Game) -> (&'static str, &'static str) { if g.fall_side > 0.0 { ("右", "左") } else { ("左", "右") } }
fn cmdline(cv: &mut Canvas, g: &Game, cx: i32, y: i32) {
    // 照準から視線を外さずに打てるよう、照準のすぐ下に重ねる
    let Some(s) = &g.cmdline else { return };
    let w = 64;
    let x = cx - w / 2;
    cv.panel(x, y, w, 5, if g.slow { "命令   時間 x0.25" } else { "命令" }, CMD);
    let x1 = cv.put(x + 2, y + 1, "CMD> ", GREEN, None);
    let x2 = cv.put(x1, y + 1, s, TEXT, None);
    cv.put(x2, y + 1, "█", GREEN, None);
    let c = Game::complete(s);
    if let Some(f) = c.first() { cv.put(x2 + 1, y + 1, &f[s.len()..], DIM, None); }
    let list = if c.is_empty() { "iso b   rad close   stance brace   bus d off   grab   help".to_string() } else { c.iter().take(4).copied().collect::<Vec<_>>().join("  |  ") };
    cv.put(x + 2, y + 2, &list, DIM, None);
    cv.put(x + 2, y + 3, "[Tab] 補完   [Enter] 実行   [Esc] 取消", DIM, None);
}

/// 投棄の選択。捨てた後の転倒率を先に見せる
fn drops(cv: &mut Canvas, g: &Game, cx: i32, y: i32) {
    let Some(p) = &g.drops else { return };
    let w = 74;
    let x = cx - w / 2;
    cv.panel(x, y, w, 9, "投棄  時間 x0.25", CAUTION);
    cv.put(x + 2, y + 1, &t!("今のまま {0}t", format!("{:.1}", g.weight())), DIM, None);
    right(cv, x + w - 2, y + 1, &t!("転倒 {0}%", (pct(g.fans[0].p()))), pcol(g.fans[0].p()));
    for i in 0..4 {
        let yy = y + 2 + i as i32;
        match g.droppable(i) {
            Some((n, t, lost)) => {
                cv.put(x + 2, yy, &t!("[{0}]", (i + 1)), CMD, None);
                cv.put(x + 6, yy, n, TEXT, None);
                right(cv, x + 28, yy, &format!("-{t:.1}t"), GREEN);
                cv.put(x + 30, yy, lost, DIM, None);
                right(cv, x + w - 2, yy, &t!("転倒 {0}%", (pct(p[i]))), pcol(p[i]));
            }
            None => { cv.put(x + 2, yy, &t!("[{0}] --", (i + 1)), FRAME, None); }
        }
    }
    cv.put(x + 2, y + 7, "数字で投棄。元には戻せない。他のキーで閉じる", DIM, None);
}

/// 急ぐ理由と、いまの損得。判断を変える残り時間だけを載せる
fn mission(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "MISSION  時間と収支", if g.tide < 20.0 { WARN } else if g.tide < 60.0 { CAUTION } else { GREEN });
    let row = |cv: &mut Canvas, i: i32, n: &str, v: &str, s: &str, c: Rgb| { cv.put(x + 2, y + i, n, DIM, None); right(cv, x + 17, y + i, v, c); cv.put(x + 19, y + i, s, c, None); };
    let to = if g.carry || g.drill { len(g.st.c) } else { len(sub([-10.0, 400.0], g.st.c)) };
    // 期限に間に合う速さを、いつも横に出す
    let need = (to - 9.0).max(0.0) / g.tide.max(0.1);
    if g.tide > 0.0 { row(cv, 1, "期限", &clock(g.tide), &t!("残り{0}m  要{1}m/s", format!("{:.0}", to), format!("{:.1}", need)), if need > 3.2 { WARN } else if need > 2.4 { CAUTION } else { TEXT }); }
    else { row(cv, 1, "期限", "0:00", &t!("超過{0}秒  残り{1}m", format!("{:.0}", g.late), format!("{:.0}", to)), WARN); }
    match g.oil_left() {
        Some(s) => row(cv, 2, "B系油", &clock(s), "空になるまで", if s < 25.0 { WARN } else { CAUTION }),
        None => row(cv, 2, "B系油", "--", if g.plant.isolated[1] { "隔離中 右脚85%" } else { "漏れなし" }, DIM),
    }
    let burn = (g.plant.supply * BURN).max(1e-6);
    let left = g.plant.fuel / burn;
    row(cv, 3, "燃料", &clock(left), &format!("{:.2}t", g.plant.fuel), if left < 40.0 { WARN } else if left < 90.0 { CAUTION } else { TEXT });
    let (s, k) = g.threat();
    let n = g.others.iter().chain([&g.enemy]).filter(|e| !e.down).count();
    let (v, m, c) = if s > 1e8 { ("--".to_string(), "撃てる敵はいない".to_string(), GREEN) } else if s > AIM { (clock(s - AIM), t!("装填中  敵{0}機", n), if s > 6.0 { GREEN } else { CAUTION }) } else if k < LOCK { ("--".into(), "狙えずにいる".to_string(), GREEN) } else { (format!("{:.1}", s.max(0.0)), "狙っている。外せ".to_string(), WARN) };
    row(cv, 4, "敵の砲", &v, &m, c);
    let l = g.ledger();
    let (a, b): (i32, i32) = (l.iter().map(|q| q.1.max(0)).sum(), l.iter().map(|q| q.1.min(0)).sum());
    row(cv, 5, "収支", &yen(a + b), &t!("報酬{0} 支出{1}", a, (-b)), if a + b < 0 { CAUTION } else { GREEN });
    if h > 7 {
        // 見つかりやすさの内訳。どれを切れば閾値を下回るかが分かる
        let e = g.exposure();
        let sum = 0.10 + g.m.seen + e.iter().sum::<f64>();
        let c = if sum >= LOCK { CAUTION } else { GREEN };
        let k = cv.put(x + 2, y + 6, &t!("露見 {0}/{1}", format!("{:.0}", sum * 100.0), format!("{:.0}", LOCK * 100.0)), c, None);
        let mut k = cv.put(k + 1, y + 6, "(", DIM, None);
        for (i, (n, v)) in ["熱", "灯", "測", "動", "砲"].iter().zip(e).enumerate() { k = cv.put(k + (i > 0) as i32, y + 6, &t!("{0}{1}", n, format!("{:.0}", v * 100.0)), if v > 0.2 { CAUTION } else { DIM }, None); }
        cv.put(k, y + 6, ")", DIM, None);
    }
}

fn echo_color(g: &Game, p: [f32; 3], born: f32, ht: f32, ground: bool, d: f32) -> Option<Rgb> {
    // 残光: 古い点ほど暗い。燐光管の見た目がそのまま情報の古さになる
    let age = g.t as f32 - born;
    let fade = (1.15 - age / 1.5).clamp(0.30, 1.0) * (1.05 - d / 480.0).clamp(0.40, 1.0);
    // 地面は間引き、立っている物を目立たせる
    if ground && g.sensor != Sensor::Lidar && hash((p[0] * 9.0) as i32, (p[1] * 9.0) as i32, 1) > 0.55 { return None; }
    if g.noise > 0.0 && hash((p[0] * 3.0) as i32, (p[2] * 2.0) as i32, (g.t * 9.0) as i32) < g.noise as f32 { return None; }
    let c = match g.sensor {
        Sensor::Thermal => {
            if ground && ht < 0.2 { Rgb(0x5A, 0x2E, 0x10) } else { Rgb(0x70, 0x30, 0x12).mix(Rgb(0xFF, 0xE0, 0x90), ht * 1.4) }
        }
        Sensor::Lidar => {
            let k = (d / 170.0).min(1.0);
            if k < 0.5 { Rgb(0xFF, 0xC8, 0x50).mix(Rgb(0x38, 0xE0, 0x90), k * 2.0) } else { Rgb(0x38, 0xE0, 0x90).mix(Rgb(0x48, 0x78, 0xFF), k * 2.0 - 1.0) }
        }
        Sensor::Fusion => {
            if ground { Rgb(0x18, 0x62, 0x44) } else {
                let k = (p[2] / 26.0).clamp(0.0, 1.0);
                Rgb(0x40, 0xFF, 0x90).mix(Rgb(0xC8, 0xF8, 0xFF), k)
            }
        }
    };
    Some(BG.mix(c, fade))
}

fn view(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    let title = match g.sensor { Sensor::Fusion => "FWD SENSOR  融合", Sensor::Lidar => "FWD SENSOR  LIDAR 距離色", Sensor::Thermal => "FWD SENSOR  赤外" };
    cv.panel(x, y, w, h, title, if g.sensor == Sensor::Thermal { CAUTION } else { GREEN });
    let (vx, vy, vw, vh) = (x + 1, y + 1, w - 2, h - 2);
    let cam = g.cam(1.2);
    let mut v = View::new(vw as usize, vh as usize, &cam);
    if g.plant.bus[2] {
        v.cloud(g.cloud.pts.iter().filter_map(|e| {
            let d = ((e.p[0] - cam.p[0]).powi(2) + (e.p[1] - cam.p[1]).powi(2)).sqrt();
            echo_color(g, e.p, e.born, e.heat, e.ground, d).map(|c| (e.p, c))
        }));
    }
    if !g.down() {
        // これから踏む足跡。物理が計画した着地点そのもの
        for (n, (f, yaw, side)) in g.plan(22).iter().enumerate() {
            let c = BG.mix(if g.health[*side] < 0.9 { CAUTION } else { CMD }, (1.1 - n as f32 * 0.035).min(1.0));
            let (s, k) = yaw.sin_cos();
            let q = |a: f64, b: f64| [(f[0] + a * k + b * s) as f32, (f[1] - a * s + b * k) as f32, 0.05];
            let p = [q(-FOOT[0], -FOOT[1]), q(FOOT[0], -FOOT[1]), q(FOOT[0], FOOT[1]), q(-FOOT[0], FOOT[1])];
            for i in 0..4 { v.line(p[i], p[(i + 1) % 4], c, false); }
        }
    }
    // 地面の区画の縁
    for z in &g.zones {
        let c = match z.kind { Ground::Mud => Rgb(0x9A, 0x6A, 0x30), Ground::Rubble => DIM, Ground::Weak => CAUTION };
        let q = [[z.lo[0], z.lo[1]], [z.hi[0], z.lo[1]], [z.hi[0], z.hi[1]], [z.lo[0], z.hi[1]]].map(|p| [p[0] as f32, p[1] as f32, 0.05]);
        for i in 0..4 { v.line(q[i], q[(i + 1) % 4], c, false); }
    }
    v.blit(cv, vx, vy, BG, g.blocks);
    let at = |p: [f32; 3]| v.project(p).filter(|q| q.0 > 2.0 && q.1 > 2.0 && q.0 < vw as f32 - 3.0 && q.1 < vh as f32 - 2.0).map(|q| (vx + q.0 as i32, vy + q.1 as i32, q.2));
    if g.down() { recovery(cv, g, vx, vy, vw, vh); return; }
    // 地物の札。形は描かず、名前と距離で場所を伝える
    for t in &g.world.tags {
        if let Some((a, b, _)) = at(t.p) {
            let d = ((t.p[0] - cam.p[0]).powi(2) + (t.p[1] - cam.p[1]).powi(2)).sqrt();
            let s = t!("{0} {1}m", t.name, format!("{:.0}", d));
            if a + (sw(&s) as i32) < vx + vw { cv.put(a, b, "┬", DIM, None); cv.put(a, b - 1, &s, DIM, None); }
        }
    }
    for z in &g.zones {
        let p = [((z.lo[0] + z.hi[0]) / 2.0) as f32, ((z.lo[1] + z.hi[1]) / 2.0) as f32, 0.1];
        if let Some((a, b, d)) = at(p) { let s = if d < 45.0 { tr(z.name()) } else { "?" }; if d < 120.0 && a + (sw(s) as i32) < vx + vw { cv.put(a, b, s, CAUTION, None); } }
    }
    for e in &g.others { if let Some((a, b, _)) = at([e.p[0] as f32, e.p[1] as f32, 3.4]) { if a + 6 < vx + vw { cv.put(a, b, &t!("{0} T{1}", (if e.los { "◆" } else { "◇" }), e.id), if e.down { DIM } else { ENEMY }, None); } } }
    // 方位目盛
    let k = vw as f32 / 2.0 / (cam.fov / 2.0).tan();
    let yaw = g.aim_yaw();
    for i in -60..=60 {
        let a = ((deg(yaw) / 5.0).round() + i as f64) * 5.0;
        let r = (a.to_radians() - deg(yaw).to_radians()) as f32;
        if r.abs() > 0.58 { continue; }
        let px = vx + vw / 2 + (r.tan() * k) as i32;
        if a as i64 % 10 == 0 { cv.put(px - 1, vy, &format!("{:03.0}", a.rem_euclid(360.0)), TEXT, None); } else { cv.put(px, vy, "·", DIM, None); }
    }
    let rel = |a: f64| { let d = (a - yaw + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI; (d.abs() < 0.58).then(|| vx + vw / 2 + (d.tan() as f32 * k) as i32) };
    cv.put(vx + vw / 2, vy + 1, "▲", TEXT, None);
    if let Some(px) = rel(g.hdg) { cv.put(px - 1, vy + 1, "[CMD]", CMD, None); }
    if let Some(px) = rel(g.st.yaw) { cv.put(px, vy + 2, "┴ 脚", GREEN, None); }
    if let Some(px) = rel(g.bearing()) { cv.put(px, vy + 1, "◆", ENEMY, None); }
    // 仰角と水平線
    let pl = 40.min(vw / 2 - 6);
    for p in [-10.0f32, -5.0, 0.0, 5.0, 10.0] {
        let py = vy + vh / 2 - ((p.to_radians() - cam.pitch).tan() * k / 2.0) as i32;
        if py > vy + 3 && py < vy + vh - 2 {
            for (s, xx) in [("─── ", vx + vw / 2 - pl), (" ───", vx + vw / 2 + pl - 4)] { cv.put(xx, py, s, if p == 0.0 { TEXT } else { DIM }, None); }
            cv.put(vx + vw / 2 + pl + 1, py, &format!("{p:+.0}"), DIM, None);
        }
    }
    // 照準。敵は立体で描かず、記号と確度で示す
    let (cx, cy) = (vx + vw / 2, vy + vh / 2);
    cv.put(cx - 5, cy, "───", TEXT, None);
    cv.put(cx + 3, cy, "───", TEXT, None);
    cv.put(cx, cy - 2, "│", TEXT, None);
    cv.put(cx, cy + 2, "│", TEXT, None);
    cv.put(cx, cy, "+", TEXT, None);
    let e = &g.enemy;
    let ep = [e.p[0] as f32, e.p[1] as f32, 3.4];
    if let Some((a, b, z)) = at(ep) {
        let c = if e.down { DIM } else { ENEMY };
        let r = (5.0 * k / z).max(3.0) as i32;
        let q = (r / 2).max(2);
        if e.los {
            for (sx, sy, s) in [(-1, -1, "┏━"), (1, -1, "━┓"), (-1, 1, "┗━"), (1, 1, "━┛")] { cv.put(a + sx * r - (sx > 0) as i32, b + sy * q, s, c, None); }
            cv.put(a, b, "◆", c, None);
        } else { cv.put(a - 1, b, "◇?", c, None); }
        let vlen = (e.v[0] * (yaw.cos()) - e.v[1] * yaw.sin()) as f32 * 4.0 * k / z;
        for i in 1..(vlen.abs() as i32).min(24) { cv.put(a + i * vlen.signum() as i32, b, "·", c, None); }
        let st = if e.down { "行動停止" } else if e.broken[3] || e.broken[4] { "歩行障害" } else { "接近中" };
        // 札は行ごとに (文, 色) の並び。右に入らなければ照準の左へ回す
        let mut tag: Vec<Vec<(String, Rgb)>> = vec![vec![(t!("T{0} WD-4 番犬", e.id), c)],
            vec![(t!("{0}m  {1}m/s  {2}", format!("{:.0}", g.range()), format!("{:.1}", len(e.v)), st), c)],
            // 命中0%の数字だけを出さず、理由と直し方を出す
            match g.why_not() { Some((why, fix)) => vec![(why, CAUTION), (fix.to_string(), CMD)], None => vec![(t!("狙い {0}  命中 {1}%", (PARTS[g.part].0), format!("{:.0}", g.p_hit * 100.0)), TEXT)] }];
        let left = e.fire_at - g.t;
        if !e.down && !e.broken[2] {
            tag.push(vec![if g.track < LOCK { (t!("敵の捕捉 {0}%  照準できない", format!("{:.0}", g.track * 100.0)), GREEN) }
                else if left > AIM { (t!("敵の捕捉 {0}%  装填 {1}秒", format!("{:.0}", g.track * 100.0), format!("{:.0}", left - AIM)), DIM) }
                else { (t!("狙われている {0}秒", format!("{:.1}", left.max(0.0))), WARN) }]);
        }
        let tw = tag.iter().map(|l| l.iter().map(|q| sw(tr(&q.0)) as i32 + 2).sum::<i32>()).max().unwrap_or(0);
        let ax = if a + r + 3 + tw < vx + vw { a + r + 3 } else { (a - r - 1 - tw).max(vx + 1) };
        for (i, l) in tag.iter().enumerate() { let mut k = ax; for (s, c) in l { k = cv.put(k, b - q + i as i32, s, *c, None) + 2; } }
    } else if !e.down {
        let d = (g.bearing() - yaw + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        if d < 0.0 { cv.put(vx + 1, cy, &t!("◀◀ T{0}", e.id), ENEMY, None); } else { cv.put(vx + vw - 7, cy, &t!("T{0} ▶▶", e.id), ENEMY, None); }
    }
    // 照準の近くに「撃った結果」を先に出す
    let pf = g.fans[1].p();
    let s = t!(" 今撃つと転倒 {0}% ", (pct(pf)));
    let rc = pcol(pf);
    if pf > 0.03 { cv.put(cx - sw(&s) as i32 / 2, cy + 5, &s, BG, Some(rc)); } else { cv.put(cx - sw(&s) as i32 / 2, cy + 5, &s, rc, None); }
    // 狙われている間は、受けた場合の結果まで見せる
    let (s, k) = g.threat();
    let hot = s <= AIM && k >= LOCK && g.tut.is_none();
    if hot { let s = t!("  狙われている {0}秒   被弾したら転倒 {1}%  ", format!("{:.1}", s.max(0.0)), (pct(g.fans[3].p()))); cv.put(cx - sw(&s) as i32 / 2, vy + 6, &s, BG, Some(WARN)); }
    if let Some((lv, m)) = g.caution() {
        let s = t!("  {0}  ", m);
        cv.put(cx - sw(&s) as i32 / 2, vy + 4, &s, BG, Some(lvc(lv)));
    }
    if g.flash > 0.4 { for i in 0..vw { cv.put(vx + i, vy + vh - 1, "▀", CAUTION, None); } }
}

fn recovery(cv: &mut Canvas, g: &Game, vx: i32, vy: i32, vw: i32, vh: i32) {
    let (w, h) = (88.min(vw - 2), 22);
    let (x, y) = (vx + (vw - w) / 2, vy + ((vh - h) / 2).max(0));
    cv.panel(x, y, w, h, "RECOVERY  起立手順", WARN);
    let (dn, up) = sides(g);
    cv.put(x + 4, y + 2, &t!("{0}側面を下にして停止   傾き 78°   減速 18G   操縦者 意識あり", dn), TEXT, None);
    // 下敷きの腕は使えない。上になった側の腕を前へ回して支える
    let st = [if g.carry { "容器を放し、武器を畳む".to_string() } else { "武器を畳む".to_string() }, t!("{0}腕を前へ回し、地面につく", up), t!("{0}脚を引き寄せる", up), t!("押し上げ、{0}腕を抜く", dn)];
    let key = ["[F]", "[J] 3回", "[K]", "[Space]"];
    for i in 0..4 {
        let yy = y + 5 + i as i32 * 2;
        let (m, c) = if i < g.recover { ("済", GREEN) } else if i == g.recover { ("▶ ", CAUTION) } else { ("  ", DIM) };
        cv.put(x + 4, yy, m, c, None);
        cv.put(x + 9, yy, &t!("{0}. {1}", (i + 1), (st[i])), if i == g.recover { TEXT } else { c }, None);
        cv.put(x + 46, yy, key[i], if i == g.recover { CMD } else { DIM }, None);
        if i == 1 && g.recover == 1 { cv.bar(x + 58, yy, 18, g.recover_n as f32 / 3.0, CMD, None); }
    }
    cv.put(x + 4, y + 13, "作動油圧 A系", DIM, None);
    cv.bar(x + 20, y + 13, 23, (g.plant.press[0] / 35.0) as f32, GREEN, Some(0.6));
    cv.put(x + 46, y + 13, &t!("{0} MPa  (起立に 21 必要)", format!("{:.1}", g.plant.press[0])), TEXT, None);
    // 倒れた直後に、何が悪かったかを短く伝える
    if let (Some(a), Some(b)) = (g.whatif.first(), g.whatif.get(2)) {
        cv.put(x + 4, y + 16, &t!("3秒前の時点の転倒率: そのまま {0}%", (pct(a.1))), CAUTION, None);
        cv.put(x + 4, y + 17, &t!("                     {0} {1}%", b.0, (pct(b.1))), GREEN, None);
    }
    cv.put(x + 4, y + 19, "[F5] 原因と、別の操作をした場合の計算結果を見る", DIM, None);
}

/// 右脚の力から見た、続けて歩ける速さの目安 [m/s](試験の表による)
fn safe_speed(g: &Game) -> f64 { let k = g.env.knee[0].min(g.env.knee[1]) / g.env.load; if k > 0.85 { 9.0 } else if k > 0.68 { 4.1 } else if k > 0.50 { 3.3 } else { 1.7 } }

fn drive(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "DRIVE  指令 / 実際", GREEN);
    for (i, (n, v)) in GEARS.iter().rev().enumerate() {
        let k = GEARS.len() - 1 - i;
        let yy = y + 2 + i as i32;
        let on = k == g.gear;
        cv.put(x + 2, yy, if on { "▶" } else { " " }, CMD, None);
        cv.put(x + 4, yy, n, if on { CMD } else { DIM }, None);
        cv.put(x + 11, yy, &format!("{v:4.1}"), if on { CMD } else { DIM }, None);
        // いまの脚の力で危ない速度段に印をつける
        let lim = safe_speed(g); if *v > lim + 0.9 { cv.put(x + 16, yy, "!", WARN, None); } else if *v > lim { cv.put(x + 16, yy, "!", CAUTION, None); }
    }
    let v = g.st.speed();
    cv.put(x + 18, y + 1, "SPD m/s", DIM, None);
    big(cv, x + 18, y + 2, &format!("{:3.1}", v.max(0.0)), TEXT);
    cv.put(x + 31, y + 3, &format!("CMD {:4.1}", g.st.vcmd), CMD, None);
    cv.put(x + 31, y + 4, &format!("{:3.0} km/h", (v * 3.6).round() + 0.0), DIM, None);
    cv.put(x + 18, y + 6, "HDG", DIM, None);
    cv.put(x + 23, y + 6, &format!("{:03.0}°", deg(g.st.yaw)), TEXT, None);
    cv.put(x + 31, y + 6, &format!("CMD {:03.0}°", deg(g.hdg)), CMD, None);
    cv.put(x + 18, y + 7, "TORSO", DIM, None);
    cv.put(x + 25, y + 7, &format!("{:+3.0}°", g.torso.to_degrees()), TEXT, None);
    cv.put(x + 31, y + 7, &format!("CMD {:+3.0}°", g.torso_cmd.to_degrees()), CMD, None);
    let st = match g.st.mode { Mode::Stand => "直立", Mode::Brace if g.st.braced() => "踏ん張り", Mode::Brace => "構え中", Mode::Walk => "歩行", Mode::Down => "転倒" };
    cv.put(x + 2, y + 9, "構え", DIM, None);
    cv.put(x + 10, y + 9, st, if g.down() { WARN } else { TEXT }, None);
    cv.put(x + 20, y + 9, &t!("路面 μ{0}", format!("{:.2}", g.env.mu)), DIM, None);
    cv.put(x + 2, y + 11, "歩容", DIM, None);
    let ph = if g.st.mode == Mode::Walk { (g.st.t / step_time(g.st.vcmd)) as f32 } else { 0.0 };
    cv.bar(x + 8, y + 11, 24, ph, CMD, Some(COMMIT as f32));
    cv.put(x + 34, y + 11, if g.st.stance == 0 { "支持 左" } else { "支持 右" }, TEXT, None);
    // 音の代わりに拍を見せる。両足が着く前後の操作は滑らか、宙にある時の操作は荒れる
    let walk = g.st.mode == Mode::Walk;
    let good = !walk || ph < 0.18 || ph > 0.86;
    cv.put(x + 2, y + 13, if good { "●" } else { "○" }, if good { GREEN } else { DIM }, None);
    cv.put(x + 4, y + 13, if good { "いま操作すれば滑らか" } else { "足が宙。操作は荒れる" }, if good { GREEN } else { DIM }, None);
    right(cv, x + w - 2, y + 13, &t!("荒さ {0}%", format!("{:.0}", (g.jolt * 50.0).min(100.0))), if g.jolt > 0.8 { CAUTION } else { DIM });
    cv.put(x + 8, y + 12, &t!("{0}秒/歩  線の後は着地点を変更不可", format!("{:.2}", step_time(g.st.vcmd))), DIM, None);
}

/// 脚の負荷と床反力。文字と数字だけで示す
fn legs(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    let v = g.st.speed().abs() / 4.8;
    let sup = |k: usize| if g.st.mode == Mode::Walk && g.st.stance != k { 0.35 } else { 1.0 };
    let load: Vec<[f64; 2]> = [(0.30, 0.45), (0.42, 0.55), (0.25, 0.35)].iter().enumerate()
        .map(|(i, (a, b))| [0, 1].map(|k| ((a + b * v) * sup(k) / if i == 1 { g.env.knee[k] } else { 1.0 }).min(1.0))).collect();
    let peak = load.iter().flatten().cloned().fold(0.0, f64::max);
    let hurt = g.env.knee.iter().any(|k| *k < 0.9);
    cv.panel(x, y, w, h, "LEG LOAD  脚の負荷", if g.down() { WARN } else if hurt || peak > 0.8 { CAUTION } else { GREEN });
    let col = |k: usize| x + 24 + k as i32 * 12;
    for (k, s) in ["左|列", "右|列"].iter().enumerate() { right(cv, col(k), y + 1, s, DIM); }
    // 倒れている間は脚に体重が掛からない
    let mut row = |yy: i32, n: &str, v: [(String, Rgb); 2]| { cv.put(x + 2, yy, n, TEXT, None); for (k, (s, c)) in v.iter().enumerate() { right(cv, col(k), yy, s, *c); } };
    for (i, n) in ["股", "膝", "足"].iter().enumerate() {
        row(y + 2 + i as i32, n, [0, 1].map(|k| if g.down() { ("--".into(), DIM) } else { (format!("{:.0} %", load[i][k] * 100.0), heat(load[i][k], 0.8, 0.97)) }));
    }
    row(y + 6, "脚の力", [0, 1].map(|k| { let f = g.env.knee[k]; (format!("{:.0} %", f * 100.0), if f < 0.5 { WARN } else if f < 0.9 { CAUTION } else { GREEN }) }));
    // 床反力: 垂直は自重、水平は重心と圧力中心のずれから
    let (vert, cop) = (g.mass() * 9.81, sub(g.st.c, g.st.cop));
    let on = |k: usize| !g.down() && (g.st.mode != Mode::Walk || g.st.stance == k);
    let share = if g.st.mode == Mode::Walk { 1.0 } else { 0.5 };
    let kn = |f: f64| [0, 1].map(|k| if on(k) { (format!("{:.0} kN", f * share), CMD) } else { ("0 kN".into(), DIM) });
    row(y + 8, "床反力 垂直", kn(vert));
    row(y + 9, "床反力 水平", kn(vert * len(cop) / COM_H));
}

/// 部位の状態と、操縦への影響。文字と色だけで示す
fn status(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    let pinned = |side: f64| g.down() && g.fall_side == side;
    let miss = if g.down() { 35.0 } else { g.noise * 100.0 };
    let ok = || ("正常".to_string(), GREEN);
    let leg = |k: usize| {
        let f = g.env.knee[k];
        let c = if f < 0.5 { WARN } else { CAUTION };
        if g.health[k] < 0.9 { (t!("シリンダ損傷  力 {0}%", format!("{:.0}", f * 100.0)), c) } else if f < 0.9 { (t!("力 {0}%", format!("{:.0}", f * 100.0)), c) } else { ok() }
    };
    let rows: [(&str, (String, Rgb)); 7] = [
        ("頭部", if miss > 1.0 { (t!("測距の欠落 {0}%", format!("{:.0}", miss)), CAUTION) } else { ok() }),
        ("姿勢", if g.gyro < 3 { (t!("姿勢計 {0}/3基", g.gyro), CAUTION) } else { ok() }),
        ("左腕", if pinned(-1.0) { ("下敷き".into(), WARN) } else if !g.arm_l { ("駆動部 停止".into(), WARN) } else if g.carry { ("容器を把持".into(), CMD) } else { ok() }),
        ("右腕", if pinned(1.0) { ("下敷き".into(), WARN) } else if !g.arms[0] { ("砲なし".into(), DIM) } else { ok() }),
        ("左脚", leg(0)),
        ("右脚", leg(1)),
        ("油圧", if g.plant.isolated[1] { ("B系 隔離中".into(), CAUTION) } else if g.plant.leak[0] > 0.0 && !g.plant.isolated[0] { ("A系 漏れ".into(), WARN) } else if g.plant.leak[1] > 0.0 { ("B系 漏れ".into(), CAUTION) } else { ok() })];
    let worst = if rows.iter().any(|r| r.1 .1 == WARN) { WARN } else if rows.iter().any(|r| r.1 .1 == CAUTION) { CAUTION } else { GREEN };
    cv.panel(x, y, w, h, "SYSTEM STATUS", worst);
    for (i, (n, (s, c))) in rows.iter().enumerate() {
        cv.put(x + 2, y + 1 + i as i32, n, TEXT, None);
        cv.put(x + 12, y + 1 + i as i32, s, *c, None);
    }
    // 影響メモ。重いものから2つ
    let s = safe_speed(g);
    let mut memo: Vec<&str> = vec![];
    if g.down() { memo.push("上の腕と脚で起き上がる"); }
    else if s < 2.0 { memo.push("踏み出しが狭い。巡航でも倒れる"); }
    else if s < 5.0 { memo.push("踏み出しが狭い。速歩から上は倒れる"); }
    if g.gyro < 3 { memo.push("先読みが粗く、転倒率は幅を持つ"); }
    if g.plant.isolated[1] { memo.push("腰の旋回が遅い"); }
    if g.carry && !g.down() { memo.push("左が重く、左へ倒れやすい"); }
    if memo.is_empty() { memo.push("HPは無い。壊れた部品が性能を変える"); }
    for (i, m) in memo.iter().take(2).enumerate() { cv.put(x + 2, y + 9 + i as i32, m, if worst == GREEN { DIM } else { CAUTION }, None); }
}

fn log(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    if h < 3 { return; }
    cv.panel(x, y, w, h, "LOG", GREEN);
    // 新しいものから下へ詰める。長い文は折り返す
    let mut yy = y + h - 1;
    let mut rows: Vec<(usize, Vec<String>)> = vec![];
    for (i, l) in g.log.iter().enumerate().rev() {
        let q = wrap(&l.msg, w as usize - 13);
        if yy - (q.len() as i32) < y + 1 { break; }
        yy -= q.len() as i32;
        rows.push((i, q));
    }
    let mut yy = y + 1;
    for (i, q) in rows.iter().rev() {
        let l = &g.log[*i];
        cv.put(x + 1, yy, &format!("{:5.1}", l.t), DIM, None);
        cv.put(x + 7, yy, l.sys, lvc(l.lv), None);
        for s in q { cv.put(x + 11, yy, s, if l.lv == Lv::Info { TEXT } else { lvc(l.lv) }, None); yy += 1; }
    }
}

fn foresight(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "FORESIGHT  先読み 5秒", if g.fans[0].p() > 0.2 { WARN } else { CMD });
    let few = !g.plant.bus[2] || g.gyro < 3;
    let rows = [("このまま", 0), ("今撃つ", 1), ("踏張って撃つ", 2), ("被弾したら", 3)];
    for (i, (n, k)) in rows.iter().enumerate() {
        let yy = y + 1 + i as i32 * 2;
        let p = g.fans[*k].p();
        cv.put(x + 2, yy, n, TEXT, None);
        let bw = w - 28;
        if few {
            // 通り数が少ない時は1つの数字で言い切らず、幅で出す
            let (lo, hi) = g.fans[*k].ci();
            let (a, b) = ((lo * bw as f64) as i32, ((hi * bw as f64).ceil() as i32).max(1));
            cv.bar(x + 16, yy, bw, 0.0, DIM, None);
            for i in a..b.min(bw) { cv.put(x + 16 + i, yy, "▒", pcol(hi), Some(TRACK)); }
            right(cv, x + w - 1, yy, &format!("{:.0}〜{:.0}%", lo * 100.0, hi * 100.0), pcol(hi));
        } else {
            cv.bar(x + 16, yy, bw, p as f32, pcol(p), None);
            right(cv, x + w - 1, yy, &t!("転倒 {0}%", (pct(p))), pcol(p));
        }
    }
    // 余裕の帯: 5%点と中央値
    let (gx, gy, gw, gh) = (x + 6, y + 9, (w - 8) as usize, h as usize - 12);
    let mut d = Dots::new(gw, gh);
    let py = |m: f64| ((1.0 - ((m + 0.6) / 2.4).clamp(0.0, 1.0)) * (gh as f64 * 4.0 - 1.0)) as f32;
    d.line((0.0, py(0.0)), (gw as f32 * 2.0, py(0.0)), WARN);
    for (k, c) in [(1usize, CAUTION), (0, CMD)] {
        let m = &g.fans[k].margin;
        let sx = gw as f32 * 2.0 / m.len().max(2) as f32;
        for i in 1..m.len() {
            d.line(((i - 1) as f32 * sx, py(m[i - 1].1)), (i as f32 * sx, py(m[i].1)), c);
            if k == 0 { for q in 0..3 { let t = i as f32 * sx - q as f32 * sx / 3.0; let (a, b) = (py(m[i].1), py(m[i].0)); let mut yy = a; while yy < b { d.dot(t as i32, yy as i32, BG.mix(CMD, 0.45)); yy += 3.0; } } }
        }
    }
    d.blit(cv, gx, gy);
    cv.put(x + 1, gy, "+1.8", DIM, None);
    cv.put(x + 1, gy + (gh as i32 * 3 / 4), "  0", WARN, None);
    cv.put(gx, y + h - 3, "今", DIM, None);
    right(cv, x + w - 2, y + h - 3, "5秒後", DIM);
    if few { cv.put(x + 2, y + h - 2, &t!("低精度 {0}通り", (g.fans[0].n)), CAUTION, None); } else { cv.put(x + 2, y + h - 2, &t!("{0}通り x4", (g.fans[0].n)), DIM, None); }
    right(cv, x + w - 2, y + h - 2, "余裕[m]", DIM);
}

/// 平衡の主計器。上から見た足場と重心。線だけで描き、意味の説明は操作一覧に置く
fn balance(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    let m = g.st.margin(&g.env);
    let c = if g.down() || m < 0.25 { WARN } else if m < 0.5 { CAUTION } else { GREEN };
    cv.panel(x, y, w, h, "BALANCE  足場と捕捉点", c);
    let dw = (w - 24).max(30) as usize;
    let dh = h as usize - 2;
    let mut d = Dots::new(dw, dh);
    let sc = dh as f64 * 4.0 / 6.4; // 上下 6.4m
    let (ox, oy) = (dw as f64, dh as f64 * 2.0 + 4.0);
    let p = |b: V2| ((ox + b[0] * sc) as f32, (oy - b[1] * sc) as f32);
    // 足が届く限界
    let r = REACH * (0.5 + 0.5 * g.env.knee[1 - g.st.stance].clamp(0.2, 1.0));
    for i in (0..180).step_by(3) { let a = i as f64 * 0.0349; let q = p([r * a.cos(), r * a.sin()]); d.dot(q.0 as i32, q.1 as i32, CMD); }
    let rect = |d: &mut Dots, f: V2, c: Rgb| {
        let b = g.st.body(sub(f, g.st.c));
        let q = [[-FOOT[0], -FOOT[1]], [FOOT[0], -FOOT[1]], [FOOT[0], FOOT[1]], [-FOOT[0], FOOT[1]]].map(|k| p(add(b, k)));
        for i in 0..4 { d.line(q[i], q[(i + 1) % 4], c); }
    };
    if !g.down() {
        let walk = g.st.mode == Mode::Walk;
        // 踏ん張りの足場は、踏ん張る間と切り替えた直後だけ
        if g.brace || g.t - g.brace_at < 2.0 {
            let (hull, c, o) = if walk { (g.st.hull_braced(g.aim_yaw(), &g.env), DIM, [0.0; 2]) } else { (g.st.hull(&g.env), GREEN, g.st.body(sub(g.st.mid(), g.st.c))) };
            for i in 0..hull.len() { d.line(p(add(hull[i], o)), p(add(hull[(i + 1) % hull.len()], o)), c); }
        }
        let tone = |i: usize| if g.health[i] < 0.9 { CAUTION } else { TEXT };
        let swing = 1 - g.st.stance;
        rect(&mut d, g.st.feet[swing], if walk { tone(swing).mix(PANEL, 0.65) } else { tone(swing) });
        if walk { rect(&mut d, g.st.plan.unwrap_or(g.st.next_foot(&g.env).1), CMD); }
        rect(&mut d, g.st.feet[g.st.stance], tone(g.st.stance));
        // これから約1歩のあいだの重心の動き。倒れない未来の平均
        let live: Vec<_> = g.fans[0].tracks.iter().filter(|q| !q.1).collect();
        let mut from = p([0.0; 2]);
        for i in 1..14 {
            let v: Vec<&V2> = live.iter().filter_map(|q| q.0.get(i)).collect();
            if v.is_empty() { break; }
            let k = 1.0 / v.len() as f64;
            let to = p([v.iter().map(|q| q[0]).sum::<f64>() * k, v.iter().map(|q| q[1]).sum::<f64>() * k]);
            d.line(from, to, GREEN);
            from = to;
        }
    }
    d.blit(cv, x + 1, y + 1);
    let mark = |cv: &mut Canvas, b: V2, s: &str, c: Rgb| { let q = p(b); let (a, e) = (x + 1 + (q.0 / 2.0) as i32, y + 1 + (q.1 / 4.0) as i32); if a > x && a < x + dw as i32 && e > y && e < y + h - 1 { cv.put(a, e, s, c, None); } };
    mark(cv, [0.0, 0.0], "×", TEXT);
    mark(cv, g.st.body(sub(g.st.xi(), g.st.c)), "●", c);
    // 右: 判断に使う数値だけ
    let tx = x + w - 21;
    cv.put(tx, y + 1, "余裕 cm", DIM, None);
    big(cv, tx + 6, y + 2, &format!("{:3.0}", (m * 100.0).clamp(-99.0, 999.0)), c);
    let b = g.bias();
    let (side, v) = if b[0].abs() >= b[1].abs() { (if b[0] < 0.0 { "左" } else { "右" }, b[0].abs()) } else { (if b[1] < 0.0 { "後" } else { "前" }, b[1].abs()) };
    let gust = g.st.body(g.st.gust);
    let kpa = g.mass() * 9.81 / (4.0 * FOOT[0] * FOOT[1]) * if g.st.mode == Mode::Walk { 1.0 } else { 0.5 };
    let rows = [("偏り", if g.down() { ("--".to_string(), DIM) } else { (t!("{0} {1}cm", side, format!("{:.0}", v * 100.0)), if v > 0.30 { CAUTION } else { TEXT }) }),
        ("状態", (if g.down() { "転倒" } else if m < 0.25 { "危険" } else if m < 0.5 { "注意" } else { "安定" }.to_string(), c)),
        ("接地圧", if g.down() { ("--".into(), DIM) } else { (format!("{kpa:.0} kPa"), TEXT) }),
        // 矢印は風が押す向き。上が機体の前
        ("突風", (format!("{} {:.2} m/s²", ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][(gust[0].atan2(gust[1]).rem_euclid(std::f64::consts::TAU) / std::f64::consts::FRAC_PI_4).round() as usize % 8], len(gust)), if len(gust) > 0.8 { CAUTION } else { TEXT }))];
    for (i, (n, (s, c))) in rows.iter().enumerate() { cv.put(tx, y + 7 + i as i32 * 2, n, DIM, None); right(cv, x + w - 2, y + 7 + i as i32 * 2, s, *c); }
}

fn tactical(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "TACTICAL  前方 250m", GREEN);
    let (dw, dh) = (w as usize - 2, h as usize - 2);
    let mut d = Dots::new(dw, dh);
    let sc = dh as f64 * 4.0 / 260.0;
    let (ox, oy) = (dw as f64, dh as f64 * 4.0 - 6.0);
    let yaw = g.aim_yaw();
    let p = |q: V2| { let r = sub(q, g.st.c); let (s, c) = yaw.sin_cos(); (ox + (r[0] * c - r[1] * s) * sc, oy - (r[0] * s + r[1] * c) * sc) };
    for r in [50.0, 100.0, 150.0, 200.0] { for i in 0..90 { let a = (i as f64 - 45.0) * 0.022; d.dot((ox + r * sc * a.sin()) as i32, (oy - r * sc * a.cos()) as i32, FRAME); } }
    for b in &g.world.blocks {
        if b.hi[2] < 2.0 { continue; }
        let c = if b.hi[2] > 6.0 { DIM } else { BG.mix(DIM, 0.6) };
        let q: Vec<_> = [(b.lo[0], b.lo[1]), (b.hi[0], b.lo[1]), (b.hi[0], b.hi[1]), (b.lo[0], b.hi[1])].iter().map(|k| { let e = p([k.0 as f64, k.1 as f64]); (e.0 as f32, e.1 as f32) }).collect();
        for i in 0..4 { d.line(q[i], q[(i + 1) % 4], c); }
    }
    let sh = [p([g.world.shore_x as f64, -40.0]), p([g.world.shore_x as f64, 420.0])];
    d.line((sh[0].0 as f32, sh[0].1 as f32), (sh[1].0 as f32, sh[1].1 as f32), CMD);
    let a = g.cloud.sweep as f64;
    d.line((ox as f32, oy as f32), ((ox + 240.0 * sc * a.sin()) as f32, (oy - 240.0 * sc * a.cos()) as f32), BG.mix(GREEN, 0.5));
    for q in &g.trail { let e = p(*q); d.dot(e.0 as i32, e.1 as i32, CMD); }
    for z in &g.zones { let q = [[z.lo[0], z.lo[1]], [z.hi[0], z.lo[1]], [z.hi[0], z.hi[1]], [z.lo[0], z.hi[1]]].map(|k| { let e = p(k); (e.0 as f32, e.1 as f32) }); for i in 0..4 { d.line(q[i], q[(i + 1) % 4], CAUTION); } }
    d.blit(cv, x + 1, y + 1);
    for o in &g.others { let e = p(o.p); let (ex, ey) = (x + 1 + (e.0 / 2.0) as i32, y + 1 + (e.1 / 4.0) as i32); if ex > x && ex < x + w - 6 && ey > y && ey < y + h - 1 { cv.put(ex, ey, &t!("{0} T{1}", (if o.los { "◆" } else { "◇" }), o.id), if o.down { DIM } else { ENEMY }, None); } }
    if g.drill { let e = p([0.0, 0.0]); let (ex, ey) = (x + 1 + (e.0 / 2.0) as i32, y + 1 + (e.1 / 4.0) as i32); if ex > x && ex < x + w - 6 && ey > y && ey < y + h - 1 { cv.put(ex, ey, "▣ 艀", GREEN, None); } }
    let e = p(g.enemy.p);
    let (ex, ey) = (x + 1 + (e.0 / 2.0) as i32, y + 1 + (e.1 / 4.0) as i32);
    if ex > x && ex < x + w - 6 && ey > y && ey < y + h - 1 { cv.put(ex, ey, &if g.enemy.los { t!("◆ T{0}", g.enemy.id) } else { t!("◇ T{0}?", g.enemy.id) }, if g.enemy.down { DIM } else { ENEMY }, None); }
    cv.put(x + 1 + dw as i32 / 2, y + h - 3, "▲", CMD, None);
    right(cv, x + w - 2, y + h - 2, "環 50m", DIM);
}

fn fire_control(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "FIRE CONTROL  弾着予測 512発", ENEMY);
    let e = &g.enemy;
    cv.put(x + 2, y + 1, &t!("T{0} WD-4 番犬", e.id), ENEMY, None);
    right(cv, x + w - 2, y + 1, if e.down { "行動停止" } else if g.ping > 0.0 { "強測距中" } else if g.smoke > 0.0 { "発煙中" } else if e.los { "追尾中" } else { "遮蔽中" }, if e.los { TEXT } else { CAUTION });
    // 今撃った場合に、どの部位へ何割が当たるか
    let why = g.why_not();
    let bw = w - 28;
    cv.put(x + 2, y + 3, "部位", DIM, None);
    right(cv, x + w - 2, y + 3, "当たる割合", DIM);
    for (i, (n, a, b, r)) in PARTS.iter().enumerate() {
        let yy = y + 4 + i as i32;
        let on = i == g.part;
        let v = if why.is_some() || g.impacts.is_empty() { 0.0 } else { g.impacts.iter().filter(|q| len(sub(**q, [*a, *b])) < *r).count() as f32 / g.impacts.len() as f32 };
        if on { cv.put(x + 1, yy, "▶", ENEMY, None); }
        cv.put(x + 3, yy, n, if e.broken[i] { WARN } else if on { TEXT } else { DIM }, None);
        cv.bar(x + 18, yy, bw, v, if on { ENEMY } else { ENEMY.mix(PANEL, 0.5) }, None);
        if e.broken[i] { right(cv, x + w - 2, yy, "破損", WARN); } else { right(cv, x + w - 2, yy, &format!("{:.0} %", v * 100.0), if on { TEXT } else { DIM }); }
    }
    // 命中率の推移。歩くと揺れるので、山を待って撃つ
    cv.put(x + 2, y + 10, "命中率 10秒", DIM, None);
    let (gw, gh) = (w as usize - 4, 3usize);
    let mut d = Dots::new(gw, gh);
    d.line((0.0, 11.0), (gw as f32 * 2.0, 11.0), FRAME);
    let q: Vec<f32> = g.hit_hist.iter().copied().collect();
    let pt = |i: usize| ((gw as f32 * 2.0 - 1.0) - (q.len() - 1 - i) as f32 * gw as f32 * 2.0 / 300.0, 10.0 - q[i] * 10.0);
    // 計算できなかった間は、0%ではなく空ける
    for i in 1..q.len() { if q[i].is_finite() && q[i - 1].is_finite() { d.line(pt(i - 1), pt(i), ENEMY); } }
    d.blit(cv, x + 2, y + 11);
    let yy = y + 15;
    cv.put(x + 2, yy, "命中", DIM, None);
    if why.is_some() { big(cv, x + 8, yy, "--%", DIM.mix(TEXT, 0.35)); } else { big(cv, x + 8, yy, &format!("{:2.0}%", g.p_hit * 100.0), if g.p_hit > 0.6 { GREEN } else { CAUTION }); }
    cv.put(x + 27, yy, &t!("距離 {0} m", format!("{:4.0}", g.range())), TEXT, None);
    cv.put(x + 27, yy + 1, &t!("散布 {0} m 1σ", format!("{:4.2}", g.sigma)), TEXT, None);
    cv.put(x + 27, yy + 2, &t!("弾着 {0} 秒後", format!("{:.2}", g.range() / 1500.0)), TEXT, None);
    match why {
        Some((a, b)) => { let k = cv.put(x + 2, yy + 4, &a, CAUTION, None); cv.put(k + 2, yy + 4, b, CMD, None); }
        None => { cv.put(x + 2, yy + 4, "[Tab] 部位  歩くと揺れる。山を待って撃つ", DIM, None); }
    }
}
fn weapons(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "WEAPONS", GREEN);
    for (i, (n, m)) in [("120mm砲 徹甲", "反動 30kN·s"), ("30mm機関砲", "敵の照準を乱す"), ("発煙弾", "双方の目隠し")].iter().enumerate() {
        let yy = y + 1 + i as i32;
        let on = i == g.weapon;
        cv.put(x + 1, yy, if on { "▶" } else { " " }, CMD, None);
        cv.put(x + 3, yy, &t!("{0} {1}", (i + 1), n), if on { TEXT } else { DIM }, None);
        if i < 2 && !g.arms[i] { right(cv, x + 27, yy, "投棄済", FRAME); continue; }
        right(cv, x + 27, yy, &t!("残{0}", format!("{:3}", g.ammo[i])), if on { TEXT } else { DIM });
        cv.put(x + 29, yy, m, DIM, None);
    }
    let no = match g.why_not() { Some((s, f)) if f == "発射不可" || f == "[1] 主砲" => Some(s), _ if g.ammo[g.weapon] == 0 => Some("弾切れ".into()), _ => None };
    if let Some(s) = no { cv.put(x + 3, y + 5, &t!("発射不可  {0}", s), WARN, None); }
    else if g.reload > 0.0 { cv.put(x + 3, y + 5, &t!("装填 {0}秒", format!("{:.1}", g.reload)), CAUTION, None); cv.bar(x + 16, y + 5, 14, 1.0 - (g.reload / 6.0) as f32, CAUTION, None); }
    else { cv.put(x + 3, y + 5, "発射可能", GREEN, None); }
    right(cv, x + w - 2, y + 5, &t!("砲身 {0}°C", format!("{:.0}", g.plant.barrel)), heat(g.plant.barrel, 180.0, 300.0));
}
fn power(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    let p = &g.plant;
    cv.panel(x, y, w, h, "POWER", GREEN);
    let b = w - 26;
    let row = |cv: &mut Canvas, i: i32, n: &str, v: f64, max: f64, s: String, c: Rgb| { cv.put(x + 2, y + i, n, TEXT, None); cv.bar(x + 11, y + i, b, (v / max) as f32, c, None); right(cv, x + w - 2, y + i, &s, c); };
    row(cv, 1, "発電", p.supply, SUPPLY_MAX, format!("{:4.0} kW", p.supply), GREEN);
    row(cv, 2, "負荷", p.demand, SUPPLY_MAX, format!("{:4.0} kW", p.demand), if p.demand > p.supply + 60.0 { CAUTION } else { GREEN });
    row(cv, 3, "蓄電", p.battery, BATTERY_MAX, format!("{:4.1} MJ", p.battery), if p.battery < 15.0 { WARN } else { GREEN });
    let net = p.supply - p.demand;
    let k = cv.put(x + 2, y + 4, if p.lights { "灯火 点" } else { "灯火 消" }, if p.lights { TEXT } else { DIM }, None);
    let k = cv.put(k + 2, y + 4, if !p.bus[2] { "測距 切" } else if p.active { "測距 能動" } else { "測距 受動" }, if p.active && p.bus[2] { TEXT } else { DIM }, None);
    cv.put(k + 2, y + 4, &format!("{net:+.0} kW"), if net < -60.0 { CAUTION } else { DIM }, None);
    let f = p.freed();
    cv.put(x + 2, y + 5, &if p.boost { t!("[O] 浮いた {0}kW を脚へ +{1}%", format!("{:.0}", f), format!("{:.0}", f / 9.0)) } else { t!("[O] 浮いた {0}kW は節約中", format!("{:.0}", f)) }, if p.boost { CMD } else { DIM }, None);
    for (i, (n, v)) in [("A 脚", p.legs_kw), ("B 火器", p.turret_kw), ("C センサ", p.sensor_kw), ("D 冷却", p.cool_kw)].iter().enumerate() {
        let yy = y + 6 + i as i32;
        cv.put(x + 2, yy, n, TEXT, None);
        cv.put(x + 12, yy, if p.bus[i] { " ON " } else { " OFF" }, BG, Some(if p.bus[i] { GREEN } else { WARN }));
        cv.bar(x + 18, yy, b - 7, (*v / 900.0) as f32, DIM, None);
        right(cv, x + w - 2, yy, &format!("{v:4.0} kW"), DIM);
    }
}
fn thermal(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    let p = &g.plant;
    cv.panel(x, y, w, h, "THERMAL", if p.knee[1] > 105.0 { CAUTION } else { GREEN });
    for (i, (n, v, warn, max, full)) in [("作動油", p.oil, 105.0, OIL_MAX, 140.0), ("左膝", p.knee[0], 105.0, 120.0, 140.0), ("右膝", p.knee[1], 105.0, 120.0, 140.0), ("機関", p.engine, 850.0, 1000.0, 1100.0), ("砲身", p.barrel, 180.0, 300.0, 340.0)].iter().enumerate() {
        let yy = y + 1 + i as i32;
        let c = heat(*v, *warn, *max);
        cv.put(x + 2, yy, n, TEXT, None);
        cv.bar(x + 11, yy, w - 26, (v / full) as f32, c, Some((max / full) as f32));
        right(cv, x + w - 2, yy, &t!("{0} °C{1}", format!("{:.0}", v), (if *v > *warn { "!" } else { " " })), c);
    }
    let k = cv.put(x + 2, y + 7, &t!("放熱器 {0}", (if p.radiator { "開" } else { "閉" })), if p.radiator { CMD } else { DIM }, None);
    cv.put(k + 2, y + 7, if p.radiator { "冷却100% 敵に見つかりやすい" } else { "冷却45% 敵に見つかりにくい" }, DIM, None);
    if h > 9 { cv.put(x + 2, y + 8, "膝は120°Cを超えると力が落ちる", if p.knee[1].max(p.knee[0]) > 120.0 { CAUTION } else { DIM }, None); }
}
fn hydraulics(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    if h < 4 { return; }
    let p = &g.plant;
    cv.panel(x, y, w, h, "HYDRAULICS", if p.leak[1] > 0.0 { CAUTION } else { GREEN });
    for k in 0..2 {
        let yy = y + 1 + k as i32 * 2;
        let c = if p.press[k] < 20.0 { WARN } else if p.leak[k] > 0.0 { CAUTION } else { GREEN };
        cv.put(x + 2, yy, ["A系 左+腕", "B系 右+腰"][k], TEXT, None);
        cv.bar(x + 13, yy, w - 28, (p.press[k] / 35.0) as f32, c, None);
        right(cv, x + w - 2, yy, &format!("{:4.1} MPa", p.press[k]), c);
        if yy + 1 < y + h - 1 { cv.put(x + 13, yy + 1, &t!("油量 {0}%  {1}", format!("{:3.0}", p.reservoir[k]), (if p.isolated[k] { "隔離中" } else if p.leak[k] > 0.0 { "漏れ" } else { "正常" })), if p.leak[k] > 0.0 { c } else { DIM }, None); }
    }
    if h > 9 { for (i, s) in wrap(tr("隔離すると漏れは止まるが、右脚の力は85%になる"), w as usize - 4).iter().take(2).enumerate() { cv.put(x + 2, y + 5 + i as i32, s, DIM, None); } }
    if h > 12 {
        // 直近60秒の推移
        let (gw, gh) = (w as usize - 4, (h - 10).min(8) as usize);
        let mut d = Dots::new(gw, gh);
        let n = 600.min(g.hist.len());
        let sx = gw as f32 * 2.0 / 600.0;
        let it: Vec<&Sample> = g.hist.iter().skip(g.hist.len() - n).collect();
        let off = (600 - n) as f32 * sx;
        for i in 1..it.len() {
            let f = |v: f64| (1.0 - v.clamp(0.0, 1.0) as f32) * (gh as f32 * 4.0 - 1.0);
            let (a, b) = (off + (i - 1) as f32 * sx, off + i as f32 * sx);
            d.line((a, f(it[i - 1].load / 1200.0)), (b, f(it[i].load / 1200.0)), DIM);
            d.line((a, f((it[i - 1].knee - 60.0) / 80.0)), (b, f((it[i].knee - 60.0) / 80.0)), CAUTION);
        }
        d.blit(cv, x + 2, y + 9);
        let k = cv.put(x + 2, y + 8, "60秒推移", DIM, None);
        let k = cv.put(k + 3, y + 8, "右膝温度", CAUTION, None);
        cv.put(k + 3, y + 8, "負荷", DIM, None);
    }
}

// ───────────────────────── 起動 ─────────────────────────

pub const STEPS: [(&str, &str, &str); 8] = [
    ("補機始動", "APU", "電源の種。ここが無いと何も点かない"), ("主機点火", "TURBINE", "1200kWの発電。立ち上がりは約4秒遅れる"), ("主母線投入", "BUS A-D", "脚・火器・センサ・冷却へ電気を配る"),
    ("油圧昇圧", "HYD A/B", "35MPa。冷えた油は粘く、暖まるまで鈍い"), ("姿勢計整定", "GYRO x3", "傾きの基準。3基で多数決を取る"), ("測距センサ", "LIDAR", "この機体に窓は無い。外界は点群で見る"),
    ("先読み計算機", "FORESIGHT", "毎秒数万通りの未来を計算し、転倒を予告する"), ("平衡制御", "BALANCE", "ここで初めて自分の脚で立つ")];

fn boot(cv: &mut Canvas, g: &Game) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, g, "COLD START");
    logo(cv, 3);
    let s = "KRG-7 KAGARI  MACHINE MONITOR  VER 7.02      灰浜重機械工業    (C) 1986-2084";
    cv.put((w - sw(s) as i32) / 2, 9, s, DIM, None);
    let cw = (w - 6) / 3;
    let ph = h - 16;
    // 左: 機体の自己診断。端末側の計測値は [F9] で別に出す
    cv.panel(1, 11, cw, ph, "SELF TEST", GREEN);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let post: Vec<(String, String, Rgb)> = vec![
        ("MACHINE MONITOR ROM".into(), "OK".into(), GREEN), ("姿勢計 3基の一致".into(), "OK".into(), GREEN), ("歩行制御 模型照合".into(), "OK".into(), GREEN), (t!("先読み {0}通り x 5秒", g.fan_n), "OK".into(), GREEN), ("油圧 A系 保圧".into(), "OK".into(), GREEN),
        ("油圧 B系 保圧".into(), "継手 滲み".into(), CAUTION),
        ("右膝シリンダ 交換後 運転時間".into(), "0.4 h".into(), CAUTION), ("前回任務の損傷記録".into(), "2件".into(), CAUTION)];
    let shown = (g.boot_t * 7.0) as usize;
    for (i, (a, b, c)) in post.iter().enumerate().take(shown) {
        let y = 13 + i as i32 * 2;
        let x = cv.put(3, y, a, TEXT, None);
        for k in x + 1..cw - 14 { cv.put(k, y, ".", FRAME, None); }
        right(cv, cw - 1, y, b, *c);
    }
    if shown > post.len() { cv.put(3, 13 + post.len() as i32 * 2 + 1, "READY", GREEN, None); if (g.boot_t * 2.0) as i32 % 2 == 0 { cv.put(9, 13 + post.len() as i32 * 2 + 1, "█", GREEN, None); } }
    let mut ly = 13 + post.len() as i32 * 2 + 3;
    if g.diag {
        cv.put(3, ly, &t!("端末 {0}x{1}桁  演算 {2}並列  先読み {3}ms  描画 {4}ms", w, h, cores, format!("{:.1}", g.fan_ms), format!("{:.1}", g.draw_ms)), CMD, None);
        ly += 2;
    }
    if ly + 12 < 11 + ph {
        cv.put(3, ly, "運転記録", DIM, None);
        for (i, (d, t, r, c)) in [("2084-10-02", "灰浜 第一埠頭  回収", "帰還  左足首 摩耗", TEXT), ("2084-10-11", "灰浜 変電所    調査", "帰還  損傷なし", TEXT), ("2084-10-19", "灰浜 貯油区    回収", "転倒1回  頭部センサ 交換", CAUTION),
            ("2084-10-27", "灰浜 第二埠頭  救難", "中止  右膝 シリンダ破断", WARN), ("2084-11-06", "整備場        試運転", "右膝 交換  合格", TEXT)].iter().enumerate() {
            cv.put(3, ly + 2 + i as i32 * 2, d, DIM, None);
            cv.put(16, ly + 2 + i as i32 * 2, t, TEXT, None);
            cv.put(40, ly + 2 + i as i32 * 2, r, *c, None);
        }
    }
    // 中: 手順
    let mx = 2 + cw;
    cv.panel(mx, 11, cw, ph, "起動手順", CAUTION);
    for (i, (n, e, why)) in STEPS.iter().enumerate() {
        let y = 13 + i as i32 * ((ph - 6) / 8).max(3);
        if y + 1 > 11 + ph - 4 { break; }
        let (m, c) = if i < g.boot { (" OK ", GREEN) } else if i == g.boot { ("NEXT", CAUTION) } else { (" -- ", FRAME) };
        cv.put(mx + 3, y, m, BG, Some(c));
        cv.put(mx + 9, y, &t!("{0}. {1}", (i + 1), n), if i <= g.boot { TEXT } else { DIM }, None);
        right(cv, mx + cw - 3, y, e, if i <= g.boot { TEXT } else { FRAME });
        cv.put(mx + 9, y + 1, why, if i == g.boot { CMD } else { DIM }, None);
    }
    let y = 11 + ph - 3;
    if g.boot < STEPS.len() { cv.put(mx + 3, y, &t!(" Enter  {0} を実行 ", (STEPS[g.boot].0)), BG, Some(CMD)); } else { cv.put(mx + 3, y, " Enter  出撃 ", BG, Some(GREEN)); }
    cv.put(mx + 32, y, "[A] 自動で全手順", DIM, None);
    // 右: 系統の状態。進めるほど立ち上がる
    let rx = mx + cw + 1;
    let rw = w - rx - 1;
    cv.panel(rx, 11, rw, ph, "系統の状態", GREEN);
    let a = rx + 3;
    let gap = if ph > 44 { 3 } else { 2 };
    let sys = [("補機 APU", 0, "28 V", 1.0), ("主機 TURBINE", 1, "420 kW", 0.64), ("主母線", 2, "600 V", 1.0), ("油圧ポンプ A/B", 3, "34.1 / 33.8 MPa", 0.90), ("冷却・放熱", 2, "放熱器 開", 1.0),
        ("姿勢計 x3", 4, "一致  傾き 0.2°", 1.0), ("LIDAR 96ch", 5, "86,400 点/秒", 0.90), ("先読み計算機", 6, "稼働", 1.0), ("平衡制御", 7, "直立  余裕 66cm", 0.66)];
    for (i, (n, k, s, v)) in sys.iter().enumerate() {
        let y = 13 + i as i32 * gap;
        let on = g.boot > *k;
        cv.put(a, y, n, if on { TEXT } else { DIM }, None);
        cv.bar(a + 19, y, rw - 43, if on { *v } else { 0.0 }, GREEN, None);
        right(cv, rx + rw - 3, y, if on { s } else { "---" }, if on { GREEN } else { FRAME });
    }
    let y = 13 + sys.len() as i32 * gap + 1;
    if y + 8 < 11 + ph {
        cv.put(a, y, "整備長より", DIM, None);
        for (i, s) in ["右膝は換えたばかりだ。慣らしが済むまで無茶をするな。", "おまえさんが走らせたい時と、膝が走れる時は違う。", "計器の「先読み」を見ろ。倒れる未来は、倒れる前に見える。"].iter().flat_map(|s| wrap(tr(s), rw as usize - 6)).enumerate() { if y + 2 + (i as i32) < 11 + ph - 1 { cv.put(a, y + 2 + i as i32, &s, TEXT, None); } }
    }
    cv.put(1, h - 2, "この機体に窓は無い。あなたの端末が、機体の表示装置そのものです。", DIM, None);
    cv.put(1, h - 1, "Enter 次の手順   A 自動   F2 整備   F3 操縦   F4 転倒の例   F5 事後検証   F6 帰路   F7 帰還の例   H 操作一覧", DIM, None);
}

// ───────────────────────── 整備 ─────────────────────────

pub const LOAD: [(&str, [&str; 3]); 5] = [("右腕 主砲", ["120mm滑腔砲 2.6t", "75mm砲 1.4t", "なし"]), ("弾薬", ["7発 0.3t", "14発 0.6t", "28発 1.2t"]), ("肩", ["空き", "発煙弾 0.7t", "測距強化 1.5t"]),
    ("増加装甲", ["なし", "脚部 1.8t", "全身 3.6t"]), ("燃料", ["1/3 0.8t", "2/3 1.6t", "満載 2.4t"])];

fn hangar(cv: &mut Canvas, g: &Game) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, g, "HANGAR");
    let ph = 44.min(h - 5);
    if h - 5 - ph > 10 { route(cv, g, 1, 2 + ph, w - 2, h - 4 - ph); }
    let (aw, bw) = (w * 32 / 100, w * 36 / 100);
    cv.panel(1, 2, aw, ph, "LOADOUT  装備と重量", GREEN);
    for (i, (n, o)) in LOAD.iter().enumerate() {
        let y = 4 + i as i32 * 5;
        let on = i == g.hangar_row;
        cv.put(3, y, if on { "▶" } else { " " }, CMD, None);
        cv.put(6, y, n, if on { TEXT } else { DIM }, None);
        let mut x = 6;
        for (k, s) in o.iter().enumerate() { let sel = k == g.loadout[i]; x = cv.put(x, y + 2, &t!(" {0} ", s), if sel { BG } else { DIM }, if sel { Some(if on { CMD } else { GREEN }) } else { None }) + 2; }
    }
    let m = g.mass();
    let y = 31;
    cv.put(3, y, "全備重量", DIM, None);
    big(cv, 14, y - 1, &format!("{m:4.1}"), if m > 26.0 { CAUTION } else { TEXT });
    cv.put(33, y + 1, "t", TEXT, None);
    let kpa = m * 9.81 / 1.9;
    let sink = 10.0 * (kpa / 124.0f64).powf(1.0 / 1.1);
    for (i, (n, v, max, s, lim)) in [("片足の接地圧", kpa, 180.0, format!("{kpa:4.0} kPa"), 135.0), ("湿った砂への沈下", sink, 18.0, format!("{sink:4.1} cm"), 11.5), ("巡航の消費電力", 0.4 * m * 9.81 * 3.2 + 200.0, 700.0, format!("{:4.0} kW", 0.4 * m * 9.81 * 3.2 + 200.0), 560.0)].iter().enumerate() {
        let yy = y + 4 + i as i32 * 2;
        cv.put(3, yy, n, TEXT, None);
        cv.bar(22, yy, aw - 38, (v / max) as f32, if v > lim { CAUTION } else { GREEN }, Some((lim / max) as f32));
        right(cv, aw - 1, yy, s, if v > lim { CAUTION } else { TEXT });
    }
    cv.put(3, y + 11, if m > 20.0 { "桟橋C(耐荷重 20t): 渡れない。浅瀬か迂回" } else { "桟橋C(耐荷重 20t): 渡れる" }, if m > 20.0 { CAUTION } else { GREEN }, None);
    cv.put(3, y + 13, "装甲は120mm弾を防げない。守りは回避と冗長系。", DIM, None);
    // 中: 装備を変えると即座に先読みが変わる
    let bx = 2 + aw;
    cv.panel(bx, 2, bw, ph, "FORESIGHT  右膝をやられた後に、横を撃つと", CMD);
    for (i, n) in ["巡航 3.2 m/s", "速歩 4.0 m/s", "停止して踏ん張り"].iter().enumerate() {
        let y = 4 + i as i32 * 12;
        let f = &g.fans[i];
        cv.put(bx + 3, y, n, TEXT, None);
        cv.put(bx + 3, y + 2, "転倒", DIM, None);
        big(cv, bx + 9, y + 1, &format!("{:2.0}%", f.p() * 100.0), pcol(f.p()));
        // 余裕の見通し。0を割ると倒れる
        let (gw, gh) = ((bw - 32) as usize, 9usize);
        let mut d = Dots::new(gw, gh);
        let py = |v: f64| (1.0 - ((v + 0.6) / 2.4).clamp(0.0, 1.0)) as f32 * (gh as f32 * 4.0 - 1.0);
        d.line((0.0, py(0.0)), (gw as f32 * 2.0, py(0.0)), WARN.mix(PANEL, 0.5));
        for low in [true, false] {
            let q: Vec<f64> = f.margin.iter().map(|m| if low { m.0 } else { m.1 }).collect();
            for k in 1..q.len() { let px = |k: usize| k as f32 / (q.len() - 1) as f32 * (gw as f32 * 2.0 - 1.0); d.line((px(k - 1), py(q[k - 1])), (px(k), py(q[k])), if low { CAUTION } else { CMD }); }
        }
        d.blit(cv, bx + 29, y);
        cv.put(bx + 3, y + 6, &t!("{0}通りの未来", f.n), DIM, None);
        cv.put(bx + 3, y + 7, "水色 中央  橙 下位5%", DIM, None);
        cv.put(bx + 3, y + 8, "縦 余裕  横 5秒", DIM, None);
    }
    if ph > 42 {
        cv.put(bx + 3, 41, "条件: 右膝60%、濡れた路面、突風あり", DIM, None);
        cv.put(bx + 3, 42, "軽い砲に替えるか、撃つ前に止まれば下がる。", TEXT, None);
    }
    let cx = bx + bw + 1;
    cv.panel(cx, 2, w - cx - 1, ph, "BRIEFING  MSN01 灰浜第三埠頭", GREEN);
    let brief: [(i32, &str, Rgb); 18] = [(0, "2084年11月、封鎖区・灰浜。夜、雨。", TEXT), (2, "管理棟から演算記録の容器(1.8t)を回収する。", TEXT), (3, "警備機「番犬」が1機。止まれなくなった機械だ。", TEXT),
        (5, "1. 冷間起動    系統を順に立ち上げる", TEXT), (6, "2. 岸壁を歩く  速度段と方位だけで進む", TEXT), (7, "3. 経路を選ぶ  桟橋/浅瀬/倉庫裏", TEXT), (8, "4. 接敵        撃つか、隠れて抜けるか", TEXT), (9, "5. 回収        左腕が塞がり、重心が偏る", TEXT), (10, "6. 帰還        潮が満ちる前に艀へ", TEXT),
        (12, "成功条件は、機体が自分の脚で帰ること。", CAUTION), (14, "報酬 2,400   期限内 +600", GREEN), (15, "控除 弾薬・燃料・修理費", TEXT), (16, "残高が2任務続けて赤字なら契約終了", CAUTION),
        (18, "整備記録", DIM), (19, "右膝シリンダ  交換済み 運転0.4h", TEXT), (20, "頭部センサ    清掃済み", TEXT), (21, "B系配管       継手に滲み", CAUTION), (23, "修理予算の残り 1,840", TEXT)];
    for (i, s, c) in brief { cv.put(cx + 3, 4 + i, s, c, None); }
    cv.put(1, h - 1, "↑↓ 項目   ←→ 変更   Enter 起動手順へ   F1-F7 画面   Esc 停止", DIM, None);
}

// ───────────────────────── 事後検証 ─────────────────────────

fn review(cv: &mut Canvas, g: &Game) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, g, "AFTER ACTION REVIEW");
    let gw = w * 62 / 100;
    let ph = h - 4;
    cv.panel(1, 2, gw, ph, "TIMELINE  直近30秒", GREEN);
    let won = g.kneel > 0.0;
    let end = if won { g.t } else { g.fall_t.unwrap_or(g.t) };
    let from = (end - 30.0).max(0.0);
    let v: Vec<&Sample> = g.hist.iter().filter(|s| s.t >= from && s.t <= end + 0.05).collect();
    let rows: [(&str, &str, fn(&Sample) -> f64, f64, f64, Rgb); 5] = [("平衡の余裕", "m", |s| s.margin, -0.5, 2.0, GREEN), ("先読みの転倒率", "%", |s| s.p_fall * 100.0, 0.0, 100.0, WARN), ("速度(水色=指令)", "m/s", |s| s.speed, 0.0, 6.5, TEXT), ("右膝温度", "°C", |s| s.knee, 60.0, 180.0, CAUTION), ("電力負荷", "kW", |s| s.load, 0.0, 1200.0, DIM)];
    let rh = (ph - 6) / 5;
    let (px, pw) = (22, (gw - 34) as usize);
    let tx = |t: f64| ((t - from) / (end - from).max(1.0) * pw as f64 * 2.0) as f32;
    for (i, (n, u, f, lo, hi, c)) in rows.iter().enumerate() {
        let y = 4 + i as i32 * rh;
        let gh = (rh - 1) as usize;
        cv.put(3, y, n, TEXT, None);
        cv.put(3, y + 1, u, DIM, None);
        let mut d = Dots::new(pw, gh);
        let py = |v: f64| ((1.0 - ((v - lo) / (hi - lo)).clamp(0.0, 1.0)) * (gh as f64 * 4.0 - 1.0)) as f32;
        for k in 0..pw as i32 * 2 { if k % 4 == 0 { d.dot(k, gh as i32 * 4 - 1, FRAME); } }
        if i == 0 { d.line((0.0, py(0.0)), (pw as f32 * 2.0, py(0.0)), BG.mix(WARN, 0.6)); }
        for k in 1..v.len() {
            d.line((tx(v[k - 1].t), py(f(v[k - 1]))), (tx(v[k].t), py(f(v[k]))), *c);
            if i == 2 { d.line((tx(v[k - 1].t), py(v[k - 1].vcmd)), (tx(v[k].t), py(v[k].vcmd)), CMD); }
        }
        d.blit(cv, px, y);
        right(cv, px - 1, y, &format!("{hi:.0}"), DIM);
        right(cv, px - 1, y + gh as i32 - 1, &if lo.fract() != 0.0 { format!("{lo:.1}") } else { format!("{lo:.0}") }, DIM);
        if let Some(l) = v.last() { cv.put(px + pw as i32 + 1, y + gh as i32 / 2, &format!("{:6.1}", f(l)), *c, None); }
    }
    // 出来事の縦線
    let ev: Vec<&Log> = g.log.iter().filter(|l| l.t >= from && l.t <= end + 0.1 && matches!(l.sys, "DMG" | "BAL" | "DRV" | "FCS" | "EVT" | "ARM")).collect();
    for (i, l) in ev.iter().enumerate() {
        let x = px + (tx(l.t) / 2.0) as i32;
        for y in 4..4 + rh * 5 - 1 { if cv.cells[(y * w + x) as usize].ch == ' ' { cv.set(x, y, Cell { ch: '┊', fg: BG.mix(lvc(l.lv), 0.6), bg: PANEL, cont: false }); } }
        cv.put(x, 4 + rh * 5 - 1, &t!("{0}", ((b'A' + i as u8) as char)), BG, Some(lvc(l.lv)));
    }
    let y = 4 + rh * 5;
    cv.put(px, y, &t!("{0}秒", format!("{:.0}", from)), DIM, None);
    right(cv, px + pw as i32, y, &t!("{0}秒", format!("{:.1}", end)), DIM);
    // 右: 因果 / 別の選択 / 好判断 / 収支
    let cx = gw + 2;
    let cw = w - cx - 1;
    let small = compact(cv);
    let (h1, h2) = if small { (17, 14) } else { (22, 18) };
    let sx = if small { cw } else { (cw * 56 / 100).max(48) };
    if !small { score(cv, g, cx + sx, 2, cw - sx, h1); }
    let full = cw;
    let cw = sx;
    cv.panel(cx, 2, cw, h1, if won { "RETURN  帰還" } else { "CAUSE  何が起きたか" }, if won { GREEN } else { CAUTION });
    let mut y = 4;
    let gap = if small { 1 } else { 2 };
    let keep = if won { 4 } else { 5 };
    for (i, l) in ev.iter().enumerate().skip(ev.len().saturating_sub(keep)) {
        cv.put(cx + 2, y, &t!("{0}", ((b'A' + i as u8) as char)), BG, Some(lvc(l.lv)));
        cv.put(cx + 5, y, &clip(&t!("{0}秒  {1}", format!("{:5.1}", l.t), l.msg), cw as usize - 7), TEXT, None);
        y += gap;
    }
    if won {
        y += 1;
        for (who, s, c) in [("OPS", "着艀を確認。よく連れて帰った。", TEXT), ("整備長", "膝はひどい。だが、脚で帰ってきた。", TEXT), ("機体", "主機停止。余熱 3時間。", DIM)] { cv.put(cx + 3, y, who, DIM, None); let q = wrap(tr(s), sx as usize - 14); for (i, s) in q.iter().enumerate() { cv.put(cx + 12, y + i as i32, s, c, None); } y += gap.max(q.len() as i32); }
    } else if g.falls > 0 {
        if let Some(s) = v.iter().find(|s| s.p_fall > 0.5) { cv.put(cx + 3, y + 1, &t!("先読みは転倒の {0} 秒前に警告していた", format!("{:.1}", end - s.t)), CMD, None); }
        cv.put(cx + 3, y + 2, &t!("右脚の力は {0}%。足の振り出しが追いつかず、", format!("{:.0}", g.snaps.back().map_or(g.env.knee[1], |s| s.env.knee[1]) * 100.0)), TEXT, None);
        cv.put(cx + 3, y + 3, "着地点が捕捉点に届かなくなって倒れた。", TEXT, None);
    } else { cv.put(cx + 3, y, "記録された転倒はありません。", DIM, None); }
    let y2 = 2 + h1;
    let (cw, gw2) = (full, sx);
    if won { cv.panel(cx, y2, gw2, h2, "STRIDE  一歩ごとの踏み出し", GREEN); strides(cv, g, cx + 1, y2 + 1, gw2 - 2, h2 - 2); } else {
        cv.panel(cx, y2, gw2, h2, "WHAT IF  3秒前からやり直した場合", CMD);
        if g.whatif.is_empty() { cv.put(cx + 3, y2 + 2, "F4 で転倒の例を再生できます。", DIM, None); }
        for (i, (n, p)) in g.whatif.iter().enumerate() {
            let yy = y2 + 2 + i as i32 * gap;
            cv.put(cx + 3, yy, n, if i == 0 { TEXT } else { CMD }, None);
            cv.bar(cx + 24, yy, gw2 - 36, *p as f32, pcol(*p), None);
            right(cv, cx + gw2 - 2, yy, &t!("転倒 {0}%", (pct(*p))), pcol(*p));
        }
        if !g.whatif.is_empty() { cv.put(cx + 3, y2 + h2 - 2, "同じ物理で各4000通りを計算", DIM, None); }
    }
    // 好判断と収支
    let (gx, gy, gw3, gh) = if small { (cx, y2 + h2, cw / 2, h - 2 - y2 - h2) } else { (cx + gw2, y2, cw - gw2, h2) };
    let (lx, ly, lw, lh) = if small { (cx + cw / 2, y2 + h2, cw - cw / 2, h - 2 - y2 - h2) } else { (cx + gw2, y2 + h2, cw - gw2, h - 2 - y2 - h2) };
    cv.panel(gx, gy, gw3, gh, "GOOD CALL  好判断", CMD);
    if g.plays.is_empty() { cv.put(gx + 2, gy + 2, "この任務ではまだありません。", DIM, None); cv.put(gx + 2, gy + 3, "危険を下げた操作が残ります。", DIM, None); }
    let fit = ((gh - 3) / 3).max(1) as usize;
    for (i, q) in g.plays.iter().rev().take(fit).enumerate() {
        let yy = gy + 2 + i as i32 * 3;
        cv.put(gx + 2, yy, &clip(&t!("{0}秒 {1}", format!("{:.0}", q.t), q.what), gw3 as usize - 4), TEXT, None);
        cv.put(gx + 4, yy + 1, &clip(&t!("{0} {1}% → {2}%", q.kind, format!("{:.0}", q.a * 100.0), format!("{:.0}", q.b * 100.0)), gw3 as usize - 6), GREEN, None);
    }
    if small && g.page != 1 { score(cv, g, lx, ly, lw, lh); return review_keys(cv, h); }
    cv.panel(lx, ly, lw, lh, "LEDGER  収支", if g.total() < 0 { CAUTION } else { GREEN });
    let l = g.ledger();
    for (i, (n, v)) in l.iter().enumerate().take(lh as usize - 5) {
        cv.put(lx + 2, ly + 1 + i as i32, n, TEXT, None);
        right(cv, lx + lw - 2, ly + 1 + i as i32, &yen(*v), if *v < 0 { CAUTION } else { GREEN });
    }
    for i in 2..lw - 2 { cv.put(lx + i, ly + lh - 4, "─", FRAME, None); }
    cv.put(lx + 2, ly + lh - 3, "差引", TEXT, None);
    right(cv, lx + lw - 2, ly + lh - 3, &yen(g.total()), if g.total() < 0 { WARN } else { GREEN });
    cv.put(lx + 2, ly + lh - 2, "修理予算", DIM, None);
    right(cv, lx + lw - 2, ly + lh - 2, &t!("1,840 → {0}", (yen(1840 + g.total()).trim_start_matches('+'))), if g.total() < -1840 { WARN } else { TEXT });
    if !small && !won { cv.panel(cx, y2 + h2, gw2, h - 2 - y2 - h2, "STRIDE  一歩ごとの踏み出し", GREEN); strides(cv, g, cx + 1, y2 + h2 + 1, gw2 - 2, h - 4 - y2 - h2); }
    review_keys(cv, h);
}

fn review_keys(cv: &mut Canvas, h: i32) {
    cv.put(1, h - 1, "F2 整備へ   F3 もう一度   F6 帰路   Y 結果カードをコピー   P 収支/スコア   Enter タイトルへ", DIM, None);
}

fn score(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "SCORE  評価", if g.kneel > 0.0 { GREEN } else { CAUTION });
    let k = cv.put(x + 3, y + 2, "評価", DIM, None);
    cv.put(k + 1, y + 2, &t!(" {0} ", g.rank()), BG, Some(match g.rank() { 'S' | 'A' => GREEN, 'B' | 'C' => CAUTION, _ => WARN }));
    right(cv, x + w - 2, y + 2, &t!("{0}点", g.points()), TEXT);
    for (i, (n, v)) in g.score().iter().enumerate() {
        cv.put(x + 3, y + 4 + i as i32, n, TEXT, None);
        right(cv, x + w - 2, y + 4 + i as i32, &yen(*v), if *v < 0 { CAUTION } else if *v > 0 { GREEN } else { DIM });
    }
    // 時間。区間ごとの通過と、これまでの記録との差
    let gx = x + 3;
    if let Some((k, new, old)) = g.result {
        cv.put(gx, y + 9, ["制限なし", "完全帰還"][k], DIM, None);
        right(cv, x + w - 2, y + 9, &lap(g.clock), CMD);
        let s = if new && old.is_none() { "初めての記録".to_string() } else if new { t!("記録更新 {0}", format!("{:+.2}", g.clock - old.unwrap_or(0.0))) } else { t!("記録まで {0}", format!("{:+.2}", g.clock - old.unwrap_or(0.0))) };
        cv.put(gx, y + 10, &s, if new { GREEN } else { DIM }, None);
    }
    // 任務を通した危険の山。結果カードにも同じ列が入る
    cv.put(x + 3, y + 11, "危険の推移", DIM, None);
    for (i, k) in g.risk(12).iter().enumerate() { cv.put(x + 3 + i as i32 * 2, y + 12, "■", [GREEN, CAUTION, WARN][*k as usize], None); }
    if h > 15 {
        if g.scored { cv.put(x + 3, y + 14, "自己最高を更新", CMD, None); } else { cv.put(x + 3, y + 14, &t!("自己最高 {0}点", g.save.score(&g.m.label()).map_or(0, |s| s.points)), DIM, None); }
    }
    if h > 17 { cv.put(x + 3, y + 16, " [Y] 結果カードをコピー ", BG, Some(CMD)); }
}

/// 進行方向を右に取り、足跡と重心の軌跡を描く
/// 一歩ごとの、必要だった踏み出しと脚が届く限界
fn strides(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    if h < 5 { return; }
    let mut v: Vec<(u32, usize, f64, f64)> = vec![];
    for s in g.snaps.iter().filter(|s| s.st.mode == Mode::Walk) {
        let (want, _, c) = s.st.next_foot(&s.env);
        let need = len(add(s.st.body(sub(want, c)), s.env.shift));
        let swing = 1 - s.st.stance;
        let lim = REACH * (0.5 + 0.5 * s.env.leg(swing));
        match v.last_mut() { Some(q) if q.0 == s.st.steps => { q.2 = q.2.max(need); q.3 = q.3.min(lim); } _ => v.push((s.st.steps, swing, need, lim)) }
    }
    if v.is_empty() { return; }
    let n = v.len().min(h as usize - 3);
    let v = &v[v.len() - n..];
    cv.put(x + 1, y + 1, "脚", DIM, None);
    right(cv, x + w - 1, y + 1, "必要 / 限界 m", DIM);
    for (i, (_, k, need, lim)) in v.iter().enumerate() {
        let yy = y + 2 + i as i32;
        let c = if need > lim { WARN } else if lim - need < 0.25 { CAUTION } else { GREEN };
        cv.put(x + 1, yy, ["左|列", "右|列"][*k], TEXT, None);
        cv.bar(x + 5, yy, w - 20, (need / 3.2) as f32, c, Some((lim / 3.2) as f32));
        right(cv, x + w - 1, yy, &format!("{need:.2} / {lim:.2}"), c);
    }
}

/// 任務の航路図。北を右に取り、横長の画面を使い切る
fn route(cv: &mut Canvas, g: &Game, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "ROUTE  灰浜第三埠頭  北 →", GREEN);
    let (dw, dh) = (w as usize - 2, h as usize - 2);
    let mut d = Dots::new(dw, dh);
    let sc = (dh as f32 * 4.0 / 150.0).min((dw as f32 * 2.0 - 40.0) / 480.0);
    let sx = ((dw as f32 * 2.0 - 60.0) / 470.0).max(sc);
    let p = |e: f32, n: f32| (30.0 + (n + 20.0) * sx, (e + 82.0) * sc);
    for b in &g.world.blocks {
        if b.hi[2] < 2.0 { continue; }
        let q = [p(b.lo[0], b.lo[1]), p(b.hi[0], b.lo[1]), p(b.hi[0], b.hi[1]), p(b.lo[0], b.hi[1])];
        for i in 0..4 { d.line(q[i], q[(i + 1) % 4], DIM); }
    }
    d.line(p(58.0, -20.0), p(58.0, 450.0), CMD);
    for (r, c) in [(vec![(0.0, 0.0), (0.0, 150.0), (-4.0, 300.0), (-8.0, 400.0)], GREEN), (vec![(0.0, 0.0), (48.0, 60.0), (52.0, 220.0), (30.0, 330.0), (-2.0, 400.0)], CAUTION), (vec![(0.0, 0.0), (-24.0, 20.0), (-70.0, 60.0), (-68.0, 300.0), (-14.0, 400.0)], CMD)] {
        for k in r.windows(2) { let (a, b) = (p(k[0].0, k[0].1), p(k[1].0, k[1].1)); let n = 60; for i in 0..n { if i % 3 != 0 { let t = i as f32 / n as f32; d.line((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), (a.0 + (b.0 - a.0) * (t + 0.012), a.1 + (b.1 - a.1) * (t + 0.012)), c); } } }
    }
    d.blit(cv, x + 1, y + 1);
    let mut lb = |e: f32, n: f32, s: &str, c: Rgb| { let q = p(e, n); cv.put(x + 1 + (q.0 / 2.0) as i32, y + 1 + (q.1 / 4.0) as i32, s, c, None); };
    lb(0.0, -14.0, "▲ 艀", CMD);
    lb(-7.0, 186.0, "◆ T1 番犬 巡回域", ENEMY);
    lb(-10.0, 400.0, "■ 管理棟 目標", CAUTION);
    lb(6.0, 70.0, "中央路 最短・遮蔽少", GREEN);
    lb(53.0, 90.0, "桟橋C 耐荷重20t", CAUTION);
    lb(-74.0, 120.0, "倉庫裏 遠回り・遮蔽多", CMD);
    lb(64.0, 300.0, "海", CMD);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    const SIZES: [(usize, usize); 5] = [(180, 50), (200, 55), (240, 60), (280, 72), (320, 90)];

    struct Check { lang: usize, bad: std::collections::BTreeMap<String, String>, shots: usize, alien: Vec<char> }
    impl Check {
        /// 全サイズで描き、はみ出し・重なり・未訳を集める
        fn look(&mut self, g: &Game, what: &str) {
            for (w, h) in SIZES {
                let mut cv = Canvas::new(w, h);
                cv.faults = Some(vec![]);
                draw(&mut cv, g);
                self.shots += 1;
                let mut f = cv.faults.take().unwrap();
                // 言語名の「日本語」だけは、どの言語でもそのまま
                let text = cv.to_text().replace("日本語", "");
                let left = |c: char| match i18n::langs()[self.lang].code { "ja" => false, "zh" => matches!(c, '\u{3041}'..='\u{30FA}'), _ => matches!(c, '\u{3041}'..='\u{30FA}' | '\u{4E00}'..='\u{9FFF}') };
                // 日本語だけの字体(中国語の訳に一度も出ない漢字)が残っていないか
                let left = |c: char| left(c) || i18n::langs()[self.lang].code == "zh" && self.alien.contains(&c);
                for l in text.replace("简体中文", "").lines().filter(|l| l.chars().any(left)) { f.push(format!("原文が残っている: {}", l.split("  ").filter(|s| s.chars().any(left)).collect::<Vec<_>>().join(" / "))); }
                for m in f {
                    // 数字違いは同じ指摘とみなす
                    let k: String = m.chars().filter(|c| !c.is_ascii_digit()).collect();
                    self.bad.entry(k).or_insert_with(|| format!("{} {what} {w}x{h}: {m}", i18n::langs()[self.lang].code));
                }
            }
        }
        fn press(&mut self, g: &mut Game, keys: &str, what: &str) {
            for c in keys.chars() {
                let k = match c { '\n' => KeyCode::Enter, '>' => KeyCode::Right, 'v' if what == "整備" => KeyCode::Down, c => KeyCode::Char(c) };
                crate::key(g, KeyEvent::new(k, KeyModifiers::NONE));
                g.update(1.0 / 30.0); g.update(1.0 / 30.0);
                self.look(g, &format!("{what} [{}]", c.escape_debug()));
            }
        }
    }

    fn walk(lang: usize) -> Check {
        i18n::set(lang);
        let mut c = Check { lang, bad: Default::default(), shots: 0, alien: i18n::tests::alien("zh") };
        let t0 = std::time::Instant::now();
        let lap = |s: &str| if std::env::var("LAP").is_ok() && lang == 0 { eprintln!("{:6.1}s {s}", t0.elapsed().as_secs_f64()); };
        let quiet = |n: usize| { let mut g = crate::scene(n, None); g.fan_n = 64; g };
        // タイトルの全項目
        let mut g = quiet(0);
        for i in 0..MENU.len() { g.menu = i; c.look(&g, "タイトル"); }
        for (code, points, clean) in [("MSN01", 4449, true), ("MSN04", 5180, false), ("#00001", 3205, true)] { g.save.scores.push(crate::save::Score { code: code.into(), points, parts: [3000, 449, 1000, -500], time: 45.13, clean }); }
        for i in 0..MENU.len() { g.menu = i; c.look(&g, "タイトル 記録あり"); }
        g.help = true; c.look(&g, "操作一覧"); g.help = false;
        g.paused = true; c.look(&g, "停止"); g.paused = false;
        g.ime = true; c.look(&g, "IME警告");
        lap("タイトル");
        // 起動手順
        let mut g = quiet(1);
        g.screen = Screen::Boot; g.diag = true;
        for _ in 0..9 { c.look(&g, "起動"); crate::key(&mut g, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); for _ in 0..90 { g.update(1.0 / 30.0); } if g.screen != Screen::Boot { break; } }
        // 整備: 全項目の全選択肢
        let mut g = quiet(2);
        c.look(&g, "整備");
        for _ in 0..5 { c.press(&mut g, ">>>v", "整備"); }
        let mut g = quiet(15);
        c.look(&g, "修理");
        for i in 0..8 { g.fix_row = i; toggle_fix(&mut g); g.leg = i % 2; c.look(&g, "修理"); }
        lap("起動と整備");
        // 訓練の全段
        let mut g = quiet(8);
        for i in 0..TUT.len() { g.tut_enter(i); g.fan_n = 64; for _ in 0..6 { g.update(1.0 / 30.0); } c.look(&g, "訓練"); }
        lap("訓練");
        // 操縦: 各任務と、全操作
        for (n, keys) in [(10, "bvvvrlofg123jx"), (11, "tz\t:"), (12, "jj1jj2jj3jj4"), (13, "wwt rl i"), (3, "ppp")] {
            let mut g = quiet(n);
            for p in 0..3 { g.page = p; c.look(&g, "操縦"); }
            g.page = 0;
            c.press(&mut g, keys, "操縦");
            lap("操縦");
            for s in ["iso a", "iso b", "iso b", "rad open", "bus d off", "stance brace", "slow on", "grab", "drop", "hdg 90", "gear 2", "zzz", "sensor lidar", "jettison gun", "fire", "push 40"] { g.exec(s); g.update(1.0 / 30.0); c.look(&g, s); }
        }
        lap("命令");
        // 警告を1つずつ
        let base = || { let mut g = quiet(10); g.fan_n = 0; g.page = 0; g };
        let sets: [(&str, fn(&mut Game)); 9] = [
            ("燃料切れ", |g| g.plant.fuel = 0.0), ("蓄電残少", |g| g.plant.battery = 3.0), ("着艀", |g| g.home = true), ("膝過熱", |g| { g.plant.leak = [0.0; 2]; g.plant.knee = [140.0, 171.0]; }),
            ("床の限界", |g| { g.set_mission(MISSIONS[2]); }), ("狙われる", |g| { g.track = 1.0; g.enemy.fire_at = g.t + 2.0; }), ("姿勢計喪失", |g| g.gyro = 2), ("センサ母線切", |g| { g.plant.bus = [true, false, false, false]; g.plant.lights = false; }), ("被弾続き", |g| { g.arm_l = false; g.health = [0.42, 0.42]; g.env.knee = [0.42, 0.42]; })];
        for (n, f) in sets { let mut g = base(); f(&mut g); for p in 0..3 { g.page = p; c.look(&g, n); } }
        for q in [0.05, 0.6] { let mut g = base(); for f in &mut g.fans { f.n = 2048; f.falls = (2048.0 * q) as usize as _; } c.look(&g, "転倒の警告"); }
        lap("警告");
        // 転倒と起立、検証、帰還
        let mut g = quiet(4);
        c.look(&g, "転倒");
        lap("転倒");
        g.screen = Screen::Review; for p in 0..2 { g.page = p; c.look(&g, "検証"); }
        g.screen = Screen::Cockpit;
        c.press(&mut g, "fjjjk ", "起立");
        lap("起立");
        let mut g = crate::scene(7, None);
        lap("帰還");
        for p in 0..2 { g.page = p; c.look(&g, "帰還"); }
        g.notice = Some((9.0, tr("結果カードをコピーした。SNSやチャットに貼れます").into())); c.look(&g, "通知");
        // 記録の無い検証と、小さすぎる画面
        let mut g = quiet(10); g.screen = Screen::Review; for p in 0..2 { g.page = p; c.look(&g, "検証 記録なし"); }
        let mut cv = Canvas::new(170, 40); cv.faults = Some(vec![]); draw(&mut cv, &g);
        for m in cv.faults.take().unwrap() { c.bad.insert(m.clone(), format!("狭い画面 {m}")); }
        c
    }
    /// 全言語・全画面・5つの大きさで、文字が枠を越えず、重ならず、原文が残らないこと
    #[test]
    fn every_screen_fits_in_every_language() {
        let r: Vec<Check> = std::thread::scope(|s| (0..i18n::langs().len()).map(|i| s.spawn(move || walk(i))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
        let n: usize = r.iter().map(|c| c.shots).sum();
        let bad: Vec<&String> = r.iter().flat_map(|c| c.bad.values()).collect();
        println!("{}言語 {n}枚を検査、指摘 {}件", r.len(), bad.len());
        assert!(n > 3000 && bad.is_empty(), "{}", bad.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
    }
}
