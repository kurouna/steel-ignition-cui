//! 整備。装備を変えると、重さと転倒率がすぐ変わる。
use super::*;
use si_game::{score, tables::*};
use si_render::Dots;

pub fn draw(cv: &mut Canvas, a: &App, s: &Hangar) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, a, "HANGAR");
    let ph = 44.min(h - 5);
    if h - 5 - ph > 10 { route(cv, &FULL, 1, 2 + ph, w - 2, h - 4 - ph); }
    let (aw, bw) = (w * 32 / 100, w * 36 / 100);
    cv.panel(1, 2, aw, ph, "LOADOUT  装備と重量", GREEN);
    for (i, b) in BAYS.iter().enumerate() {
        let y = 4 + i as i32 * 4;
        let on = i == s.row;
        cv.put(3, y, if on { "▶" } else { " " }, CMD, None);
        cv.put(6, y, b.name, if on { TEXT } else { DIM }, None);
        let mut x = 6;
        for (k, o) in b.options.iter().enumerate() { let sel = k == s.kit.bays[i]; x = cv.put(x, y + 1, &t!(" {0} ", o.name), if sel { BG } else { DIM }, if sel { Some(if on { CMD } else { GREEN }) } else { None }) + 2; }
    }
    let mut m = Mech::new(Wear::NEW, [0.0; 2], 0.0);
    s.kit.fit(&mut m);
    let t = m.weight();
    let y = 6 + BAYS.len() as i32 * 4;
    let x = cv.put(3, y, "全備重量", DIM, None).max(12) + 2;
    let x = big(cv, x, y - 1, &format!("{t:4.1}"), TEXT);
    cv.put(x + 1, y + 1, "t", TEXT, None);
    let kpa = t * 9.81 / 1.9;
    let kw = 0.4 * t * 9.81 * 3.2 + 200.0;
    for (i, (n, v, max, s)) in [("片足の接地圧", kpa, 180.0, format!("{kpa:4.0} kPa")), ("荷物を抱えた重量", t + CARGO_T, 32.0, format!("{:4.1} t", t + CARGO_T)), ("巡航の消費電力", kw, 700.0, format!("{kw:4.0} kW"))].iter().enumerate() {
        let yy = y + 4 + i as i32 * 2;
        cv.put(3, yy, n, TEXT, None);
        cv.bar(22, yy, aw - 38, (v / max) as f32, GREEN, None);
        right(cv, aw - 1, yy, s, TEXT);
    }
    for (i, s) in fold(tr(if BAYS[s.row].name == "歩行調整" { TUNES[m.tune].note } else { "重いほど止まりにくく、膝への負担も増える。燃料は歩くと減る。" }), aw as usize - 6).iter().enumerate().take(3) { cv.put(3, y + 11 + i as i32, s, DIM, None); }
    // 中: 装備を変えると先読みが変わる
    let bx = 2 + aw;
    cv.panel(bx, 2, bw, ph, "FORESIGHT  右膝をやられた後に、横を撃つと", CMD);
    for (i, n) in ["巡航 3.2 m/s", "早足 4.0 m/s", "停止して踏ん張り"].iter().enumerate() {
        let y = 4 + i as i32 * 12;
        cv.put(bx + 3, y, n, TEXT, None);
        cv.put(bx + 3, y + 2, "転倒", DIM, None);
        let p = a.bench.p(i);
        big(cv, bx + 9, y + 1, &p.map_or("--%".into(), |p| format!("{:2.0}%", p * 100.0)), risk(p).1);
        // 余裕の見通し。0を割ると倒れる
        let (gw, gh) = ((bw - 32) as usize, 9usize);
        let mut d = Dots::new(gw, gh);
        let py = |v: f64| (1.0 - ((v + 0.6) / 2.4).clamp(0.0, 1.0)) as f32 * (gh as f32 * 4.0 - 1.0);
        d.line((0.0, py(0.0)), (gw as f32 * 2.0, py(0.0)), WARN.mix(PANEL, 0.5));
        if let Some(f) = a.bench.fan(i) {
            for low in [true, false] {
                let q: Vec<f64> = f.margin.iter().map(|m| if low { m.0 } else { m.1 }).collect();
                for k in 1..q.len() { let px = |k: usize| k as f32 / (q.len() - 1) as f32 * (gw as f32 * 2.0 - 1.0); d.line((px(k - 1), py(q[k - 1])), (px(k), py(q[k])), if low { CAUTION } else { CMD }); }
            }
            cv.put(bx + 3, y + 6, &t!("{0}通りの未来", f.n), DIM, None);
        }
        d.blit(cv, bx + 29, y);
        cv.put(bx + 3, y + 7, "水色 中央  橙 下位5%", DIM, None);
        cv.put(bx + 3, y + 8, "縦 余裕  横 5秒", DIM, None);
    }
    if ph > 42 {
        cv.put(bx + 3, 41, "条件: 右膝60%、濡れた路面、突風あり", DIM, None);
        cv.put(bx + 3, 42, "軽い砲に替えるか、撃つ前に止まれば下がる。", TEXT, None);
    }
    let cx = bx + bw + 1;
    cv.panel(cx, 2, w - cx - 1, ph, &t!("BRIEFING  {0} {1}", FULL.id, FULL.name), GREEN);
    let brief: [(i32, String, Rgb); 17] = [(0, "2084年11月、封鎖区・灰浜。夜、雨。".into(), TEXT), (2, "岸壁に残された演算記録の入った荷物(1.8t)を回収する。".into(), TEXT), (3, "警備機「番犬」がいる。止まれなくなった機械だ。".into(), TEXT),
        (5, "1. 起動        系統を順に立ち上げる".into(), TEXT), (6, "2. 岸壁を歩く  速さと向きだけで進む".into(), TEXT), (7, "3. 接敵        撃つか、隠れて抜けるか".into(), TEXT), (8, "4. 回収        止まって [K]。重心が左へ偏る".into(), TEXT), (9, "5. 帰還        潮が満ちる前に回収船へ".into(), TEXT),
        (11, "成功条件は、機体が自分の脚で帰ること。".into(), CAUTION), (13, t!("報酬 {0}   期限内 +{1}   期限 {2}", num(score::PAY), num(score::ONTIME), (clock(FULL.limit))), GREEN), (14, "控除 弾薬・燃料・修理費".into(), TEXT),
        (16, "整備記録".into(), DIM), (17, "右膝シリンダ  交換済み 運転0.4h".into(), TEXT), (18, "頭部センサー    清掃済み".into(), TEXT), (19, "B系配管       つなぎ目から油にじみ".into(), CAUTION),
        (21, "増加装甲は被弾の揺れと損傷を減らす。重くはなる。".into(), DIM), (22, "右腕の主砲は、左で抱える荷物と釣り合う重りにもなる。".into(), DIM)];
    for (i, s, c) in brief { cv.put(cx + 3, 4 + i, &clip(tr(&s), (w - cx - 7) as usize), c, None); }
    cv.put(1, h - 1, "↑↓ 項目   ←→ 変更   Enter 起動手順へ   H 操作一覧   Esc 停止", DIM, None);
}

