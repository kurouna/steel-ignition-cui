//! 操縦席の配置。どの計器をどこへ置くかを決め、描くのは各計器に任せる。
use super::{gauges::{self, *}, view::view, *};
use crate::{command, session::Kind};
use si_game::{forecast::What, tables::*, training, Lv, Run};

/// 倒れた側と、上になった側
pub fn sides(r: &Run) -> (&'static str, &'static str) { if r.fall_side > 0.0 { ("右", "左") } else { ("左", "右") } }

pub fn draw(cv: &mut Canvas, a: &App, c: &Cockpit, g: &Session) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, a, if g.kind == Kind::Replay { "REPLAY" } else if g.run.down() { "RECOVERY" } else { "COMBAT" });
    let small = compact(cv);
    let (lw, rw, bh) = if small { (44, 44, 18) } else { (44, 50, 20) };
    let cw = w - lw - rw;
    let vh = h - 1 - bh - 3;
    view(cv, g, &a.opts, lw, 1, cw, vh);
    // 下段: 先読み | バランス | 戦術図。バランスは照準の真下
    let by = 1 + vh;
    let side = if small { 38 } else { ((cw - 66) / 2).max(38) };
    let mid = if small { cw - side } else { cw - side * 2 };
    let full = h - 4;
    let rx = w - rw;
    let mut at: Vec<(Gauge, [i32; 4])> = vec![(foresight, [lw, by, side, bh]), (balance, [lw + side, by, mid, bh]), (drive, [0, 1, lw, 15]), (fire_control, [rx, 1, rw, 21]), (weapons, [rx, 22, rw, 7])];
    if small {
        // レーダーと期限はいつも出し、切り替えるのは左下だけにする
        at.extend([(tactical as Gauge, [rx, 29, rw, full - 28]), (gauges::mission, [0, 16, lw, 8])]);
        let r = full - 23;
        at.extend(match a.opts.page {
            0 => [(status as Gauge, [0, 24, lw, 12]), (log as Gauge, [0, 36, lw, r - 12])],
            1 => [(power as Gauge, [0, 24, lw, 11]), (hydraulics as Gauge, [0, 35, lw, r - 11])],
            _ => [(legs as Gauge, [0, 24, lw, 12]), (thermal as Gauge, [0, 36, lw, r - 12])],
        });
    } else {
        at.extend([(legs as Gauge, [0, 16, lw, 12]), (status, [0, 28, lw, 12]), (tactical, [lw + side + mid, by, side, bh]), (gauges::mission, [0, 40, lw, 8]), (log, [0, 48, lw, full - 47]), (power, [rx, 29, rw, 11]), (thermal, [rx, 40, rw, 10]), (hydraulics, [rx, 50, rw, full - 49])]);
    }
    for (f, [x, y, w, h]) in at { f(cv, g, x, y, w, h); }
    // 無線・コマンド欄・キー
    if let Some(l) = g.rec.log.iter().rev().find(|l| l.lv == Lv::Radio) { cv.put(1, h - 3, &t!("{0}> {1}", l.sys, (i18n::say(&l.msg))), TEXT, None); }
    cv.put(1, h - 2, &t!("CMD> {0}", (if c.reply.is_empty() { "[:] でコマンド入力。打てるコマンドの一覧が出る" } else { &c.reply })), if c.reply.is_empty() { FRAME } else { CMD }, None);
    if g.kind == Kind::Replay {
        cv.fill(0, h - 2, w - if small { 20 } else { 0 }, 1, BG);
        cv.put(1, h - 2, &t!("再生中  x{0}   名乗っている結果 {1}点  TIME {2}", g.speed, num(g.script.as_ref().map_or(0, |p| p.points)), lap(g.script.as_ref().map_or(0.0, |p| p.clock))), CMD, None);
        cv.put(1, h - 1, "←→ 再生の速さ   P 計器   G 点の描き方   H 操作一覧   M 音   Esc 停止", DIM, None);
    } else if g.run.down() {
        let (_, up) = sides(&g.run);
        cv.put(1, h - 1, &t!("F 武器をたたむ   J {0}腕をつく(3回)   K {1}脚を引き寄せる   Space 起き上がる   I 油漏れを止める   : コマンド   F5 転倒の原因   Esc 停止", up, up), DIM, None);
    } else {
        keyline(cv, h - 1);
    }
    if small { right(cv, w - 1, h - 2, &t!("[P] 計器 {0}/3", (a.opts.page + 1)), CMD); }
    let (cx, cy) = (lw + cw / 2, 1 + vh / 2 + 5);
    if let Some(s) = &c.cmdline { cmdline(cv, s, a.opts.slow, cx, cy); }
    if c.drops { drops(cv, g, cx, cy); }
    if g.run.over() { brief::finish(cv, g); }
}
/// 最下段のキー。よく使う物だけを明るくし、入りきらない物は操作一覧に任せる
fn keyline(cv: &mut Canvas, y: i32) {
    const MAIN: [&str; 9] = ["W/S 速さ", "A/D 曲がる", "X 停止", "T 敵へ向く", "B 踏ん張り", "Space 発射", "1-3 武装", "K 膝をつく", "J 捨てる"];
    const MORE: [&str; 7] = ["F 強スキャン", "L ライト", "I 油漏れを止める", "R ラジエーター", "O 脚へ電力", "V センサー", "Z 別の敵"];
    let end = cv.w as i32 - sw(tr("H 操作一覧")) as i32 - 2;
    right(cv, cv.w as i32 - 1, y, "H 操作一覧", CMD);
    let mut x = 1;
    for (s, c) in MAIN.iter().map(|s| (s, TEXT)).chain(MORE.iter().map(|s| (s, DIM))) { if x + sw(tr(s)) as i32 + 2 > end { break; } x = cv.put(x, y, s, c, None) + 3; }
}
/// 照準から視線を外さずに打てるよう、照準のすぐ下に重ねる。打てる物と意味を並べ、打つほど絞る
fn cmdline(cv: &mut Canvas, s: &str, slow: bool, cx: i32, y: i32) {
    let v = command::matching(s);
    let w = 84;
    let h = v.len() as i32 + 5;
    let (x, y) = (cx - w / 2, y.min(cv.h as i32 - 3 - h));
    cv.panel(x, y, w, h, if slow { "コマンド入力   時間 x0.25" } else { "コマンド入力" }, CMD);
    let x1 = cv.put(x + 2, y + 1, "CMD> ", GREEN, None);
    let x2 = cv.put(x1, y + 1, s, TEXT, None);
    cv.put(x2, y + 1, "█", GREEN, None);
    if let Some(f) = command::complete(s).first() { cv.put(x2 + 1, y + 1, &f[s.len()..], DIM, None); }
    for (i, c) in v.iter().enumerate() {
        let yy = y + 2 + i as i32;
        cv.put(x + 2, yy, c.usage, CMD, None);
        cv.put(x + 27, yy, c.what, TEXT, None);
        right(cv, x + w - 2, yy, c.key, DIM);
    }
    if v.is_empty() { cv.put(x + 2, y + 2, "合うコマンドが無い。[Backspace] で消すと一覧に戻る", CAUTION, None); }
    cv.put(x + 2, y + h - 2, "[Tab] 続きを補う   [Enter] 実行   [Esc] やめる", DIM, None);
}
/// 投棄の選択。捨てた後の転倒率を先に見せる
fn drops(cv: &mut Canvas, g: &Session, cx: i32, y: i32) {
    let w = 84;
    let x = cx - w / 2;
    let m = &g.run.mech;
    cv.panel(x, y, w, DROPS.len() as i32 + 5, "捨てる  時間 x0.25", CAUTION);
    cv.put(x + 2, y + 1, &t!("今のまま {0}t", format!("{:.1}", m.weight())), DIM, None);
    let (s, c) = risk(g.ahead.p(What::Keep));
    right(cv, x + w - 2, y + 1, &t!("転倒 {0}%", s), c);
    for (i, d) in DROPS.iter().enumerate() {
        let yy = y + 2 + i as i32;
        let t = (d.loose)(m);
        if t <= 0.0 { cv.put(x + 2, yy, &t!("[{0}] --", (i + 1)), FRAME, None); continue; }
        cv.put(x + 2, yy, &t!("[{0}]", (i + 1)), CMD, None);
        cv.put(x + 6, yy, d.name, TEXT, None);
        right(cv, x + 28, yy, &format!("-{t:.1}t"), GREEN);
        cv.put(x + 30, yy, d.lost, DIM, None);
        // 帰った時に請求される額
        let fee = (d.fee)(m);
        if fee > 0 { right(cv, x + w - 14, yy, &yen(-fee), CAUTION); }
        let (s, c) = risk(g.ahead.drops.get(i).copied().flatten());
        right(cv, x + w - 2, yy, &t!("転倒 {0}%", s), c);
    }
    cv.put(x + 2, y + DROPS.len() as i32 + 3, "数字で捨てる。元には戻せない。他のキーで閉じる", DIM, None);
}

