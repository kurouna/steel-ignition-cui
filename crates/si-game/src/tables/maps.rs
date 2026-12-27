//! 地図。回収船が原点、北が +y。中央の幅 12m は、どの地図でも歩けるように空けておく。
use super::Zone;
use si_sim::{lidar::*, Rng};

pub struct MapDef { pub id: &'static str, pub name: &'static str, pub build: fn(&mut Rng) -> World, /// ランダム任務で使うか
    pub random: bool }
pub static MAPS: &[MapDef] = &[
    MapDef { id: "pier", name: "灰浜第三埠頭", build: |_| World::pier(), random: false },
    MapDef { id: "railyard", name: "霧の操車場", build: railyard, random: false },
    MapDef { id: "viaduct", name: "強風の高架", build: viaduct, random: false },
    MapDef { id: "blockade", name: "封鎖線", build: blockade, random: false },
    MapDef { id: "yard", name: "資材置き場", build: World::yard, random: true },
];

/// 箱と札を並べる手間を減らす
struct Site(World);
impl Site {
    fn new(shore: f32) -> Site { Site(World { blocks: vec![], tags: vec![], shore_x: shore }) }
    /// 中心 (x, y) に、幅・奥行き・高さの箱を床から立てる
    fn put(&mut self, x: f32, y: f32, w: f32, d: f32, h: f32, heat: f32) { self.lift(x, y, 0.0, w, d, h, heat); }
    /// 床から z だけ浮かせて置く
    fn lift(&mut self, x: f32, y: f32, z: f32, w: f32, d: f32, h: f32, heat: f32) { self.0.blocks.push(Block { lo: [x - w / 2.0, y - d / 2.0, z], hi: [x + w / 2.0, y + d / 2.0, z + h], heat }); }
    fn tag(&mut self, x: f32, y: f32, z: f32, name: &'static str) { self.0.tags.push(Tag { p: [x, y, z], name }); }
    fn lamp(&mut self, x: f32, y: f32) { self.put(x, y, 0.4, 0.4, 11.0, 0.3); self.lift(x, y, 10.8, 1.8, 0.6, 0.4, 0.8); }
}

/// 停まったままの貨車の列と、低い上屋
fn railyard(_: &mut Rng) -> World {
    let mut s = Site::new(1e6);
    for (x, from, n) in [(-13.0, 0.0, 9), (-19.0, 24.0, 10), (13.0, 14.0, 8), (19.5, -6.0, 11), (26.0, 40.0, 7)] {
        for k in 0..n { if (k * 7 + x as i32).rem_euclid(5) != 0 { s.put(x, from + 14.5 * k as f32, 3.0, 13.0, 4.2, 0.14); } }
    }
    s.put(-42.0, 70.0, 26.0, 90.0, 9.0, 0.22);
    s.tag(-29.0, 70.0, 9.5, "貨物倉庫");
    s.put(40.0, 118.0, 8.0, 8.0, 17.0, 0.30);
    s.tag(40.0, 118.0, 17.5, "信号所");
    for i in 0..7 { s.lamp(if i % 2 == 0 { -9.5 } else { 9.5 }, 12.0 + 26.0 * i as f32); }
    // 線路をまたぐ架線柱
    for y in [36.0, 84.0, 132.0] { for x in [-10.5, 10.5] { s.put(x, y, 0.6, 0.6, 9.0, 0.16); } s.lift(0.0, y, 9.0, 22.0, 0.6, 0.6, 0.16); }
    s.tag(13.0, 60.0, 5.0, "貨車(隠れられる)");
    s.0
}
/// 両側が欄干の高い道。外は何も無い
fn viaduct(_: &mut Rng) -> World {
    let mut s = Site::new(12.0);
    for k in 0..34 {
        let y = -12.0 + 6.0 * k as f32;
        s.put(-11.6, y, 0.5, 5.4, 1.6, 0.12);
        if k % 9 != 5 { s.put(11.6, y, 0.5, 5.4, 1.6, 0.12); }
    }
    for y in [30.0, 78.0, 126.0] { for x in [-11.0, 11.0] { s.put(x, y, 1.0, 1.0, 26.0, 0.14); } s.lift(0.0, y, 22.0, 22.0, 1.0, 1.2, 0.14); }
    s.tag(-11.0, 78.0, 26.5, "主塔");
    for (x, y) in [(8.2, 22.0), (-8.4, 60.0), (8.6, 108.0)] { s.put(x, y, 2.4, 5.0, 2.4, 0.16); }
    s.tag(-8.4, 60.0, 3.0, "放置車両");
    for i in 0..5 { s.lamp(-10.2, 10.0 + 34.0 * i as f32); }
    s.0
}
/// 道の先に土嚢と車止め。両側は倉庫の壁
fn blockade(_: &mut Rng) -> World {
    let mut s = Site::new(58.0);
    for (x, y, d, h) in [(-34.0, 30.0, 52.0, 16.0), (-34.0, 100.0, 64.0, 21.0), (34.0, 60.0, 70.0, 13.0), (34.0, 140.0, 56.0, 18.0)] { s.put(x, y, 30.0, d, h, 0.22); }
    s.tag(-19.0, 100.0, 21.5, "倉庫");
    s.tag(19.0, 60.0, 13.5, "倉庫");
    for (x, y, n) in [(-13.5, 58.0, 2), (12.5, 66.0, 1), (-12.0, 92.0, 1), (14.0, 98.0, 3), (-14.0, 128.0, 2)] { for k in 0..n { s.lift(x, y, 2.6 * k as f32, 2.4, 12.2, 2.6, 0.12); } }
    for x in [-15.0, -11.5, 11.5, 15.0] { s.put(x, 36.0, 2.6, 1.6, 1.7, 0.1); }
    s.tag(12.5, 36.0, 2.2, "車止め");
    for i in 0..5 { s.lamp(if i % 2 == 0 { 10.0 } else { -10.0 }, 20.0 + 32.0 * i as f32); }
    s.0
}

// ── 終わりの無い街 ──────────────────────────────
// 練習では、作り置きの埠頭の外にも街区が続く。区画の番号だけから決まるので、来た道を戻れば同じ景色がある。

/// 1区画の広さ [m]。境目は大通りで、歩けるように空けておく
const LOT: f32 = 100.0;
/// いる区画との隙間がこれより遠い区画は建てない [m]
const SIGHT: f32 = 230.0;
/// 埠頭の地図が受け持つ区画
fn pier_lot(i: i32, j: i32) -> bool { (-1..=0).contains(&i) && (0..=4).contains(&j) }
/// 点のある区画の番号
pub fn lot(p: [f64; 2]) -> (i32, i32) { ((p[0] / LOT as f64).floor() as i32, (p[1] / LOT as f64).floor() as i32) }

/// 区画 at の周りに見える物と、足場の悪い所
pub fn around(at: (i32, i32)) -> (World, Vec<Zone>) {
    let mut s = Site(World::pier());
    let (mut zones, n) = (vec![], (SIGHT / LOT) as i32 + 1);
    // 区画どうしの隙間の距離。0 なら隣
    let gap = |d: i32| (d.abs() - 1).max(0) as f32 * LOT;
    // 遠く離れたら、埠頭そのものも置かない
    if gap(at.0 + 1).min(gap(at.0)).hypot(gap(at.1 - at.1.clamp(0, 4))) > SIGHT { s.0.blocks.clear(); s.0.tags.clear(); }
    for i in at.0 - n..=at.0 + n { for j in at.1 - n..=at.1 + n {
        // 東は海。沖の1列に船と防波堤を置き、その先は作らない
        if i > 1 || pier_lot(i, j) || gap(i - at.0).hypot(gap(j - at.1)) > SIGHT { continue; }
        let mut g = Rng::new((i as i64 as u64).wrapping_mul(0x9E37_79B9).wrapping_add((j as i64 as u64).wrapping_mul(0x85EB_CA6B)) ^ 0x5EED);
        for _ in 0..8 { g.u(); }
        let (x, y) = (i as f32 * LOT, j as f32 * LOT);
        if i == 1 { offing(&mut s, y, &mut g); continue; }
        if i == 0 { quay(&mut s, y, &mut g); } else { block(&mut s, x, y, &mut g, &mut zones); }
        // 大通りの角の灯
        s.lamp(x + 9.5, y + 9.5);
    } }
    (s.0, zones)
}
/// 岸壁。幅 58m の帯に、箱か起重機が並ぶ
fn quay(s: &mut Site, y: f32, g: &mut Rng) {
    let mut u = |a: f32, b: f32| a + (b - a) * g.u() as f32;
    if u(0.0, 1.0) < 0.45 {
        let c = y + 50.0;
        for (a, b) in [(-8.0, -7.0), (8.0, -7.0), (-8.0, 7.0), (8.0, 7.0)] { s.put(42.0 + a, c + b, 1.4, 1.4, 30.0, 0.14); }
        s.lift(42.0, c, 29.1, 18.0, 16.0, 1.8, 0.14);
        s.lift(48.0, c, 32.9, 84.0, 2.4, 2.2, 0.14);
        s.tag(42.0, c - 7.0, 36.0, "岸壁クレーン");
    }
    for r in 0..4 { let (x, h) = (u(17.0, 31.0), u(1.0, 4.9) as i32); for k in 0..h { s.lift(x, y + 20.0 + 20.0 * r as f32, 2.6 * k as f32, 2.4, 12.2, 2.6, 0.12); } if h == 4 { s.tag(x, y + 20.0 + 20.0 * r as f32, 11.0, "コンテナ4段"); } }
}
/// 沖。防波堤が続き、手前に船が泊まる
fn offing(s: &mut Site, y: f32, g: &mut Rng) {
    let mut u = |a: f32, b: f32| a + (b - a) * g.u() as f32;
    s.put(188.0, y + 45.0, 7.0, 90.0, 8.5, 0.1);
    if u(0.0, 1.0) < 0.6 {
        let (x, c, n) = (u(112.0, 150.0), y + 50.0, u(1.0, 4.0) as i32);
        s.put(x, c, 13.0, 74.0, 6.5, 0.16);
        s.lift(x, c - 28.0, 6.5, 11.0, 11.0, u(9.0, 14.0), 0.26);
        for k in 0..n { s.lift(x, c - 8.0 + 15.0 * k as f32, 6.5, 10.0, 12.2, 5.2, 0.13); }
        s.tag(x, c - 28.0, 21.0, "停泊船");
    }
}
/// 内陸の1区画。用途は隣どうしでなるべく変わる
fn block(s: &mut Site, x: f32, y: f32, g: &mut Rng, zones: &mut Vec<Zone>) {
    let kind = (g.u() * 7.0) as usize;
    let mut u = |a: f32, b: f32| a + (b - a) * g.u() as f32;
    let (cx, cy) = (x + 50.0, y + 50.0);
    let mut soil = |w: f32, d: f32, ground| zones.push(Zone { lo: [(cx - w) as f64, (cy - d) as f64], hi: [(cx + w) as f64, (cy + d) as f64], ground });
    match kind {
        0 => {
            for (k, d) in [(0, 26.0), (1, 26.0)] { let h = u(10.0, 24.0); s.put(cx, y + 29.0 + 42.0 * k as f32, 64.0, d, h, 0.22); if h > 14.0 { s.tag(cx, y + 29.0 + 42.0 * k as f32, h + 0.5, "倉庫"); } }
        }
        1 => {
            for a in 0..4 { for b in 0..3 { let h = u(0.0, 5.0) as i32; for k in 0..h { s.lift(x + 23.0 + 18.0 * a as f32, y + 24.0 + 26.0 * b as f32, 2.6 * k as f32, 2.4, 12.2, 2.6, 0.12); } } }
            s.tag(cx, cy, 11.0, "コンテナ置き場");
        }
        2 => {
            for a in 0..4 { for b in 0..5 { if u(0.0, 1.0) < 0.75 { s.put(x + 26.0 + 9.0 * a as f32, y + 20.0 + 14.5 * b as f32, 3.0, 13.0, 4.2, 0.14); } } }
            s.put(x + 74.0, cy, 18.0, 60.0, 9.0, 0.22);
            s.tag(x + 74.0, cy, 9.5, "貨物倉庫");
        }
        3 => {
            for (a, b) in [(30.0, 30.0), (70.0, 30.0), (30.0, 70.0), (70.0, 70.0)] { let h = u(9.0, 15.0); s.put(x + a, y + b, 20.0, 20.0, h, 0.34); s.put(x + a, y + b, 25.0, 13.0, h - 0.3, 0.34); }
            s.tag(cx, cy, 16.0, "燃料タンク");
        }
        4 => {
            for _ in 0..7 { let (a, b, h) = (u(22.0, 78.0), u(22.0, 78.0), u(2.2, 9.0)); s.put(x + a, y + b, u(4.0, 16.0), u(4.0, 16.0), h, 0.16); }
            s.tag(cx, cy, 10.0, "廃墟");
            soil(38.0, 38.0, "rubble");
        }
        5 => {
            for (a, b) in [(-5.0, -5.0), (5.0, -5.0), (-5.0, 5.0), (5.0, 5.0)] { s.put(cx + a, cy + b, 1.0, 1.0, 44.0, 0.14); }
            for z in [14.0, 28.0, 43.0] { s.lift(cx, cy, z, 11.0, 11.0, 0.8, 0.14); }
            for (a, b) in [(24.0, 26.0), (76.0, 72.0)] { s.put(x + a, y + b, 12.0, 9.0, u(4.0, 8.0), 0.2); }
            s.tag(cx, cy, 45.0, "鉄塔");
            soil(32.0, 32.0, "mud");
        }
        _ => {
            let h = u(24.0, 46.0);
            s.put(cx, cy, 34.0, 24.0, h, 0.2);
            s.put(cx, cy, 58.0, 50.0, 6.0, 0.2);
            s.tag(cx, cy, h + 0.5, "庁舎");
        }
    }
}
