//! 操縦席の計器。どれも数字・棒・折れ線だけで示す。図で描くのは、バランス計の足場と戦術図だけ。
use super::*;
use si_game::{foe::*, forecast::What, recorder::*, run::*, tables::*};
use si_render::Dots;
use si_sim::{balance::*, plant::*};

/// 計器1つ。どこへ置くかは操縦席の配置表が決める
pub type Gauge = fn(&mut Canvas, &Session, i32, i32, i32, i32);

/// 急ぐ理由と、いまの損得。判断を変える残り時間だけを載せる
pub fn mission(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    cv.panel(x, y, w, h, "MISSION  時間と収支", if r.calm { GREEN } else if r.left < 20.0 { WARN } else if r.left < 60.0 { CAUTION } else { GREEN });
    let row = |cv: &mut Canvas, i: i32, n: &str, v: &str, s: &str, c: Rgb| { cv.put(x + 2, y + i, n, DIM, None); right(cv, x + 17, y + i, v, c); cv.put(x + 19, y + i, s, c, None); };
    let to = r.goal().1;
    // 荷物を取りに行く間は、帰り道の分も足す
    let all = if r.fetched { to } else { to + r.m.dist };
    // 期限に間に合う速さを、いつも横に出す
    let need = (all - PORT).max(0.0) / r.left.max(0.1);
    if r.calm { row(cv, 1, "期限", "--", "期限なし。何度でも", GREEN); }
    else if r.left > 0.0 { row(cv, 1, "期限", &clock(r.left), &t!("残り{0}m  要{1}m/s", format!("{:.0}", to), format!("{:.1}", need)), if need > 3.2 { WARN } else if need > 2.4 { CAUTION } else { TEXT }); }
    else { row(cv, 1, "期限", &clock(GRACE - r.late), &t!("出航まで。残り{0}m", format!("{:.0}", all)), WARN); }
    match r.oil_left() {
        Some((k, s)) => row(cv, 2, ["A系油", "B系油"][k], &clock(s), "空になるまで", if s < 25.0 { WARN } else { CAUTION }),
        None => row(cv, 2, "作動油", "--", if m.plant.isolated[1] { "漏れ停止 右脚85%" } else if m.plant.isolated[0] { "漏れ停止 左脚85%" } else { "漏れなし" }, DIM),
    }
    let burn = (m.plant.supply * BURN).max(1e-6);
    let left = m.plant.fuel / burn;
    row(cv, 3, "燃料", &clock(left), &format!("{:.2}t", m.plant.fuel), if left < 40.0 { WARN } else if left < 90.0 { CAUTION } else { TEXT });
    let (s, k) = r.threat().filter(|_| !r.calm).unwrap_or((f64::MAX, 0.0));
    let n = r.foes.iter().filter(|e| !e.down).count();
    let (v, m, c) = if s > 1e8 { ("--".to_string(), "撃てる敵はいない".to_string(), GREEN) } else if s > AIM { (clock(s - AIM), t!("装填中  敵{0}機", n), if s > 6.0 { GREEN } else { CAUTION }) } else if k < LOCK { ("--".into(), "狙えずにいる".to_string(), GREEN) } else { (format!("{:.1}", s.max(0.0)), "狙っている。外せ".to_string(), WARN) };
    row(cv, 4, "敵の砲", &v, &m, c);
    let l = score::ledger(r, g.contract());
    let (a, b): (i32, i32) = (l.iter().map(|q| q.1.max(0)).sum(), l.iter().map(|q| q.1.min(0)).sum());
    // 練習では金額の代わりに、どれだけ離れたかを出す
    if r.calm {
        let c = g.run.mech.st.c;
        let (e, n) = (c[0], c[1] - r.m.dist);
        let far = |v: f64, a: &'static str, b: &'static str| if v.abs() < 0.5 { String::new() } else { t!(if v > 0.0 { a } else { b }, format!("{:.0}", v.abs())) };
        row(cv, 5, "スタートから", &format!("{:.0}m", e.hypot(n)), &format!("{} {}", far(e, "東{0}m", "西{0}m"), far(n, "北{0}m", "南{0}m")), GREEN);
    } else { row(cv, 5, "収支", &yen(a + b), &t!("報酬{0} 支出{1}", a, (-b)), if a + b < 0 { CAUTION } else { GREEN }); }
    if h > 7 {
        // 見つかりやすさの内訳。どれを切れば閾値を下回るかが分かる
        let (e, (sum, lim)) = (r.exposure(), r.showing());
        let c = if sum >= lim { CAUTION } else { GREEN };
        let k = cv.put(x + 2, y + 6, &t!("発見度 {0}/{1}", format!("{:.0}", e.iter().map(|v| (v * 100.0).round()).sum::<f64>()), format!("{:.0}", lim * 100.0)), c, None);
        let mut k = cv.put(k + 1, y + 6, "(", DIM, None);
        for (i, (n, v)) in ["熱", "光", "探", "動", "砲"].iter().zip(e).enumerate() { k = cv.put(k + (i > 0) as i32, y + 6, &t!("{0}{1}", n, format!("{:.0}", v * 100.0)), if v > 0.2 { CAUTION } else { DIM }, None); }
        cv.put(k, y + 6, ")", DIM, None);
    }
}

