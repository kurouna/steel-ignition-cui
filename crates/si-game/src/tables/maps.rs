//! 地図。艀が原点、北が +y。中央の幅 12m は、どの地図でも歩けるように空けておく。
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
    s.tag(-29.0, 70.0, 9.5, "貨物上屋");
    s.put(40.0, 118.0, 8.0, 8.0, 17.0, 0.30);
    s.tag(40.0, 118.0, 17.5, "信号扱所");
    for i in 0..7 { s.lamp(if i % 2 == 0 { -9.5 } else { 9.5 }, 12.0 + 26.0 * i as f32); }
    // 線路をまたぐ架線柱
    for y in [36.0, 84.0, 132.0] { for x in [-10.5, 10.5] { s.put(x, y, 0.6, 0.6, 9.0, 0.16); } s.lift(0.0, y, 9.0, 22.0, 0.6, 0.6, 0.16); }
    s.tag(13.0, 60.0, 5.0, "貨車 遮蔽可");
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
