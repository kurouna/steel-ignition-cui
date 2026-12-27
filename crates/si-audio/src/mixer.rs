//! 音を混ぜる。作り置きの波形を足し、続く音をその場で作り、最後に頭を丸める
use crate::synth::{spec, wave, Rng, Svf, SR};
use crate::{Bed, Cue};
use std::f32::consts::TAU;

/// 同時に鳴らす数の上限と、同じ音の上限
const VOICES: usize = 20;
const SAME: usize = 2;
/// 消す時の長さ [標本]。30ms
const FADE: u32 = 1440;
/// 同じ音がこれより近く重なっても、大きくなるだけで2つには聞こえない [標本]。15ms
const APART: u64 = 720;
/// これより上を丸める
const KNEE: f32 = 0.72;
/// 続く音の高さや濾し方を見直す間隔 [標本]
const SLOW: u64 = 32;

struct Voice { c: Cue, w: &'static [f32], at: usize, gain: f32, born: u64, fade: Option<u32> }

/// 音を混ぜる。時計を持たず、頼まれた長さだけ波形を作る
pub struct Mixer {
    live: Vec<Voice>,
    /// Cue ごとの、鳴らした回数と最後の時刻
    past: Vec<(Cue, usize, u64)>,
    drone: Drone,
    t: u64,
    /// 頭打ちの手前で音量を下げるための、いまの山の高さ
    peak: f32,
    /// 奇数の長さで頼まれた時に、次へ回す右の1標本
    half: Option<f32>,
}
impl Default for Mixer { fn default() -> Self { Mixer::new() } }
impl Mixer {
    pub fn new() -> Mixer { Mixer { live: Vec::with_capacity(VOICES * 2), past: Vec::new(), drone: Drone::new(), t: 0, peak: 0.0, half: None } }
    pub fn play(&mut self, c: Cue) {
        let k = self.past.iter().position(|p| p.0 == c).unwrap_or_else(|| { self.past.push((c, usize::MAX, 0)); self.past.len() - 1 });
        let (_, n, last) = self.past[k];
        if n != usize::MAX && self.t - last < APART { return; }
        // 得点の音は続く間だけ上がり、間が空いたら下から
        let n = if c == Cue::Tally { if n == usize::MAX || self.t - last > SR as u64 / 2 { 0 } else { (n + 1).min(spec(c).1 - 1) } } else { n.wrapping_add(1) };
        self.past[k] = (c, n, self.t);
        // 溢れたら、同じ音は古い順に、違う音は小さい順に譲る
        if self.live.iter().filter(|v| v.c == c && v.fade.is_none()).count() >= SAME { self.yield_one(|v| (v.c == c).then_some(v.born as f32)); }
        if self.live.iter().filter(|v| v.fade.is_none()).count() >= VOICES { self.yield_one(|v| Some(spec(v.c).2)); }
        // 足音は1歩ごとに強さもわずかに変える
        let gain = if let Cue::Step(_) = c { 1.0 + 0.10 * Rng::new(n as u32 * 31 + 7).n() } else { 1.0 };
        self.live.push(Voice { c, w: wave(c, n), at: 0, gain, born: self.t, fade: None });
    }
    fn yield_one(&mut self, rank: impl Fn(&Voice) -> Option<f32>) {
        let v = self.live.iter_mut().filter(|v| v.fade.is_none()).filter_map(|v| rank(v).map(|r| (r, v))).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, v)) = v { v.fade = Some(FADE); }
    }
    /// 続く音の強さを変える。急に変えても途切れた音にならない
    pub fn bed(&mut self, b: Bed) { self.drone.aim([b.engine, b.servo, b.wind], 0.07); }
    /// 鳴っている音を全部、耳障りにならない速さで消す。続く音も、次に [`Mixer::bed`] で頼まれるまで止む
    pub fn hush(&mut self) {
        for v in &mut self.live { v.fade.get_or_insert(FADE); }
        self.drone.aim([0.0; 3], 0.007);
    }
    /// いま鳴っている効果音の数
    pub fn voices(&self) -> usize { self.live.len() }
    /// 続く音も含めて、もう何も鳴っていない
    pub fn silent(&self) -> bool { self.live.is_empty() && self.drone.now == [0.0; 3] }

    /// out は左右交互。全部を書き換える。値は -1..1
    pub fn render(&mut self, out: &mut [f32]) {
        let mut out = out;
        if !out.is_empty() { if let Some(r) = self.half.take() { out[0] = r; out = &mut out[1..]; } }
        let (body, odd) = out.split_at_mut(out.len() / 2 * 2);
        self.frames(body);
        if let [last] = odd { let mut f = [0.0; 2]; self.frames(&mut f); *last = f[0]; self.half = Some(f[1]); }
    }
    fn frames(&mut self, out: &mut [f32]) {
        for (i, f) in out.chunks_exact_mut(2).enumerate() { let (l, r) = self.drone.next(self.t + i as u64); f[0] = l; f[1] = r; }
        for v in &mut self.live {
            for (f, w) in out.chunks_exact_mut(2).zip(v.w[v.at..].chunks_exact(2)) {
                let g = match &mut v.fade { None => v.gain, Some(0) => break, Some(n) => { *n -= 1; v.gain * *n as f32 / FADE as f32 } };
                f[0] += w[0] * g; f[1] += w[1] * g;
            }
            v.at = (v.at + out.len()).min(v.w.len());
        }
        self.live.retain(|v| v.at < v.w.len() && v.fade != Some(0));
        self.t += out.len() as u64 / 2;
        // 重なって大きくなった分は、まず全体の音量を下げて受ける。間に合わない一瞬だけを丸める
        for f in out.chunks_exact_mut(2) {
            let x = f[0].abs().max(f[1].abs());
            self.peak += (x - self.peak) * if x > self.peak { 0.06 } else { 0.00012 };
            let g = 0.86 / self.peak.max(0.86);
            for s in f { *s = soft(*s * g); }
        }
    }
}
fn soft(x: f32) -> f32 { if x.abs() <= KNEE { x } else { (KNEE + (1.0 - KNEE) * 0.98 * ((x.abs() - KNEE) / (1.0 - KNEE)).tanh()).copysign(x) } }