pub fn drive(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    cv.panel(x, y, w, h, "DRIVE  指令 / 実際", GREEN);
    for (i, (n, v)) in GEARS.iter().rev().enumerate() {
        let k = GEARS.len() - 1 - i;
        let yy = y + 2 + i as i32;
        let on = k == r.gear;
        cv.put(x + 2, yy, if on { "▶" } else { " " }, CMD, None);
        cv.put(x + 4, yy, n, if on { CMD } else { DIM }, None);
        cv.put(x + 11, yy, &format!("{v:4.1}"), if on { CMD } else { DIM }, None);
        // いまの脚の力で危ない速度段に印をつける
        match gear_risk(r, k) { 0 => {} n => { cv.put(x + 15, yy, if n > 1 { "!!" } else { "!" }, if n > 1 { WARN } else { CAUTION }, None); } }
    }
    let v = m.st.speed();
    cv.put(x + 18, y + 1, "SPD m/s", DIM, None);
    big(cv, x + 18, y + 2, &format!("{:3.1}", v.max(0.0)), TEXT);
    cv.put(x + 31, y + 3, &format!("CMD {:4.1}", m.st.vcmd), CMD, None);
    cv.put(x + 31, y + 4, &format!("{:3.0} km/h", (v * 3.6).round() + 0.0), DIM, None);
    cv.put(x + 18, y + 6, "HDG", DIM, None);
    cv.put(x + 23, y + 6, &format!("{:03.0}°", deg(m.st.yaw)), TEXT, None);
    cv.put(x + 31, y + 6, &format!("CMD {:03.0}°", deg(r.hdg)), CMD, None);
    cv.put(x + 18, y + 7, "TORSO", DIM, None);
    cv.put(x + 25, y + 7, &format!("{:+3.0}°", r.torso.to_degrees()), TEXT, None);
    cv.put(x + 31, y + 7, &format!("CMD {:+3.0}°", r.torso_cmd.to_degrees()), CMD, None);
    let st = match m.st.mode { Mode::Stand => "直立", Mode::Brace if m.st.braced() => "踏ん張り", Mode::Brace => "構え中", Mode::Walk => "歩行", Mode::Down => "転倒" };
    cv.put(x + 2, y + 9, "構え", DIM, None);
    cv.put(x + 10, y + 9, st, if r.down() { WARN } else { TEXT }, None);
    cv.put(x + 20, y + 9, &t!("路面 μ{0}", format!("{:.2}", m.env.mu)), DIM, None);
    cv.put(x + 2, y + 11, "歩み", DIM, None);
    let ph = if m.st.mode == Mode::Walk { (m.st.t / step_time(m.st.vcmd)) as f32 } else { 0.0 };
    cv.bar(x + 8, y + 11, 24, ph, CMD, Some(COMMIT as f32));
    cv.put(x + 34, y + 11, if m.st.stance == 0 { "軸足 左" } else { "軸足 右" }, TEXT, None);
    // 音の代わりに拍を見せる。両足が着く前後の操作は滑らか、宙にある時の操作は荒れる
    let walk = m.st.mode == Mode::Walk;
    let good = !walk || ph < 0.18 || ph > 0.86;
    cv.put(x + 2, y + 13, if good { "●" } else { "○" }, if good { GREEN } else { DIM }, None);
    cv.put(x + 4, y + 13, if good { "いま操作すれば滑らか" } else { "足が宙。操作は荒れる" }, if good { GREEN } else { DIM }, None);
    right(cv, x + w - 2, y + 13, &t!("荒さ {0}%", format!("{:.0}", (r.jolt * 50.0).min(100.0))), if r.jolt > 0.8 { CAUTION } else { DIM });
    cv.put(x + 8, y + 12, &t!("{0}秒/歩  線の後は着地点が固定", format!("{:.2}", step_time(m.st.vcmd))), DIM, None);
}