/// 任務の航路図。北を右に取り、横長の画面を使い切る
fn route(cv: &mut Canvas, m: &Mission, x: i32, y: i32, w: i32, h: i32) {
    cv.panel(x, y, w, h, &t!("ROUTE  {0}  北 →", m.name), GREEN);
    let (dw, dh) = (w as usize - 2, h as usize - 2);
    let map = (get(MAPS, m.map).build)(&mut si_sim::Rng::new(1));
    let mut d = Dots::new(dw, dh);
    // 目的地の少し先までを横幅いっぱいに
    let far = m.dist as f32 + 40.0;
    let sy = dh as f32 * 4.0 / 150.0;
    let sx = (dw as f32 * 2.0 - 60.0) / (far + 20.0);
    let p = |e: f32, n: f32| (30.0 + (n + 20.0) * sx, (e + 82.0) * sy);
    for b in map.blocks.iter().filter(|b| b.hi[2] >= 2.0 && b.lo[1] < far) {
        let q = [p(b.lo[0], b.lo[1]), p(b.hi[0], b.lo[1]), p(b.hi[0], b.hi[1]), p(b.lo[0], b.hi[1])];
        for i in 0..4 { d.line(q[i], q[(i + 1) % 4], DIM); }
    }
    if map.shore_x < 80.0 { d.line(p(map.shore_x, -20.0), p(map.shore_x, far), CMD); }
    let goal = if let Goal::Fetch { at } = m.goal { [at[0] as f32, at[1] as f32] } else { [0.0, m.dist as f32] };
    for i in 0..90 { if i % 3 != 0 { let q = |t: f32| p(goal[0] * t, goal[1] * t); d.line(q(i as f32 / 90.0), q((i as f32 + 0.7) / 90.0), GREEN); } }
    d.blit(cv, x + 1, y + 1);
    let mut lb = |e: f32, n: f32, s: &str, c: Rgb| { let q = p(e, n); cv.put(x + 1 + (q.0 / 2.0) as i32, y + 1 + (q.1 / 4.0) as i32, s, c, None); };
    lb(0.0, -14.0, "▲ 回収船", CMD);
    lb(goal[0], goal[1], "■ 荷物", CAUTION);
    for (i, f) in m.foes.iter().enumerate() { if let Place::Block { at } = f.place { lb(at[0] as f32, at[1] as f32, &t!("◆ T{0} {1}", (i + 1), get(FOES, f.foe).name), ENEMY); } }
    if map.shore_x < 80.0 { lb(map.shore_x + 6.0, far * 0.7, "海", CMD); }
}