/// 訓練の1段。(見出し, やること, キー, なぜ, 明るく残す計器)
type Step = (&'static str, &'static str, &'static str, &'static str, &'static [&'static str]);
pub const LESSONS: [Step; training::STEPS] = [
    ("歩く", "速度を「巡航」まで上げる", "[W]", "速さは段で指示する。押し続けなくてよい。機体は遅れて付いてくる", &["DRIVE", "SYSTEM"]),
    ("止まる", "停止を指示して、止まりきるまで待つ", "[X]", "24トンはすぐには止まれない。止まるにも数歩かかる", &["DRIVE", "BALANCE"]),
    ("先読みを見る", "「全速」まで上げ、赤くなったらすぐ「巡航」へ戻す", "[W] を2回 → 赤くなったら [S] を2回", "先読みは5秒先に倒れる確率。赤くなったら、まだ間に合う", &["DRIVE", "FORESIGHT"]),
    ("構えて撃つ", "敵へ向き、踏ん張り、構えが完成したら撃つ", "[T] → [B] → [Space]", "砲の反動は機体を倒す。「今撃つ」と「踏張って撃つ」を見比べる", &["FORESIGHT", "FWD SENSOR", "DRIVE"]),
    ("隠れる", "ライトを消し、「発見度」が下がるのを見る", "[L]", "熱・ライト・スキャン・動きで見つかる。何かを切れば、何かを失う", &["MISSION", "POWER", "THERMAL"]),
    ("起き上がる", "上になった側の腕と脚で起こす", "[F] → [J] を3回 → [K] → [Space]", "転倒は終わりではない。ただし修理費と時間を失う", &["RECOVERY", "SYSTEM"]),
    ("訓練終了", "先読みを見て、急ぐか、止まるか、撃つかを決める", "[Enter] はじめての帰り道へ", "撃破は目的ではない。壊れても、自分の脚で帰れば成功", &["FORESIGHT", "MISSION", "FWD SENSOR"])];