/// 脚の負荷と床反力。文字と数字だけで示す
pub fn legs(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    let v = m.st.speed().abs() / 4.8;
    let sup = |k: usize| if m.st.mode == Mode::Walk && m.st.stance != k { 0.35 } else { 1.0 };
    let load: Vec<[f64; 2]> = [(0.30, 0.45), (0.42, 0.55), (0.25, 0.35)].iter().enumerate()
        .map(|(i, (a, b))| [0, 1].map(|k| ((a + b * v) * sup(k) / if i == 1 { m.env.knee[k] } else { 1.0 }).min(1.0))).collect();
    let peak = load.iter().flatten().cloned().fold(0.0, f64::max);
    let hurt = m.env.knee.iter().any(|k| *k < 0.9);
    cv.panel(x, y, w, h, "LEG LOAD  脚の負荷", if r.down() { WARN } else if hurt || peak > 0.8 { CAUTION } else { GREEN });
    let col = |k: usize| x + 24 + k as i32 * 12;
    for (k, s) in ["左|列", "右|列"].iter().enumerate() { right(cv, col(k), y + 1, s, DIM); }
    // 倒れている間は脚に体重が掛からない
    let mut row = |yy: i32, n: &str, v: [(String, Rgb); 2]| { cv.put(x + 2, yy, n, TEXT, None); for (k, (s, c)) in v.iter().enumerate() { right(cv, col(k), yy, s, *c); } };
    for (i, n) in ["股", "膝", "足"].iter().enumerate() {
        row(y + 2 + i as i32, n, [0, 1].map(|k| if r.down() { ("--".into(), DIM) } else { (format!("{:.0} %", load[i][k] * 100.0), heat(load[i][k], 0.8, 0.97)) }));
    }
    row(y + 6, "脚の力", [0, 1].map(|k| { let f = m.env.knee[k]; (format!("{:.0} %", f * 100.0), if f < 0.5 { WARN } else if f < 0.9 { CAUTION } else { GREEN }) }));
    // 床反力: 垂直は自重、水平は重心と圧力中心のずれから。摩擦を超える分は伝わらず滑る
    let (vert, cop) = (m.weight() * 9.81, sub(m.st.c, m.st.cop));
    let on = |k: usize| !r.down() && (m.st.mode != Mode::Walk || m.st.stance == k);
    let share = if m.st.mode == Mode::Walk { 1.0 } else { 0.5 };
    let kn = |f: f64| [0, 1].map(|k| if on(k) { (format!("{:.0} kN", f * share), CMD) } else { ("0 kN".into(), DIM) });
    row(y + 8, "足裏の力 縦", kn(vert));
    row(y + 9, "足裏の力 横", kn(vert * (len(cop) / m.env.high).min(m.env.mu)));
}

/// 部位の状態と、操縦への影響。文字と色だけで示す
pub fn status(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    let pinned = |side: f64| r.down() && r.fall_side == side;
    let miss = r.dropout() * 100.0;
    let ok = || ("正常".to_string(), GREEN);
    let leg = |k: usize| {
        let f = m.env.knee[k];
        let c = if f < 0.5 { WARN } else { CAUTION };
        if m.wear.knee[k] < 0.9 { (t!("シリンダ損傷  力 {0}%", format!("{:.0}", f * 100.0)), c) } else if f < 0.9 { (t!("力 {0}%", format!("{:.0}", f * 100.0)), c) } else { ok() }
    };
    let rows: [(&str, (String, Rgb)); 7] = [
        ("頭部", if miss > 1.0 { (t!("スキャンの欠け {0}%", format!("{:.0}", miss)), CAUTION) } else { ok() }),
        ("姿勢", if m.wear.gyro < GYROS { (t!("ジャイロ {0}/3基", m.wear.gyro), if m.wear.gyro < 2 { WARN } else { CAUTION }) } else { ok() }),
        ("左腕", if pinned(-1.0) { ("下敷き".into(), WARN) } else if !m.wear.arm_l { ("駆動部 停止".into(), WARN) } else if m.carry { ("荷物を保持".into(), CMD) } else { ok() }),
        ("右腕", if pinned(1.0) { ("下敷き".into(), WARN) } else if !m.wear.arms[0] { ("砲なし".into(), DIM) } else { ok() }),
        ("左脚", leg(0)),
        ("右脚", leg(1)),
        ("油圧", { let p = &m.plant; let (a, b) = (p.leak[0] > 0.0 && !p.isolated[0], p.leak[1] > 0.0 && !p.isolated[1]); if a && b { ("両系 漏れ".into(), WARN) } else if a { ("A系 漏れ".into(), WARN) } else if b { ("B系 漏れ".into(), CAUTION) } else if p.isolated[1] { ("B系 遮断中".into(), CAUTION) } else if p.isolated[0] { ("A系 遮断中".into(), CAUTION) } else { ok() } })];
    let worst = if rows.iter().any(|r| r.1 .1 == WARN) { WARN } else if rows.iter().any(|r| r.1 .1 == CAUTION) { CAUTION } else { GREEN };
    cv.panel(x, y, w, h, "SYSTEM STATUS", worst);
    for (i, (n, (s, c))) in rows.iter().enumerate() {
        cv.put(x + 2, y + 1 + i as i32, n, TEXT, None);
        cv.put(x + 12, y + 1 + i as i32, s, *c, None);
    }
    // 影響メモ。重いものから2つ
    let s = safe_speed(r);
    let mut memo: Vec<&str> = vec![];
    if r.down() { memo.push("上の腕と脚で起き上がる"); }
    else if s < 2.0 { memo.push("踏み出しが狭い。巡航でも倒れる"); }
    else if s < 3.5 { memo.push("早足は危うく、全速は倒れる"); }
    else if s < 5.0 { memo.push("全速は倒れる"); }
    if m.wear.gyro < 3 { memo.push("先読みが粗く、転倒率は幅を持つ"); }
    if m.plant.isolated[1] { memo.push("腰の旋回が遅い"); }
    if m.carry && !r.down() { memo.push("左が重く、左へ倒れやすい"); }
    if memo.is_empty() { memo.push("HPは無い。壊れた部品が性能を変える"); }
    for (i, m) in memo.iter().take(2).enumerate() { cv.put(x + 2, y + 9 + i as i32, m, if worst == GREEN { DIM } else { CAUTION }, None); }
}

