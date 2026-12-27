//! 契約の合間。どこを直し、どこへ行くかを決める。終わった契約の結果もここに出す。
use super::*;
use si_game::{contract::Contract, forecast::REPAIR_ROWS, tables::*};

pub fn draw(cv: &mut Canvas, a: &App, s: &Shop) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, a, "REPAIR");
    let Some(c) = &a.profile.ongoing else { return };
    // 広い画面でも、表の左右が離れないよう幅を抑えて中央に置く
    let tw = (w - 2).min(178);
    let (x0, y0) = ((w - tw) / 2, ((h - 44) / 3).max(1));
    ledger(cv, c, x0, y0, tw);
    let y0 = y0 + 5;
    if c.over() { return result(cv, a, c, x0, y0, tw, h); }
    let v = if c.mended < c.legs.len() { c.needs() } else { vec![] };
    guide(cv, c, s, &v, x0, y0, tw);
    let y0 = y0 + 3;
    let lw = tw * 54 / 100;
    let ph = 32.min(h - y0 - 3);
    cv.panel(x0, y0, lw, ph, "1 REPAIR  直す所を選ぶ", if v.is_empty() { DIM } else { GREEN });
    let mid = lw * 56 / 100;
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
    // 選んでいる行が、何に効くか
    if let Some(k) = v.get(s.row) { cv.put(x0 + 3, y0 + 20, &clip(tr(effect(REPAIRS[*k].id)), lw as usize - 5), CMD, None); }
    let y = y0 + 21;
    let cost = score::cost(&s.picks);
    cv.put(x0 + 3, y, "修理予算", TEXT, None);
    right(cv, x0 + lw - 2, y, &format!("{} → {}", num(c.budget), num(c.budget - cost)), if cost > 0 { CMD } else { TEXT });
    cv.bar(x0 + 3, y + 1, lw - 6, (c.budget - cost) as f32 / c.def.budget as f32, GREEN, None);
    for (i, s) in ["残した予算は、そのまま契約の得点になる。", "直さない損傷は、次の任務へ持ち越す。"].iter().enumerate() { cv.put(x0 + 3, y + 3 + i as i32, s, DIM, None); }
    // 歩行の調整。ただで何度でも変えられる
    let y = y0 + 27;
    let mut xx = cv.put(x0 + 3, y, "[T] 歩行調整", CMD, None) + 2;
    for (i, d) in TUNES.iter().enumerate() { let on = i == c.tune; xx = cv.put(xx, y, &t!(" {0} ", d.name), if on { BG } else { DIM }, if on { Some(CMD) } else { None }) + 1; }
    for (i, l) in fold(tr(TUNES[c.tune].note), lw as usize - 6).iter().enumerate().take(2) { cv.put(x0 + 3, y + 1 + i as i32, l, DIM, None); }
    // 右: 行き先と、直した場合の見通し
    let (x, rw) = (x0 + lw, tw - lw);
    cv.panel(x, y0, rw, 12, "2 NEXT  行き先を選ぶ", CMD);
    let o = c.options();
    for (i, id) in o.iter().enumerate() {
        let (m, on) = (mission(id), i == s.leg);
        let yy = y0 + 2 + i as i32 * 4;
        cv.put(x + 2, yy, &t!("{0} {1} {2} ", (if on { "▶" } else { " " }), m.id, m.name), if on { BG } else { DIM }, if on { Some(GREEN) } else { None });
        cv.put(x + 4, yy + 1, &clip(tr(m.hint), rw as usize - 6), if on { TEXT } else { DIM }, None);
        // 期限に間に合う速さを、下の転倒率と見比べられるように出す
        cv.put(x + 4, yy + 2, &t!("期限 {0} (平均 {1} m/s)  突風 {2}  敵 {3}", (clock(m.limit)), format!("{:.1}", m.dist / m.limit), format!("{:.2}", m.gust), m.foes.len()), DIM, None);
        let mut xx = cv.put(x + 4, yy + 3, "転倒率", DIM, None) + 2;
        for (n, p) in ["巡航", "早足", "早足で被弾"].iter().zip(way(a, i)) { let (s, c) = risk(p); xx = cv.put(xx, yy + 3, n, DIM, None) + 1; xx = cv.put(xx, yy + 3, &t!("{0}%", s.trim_start()), c, None) + 3; }
    }
    cv.put(x + 2, y0 + 10, if o.len() > 1 { "[←][→] 行き先を変える" } else { "行き先は1つだけ" }, if o.len() > 1 { CMD } else { DIM }, None);
    let k = tr(" 3 [Enter] 出撃する ");
    cv.put(x + rw - 2 - sw(k) as i32, y0 + 10, k, BG, Some(CMD));
    cv.panel(x, y0 + 12, rw, ph - 12, "FORESIGHT  荷物を抱えた時の転倒率", CMD);
    right(cv, x + rw - 16, y0 + 14, "何もしない", DIM);
    right(cv, x + rw - 3, y0 + 14, "この整備", DIM);
    for (i, (k, hit)) in REPAIR_ROWS.iter().enumerate() {
        let yy = y0 + 16 + i as i32 * 2;
        cv.put(x + 3, yy, &t!("{0} {1}{2}", (GEARS[*k].0), format!("{:.1} m/s", GEARS[*k].1), (if *hit { " で被弾" } else { "" })), TEXT, None);
        for (j, xx) in [(0, x + rw - 16), (1, x + rw - 3)] { let (s, c) = risk(a.bench.p(i * 2 + j)); right(cv, xx, yy, &t!("{0}%", s), c); }
    }
    cv.put(x + 3, y0 + 25, "漏れた側の脚は、遮断した力(85%)で計算", DIM, None);
    let y = y0 + ph + 1;
    if h - y > 12 { progress(cv, c, x0, y, tw, 12.min(h - y - 1)); }
    cv.put(1, h - 1, if c.legs.is_empty() { "↑↓ 選ぶ   Space 直す/やめる   T 歩行調整   ←→ 行き先   Enter 出撃   H 操作一覧   Esc 停止" } else { "↑↓ 選ぶ   Space 直す/やめる   T 歩行調整   ←→ 行き先   Enter 出撃   N 最初からやり直す   H 操作一覧   Esc 停止" }, TEXT, None);
    if s.drop {
        let w0 = 72;
        let (x, y) = ((w - w0) / 2, h / 2 - 4);
        cv.panel(x, y, w0, 7, "CONTRACT  破棄", WARN);
        cv.put(x + 4, y + 2, "ここまでの得点と修理予算を捨てて、1本目から始める。", TEXT, None);
        cv.put(x + 4, y + 4, "[Enter] 破棄して最初から   他のキーで戻る", CMD, None);
    }
}
/// やることの順番と、いま押すキー
fn guide(cv: &mut Canvas, c: &Contract, s: &Shop, v: &[usize], x: i32, y: i32, w: i32) {
    cv.panel(x, y, w, 3, "", CMD);
    let n = s.picks.len();
    let cheap = v.iter().map(|k| REPAIRS[*k].price).min();
    let (at, now) = if c.legs.is_empty() { (3, tr("1本目は直せない。[Enter] で出撃").to_string()) }
        else if v.is_empty() { (3, tr("直す所は無い。行き先を決めて [Enter] で出撃").into()) }
        else if n > 0 { (3, t!("{0}か所を直す。よければ [Enter] で出撃", n)) }
        else if cheap.is_some_and(|p| p > c.budget) { (3, tr("予算が足りない。直さずに [Enter] で出撃").into()) }
        else { (1, tr("[↑][↓] で選び、[Space] で ▶ の行を直す").into()) };
    let mut k = x + 2;
    for (i, t) in ["1 直す所を選ぶ", "2 行き先を選ぶ", "3 出撃する"].iter().enumerate() {
        if i > 0 { k = cv.put(k + 1, y + 1, "→", DIM, None) + 1; }
        let on = i + 1 == at;
        k = cv.put(k, y + 1, &t!(" {0} ", tr(t)), if on { BG } else { DIM }, on.then_some(CMD));
    }
    cv.put(k + 3, y + 1, &now, TEXT, None);
}
/// 直すと何が良くなるか
fn effect(id: &str) -> &'static str {
    match id {
        "knee_r" | "patch_r" | "knee_l" | "patch_l" => "膝が弱いと、速く歩いた時に倒れやすい",
        "pipe_a" | "pipe_b" => "油が漏れ切ると、脚の力が落ちる",
        "head" => "前が見えにくく、狙いも荒くなる",
        "gyro" => "減るほど、転倒の先読みが粗くなる",
        "arm_l" => "左腕が動かないと、機関砲を撃てない",
        "gun" => "敵の砲を遠くから壊せる",
        _ => "近い敵を連射で止められる",
    }
}
/// 行き先 o の転倒率。選んだ修理と調整をした場合で、並びは app::WAYS
pub fn way(a: &App, o: usize) -> [Option<f64>; 3] { [0, 1, 2].map(|k| a.bench.p(REPAIR_ROWS.len() * 2 + o * WAYS.len() + k)) }
/// 契約の現在地。得点の積み上がりと、修理予算の推移
fn progress(cv: &mut Canvas, c: &Contract, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, "PROGRESS  契約の現在地", GREEN);
    let top = c.def.ranks[0] as f32 * 1.05;
    let bw = w * 54 / 100 - 40;
    let mut sum = 0;
    for i in 0..c.def.legs.len() {
        let yy = y + 2 + i as i32;
        let l = c.legs.get(i);
        sum += l.map_or(0, |l| l.points);
        cv.put(x + 3, yy, &t!("{0}本目", (i + 1)), if l.is_some() { TEXT } else { DIM }, None);
        cv.put(x + 12, yy, l.map_or("--", |l| l.id.as_str()), DIM, None);
        cv.bar(x + 20, yy, bw, if l.is_some() { sum as f32 / top } else { 0.0 }, GREEN, None);
        right(cv, x + 32 + bw, yy, &l.map_or("--".into(), |_| num(sum)), if l.is_some() { TEXT } else { DIM });
    }
    // 評価の下限を同じ物差しの上に並べる
    let yy = y + 3 + c.def.legs.len() as i32;
    cv.put(x + 3, yy, "評価", DIM, None);
    let now = score::rank(c.points(), &c.def.ranks);
    for (r, p) in ['S', 'A', 'B', 'C'].iter().zip(c.def.ranks) { cv.put(x + 20 + (p as f32 / top * bw as f32) as i32, yy, &r.to_string(), if *r == now { CMD } else { DIM }, None); }
    if let Some((r, n)) = score::to_next(c.points(), &c.def.ranks) { cv.put(x + 3, yy + 2, &t!("いまの得点 {0}。{1} まで あと {2}点", num(c.points()), r, num(n)), CMD, None); }
    if c.breaks > 0 { cv.put(x + 3, yy + 3, &t!("出撃の中断 {0}回 -{1}点", c.breaks, num(c.breaks as i32 * si_game::contract::BREAK)), CAUTION, None); }
    let x2 = x + w * 54 / 100 + 2;
    let bw = x + w - x2 - 30;
    cv.put(x2, y + 1, "修理予算の推移", DIM, None);
    let max = c.legs.iter().map(|l| l.left).chain([c.def.budget, c.budget]).max().unwrap().max(1) as f32;
    let rows = std::iter::once((tr("始め").to_string(), c.def.budget)).chain(c.legs.iter().enumerate().map(|(i, l)| (t!("{0}本目の後", (i + 1)), l.left))).chain([(tr("いま").to_string(), c.budget)]);
    for (i, (n, v)) in rows.enumerate().take(h as usize - 3) { let yy = y + 2 + i as i32; cv.put(x2, yy, &n, TEXT, None); cv.bar(x2 + 16, yy, bw, v.max(0) as f32 / max, if v < 0 { WARN } else { CMD }, None); right(cv, x + w - 2, yy, &num(v), if v < 0 { WARN } else { TEXT }); }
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
        "head" => t!("欠け {0}%", format!("{:.0}", w.noise * 100.0)),
        "gyro" => format!("{}/{GYROS}", w.gyro),
        "arm_l" => tr(if w.arm_l { "正常" } else { "損傷" }).into(),
        "gun" => has(w.arms[0]),
        "mg" => has(w.arms[1]),
        _ => if (d.needed)(w) { tr("損傷").into() } else { tr("正常").into() },
    }
}
/// ここまでの帰り道と、得点・予算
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
    cv.put(x + 4, y + 2, if c.complete() { "全部の帰り道から、自分の脚で帰った。" } else if c.bust() { "回収費で修理予算が尽きた。機体は引き上げられる。" } else { "帰れなかった帰り道がある。" }, TEXT, None);
    cv.put(x + 4, y + 5, "評価", DIM, None);
    cv.put(x + 12, y + 5, &t!(" {0} ", c.rank()), BG, Some(col));
    cv.put(x + 18, y + 5, &t!("{0}点", num(c.points())), TEXT, None);
    let rows = [(t!("帰り道の合計"), c.legs.iter().map(|l| l.points).sum::<i32>()), (t!("残した修理予算"), c.budget.max(0)), (t!("全部帰還の加算"), if c.complete() { c.def.bonus } else { 0 })];
    for (i, (n, v)) in rows.iter().enumerate() { cv.put(x + 4, y + 7 + i as i32, n, TEXT, None); right(cv, x + 44, y + 7 + i as i32, &yen(*v), if *v > 0 { GREEN } else { DIM }); }
    if let Some((r, n)) = score::to_next(c.points(), &c.def.ranks) { cv.put(x + 4, y + 11, &t!("{0} まで あと {1}点", r, num(n)), CMD, None); }
    cv.put(x + 60, y + 5, "これまでの契約", DIM, None);
    for (i, t) in a.profile.tours.iter().filter(|t| t.id == c.def.id).take(5).enumerate() { let me = t.points == c.points() && t.route == c.route(); cv.put(x + 60, y + 7 + i as i32, &t!("{0}. {1} {2}   帰還 {3}/{4}   残した予算 {5}   {6}", (i + 1), num(t.points), score::rank(t.points, &c.def.ranks), t.homes, c.def.legs.len(), num(t.money), t.route), if me { CMD } else { DIM }, None); }
    cv.put(1, h - 1, "Enter タイトルへ   Esc 停止", DIM, None);
}
