//! 距離センサーの模擬。画面のための絵ではなく「戻ってきた点」だけを作る。
use crate::Rng;

pub type P3 = [f32; 3];
#[derive(Clone)]
pub struct Block { pub lo: P3, pub hi: P3, pub heat: f32 }
#[derive(Clone)]
pub struct Tag { pub p: P3, pub name: &'static str }
#[derive(Clone)]
pub struct World { pub blocks: Vec<Block>, pub tags: Vec<Tag>, pub shore_x: f32 }

#[derive(Clone, Copy)]
pub struct Echo { pub p: P3, pub born: f32, pub heat: f32, pub ground: bool }

impl World {
    pub fn pier() -> World {
        let mut w = World { blocks: vec![], tags: vec![], shore_x: 58.0 };
        let mut b = |x: f32, y: f32, z: f32, hx: f32, hy: f32, hz: f32, heat: f32| {
            w.blocks.push(Block { lo: [x - hx, y - hy, z - hz], hi: [x + hx, y + hy, z + hz], heat });
        };
        for (i, (h, d)) in [(11.0, 24.0), (8.0, 20.0), (14.0, 26.0), (9.0, 22.0)].iter().enumerate() {
            let y = 50.0 + i as f32 * 62.0;
            b(-46.0, y, *h, 16.0, *d, *h, 0.22);
            b(-46.0, y, h * 2.0 + 1.2, 5.0, 4.0, 1.2, 0.35);
            for k in 0..4 { b(-29.6, y - d + 6.0 + k as f32 * d * 0.45, 2.6, 0.5, 1.8, 2.6, 0.2); }
        }
        for (x, y, n) in [(17.0, 42.0, 2), (17.5, 56.0, 3), (24.0, 48.0, 3), (18.0, 86.0, 1), (25.0, 92.0, 3), (31.0, 70.0, 4), (20.0, 128.0, 2),
            (28.0, 134.0, 4), (-15.0, 118.0, 1), (-18.0, 132.0, 2), (-12.0, 212.0, 2), (16.0, 205.0, 3), (34.0, 112.0, 2), (22.0, 176.0, 3)] {
            for k in 0..n { b(x + (k % 2) as f32 * 0.25, y, 1.3 + 2.6 * k as f32, 1.22, 6.1, 1.3, 0.12); }
        }
        for (x, y) in [(40.0, 165.0), (42.0, 265.0)] {
            for (a, c) in [(-8.0, -7.0), (8.0, -7.0), (-8.0, 7.0), (8.0, 7.0)] { b(x + a, y + c, 15.0, 0.7, 0.7, 15.0, 0.14); }
            for z in [10.0, 20.0] { b(x - 8.0, y, z, 0.4, 7.0, 0.4, 0.14); b(x + 8.0, y, z, 0.4, 7.0, 0.4, 0.14); }
            b(x, y, 30.0, 9.0, 8.0, 0.9, 0.14);
            b(x + 6.0, y, 34.0, 42.0, 1.2, 1.1, 0.14);
            b(x, y, 41.0, 0.7, 0.7, 7.0, 0.14);
        }
        b(-10.0, 420.0, 16.0, 38.0, 14.0, 16.0, 0.2);
        b(-70.0, 390.0, 38.0, 4.0, 4.0, 38.0, 0.6);
        for (x, y) in [(-26.0, 36.0), (-26.0, 98.0), (12.0, 110.0), (-24.0, 176.0), (14.0, 236.0)] { b(x, y, 5.5, 0.2, 0.2, 5.5, 0.3); b(x, y, 11.0, 0.9, 0.3, 0.2, 0.8); }
        for i in 0..14 { b(9.0, 20.0 + i as f32 * 15.0, 0.4, 0.4, 1.4, 0.4, 0.1); }
        for (p, name) in [([-30.0, 44.0, 23.5], "倉庫A"), ([-30.0, 106.0, 17.5], "倉庫B"), ([-30.0, 168.0, 29.5], "倉庫C 高29m"), ([40.0, 158.0, 49.0], "岸壁クレーン1"),
            ([42.0, 258.0, 49.0], "岸壁クレーン2"), ([31.0, 70.0, 12.0], "コンテナ4段(隠れられる)"), ([-10.0, 406.0, 34.0], "管理棟")] { w.tags.push(Tag { p, name }); }
        w
    }
    /// 乱数で並べた資材置き場。中央の道は空けてある
    pub fn yard(rng: &mut Rng) -> World {
        let mut w = World { blocks: vec![], tags: vec![], shore_x: 58.0 };
        let mut u = |a: f32, b: f32| a + (b - a) * rng.u() as f32;
        for side in [-1.0f32, 1.0] {
            let mut y = -10.0;
            while y < 320.0 {
                let (x, k) = (side * u(13.0, 24.0), u(0.0, 10.0));
                let mut b = |x: f32, y: f32, z: f32, hx: f32, hy: f32, hz: f32, heat: f32| w.blocks.push(Block { lo: [x - hx, y - hy, z - hz], hi: [x + hx, y + hy, z + hz], heat });
                if k < 5.0 {
                    let n = u(1.0, 5.0) as i32;
                    for i in 0..n { b(x, y, 1.3 + 2.6 * i as f32, 1.22, 6.1, 1.3, 0.12); }
                } else if k < 7.0 {
                    let (h, d) = (u(6.0, 13.0), u(10.0, 20.0));
                    b(side * 40.0, y + d, h, 14.0, d, h, 0.22);
                    if h > 9.0 { w.tags.push(Tag { p: [side * 27.0, y + d, h * 2.0], name: "倉庫" }); }
                } else if k < 8.0 {
                    let h = u(9.0, 17.0);
                    b(side * 30.0, y, h, 1.2, 1.2, h, 0.3);
                    w.tags.push(Tag { p: [side * 30.0, y, h * 2.0], name: "塔" });
                } else { b(x, y, 5.5, 0.2, 0.2, 5.5, 0.3); b(x, y, 11.0, 0.9, 0.3, 0.2, 0.8); }
                y += u(12.0, 30.0);
            }
        }
        w
    }
    /// 最も近い面までの距離。(距離, 熱, 地面か)
    pub fn cast(&self, o: P3, d: P3) -> Option<(f32, f32, bool)> {
        let mut best = (f32::MAX, 0.0, false);
        if d[2] < -1e-4 {
            let t = -o[2] / d[2];
            // 水面は光を返さない
            if o[0] + d[0] * t < self.shore_x { best = (t, 0.14, true); }
        }
        let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
        for b in &self.blocks {
            let (mut a, mut z) = (0.0f32, best.0);
            for k in 0..3 {
                let (x, y) = ((b.lo[k] - o[k]) * inv[k], (b.hi[k] - o[k]) * inv[k]);
                a = a.max(x.min(y));
                z = z.min(x.max(y));
            }
            if a <= z && a > 0.0 && a < best.0 { best = (a, b.heat, false); }
        }
        (best.0 < 320.0).then_some(best)
    }
    /// o から yaw ± half の扇に掛かる物だけの写し。光線ごとに全部の箱を調べないため
    fn wedge(&self, o: P3, yaw: f32, half: f32) -> World {
        let keep = |b: &&Block| {
            let (x, y) = ((b.lo[0] + b.hi[0]) / 2.0 - o[0], (b.lo[1] + b.hi[1]) / 2.0 - o[1]);
            let (r, d) = ((b.hi[0] - b.lo[0]).hypot(b.hi[1] - b.lo[1]) / 2.0, x.hypot(y));
            let off = (x.atan2(y) - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            d <= r + 0.1 || d - r < 330.0 && off.abs() < half + (r / d).asin() + 0.02
        };
        World { blocks: self.blocks.iter().filter(keep).cloned().collect(), tags: vec![], shore_x: self.shore_x }
    }
    pub fn visible(&self, a: P3, b: P3) -> bool {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        self.cast(a, [d[0] / l, d[1] / l, d[2] / l]).is_none_or(|h| h.0 > l - 1.0)
    }
}

/// 点群の記憶。古い点から上書きする
pub struct Cloud { pub pts: Vec<Echo>, next: usize, cap: usize, az: f32, pub sweep: f32, pub rays: u64 }
impl Cloud {
    pub fn new(cap: usize) -> Cloud { Cloud { pts: Vec::with_capacity(cap), next: 0, cap, az: 0.0, sweep: 0.0, rays: 0 } }
    fn push(&mut self, e: Echo) {
        if self.pts.len() < self.cap { self.pts.push(e); } else { self.pts[self.next] = e; }
        self.next = (self.next + 1) % self.cap;
    }
    /// 前方 ±half を往復走査する。n 本を 96 チャンネルに割る。loss は雨・粉塵・損傷で戻らない割合
    pub fn scan(&mut self, w: &World, o: P3, yaw: f32, half: f32, n: usize, now: f32, loss: f64, rng: &mut Rng) {
        const CH: usize = 96;
        let cols = n / CH;
        let step = 2.0 * half / 420.0;
        let w = &w.wedge(o, yaw, half);
        for _ in 0..cols {
            self.az += step;
            if self.az > 2.0 * half { self.az -= 2.0 * half; }
            self.sweep = self.az - half;
            for c in 0..CH {
                // 地平線付近を細かく、上下端を粗く
                let u = c as f32 / (CH - 1) as f32 * 2.0 - 1.0;
                let el = u.signum() * u.abs().powf(1.6) * if u < 0.0 { 0.62 } else { 0.42 } + 0.0009 * rng.n() as f32;
                let az = yaw + self.sweep + step * (rng.u() as f32 - 0.5);
                self.rays += 1;
                if rng.u() < loss { continue; }
                let d = [az.sin() * el.cos(), az.cos() * el.cos(), el.sin()];
                if let Some((t, heat, ground)) = w.cast(o, d) {
                    if rng.u() < (t / 420.0) as f64 { continue; }
                    let t = t + 0.03 * rng.n() as f32;
                    self.push(Echo { p: [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t], born: now, heat, ground });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ground_range_is_exact() {
        let w = World { blocks: vec![], tags: vec![], shore_x: 1e9 };
        let k = std::f32::consts::FRAC_1_SQRT_2;
        let (t, _, g) = w.cast([0.0, 0.0, 7.0], [0.0, k, -k]).unwrap();
        assert!(g && (t - 7.0 / k).abs() < 1e-3);
    }
    /// 扇の外を省いても、扇の中の光線の結果は変わらない
    #[test]
    fn the_wedge_changes_nothing() {
        let (w, mut r) = (World::pier(), Rng::new(9));
        for _ in 0..400 {
            let (o, yaw) = ([(r.n() * 25.0) as f32, (r.u() * 420.0) as f32, 7.0], (r.u() * 12.0 - 6.0) as f32);
            let k = w.wedge(o, yaw, 0.72);
            for _ in 0..60 { let (a, e) = (yaw + 0.72 * (r.u() * 2.0 - 1.0) as f32, (r.u() * 0.9 - 0.5) as f32); let d = [a.sin() * e.cos(), a.cos() * e.cos(), e.sin()]; assert_eq!(w.cast(o, d), k.cast(o, d)); }
        }
    }
    #[test]
    fn walls_block_sight() {
        let w = World::pier();
        assert!(!w.visible([0.0, 50.0, 7.0], [-90.0, 50.0, 7.0]));
        assert!(w.visible([0.0, 0.0, 7.0], [0.0, 100.0, 7.0]));
    }
}