/// 関係する計器だけを明るく残し、やることを1つだけ示す
pub fn lesson(cv: &mut Canvas, a: &App, n: usize) {
    let (t, todo, key, why, focus) = LESSONS[n];
    let down = a.play.as_ref().is_some_and(|s| s.run.down());
    let view = cv.panels.iter().find(|p| p.0.starts_with("FWD SENSOR")).map_or([0, 0, cv.w as i32, cv.h as i32], |p| p.1);
    let keep: Vec<[i32; 4]> = cv.panels.iter().filter(|p| focus.iter().any(|f| p.0.starts_with(f))).map(|p| p.1).collect();
    cv.dim_except(&keep, 0.72);
    let w = 82.min(view[2] - 2);
    let (x, y) = (view[0] + (view[2] - w) / 2, if down { view[1] + view[3] - 2 } else { view[1] + view[3] - 10 });
    cv.panel(x, y, w, 9, &t!("訓練 {0}/{1}  {2}", (n + 1), LESSONS.len(), t), CMD);
    cv.put(x + 3, y + 2, todo, TEXT, None);
    cv.put(x + 3, y + 4, &t!(" {0} ", key), BG, Some(CMD));
    cv.put(x + 3, y + 6, why, DIM, None);
    right(cv, x + w - 2, y + 8, " [N] 次へ飛ばす   [Esc][M] タイトルへ ", DIM);
}