pub fn log(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    if h < 3 { return; }
    cv.panel(x, y, w, h, "LOG", GREEN);
    // 新しいものから下へ詰める。長い文は折り返す
    let mut yy = y + h - 1;
    let mut rows: Vec<(usize, Vec<String>)> = vec![];
    for (i, l) in g.rec.log.iter().enumerate().rev() {
        let q = fold(&i18n::say(&l.msg), w as usize - 13);
        if yy - (q.len() as i32) < y + 1 { break; }
        yy -= q.len() as i32;
        rows.push((i, q));
    }
    let mut yy = y + 1;
    for (i, q) in rows.iter().rev() {
        let l = &g.rec.log[*i];
        cv.put(x + 1, yy, &format!("{:5.1}", l.t), DIM, None);
        cv.put(x + 7, yy, l.sys, lvc(l.lv), None);
        for s in q { cv.put(x + 11, yy, s, if l.lv == Lv::Info { TEXT } else { lvc(l.lv) }, None); yy += 1; }
    }
}

pub fn foresight(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let m = &g.run.mech;
    cv.panel(x, y, w, h, "FORESIGHT  先読み 5秒", if g.ahead.p(What::Keep).is_some_and(|p| p > 0.2) { WARN } else { CMD });
    // ジャイロやセンサーを失うか、512通りも解けていない時
    let few = !m.plant.bus[2] || m.wear.gyro < 3 || g.ahead.keep().is_some_and(|f| f.n < 512);
    let rows = [("このまま", 0usize), ("今撃つ", 1), ("踏張って撃つ", 2), ("被弾したら", 3)];
    for (i, (n, k)) in rows.iter().enumerate() {
        let yy = y + 1 + i as i32 * 2;
        cv.put(x + 2, yy, n, TEXT, None);
        let bw = w - 29;
        // 計算できていない・問いが成り立たないものは、0%と区別して出す
        let Some(f) = &g.ahead.fans[*k] else { cv.bar(x + 16, yy, bw, 0.0, DIM, None); right(cv, x + w - 2, yy, &t!("転倒 {0}%", "--"), DIM); continue; };
        let p = f.p();
        if few {
            // 通り数が少ない時は1つの数字で言い切らず、幅で出す
            let (lo, hi) = f.ci();
            let (a, b) = ((lo * bw as f64) as i32, ((hi * bw as f64).ceil() as i32).max(1));
            cv.bar(x + 16, yy, bw, 0.0, DIM, None);
            for i in a..b.min(bw) { cv.put(x + 16 + i, yy, "▒", pcol(hi), Some(TRACK)); }
            right(cv, x + w - 2, yy, &format!("{:.0}〜{:.0}%", lo * 100.0, hi * 100.0), pcol(hi));
        } else {
            cv.bar(x + 16, yy, bw, p as f32, pcol(p), None);
            right(cv, x + w - 2, yy, &t!("転倒 {0}%", (pct(p))), pcol(p));
        }
    }
    // 余裕の帯: 5%点と中央値
    let (gx, gy, gw, gh) = (x + 6, y + 9, (w - 8) as usize, h as usize - 12);
    let mut d = Dots::new(gw, gh);
    let py = |m: f64| ((1.0 - ((m + 0.6) / 2.4).clamp(0.0, 1.0)) * (gh as f64 * 4.0 - 1.0)) as f32;
    d.line((0.0, py(0.0)), (gw as f32 * 2.0, py(0.0)), WARN);
    for (k, c) in [(1usize, CAUTION), (0, CMD)] {
        let Some(f) = &g.ahead.fans[k] else { continue };
        let m = &f.margin;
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
    let n = g.ahead.keep().map_or("--".into(), |f| f.n.to_string());
    if few { cv.put(x + 2, y + h - 2, &t!("低精度 {0}通り", n), CAUTION, None); } else { cv.put(x + 2, y + h - 2, &t!("{0}通り x4", n), DIM, None); }
    right(cv, x + w - 2, y + h - 2, "余裕[m]", DIM);
}

/// バランスの主計器。上から見た足場と重心。線だけで描き、意味の説明は操作一覧に置く
pub fn balance(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    let left = m.st.margin(&m.env);
    let c = if r.down() || left < 0.25 { WARN } else if left < 0.5 { CAUTION } else { GREEN };
    cv.panel(x, y, w, h, "BALANCE  足場とバランス点", c);
    let dw = (w - 24).max(30) as usize;
    let dh = h as usize - 2;
    let mut d = Dots::new(dw, dh);
    let sc = dh as f64 * 4.0 / 6.4; // 上下 6.4m
    let (ox, oy) = (dw as f64, dh as f64 * 2.0 + 4.0);
    let p = |b: V2| ((ox + b[0] * sc) as f32, (oy - b[1] * sc) as f32);
    // 足が届く限界
    let reach = REACH * (0.5 + 0.5 * m.env.leg(1 - m.st.stance));
    for i in (0..180).step_by(3) { let a = i as f64 * 0.0349; let q = p([reach * a.cos(), reach * a.sin()]); d.dot(q.0 as i32, q.1 as i32, CMD); }
    let rect = |d: &mut Dots, f: V2, c: Rgb| {
        let b = m.st.body(sub(f, m.st.c));
        let q = [[-FOOT[0], -FOOT[1]], [FOOT[0], -FOOT[1]], [FOOT[0], FOOT[1]], [-FOOT[0], FOOT[1]]].map(|k| p(add(b, k)));
        for i in 0..4 { d.line(q[i], q[(i + 1) % 4], c); }
    };
    if !r.down() {
        let walk = m.st.mode == Mode::Walk;
        // 踏ん張りの足場は、踏ん張る間と切り替えた直後だけ
        if r.brace || r.t - r.brace_at < 2.0 {
            let (hull, c, o) = if walk { (m.st.hull_braced(r.aim_yaw(), &m.env), DIM, [0.0; 2]) } else { (m.st.hull(&m.env), GREEN, m.st.body(sub(m.st.mid(), m.st.c))) };
            for i in 0..hull.len() { d.line(p(add(hull[i], o)), p(add(hull[(i + 1) % hull.len()], o)), c); }
        }
        let tone = |i: usize| if m.wear.knee[i] < 0.9 { CAUTION } else { TEXT };
        let swing = 1 - m.st.stance;
        rect(&mut d, m.st.feet[swing], if walk { tone(swing).mix(PANEL, 0.65) } else { tone(swing) });
        if walk { rect(&mut d, m.st.plan.unwrap_or(m.st.next_foot(&m.env).1), CMD); }
        rect(&mut d, m.st.feet[m.st.stance], tone(m.st.stance));
        // これから約1歩のあいだの重心の動き。倒れない未来の平均
        let live: Vec<_> = g.ahead.keep().into_iter().flat_map(|f| &f.tracks).filter(|q| !q.1).collect();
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
    mark(cv, m.st.body(sub(m.st.xi(), m.st.c)), "●", c);
    // 右: 判断に使う数値だけ
    let tx = x + w - 21;
    cv.put(tx, y + 1, "余裕 cm", DIM, None);
    big(cv, tx + 6, y + 2, &format!("{:3.0}", (left * 100.0).clamp(-99.0, 999.0)), c);
    let b = r.bias();
    let (side, v) = if b[0].abs() >= b[1].abs() { (if b[0] < 0.0 { "左" } else { "右" }, b[0].abs()) } else { (if b[1] < 0.0 { "後" } else { "前" }, b[1].abs()) };
    let gust = m.st.body(m.st.gust);
    let kpa = m.weight() * 9.81 / (4.0 * FOOT[0] * FOOT[1]) * if m.st.mode == Mode::Walk { 1.0 } else { 0.5 };
    let rows = [("偏り", if r.down() { ("--".to_string(), DIM) } else { (t!("{0} {1}cm", side, format!("{:.0}", v * 100.0)), if v > 0.30 { CAUTION } else { TEXT }) }),
        ("状態", (if r.down() { "転倒" } else if left < 0.25 { "危険" } else if left < 0.5 { "注意" } else { "安定" }.to_string(), c)),
        ("接地圧", if r.down() { ("--".into(), DIM) } else { (format!("{kpa:.0} kPa"), TEXT) }),
        // 矢印は風が押す向き。上が機体の前
        ("突風", (format!("{} {:.2} m/s²", ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][(gust[0].atan2(gust[1]).rem_euclid(std::f64::consts::TAU) / std::f64::consts::FRAC_PI_4).round() as usize % 8], len(gust)), if len(gust) > 0.8 { CAUTION } else { TEXT }))];
    for (i, (n, (s, c))) in rows.iter().enumerate() { cv.put(tx, y + 7 + i as i32 * 2, n, DIM, None); right(cv, x + w - 2, y + 7 + i as i32 * 2, s, *c); }
}

pub fn tactical(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    cv.panel(x, y, w, h, "TACTICAL  前方 250m", GREEN);
    let (dw, dh) = (w as usize - 2, h as usize - 2);
    let mut d = Dots::new(dw, dh);
    let sc = dh as f64 * 4.0 / 260.0;
    let (ox, oy) = (dw as f64, dh as f64 * 4.0 - 6.0);
    let yaw = r.aim_yaw();
    let p = |q: V2| { let r = sub(q, m.st.c); let (s, c) = yaw.sin_cos(); (ox + (r[0] * c - r[1] * s) * sc, oy - (r[0] * s + r[1] * c) * sc) };
    for r in [50.0, 100.0, 150.0, 200.0] { for i in 0..90 { let a = (i as f64 - 45.0) * 0.022; d.dot((ox + r * sc * a.sin()) as i32, (oy - r * sc * a.cos()) as i32, FRAME); } }
    for b in &r.map.blocks {
        if b.hi[2] < 2.0 { continue; }
        let c = if b.hi[2] > 6.0 { DIM } else { BG.mix(DIM, 0.6) };
        let q: Vec<_> = [(b.lo[0], b.lo[1]), (b.hi[0], b.lo[1]), (b.hi[0], b.hi[1]), (b.lo[0], b.hi[1])].iter().map(|k| { let e = p([k.0 as f64, k.1 as f64]); (e.0 as f32, e.1 as f32) }).collect();
        for i in 0..4 { d.line(q[i], q[(i + 1) % 4], c); }
    }
    // 練習の街では、岸がどこまでも続く
    let (a, b) = if r.calm { (m.st.c[1] - 300.0, m.st.c[1] + 300.0) } else { (-40.0, 420.0) };
    let sh = [p([r.map.shore_x as f64, a]), p([r.map.shore_x as f64, b])];
    d.line((sh[0].0 as f32, sh[0].1 as f32), (sh[1].0 as f32, sh[1].1 as f32), CMD);
    let a = g.cloud.sweep as f64;
    d.line((ox as f32, oy as f32), ((ox + 240.0 * sc * a.sin()) as f32, (oy - 240.0 * sc * a.cos()) as f32), BG.mix(GREEN, 0.5));
    for q in &g.rec.trail { let e = p(*q); d.dot(e.0 as i32, e.1 as i32, CMD); }
    for z in r.m.zones.iter() { let q = [[z.lo[0], z.lo[1]], [z.hi[0], z.lo[1]], [z.hi[0], z.hi[1]], [z.lo[0], z.hi[1]]].map(|k| { let e = p(k); (e.0 as f32, e.1 as f32) }); for i in 0..4 { d.line(q[i], q[(i + 1) % 4], CAUTION); } }
    d.blit(cv, x + 1, y + 1);
    let mut mark = |q: V2, s: &str, c: Rgb| { let e = p(q); let (ex, ey) = (x + 1 + (e.0 / 2.0).floor() as i32, y + 1 + (e.1 / 4.0).floor() as i32); if ex > x && ex < x + w - 6 && ey > y && ey < y + h - 1 { cv.put(ex, ey, s, c, None); } };
    if let Some(q) = r.cargo_at.filter(|_| r.fetched) { mark(q, "■ 荷物", CAUTION); }
    // 狙っている敵を最後に描き、重なっても隠れないようにする
    for (i, e) in r.foes.iter().enumerate().filter(|q| q.0 != r.target).chain(r.foes.get(r.target).map(|e| (r.target, e))) { mark(e.p, &t!("{0} T{1}{2}", (if e.los { "◆" } else { "◇" }), e.id, (if e.los || i != r.target { "" } else { "?" })), if e.down { DIM } else { ENEMY }); }
    cv.put(x + 1 + dw as i32 / 2, y + h - 3, "▲", CMD, None);
    // 目的地は、範囲の外や後ろにあっても、縁に寄せて必ず出す
    if !r.calm {
        let (q, far) = r.goal();
        let s = t!(if r.fetched { "▣ 回収船 {0}m" } else { "■ 荷物 {0}m" }, format!("{far:.0}"));
        let e = p(q);
        let (ex, ey) = ((x + 1 + (e.0 / 2.0).floor() as i32).clamp(x + 2, x + w - 3 - sw(&s) as i32), (y + 1 + (e.1 / 4.0).floor() as i32).clamp(y + 1, y + h - 4));
        cv.put(ex, ey, &s, GREEN, None);
    }
    // 記号の意味
    let k = cv.put(x + 2, y + h - 2, "▲自機", CMD, None);
    let k = cv.put(k + 1, y + h - 2, "◆敵", ENEMY, None);
    cv.put(k + 1, y + h - 2, "◇見失った敵", DIM, None);
    right(cv, x + w - 2, y + h - 2, "輪 50m", DIM);
}

pub fn fire_control(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let r = &g.run;
    cv.panel(x, y, w, h, "FIRE CONTROL  着弾予測 512発", ENEMY);
    match r.foe() {
        Some(e) => {
            cv.put(x + 2, y + 1, &t!("T{0} {1}", e.id, e.def.name), ENEMY, None);
            right(cv, x + w - 2, y + 1, if e.down { "行動停止" } else if r.ping > 0.0 { "強スキャン中" } else if r.smoke > 0.0 { "スモーク中" } else if e.los { "追尾中" } else { "物陰にいる" }, if e.los { TEXT } else { CAUTION });
        }
        None => { cv.put(x + 2, y + 1, "敵なし", DIM, None); }
    }
    // 今撃った場合に、どの部位へ何割が当たるか
    let why = r.why_not();
    let bw = w - 28;
    cv.put(x + 2, y + 3, "部位", DIM, None);
    right(cv, x + w - 2, y + 3, "当たる割合", DIM);
    for (i, p) in r.foe().map_or(&[][..], |e| e.def.parts).iter().enumerate().take(6) {
        let yy = y + 4 + i as i32;
        let (on, broken) = (i == r.part, r.foe().is_some_and(|e| e.is_broken(i)));
        let v = r.hit_rate(i).filter(|_| !broken);
        if on { cv.put(x + 1, yy, "▶", ENEMY, None); }
        cv.put(x + 3, yy, p.name, if broken { WARN } else if on { TEXT } else { DIM }, None);
        cv.bar(x + 18, yy, bw, v.unwrap_or(0.0) as f32, if on { ENEMY } else { ENEMY.mix(PANEL, 0.5) }, None);
        if broken { right(cv, x + w - 2, yy, "破損", WARN); } else { right(cv, x + w - 2, yy, &v.map_or("--%".into(), |v| format!("{:.0} %", v * 100.0)), if on && v.is_some() { TEXT } else { DIM }); }
    }
    // 命中率の推移。歩くと揺れるので、山を待って撃つ
    cv.put(x + 2, y + 10, "命中率 10秒", DIM, None);
    let (gw, gh) = (w as usize - 4, 3usize);
    let mut d = Dots::new(gw, gh);
    d.line((0.0, 11.0), (gw as f32 * 2.0, 11.0), FRAME);
    let q: Vec<f32> = g.rec.hit_hist.iter().copied().collect();
    let pt = |i: usize| ((gw as f32 * 2.0 - 1.0) - (q.len() - 1 - i) as f32 * gw as f32 * 2.0 / 100.0, 10.0 - q[i] * 10.0);
    // 計算できなかった間は、0%ではなく空ける
    for i in 1..q.len() { if q[i].is_finite() && q[i - 1].is_finite() { d.line(pt(i - 1), pt(i), ENEMY); } }
    d.blit(cv, x + 2, y + 11);
    let yy = y + 15;
    cv.put(x + 2, yy, "命中", DIM, None);
    match r.hit_rate(r.part) { None => { big(cv, x + 8, yy, "--%", DIM.mix(TEXT, 0.35)); } Some(p) => { big(cv, x + 8, yy, &format!("{:2.0}%", p * 100.0), if p > 0.6 { GREEN } else { CAUTION }); } }
    let has = r.foe().is_some();
    let n = |v: String| if has { v } else { "--".into() };
    cv.put(x + 27, yy, &t!("距離 {0} m", n(format!("{:4.0}", r.range()))), TEXT, None);
    cv.put(x + 27, yy + 1, &t!("誤差 {0} m 1σ", n(format!("{:4.2}", r.sigma()))), TEXT, None);
    cv.put(x + 27, yy + 2, &t!("着弾 {0} 秒後", n(format!("{:.2}", r.range() / 1500.0))), TEXT, None);
    match why {
        Some((a, b)) => { let k = cv.put(x + 2, yy + 4, &i18n::say(&a), CAUTION, None); cv.put(k + 2, yy + 4, b, CMD, None); }
        None => { cv.put(x + 2, yy + 4, "[Tab] 部位  歩くと揺れる。山を待って撃つ", DIM, None); }
    }
}

pub fn weapons(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    cv.panel(x, y, w, h, "WEAPONS", GREEN);
    for i in 0..3 {
        let d = weapon(m, i);
        let yy = y + 1 + i as i32;
        let on = i == r.weapon;
        cv.put(x + 1, yy, if on { "▶" } else { " " }, CMD, None);
        cv.put(x + 3, yy, &t!("{0} {1}", (i + 1), d.name), if on { TEXT } else { DIM }, None);
        if i < 2 && !m.wear.arms[i] { right(cv, x + 27, yy, if r.dropped.iter().any(|q| q.0 == i) { "捨てた" } else { "なし" }, FRAME); continue; }
        right(cv, x + 27, yy, &t!("残{0}", format!("{:3}", m.ammo[i])), if on { TEXT } else { DIM });
        cv.put(x + 29, yy, d.note, DIM, None);
    }
    let no = match r.why_not() { Some((s, f)) if f == "発射不可" || f == "[1] 主砲" => Some(s), _ if m.ammo[r.weapon] == 0 => Some("弾切れ".into()), _ => None };
    if let Some(s) = no { cv.put(x + 3, y + 5, &t!("発射不可  {0}", (i18n::say(&s))), WARN, None); }
    else if r.reload > 0.0 { cv.put(x + 3, y + 5, &t!("装填 {0}秒", format!("{:.1}", r.reload)), CAUTION, None); cv.bar(x + 16, y + 5, 14, 1.0 - (r.reload / r.arm().reload) as f32, CAUTION, None); }
    else { cv.put(x + 3, y + 5, "発射可能", GREEN, None); }
    right(cv, x + w - 2, y + 5, &t!("砲身 {0}°C", format!("{:.0}", m.plant.barrel)), heat(m.plant.barrel, 180.0, 300.0));
}

pub fn power(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let m = &g.run.mech;
    let p = &m.plant;
    cv.panel(x, y, w, h, "POWER", GREEN);
    let b = w - 26;
    let row = |cv: &mut Canvas, i: i32, n: &str, v: f64, max: f64, s: String, c: Rgb| { cv.put(x + 2, y + i, n, TEXT, None); cv.bar(x + 11, y + i, b, (v / max) as f32, c, None); right(cv, x + w - 2, y + i, &s, c); };
    row(cv, 1, "発電", p.supply, SUPPLY_MAX, format!("{:4.0} kW", p.supply), GREEN);
    row(cv, 2, "負荷", p.demand, SUPPLY_MAX, format!("{:4.0} kW", p.demand), if p.demand > p.supply + 60.0 { CAUTION } else { GREEN });
    row(cv, 3, "電池", p.battery, BATTERY_MAX, format!("{:4.1} MJ", p.battery), if p.battery < 15.0 { WARN } else { GREEN });
    let net = p.supply - p.demand;
    let k = cv.put(x + 2, y + 4, if p.lights { "ライト 点" } else { "ライト 消" }, if p.lights { TEXT } else { DIM }, None);
    let k = cv.put(k + 2, y + 4, if !p.bus[2] { "スキャン 切" } else if p.active { "スキャン 動作中" } else { "スキャン 休止中" }, if p.active && p.bus[2] { TEXT } else { DIM }, None);
    cv.put(k + 2, y + 4, &format!("{net:+.0} kW"), if net < -60.0 { CAUTION } else { DIM }, None);
    let f = p.freed();
    cv.put(x + 2, y + 5, &if p.boost { t!("[O] 浮いた {0}kW を脚へ +{1}%", format!("{:.0}", f), format!("{:.0}", f / 9.0)) } else { t!("[O] 浮いた {0}kW は節約中", format!("{:.0}", f)) }, if p.boost { CMD } else { DIM }, None);
    for (i, (n, v)) in [("A 脚", p.legs_kw), ("B 武器", p.turret_kw), ("C センサー", p.sensor_kw), ("D 冷却", p.cool_kw)].iter().enumerate() {
        let yy = y + 6 + i as i32;
        cv.put(x + 2, yy, n, TEXT, None);
        cv.put(x + 12, yy, if p.bus[i] { " ON " } else { " OFF" }, BG, Some(if p.bus[i] { GREEN } else { WARN }));
        cv.bar(x + 18, yy, b - 7, (*v / 900.0) as f32, DIM, None);
        right(cv, x + w - 2, yy, &format!("{v:4.0} kW"), DIM);
    }
}

pub fn thermal(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let m = &g.run.mech;
    let p = &m.plant;
    cv.panel(x, y, w, h, "THERMAL", if p.knee[1].max(p.knee[0]) > 105.0 { CAUTION } else { GREEN });
    for (i, (n, v, warn, max, full)) in [("作動油", p.oil, 105.0, OIL_MAX, 140.0), ("左膝", p.knee[0], 105.0, 120.0, 140.0), ("右膝", p.knee[1], 105.0, 120.0, 140.0), ("機関", p.engine, 850.0, 1000.0, 1100.0), ("砲身", p.barrel, 180.0, 300.0, 340.0)].iter().enumerate() {
        let yy = y + 1 + i as i32;
        let c = heat(*v, *warn, *max);
        cv.put(x + 2, yy, n, TEXT, None);
        cv.bar(x + 11, yy, w - 26, (v / full) as f32, c, Some((max / full) as f32));
        right(cv, x + w - 2, yy, &t!("{0} °C{1}", format!("{:.0}", v), (if *v > *warn { "!" } else { " " })), c);
    }
    let k = cv.put(x + 2, y + 7, &t!("ラジエーター {0}", (if p.radiator { "開" } else { "閉" })), if p.radiator { CMD } else { DIM }, None);
    cv.put(k + 2, y + 7, if p.radiator { "冷却100% 見つかりやすい" } else { "冷却45% 見つかりにくい" }, DIM, None);
    if h > 9 { cv.put(x + 2, y + 8, "膝は120°Cを超えると力が落ちる", if p.knee[1].max(p.knee[0]) > 120.0 { CAUTION } else { DIM }, None); }
}

pub fn hydraulics(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let m = &g.run.mech;
    if h < 4 { return; }
    let p = &m.plant;
    cv.panel(x, y, w, h, "HYDRAULICS", if p.leak.iter().any(|l| *l > 0.0) { CAUTION } else { GREEN });
    for k in 0..2 {
        let yy = y + 1 + k as i32 * 2;
        let c = if p.press[k] < 20.0 { WARN } else if p.leak[k] > 0.0 { CAUTION } else { GREEN };
        cv.put(x + 2, yy, ["A系 左+腕", "B系 右+腰"][k], TEXT, None);
        cv.bar(x + 13, yy, w - 28, (p.press[k] / 35.0) as f32, c, None);
        right(cv, x + w - 2, yy, &format!("{:4.1} MPa", p.press[k]), c);
        if yy + 1 < y + h - 1 { cv.put(x + 13, yy + 1, &t!("油量 {0}%  {1}", format!("{:3.0}", p.reservoir[k]), (if p.isolated[k] { "遮断中" } else if p.leak[k] > 0.0 { "漏れ" } else { "正常" })), if p.leak[k] > 0.0 { c } else { DIM }, None); }
    }
    if h > 9 { for (i, s) in fold(tr("遮断すると漏れは止まるが、その側の脚の力は85%になる"), w as usize - 4).iter().take(2).enumerate() { cv.put(x + 2, y + 5 + i as i32, s, DIM, None); } }
    if h > 12 {
        // 直近60秒の推移
        let (gw, gh) = (w as usize - 4, (h - 10).min(8) as usize);
        let mut d = Dots::new(gw, gh);
        let n = 600.min(g.rec.hist.len());
        let sx = gw as f32 * 2.0 / 600.0;
        let it: Vec<&Sample> = g.rec.hist.iter().skip(g.rec.hist.len() - n).collect();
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

