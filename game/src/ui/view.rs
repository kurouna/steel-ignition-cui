//! 前方センサー。点群と記号と文字札だけで外を見せる。
use super::{cockpit::sides, *};
use crate::app::Opts;
use si_game::{action::Sensor, coach, foe::*, forecast::What, recorder::*, run::wrap, tables::*};
use si_render::{math::hash, View};
use si_sim::balance::*;

fn echo_color(g: &Session, p: [f32; 3], born: f32, ht: f32, ground: bool, d: f32) -> Option<Rgb> {
    let (r, m) = (&g.run, &g.run.mech);
    // 残光: 古い点ほど暗い。燐光管の見た目がそのまま情報の古さになる
    let age = r.t as f32 - born;
    let fade = (1.15 - age / 1.5).clamp(0.30, 1.0) * (1.05 - d / 480.0).clamp(0.40, 1.0);
    // 地面は間引き、立っている物を目立たせる
    if ground && r.sensor != Sensor::Lidar && hash((p[0] * 9.0) as i32, (p[1] * 9.0) as i32, 1) > 0.55 { return None; }
    if m.wear.noise > 0.0 && hash((p[0] * 3.0) as i32, (p[2] * 2.0) as i32, (r.t * 9.0) as i32) < m.wear.noise as f32 { return None; }
    let c = match r.sensor {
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

pub fn view(cv: &mut Canvas, g: &Session, o: &Opts, x: i32, y: i32, w: i32, h: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    let title = match r.sensor { Sensor::Fusion => "FWD SENSOR  総合", Sensor::Lidar => "FWD SENSOR  LIDAR 距離色", Sensor::Thermal => "FWD SENSOR  赤外線" };
    cv.panel(x, y, w, h, title, if r.sensor == Sensor::Thermal { CAUTION } else { GREEN });
    let (vx, vy, vw, vh) = (x + 1, y + 1, w - 2, h - 2);
    let cam = g.cam(1.2);
    let mut v = View::new(vw as usize, vh as usize, &cam);
    if m.plant.bus[2] {
        v.cloud(g.cloud.pts.iter().filter_map(|e| {
            let d = ((e.p[0] - cam.p[0]).powi(2) + (e.p[1] - cam.p[1]).powi(2)).sqrt();
            echo_color(g, e.p, e.born, e.heat, e.ground, d).map(|c| (e.p, c))
        }));
    }
    if !r.down() {
        // これから踏む足跡。物理が計画した着地点そのもの
        for (n, (f, yaw, side)) in r.footprints(22).iter().enumerate() {
            let c = BG.mix(if m.wear.knee[*side] < 0.9 { CAUTION } else { CMD }, (1.1 - n as f32 * 0.035).min(1.0));
            let (s, k) = yaw.sin_cos();
            let q = |a: f64, b: f64| [(f[0] + a * k + b * s) as f32, (f[1] - a * s + b * k) as f32, 0.05];
            let p = [q(-FOOT[0], -FOOT[1]), q(FOOT[0], -FOOT[1]), q(FOOT[0], FOOT[1]), q(-FOOT[0], FOOT[1])];
            for i in 0..4 { v.line(p[i], p[(i + 1) % 4], c, false); }
        }
    }
    // 地面の区画の縁
    for z in r.m.zones.iter() {
        let c = match z.def().tone { Tone::Soil => Rgb(0x9A, 0x6A, 0x30), Tone::Debris => DIM, Tone::Danger => CAUTION };
        let q = [[z.lo[0], z.lo[1]], [z.hi[0], z.lo[1]], [z.hi[0], z.hi[1]], [z.lo[0], z.hi[1]]].map(|p| [p[0] as f32, p[1] as f32, 0.05]);
        for i in 0..4 { v.line(q[i], q[(i + 1) % 4], c, false); }
    }
    // 目的地には光の柱を立てる。建物の向こうでも見える
    let goal = (!r.calm && !r.down()).then(|| r.goal());
    if let Some((q, _)) = goal { for dx in [-0.15, 0.0, 0.15] { v.line([(q[0] + dx) as f32, q[1] as f32, 0.0], [(q[0] + dx) as f32, q[1] as f32, 15.0], GREEN, false); } }
    v.blit(cv, vx, vy, BG, o.blocks);
    let at = |p: [f32; 3]| v.project(p).filter(|q| q.0 > 2.0 && q.1 > 2.0 && q.0 < vw as f32 - 3.0 && q.1 < vh as f32 - 2.0).map(|q| (vx + q.0 as i32, vy + q.1 as i32, q.2));
    if r.down() { recovery(cv, g, vx, vy, vw, vh); return; }
    // 地物の札。形は描かず、名前と距離で場所を伝える
    // 近い物から置き、先に置いた札と重なる物は出さない
    let far = |p: [f32; 3]| ((p[0] - cam.p[0]).powi(2) + (p[1] - cam.p[1]).powi(2)).sqrt();
    let mut tags: Vec<_> = r.map.tags.iter().map(|t| (far(t.p), t)).collect();
    tags.sort_by(|a, b| a.0.total_cmp(&b.0));
    // 照準と、狙っている敵の札の場所は空けておく
    let mut used: Vec<(i32, i32, i32)> = (-1..=1).map(|i| (vy + vh / 2 + i, vx + vw / 2 - 6, vx + vw / 2 + 6)).collect();
    if let Some((a, b, _)) = r.foe().and_then(|e| at([e.p[0] as f32, e.p[1] as f32, 3.4])) { for i in -3..=3 { used.push((b + i, a - 8, a + 36)); } }
    let port = tr(if r.fetched { "▣ 回収船" } else { "■ 荷物" });
    if let Some((a, b, _)) = goal.and_then(|(q, _)| at([q[0] as f32, q[1] as f32, 15.0])) {
        let b = if (a - vx - vw / 2).abs() < 14 { (b - 1).min(vy + vh / 2 - 4) } else { b - 1 }.max(vy + 5);
        let a = (a - sw(port) as i32 / 2).clamp(vx + 1, vx + vw - 2 - sw(port) as i32);
        cv.put(a, b, port, GREEN, None);
        used.push((b, a, a + sw(port) as i32));
    }
    for (d, t) in tags {
        let Some((a, b, _)) = at(t.p) else { continue };
        let s = t!("{0} {1}m", t.name, format!("{:.0}", d));
        let e = a + sw(&s) as i32;
        if e >= vx + vw || used.iter().any(|u| (u.0 - b).abs() < 2 && a <= u.2 && u.1 <= e) { continue; }
        used.push((b, a, e));
        cv.put(a, b, "┬", DIM, None);
        cv.put(a, b - 1, &s, DIM, None);
    }
    for z in r.m.zones.iter() {
        let p = [((z.lo[0] + z.hi[0]) / 2.0) as f32, ((z.lo[1] + z.hi[1]) / 2.0) as f32, 0.1];
        if let Some((a, b, d)) = at(p) { let s = if d < 45.0 { tr(z.def().name) } else { "?" }; if d < 120.0 && a + (sw(s) as i32) < vx + vw { cv.put(a, b, s, CAUTION, None); } }
    }
    for e in r.foes.iter().enumerate().filter(|q| q.0 != r.target).map(|q| q.1) { if let Some((a, b, _)) = at([e.p[0] as f32, e.p[1] as f32, 3.4]) { if a + 6 < vx + vw { cv.put(a, b, &t!("{0} T{1}", (if e.los { "◆" } else { "◇" }), e.id), if e.down { DIM } else { ENEMY }, None); } } }
    // 方位目盛
    let k = vw as f32 / 2.0 / (cam.fov / 2.0).tan();
    let yaw = r.aim_yaw();
    for i in -60..=60 {
        let a = ((deg(yaw) / 5.0).round() + i as f64) * 5.0;
        let r = (a.to_radians() - deg(yaw).to_radians()) as f32;
        if r.abs() > 0.58 { continue; }
        let px = vx + vw / 2 + (r.tan() * k) as i32;
        if a as i64 % 10 == 0 { cv.put(px - 1, vy, &format!("{:03.0}", a.rem_euclid(360.0)), TEXT, None); } else { cv.put(px, vy, "·", DIM, None); }
    }
    let rel = |a: f64| { let d = (a - yaw + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI; (d.abs() < 0.58).then(|| vx + vw / 2 + (d.tan() as f32 * k) as i32) };
    cv.put(vx + vw / 2, vy + 1, "▲", TEXT, None);
    if let Some(px) = rel(r.hdg) { cv.put(px - 1, vy + 1, "[CMD]", CMD, None); }
    if let Some(px) = rel(m.st.yaw) { cv.put(px, vy + 2, "┴ 脚", GREEN, None); }
    if let Some(px) = r.foe().and_then(|_| rel(r.bearing())) { cv.put(px, vy + 1, "◆", ENEMY, None); }
    // 目的地の向き。視界の外にある時は、向くべき側の端に出す
    if !r.calm {
        let (p, d) = r.goal();
        let to = sub(p, m.st.c);
        let dir = to[0].atan2(to[1]);
        let off = wrap(dir - r.hdg);
        let s = t!(if r.fetched { " ▣ 回収船まで あと {0}m " } else { " ■ 荷物まで あと {0}m " }, format!("{d:.0}"));
        // 曲がる向きは、機体が進む方位から測る。押すキーと同じになる
        let turn = format!("{:.0}", off.abs().to_degrees());
        let side = if d < si_game::run::PORT { "すぐそば".to_string() } else if off.abs() < 0.07 { "正面".to_string() } else if off > 0.0 { t!("右へ {0}° [D]", turn) } else { t!("左へ {0}° [A]", turn) };
        let v = m.st.speed();
        let eta = if v > 0.8 && off.abs() < 1.0 { t!("約{0}秒", format!("{:.0}", d / v)) } else { String::new() };
        let n = (sw(&s) + sw(tr(&side)) + sw(&eta)) as i32 + 4;
        let k = cv.put(vx + vw / 2 - n / 2, vy + 3, &s, BG, Some(GREEN));
        let k = cv.put(k + 2, vy + 3, &side, if off.abs() < 0.07 { GREEN } else { CMD }, None);
        cv.put(k + 2, vy + 3, &eta, DIM, None);
        match rel(dir) {
            // 正面に近く、脚の向きの印と重なる時は、帯の「正面」に任せる
            Some(px) => if rel(m.st.yaw).is_none_or(|q| !(q - 2..=q + 6).contains(&px)) { cv.put(px, vy + 2, "▣", GREEN, None); },
            None if wrap(dir - yaw) < 0.0 => { cv.put(vx + 1, vy + 3, "◀◀ ▣", GREEN, None); }
            None => { cv.put(vx + vw - 6, vy + 3, "▣ ▶▶", GREEN, None); }
        }
    }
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
    if let Some(e) = r.foe() {
        let ep = [e.p[0] as f32, e.p[1] as f32, 3.4];
        if let Some((a, b, z)) = at(ep) {
            let c = if e.down { DIM } else { ENEMY };
            let half = (5.0 * k / z).max(3.0) as i32;
            let q = (half / 2).max(2);
            if e.los {
                for (sx, sy, s) in [(-1, -1, "┏━"), (1, -1, "━┓"), (-1, 1, "┗━"), (1, 1, "━┛")] { cv.put(a + sx * half - (sx > 0) as i32, b + sy * q, s, c, None); }
                cv.put(a, b, "◆", c, None);
            } else { cv.put(a - 1, b, "◇?", c, None); }
            let vlen = (e.v[0] * (yaw.cos()) - e.v[1] * yaw.sin()) as f32 * 4.0 * k / z;
            for i in 1..(vlen.abs() as i32).min(24) { cv.put(a + i * vlen.signum() as i32, b, "·", c, None); }
            let st = if e.down { "行動停止" } else if e.lost(Role::Leg) > 0 { "歩行障害" } else { "接近中" };
            // 札は行ごとに (文, 色) の並び。右に入らなければ照準の左へ回す
            let mut tag: Vec<Vec<(String, Rgb)>> = vec![vec![(t!("T{0} {1}", e.id, e.def.name), c)],
                vec![(t!("{0}m  {1}m/s  {2}", format!("{:.0}", r.range()), format!("{:.1}", len(e.v)), st), c)],
                // 命中0%の数字だけを出さず、理由と直し方を出す
                match r.why_not() { Some((why, fix)) => vec![(i18n::say(&why), CAUTION), (fix.to_string(), CMD)], None => vec![(t!("狙い {0}  命中 {1}%", (e.def.parts[r.part].name), r.hit_rate(r.part).map_or("--".into(), |p| format!("{:.0}", p * 100.0))), TEXT)] }];
            let left = e.fire_at - r.t;
            if e.can_fire() && !r.calm {
                tag.push(vec![if e.track < LOCK { (t!("敵のロック {0}%  照準できない", format!("{:.0}", e.track * 100.0)), GREEN) }
                    else if left > AIM { (t!("敵のロック {0}%  装填 {1}秒", format!("{:.0}", e.track * 100.0), format!("{:.0}", left - AIM)), DIM) }
                    else { (t!("狙われている {0}秒", format!("{:.1}", left.max(0.0))), WARN) }]);
            }
            let tw = tag.iter().map(|l| l.iter().map(|q| sw(tr(&q.0)) as i32 + 2).sum::<i32>()).max().unwrap_or(0);
            let ax = if a + half + 3 + tw < vx + vw { a + half + 3 } else { (a - half - 1 - tw).max(vx + 1) };
            for (i, l) in tag.iter().enumerate() { let mut k = ax; for (s, c) in l { k = cv.put(k, b - q + i as i32, s, *c, None) + 2; } }
        } else if !e.down {
            let d = (r.bearing() - yaw + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
            if d < 0.0 { cv.put(vx + 1, cy, &t!("◀◀ T{0}", e.id), ENEMY, None); } else { cv.put(vx + vw - 7, cy, &t!("T{0} ▶▶", e.id), ENEMY, None); }
        }
    }
    // 照準の近くに「撃った結果」を先に出す
    // スモーク弾には反動が無いので出さない
    if r.recoil().is_some() {
        let (t, rc) = risk(g.ahead.p(What::Fire));
        let s = t!(" 今撃つと転倒 {0}% ", t);
        if rc == GREEN || rc == DIM { cv.put(cx - sw(&s) as i32 / 2, cy + 5, &s, rc, None); } else { cv.put(cx - sw(&s) as i32 / 2, cy + 5, &s, BG, Some(rc)); }
    }
    // 狙われている間は、受けた場合の結果まで見せる
    if let Some(left) = r.aimed_at() { let s = t!("  狙われている {0}秒   命中 {1}%   被弾したら転倒 {2}%  ", format!("{:.1}", left), format!("{:.0}", r.odds().unwrap_or(0.0) * 100.0), (risk(g.ahead.p(What::Struck)).0)); cv.put(cx - sw(&s) as i32 / 2, vy + 6, &s, BG, Some(WARN)); }
    // 警告は何が起きているか、次の一手は何をするか。両方ある時は、手を次の一手に任せる
    let next = if g.assist { coach::advice(r, &g.ahead) } else { None };
    if let Some(c) = caution(r, &g.ahead) {
        let mut s = format!("  {}  ", i18n::say(&c.what));
        if let Some(h) = c.how_beside(next.as_ref().map(|q| &q.msg)) { s += &format!(" {}  ", i18n::say(h)); }
        cv.put(cx - sw(&s) as i32 / 2, vy + 4, &s, BG, Some(lvc(c.lv)));
    }
    // うまくいった事を、視線の先で伝える
    if let Some(q) = &g.rec.cheer {
        let s = t!("   {0}   ", i18n::say(&q.msg));
        let n = sw(&s) as i32;
        let c = match q.lv { Lv::Good => GREEN, Lv::Caution => CAUTION, _ => CMD };
        cv.fill(cx - n / 2, vy + 8, n, 3, c);
        cv.put(cx - n / 2, vy + 9, &s, BG, Some(c));
    }
    if let Some(q) = next {
        // やることがある時だけ目立たせる
        let s = if q.act.is_some() { t!(" 次の一手  {0} ", i18n::say(&q.msg)) } else { i18n::say(&q.msg) };
        cv.put(cx - sw(&s) as i32 / 2, cy + 7, &s, if q.act.is_some() { BG } else { DIM }, q.act.is_some().then_some(CMD));
    }
    if g.rec.flash > 0.4 { for i in 0..vw { cv.put(vx + i, vy + vh - 1, "▀", CAUTION, None); } }
}

fn recovery(cv: &mut Canvas, g: &Session, vx: i32, vy: i32, vw: i32, vh: i32) {
    let (r, m) = (&g.run, &g.run.mech);
    let (w, h) = (88.min(vw - 2), 22);
    let (x, y) = (vx + (vw - w) / 2, vy + ((vh - h) / 2).max(0));
    cv.panel(x, y, w, h, "RECOVERY  起き上がる手順", WARN);
    let (dn, up) = sides(r);
    cv.put(x + 4, y + 2, &t!("{0}側面を下にして停止", dn), TEXT, None);
    // 下敷きの腕は使えない。上になった側の腕を前へ回して支える
    let st = [if m.carry { "荷物を放し、武器をたたむ".to_string() } else { "武器をたたむ".to_string() }, t!("{0}腕を前へ回し、地面につく", up), t!("{0}脚を引き寄せる", up), t!("押し上げ、{0}腕を抜く", dn)];
    let key = ["[F]", "[J] 3回", "[K]", "[Space]"];
    let step = r.recover as usize;
    for i in 0..4 {
        let yy = y + 5 + i as i32 * 2;
        let (m, c) = if i < step { ("済", GREEN) } else if i == step { ("▶ ", CAUTION) } else { ("  ", DIM) };
        cv.put(x + 4, yy, m, c, None);
        cv.put(x + 9, yy, &t!("{0}. {1}", (i + 1), (st[i])), if i == step { TEXT } else { c }, None);
        cv.put(x + 46, yy, key[i], if i == step { CMD } else { DIM }, None);
        if i == 1 && r.recover == 1 { cv.bar(x + 58, yy, 18, r.recover_n as f32 / 3.0, CMD, None); }
    }
    // 生きている系のうち、圧の高い方で起きる
    let (k, p) = if m.plant.press[1] > m.plant.press[0] { (1, m.plant.press[1]) } else { (0, m.plant.press[0]) };
    let c = if p < LIFT { WARN } else { GREEN };
    cv.put(x + 4, y + 13, ["作動油圧 A系", "作動油圧 B系"][k], DIM, None);
    cv.bar(x + 20, y + 13, 23, (p / 35.0) as f32, c, Some(0.6));
    cv.put(x + 46, y + 13, &t!("{0} MPa  ({1} 必要)", format!("{p:.1}"), format!("{LIFT:.0}")), if p < LIFT { WARN } else { TEXT }, None);
    if p < LIFT { cv.put(x + 4, y + 14, "圧が足りない。[I] で遮断を戻すか、圧が上がるのを待つ", CAUTION, None); }
    // 倒れた直後に、何が悪かったかを短く伝える
    if let (Some(a), Some(b)) = (g.ahead.redo.first(), g.ahead.redo.get(2)) {
        cv.put(x + 4, y + 16, &t!("3秒前の時点の転倒率: そのまま {0}%", (risk(a.1).0)), CAUTION, None);
        cv.put(x + 4, y + 17, &t!("                     {0} {1}%", b.0, (risk(b.1).0)), GREEN, None);
    }
    cv.put(x + 4, y + 19, "[F5] 原因と、別の操作をした場合の計算結果を見る", DIM, None);
}
