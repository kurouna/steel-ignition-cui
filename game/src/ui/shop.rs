//! 契約の合間。どこを直し、どこへ行くかを決める。終わった契約の結果もここに出す。
use super::*;
use si_game::{contract::Contract, forecast::REPAIR_ROWS, tables::*};

pub fn draw(cv: &mut Canvas, a: &App, s: &Shop) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, a, "REPAIR");
    let Some(c) = &a.contract else { return };
    // 広い画面でも、表の左右が離れないよう幅を抑えて中央に置く
    let tw = (w - 2).min(178);
    let (x0, y0) = ((w - tw) / 2, ((h - 42) / 3).max(2));
    ledger(cv, c, x0, y0, tw);
    let y0 = y0 + 6;
    if c.over() { return result(cv, a, c, x0, y0, tw, h); }
    let lw = tw * 54 / 100;
    let ph = 32.min(h - y0 - 3);
    cv.panel(x0, y0, lw, ph, "REPAIR  どこを直すか", GREEN);
    let mid = lw * 56 / 100;
    let v = if c.mended < c.legs.len() { c.needs() } else { vec![] };
    if v.is_empty() { cv.put(x0 + 3, y0 + 4, if c.legs.is_empty() { "1本目は、前の任務の傷を抱えたまま出る。直せるのは帰ってから。" } else { "直す所は無い。" }, DIM, None); }
    else { cv.put(x0 + 3, y0 + 2, "部位", DIM, None); right(cv, x0 + mid, y0 + 2, "いま", DIM); cv.put(x0 + mid + 5, y0 + 2, "修理後", DIM, None); right(cv, x0 + lw - 2, y0 + 2, "価格", DIM); }
    for (i, k) in v.iter().enumerate() {
        let d = &REPAIRS[*k];
        let y = y0 + 4 + i as i32 * if v.len() > 8 { 1 } else { 2 };
        let (on, sel) = (s.picks.contains(k), i == s.row);
        let after = si_game::score::mended(&c.wear, &[*k]);
        cv.put(x0 + 1, y, if sel { "▶" } else { " " }, CMD, None);
        cv.put(x0 + 3, y, if on { "[■]" } else { "[ ]" }, if on { CMD } else { DIM }, None);
        cv.put(x0 + 7, y, d.name, if on || sel { TEXT } else { DIM }, None);
        right(cv, x0 + mid, y, &state(&c.wear, d), CAUTION);
        cv.put(x0 + mid + 2, y, "→", DIM, None);
        cv.put(x0 + mid + 5, y, &state(&after, d), if on { GREEN } else { DIM }, None);
        right(cv, x0 + lw - 2, y, &num(d.price), if on { CMD } else { DIM });
    }
    let y = y0 + 21;
    let cost = score::cost(&s.picks);
    cv.put(x0 + 3, y, "修理予算", TEXT, None);
    right(cv, x0 + lw - 2, y, &format!("{} → {}", num(c.budget), num(c.budget - cost)), if cost > 0 { CMD } else { TEXT });
    cv.bar(x0 + 3, y + 1, lw - 6, (c.budget - cost) as f32 / c.def.budget as f32, GREEN, None);
    for (i, s) in ["残した予算は、そのまま契約の得点になる。", "直さない損傷は、次の任務へ持ち越す。"].iter().enumerate() { cv.put(x0 + 3, y + 3 + i as i32, s, DIM, None); }
    // 右: 行き先と、直した場合の見通し
    let (x, rw) = (x0 + lw, tw - lw);
    cv.panel(x, y0, rw, 12, "NEXT  次の任務", CMD);
    let o = c.options();
    for (i, id) in o.iter().enumerate() {
        let (m, on) = (mission(id), i == s.leg);
        let yy = y0 + 2 + i as i32 * 4;
        cv.put(x + 2, yy, &t!("{0} {1} {2} ", (if on { "▶" } else { " " }), m.id, m.name), if on { BG } else { DIM }, if on { Some(GREEN) } else { None });
        cv.put(x + 4, yy + 1, &clip(tr(m.hint), rw as usize - 6), if on { TEXT } else { DIM }, None);
        cv.put(x + 4, yy + 2, &t!("期限 {0}  突風 {1}  敵 {2}", (clock(m.limit)), format!("{:.2}", m.gust), m.foes.len()), DIM, None);
    }
    cv.put(x + 2, y0 + 10, if o.len() > 1 { "[←][→] 行き先を変える" } else { "行き先は1つだけ" }, DIM, None);
    cv.panel(x, y0 + 12, rw, ph - 12, "FORESIGHT  容器を抱えた時の転倒率", CMD);
    right(cv, x + rw - 16, y0 + 14, "修理前", DIM);
    right(cv, x + rw - 3, y0 + 14, "修理後", DIM);
    for (i, (k, hit)) in REPAIR_ROWS.iter().enumerate() {
        let yy = y0 + 16 + i as i32 * 2;
        cv.put(x + 3, yy, &t!("{0} {1}{2}", (GEARS[*k].0), format!("{:.1} m/s", GEARS[*k].1), (if *hit { " で被弾" } else { "" })), TEXT, None);
        for (j, xx) in [(0, x + rw - 16), (1, x + rw - 3)] { let (s, c) = risk(a.bench.p(i * 2 + j)); right(cv, xx, yy, &t!("{0}%", s), c); }
    }
    cv.put(x + 3, y0 + 25, "漏れた系統は、隔離した力(85%)で計算", DIM, None);
    cv.put(1, h - 1, "↑↓ 選ぶ   Space 直す/やめる   ←→ 行き先   Enter 出撃   H 操作一覧   Esc 停止", DIM, None);
}
/// 修理する部位の、いまの状態
fn state(w: &Wear, d: &RepairDef) -> String {
    let leak = |k: usize| if w.leak[k] > 0.0 { tr("漏れ").to_string() } else { tr("正常").into() };
    let has = |b: bool| tr(if b { "あり" } else { "なし" }).to_string();
    match d.id {
        "knee_r" | "patch_r" => format!("{:.0}%", w.knee[1] * 100.0),
        "knee_l" | "patch_l" => format!("{:.0}%", w.knee[0] * 100.0),
        "pipe_a" => leak(0),
        "pipe_b" => leak(1),
        "head" => t!("欠落 {0}%", format!("{:.0}", w.noise * 100.0)),
        "gyro" => format!("{}/{GYROS}", w.gyro),
        "arm_l" => tr(if w.arm_l { "正常" } else { "損傷" }).into(),
        "gun" => has(w.arms[0]),
        "mg" => has(w.arms[1]),
        _ => if (d.needed)(w) { tr("損傷").into() } else { tr("正常").into() },
    }
}
/// ここまでの帰路と、得点・予算
fn ledger(cv: &mut Canvas, c: &Contract, x: i32, y: i32, w: i32) {
    cv.panel(x, y, w, 5, &t!("CONTRACT  {0}", c.def.name), if c.bust() { WARN } else { GREEN });
    let n = c.def.legs.len() as i32;
    let cw = (w - 40) / n.max(1);
    for i in 0..n {
        let xx = x + 3 + i * cw;
        match c.legs.get(i as usize) {
            Some(l) => { cv.put(xx, y + 1, &t!("{0}. {1}", (i + 1), l.id), TEXT, None); cv.put(xx, y + 2, &t!("{0} {1}点", (if !l.home { "未帰還" } else if l.ontime { "期限内に帰還" } else { "帰還 遅れ" }), num(l.points)), if l.home { GREEN } else { WARN }, None); }
            None => { let ids = c.def.legs[i as usize];
                let name = if let [id] = ids { format!("{id} {}", tr(mission(id).name)) } else { ids.join(" / ") };
                cv.put(xx, y + 1, &t!("{0}. {1}", (i + 1), name), DIM, None); cv.put(xx, y + 2, if i == c.legs.len() as i32 && !c.over() { "次はここ" } else { "--" }, if i == c.legs.len() as i32 { CMD } else { FRAME }, None); }
        }
    }
    right(cv, x + w - 2, y + 1, &t!("契約の得点 {0}", num(c.points())), TEXT);
    right(cv, x + w - 2, y + 2, &t!("修理予算 {0}", num(c.budget)), if c.bust() { WARN } else { DIM });
}
/// 契約の終わり
fn result(cv: &mut Canvas, a: &App, c: &Contract, x: i32, y: i32, w: i32, h: i32) {
    let col = if c.complete() { GREEN } else { CAUTION };
    cv.panel(x, y, w, 20, if c.complete() { "COMPLETE  契約完了" } else if c.bust() { "BANKRUPT  契約打ち切り" } else { "CLOSED  契約終了" }, col);
    cv.put(x + 4, y + 2, if c.complete() { "全部の帰路から、自分の脚で帰った。" } else if c.bust() { "回収費で修理予算が尽きた。機体は引き上げられる。" } else { "帰れなかった帰路がある。" }, TEXT, None);
    cv.put(x + 4, y + 5, "評価", DIM, None);
    cv.put(x + 12, y + 5, &t!(" {0} ", c.rank()), BG, Some(col));
    cv.put(x + 18, y + 5, &t!("{0}点", num(c.points())), TEXT, None);
    let rows = [(t!("帰路の合計"), c.legs.iter().map(|l| l.points).sum::<i32>()), (t!("残した修理予算"), c.budget.max(0)), (t!("全部帰還の加算"), if c.complete() { c.def.bonus } else { 0 })];
    for (i, (n, v)) in rows.iter().enumerate() { cv.put(x + 4, y + 7 + i as i32, n, TEXT, None); right(cv, x + 44, y + 7 + i as i32, &yen(*v), if *v > 0 { GREEN } else { DIM }); }
    if let Some((r, n)) = score::to_next(c.points(), &c.def.ranks) { cv.put(x + 4, y + 11, &t!("{0} まで あと {1}点", r, num(n)), CMD, None); }
    cv.put(x + 60, y + 5, "これまでの契約", DIM, None);
    for (i, t) in a.profile.tours.iter().filter(|t| t.id == c.def.id).take(5).enumerate() { let me = t.points == c.points() && t.route == c.route(); cv.put(x + 60, y + 7 + i as i32, &t!("{0}. {1} {2}   帰還 {3}/{4}   残した予算 {5}   {6}", (i + 1), num(t.points), score::rank(t.points, &c.def.ranks), t.homes, c.def.legs.len(), num(t.money), t.route), if me { CMD } else { DIM }, None); }
    cv.put(1, h - 1, "Enter タイトルへ   Esc 停止", DIM, None);
}
