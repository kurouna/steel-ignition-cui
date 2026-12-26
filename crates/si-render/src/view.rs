//! 一人称視界。面を塗らず、点・線・文字札だけを投影する。
//! 1点あたりの処理は行列1回分なので、数万点でも1ms程度で済む。
use crate::cell::{Canvas, Rgb};
use crate::math::*;

#[derive(Clone, Copy, Debug)]
pub struct Cam { pub p: V3, pub yaw: f32, pub pitch: f32, pub roll: f32, pub fov: f32 }

pub struct View { pub w: usize, pub h: usize, f: V3, r: V3, u: V3, p: V3, k: f32, near: Vec<f32>, mask: Vec<u8>, col: Vec<Rgb> }

impl View {
    pub fn new(w: usize, h: usize, cam: &Cam) -> View {
        let (sy, cy) = cam.yaw.sin_cos();
        let (sp, cp) = cam.pitch.sin_cos();
        let f = [sy * cp, cy * cp, sp];
        let r = [cy, -sy, 0.0];
        let u = cross(r, f);
        let (s, c) = cam.roll.sin_cos();
        View { w, h, f, r: add(mul(r, c), mul(u, -s)), u: add(mul(u, c), mul(r, s)), p: cam.p, k: w as f32 / 2.0 / (cam.fov / 2.0).tan(),
            near: vec![f32::MAX; w * h], mask: vec![0; w * h], col: vec![Rgb(0, 0, 0); w * h] }
    }
    /// 世界座標 → セル座標(小数)と奥行き
    pub fn project(&self, p: V3) -> Option<(f32, f32, f32)> {
        let d = sub(p, self.p);
        let z = dot(d, self.f);
        (z > 0.6).then(|| (self.w as f32 / 2.0 + dot(d, self.r) / z * self.k, self.h as f32 / 2.0 - dot(d, self.u) / z * self.k / 2.0, z))
    }
    fn cell(&self, x: f32, y: f32) -> Option<usize> {
        (x >= 0.0 && y >= 0.0 && (x as usize) < self.w && (y as usize) < self.h).then(|| y as usize * self.w + x as usize)
    }
    fn plot(&mut self, x: f32, y: f32, z: f32, c: Rgb) {
        if let Some(i) = self.cell(x, y) {
            let bit = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]][((y.fract()) * 4.0) as usize & 3][((x.fract()) * 2.0) as usize & 1];
            if self.mask[i] == 0 || z <= self.near[i] { self.col[i] = c; self.near[i] = self.near[i].min(z); }
            self.mask[i] |= bit;
        }
    }
    /// 点群。手前の壁の後ろにある点は、セル単位の奥行きで隠す
    pub fn cloud(&mut self, pts: impl Iterator<Item = (V3, Rgb)> + Clone) {
        let mut buf = Vec::with_capacity(1 << 15);
        let mut depth = vec![f32::MAX; self.w * self.h];
        for (p, c) in pts {
            if let Some((x, y, z)) = self.project(p) {
                if let Some(i) = self.cell(x, y) { depth[i] = depth[i].min(z); buf.push((x, y, z, i, c)); }
            }
        }
        for (x, y, z, i, c) in buf {
            // 縦に近い隣のセルの最小値も見て、壁の隙間からの透けを減らす
            let d = depth[i].min(if i >= self.w { depth[i - self.w] } else { f32::MAX }.max(depth[i] * 0.5));
            if z <= d * 1.12 + 0.8 { self.plot(x, y, z, c); }
        }
    }
    pub fn line(&mut self, a: V3, b: V3, c: Rgb, dash: bool) {
        let n = 1 + (len(sub(b, a)) * 1.5) as i32;
        let mut prev: Option<(f32, f32, f32)> = None;
        let mut odd = 0;
        for i in 0..=n {
            let q = self.project(add(a, mul(sub(b, a), i as f32 / n as f32)));
            if let (Some(s), Some(e)) = (prev, q) {
                let m = ((e.0 - s.0).abs() * 2.0).max((e.1 - s.1).abs() * 4.0).ceil().clamp(1.0, 900.0) as i32;
                for k in 0..m {
                    odd += 1;
                    if dash && odd % 6 > 2 { continue; }
                    let t = k as f32 / m as f32;
                    self.plot(s.0 + (e.0 - s.0) * t, s.1 + (e.1 - s.1) * t, 0.7, c);
                }
            }
            prev = q;
        }
    }
    /// blocks が真なら、点字の代わりに 2×2 のブロック文字で描く(粗いが隙間が出ない)
    pub fn blit(&self, cv: &mut Canvas, x: i32, y: i32, bg: Rgb, blocks: bool) {
        for j in 0..self.h {
            for i in 0..self.w {
                let k = j * self.w + i;
                let ch = if self.mask[k] == 0 { ' ' } else if blocks {
                    let m = self.mask[k];
                    let q = |b: u8, v: usize| if m & b != 0 { v } else { 0 };
                    [' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█'][q(0x03, 1) + q(0x18, 2) + q(0x44, 4) + q(0xA0, 8)]
                } else { char::from_u32(0x2800 + self.mask[k] as u32).unwrap() };
                cv.set(x + i as i32, y + j as i32, crate::Cell { ch, fg: self.col[k], bg, cont: false });
            }
        }
    }
}