/// 鳴り続ける音。主機、脚の油圧、風
struct Drone { now: [f32; 3], goal: [f32; 3], k: f32, ph: [f32; 5], dp: [f32; 5], rng: Rng, oil: [Svf; 2], air: [Svf; 2], core: [Svf; 2], sway: [f32; 2] }
impl Drone {
    fn new() -> Drone { Drone { now: [0.0; 3], goal: [0.0; 3], k: 0.0, ph: [0.0; 5], dp: [0.0; 5], rng: Rng::new(77), oil: Default::default(), air: Default::default(), core: Default::default(), sway: [1.0; 2] } }
    fn aim(&mut self, b: [f32; 3], secs: f32) {
        self.goal = b.map(|x| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 });
        self.k = 1.0 - (-1.0 / (secs * SR)).exp();
    }
    fn next(&mut self, t: u64) -> (f32, f32) {
        for i in 0..3 {
            let d = self.goal[i] - self.now[i];
            self.now[i] = if d.abs() < 1e-5 { self.goal[i] } else { self.now[i] + d * self.k };
        }
        let [e, s, w] = self.now;
        if t % SLOW == 0 { self.tune(t); }
        let (mut l, mut r) = (0.0, 0.0);
        for i in 0..5 { self.ph[i] = (self.ph[i] + self.dp[i]).fract(); }
        if e > 0.0 {
            // 左右で高さを僅かにずらし、うなりで機械らしい揺れを出す
            let hum = |p: f32| { let x = p * TAU; x.sin() * 0.55 + (x * 2.0).sin() * 0.42 + (x * 3.0).sin() * 0.36 + (x * 5.0).sin() * (0.12 + 0.12 * e) };
            let g = 0.030 * e.sqrt() * (0.6 + 0.4 * e);
            // 燃焼の轟きと、羽根車の細い唸り。唸りだけは静かに、轟きは軸の回転で揺らす
            let mut roar = |i: usize| self.core[i].run(self.rng.n()).0 * (0.75 + 0.25 * (self.ph[i] * TAU).sin()) * 6.0;
            let (a, b) = (roar(0), roar(1));
            let whine = (self.ph[4] * TAU).sin() * 0.05 * e;
            l += (hum(self.ph[0]) * 0.8 + a + whine) * g; r += (hum(self.ph[1]) * 0.8 + b + whine) * g;
        }
        if s > 0.0 {
            // 左右の脚が交互に働く
            let sway = (self.ph[3] * TAU).sin() * 0.35;
            let x = self.ph[2] * TAU;
            let whine = (x.sin() + (x * 2.0).sin() * 0.5 + (x * 3.0).sin() * 0.25) * 0.12;
            let g = 0.055 * s;
            l += (whine + self.oil[0].run(self.rng.n()).1 * 1.5) * g * (0.75 + sway);
            r += (whine + self.oil[1].run(self.rng.n()).1 * 1.5) * g * (0.75 - sway);
        }
        if w > 0.0 {
            let g = 0.150 * w;
            l += self.air[0].run(self.rng.n()).1 * g * self.sway[0];
            r += self.air[1].run(self.rng.n()).1 * g * self.sway[1];
        }
        (l, r)
    }
    fn tune(&mut self, t: u64) {
        let [e, s, w] = self.now;
        let f = 43.0 + 17.0 * e;
        self.dp = [f / SR, (f + 0.37) / SR, (148.0 + 84.0 * s) / SR, (0.55 + 0.65 * s) / SR, f * 23.3 / SR];
        let sec = (t % (SR as u64 * 1000)) as f32 / SR;
        for i in 0..2 {
            let p = i as f32 * 1.7;
            let slow = ((sec * 0.123 * TAU + p).sin() + (sec * 0.297 * TAU + p * 2.0).sin()) * 0.5;
            self.oil[i].set(320.0 + 190.0 * s, 1.1);
            self.core[i].set(230.0 + 170.0 * e, 0.6);
            self.air[i].set(210.0 + 150.0 * w + 70.0 * slow, 0.8);
            self.sway[i] = 0.78 + 0.22 * slow;
        }
    }
}
