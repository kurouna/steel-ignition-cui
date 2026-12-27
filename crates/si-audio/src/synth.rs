//! 音の作り。1つの効果音は、短い層をいくつか重ねた左右2系統の波形。
//! 一度作ったら覚えておき、鳴らす時は足すだけにする。合成の重さが鳴る瞬間に出ない。
use crate::{Cue, RATE};
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

pub(crate) const SR: f32 = RATE as f32;

/// 長さ[秒]、作り分けの数、聞こえの大きさ([`heard`] の値)。大きさの順はこの表だけで決まる
pub(crate) fn spec(c: Cue) -> (f32, usize, f32) {
    match c {
        // 左右で数を変え、同じ組み合わせが35歩に1回しか来ないようにする
        Cue::Step(0) => (0.80, 7, 0.046), Cue::Step(_) => (0.80, 5, 0.046),
        Cue::Gun120 => (2.80, 2, 0.330), Cue::Gun75 => (1.50, 2, 0.160), Cue::Burst => (1.25, 2, 0.135), Cue::Smoke => (1.10, 1, 0.110),
        Cue::Struck => (1.40, 3, 0.215), Cue::NearMiss => (0.95, 3, 0.115),
        Cue::Broke => (0.90, 2, 0.130), Cue::Kill => (1.70, 2, 0.158),
        Cue::Lock => (0.08, 1, 0.080), Cue::Danger => (0.46, 1, 0.100), Cue::Alarm => (0.72, 1, 0.105), Cue::Caution => (0.32, 1, 0.075),
        Cue::Fall => (2.00, 1, 0.225), Cue::Stand => (1.25, 1, 0.090),
        Cue::GearUp | Cue::GearDown => (0.30, 1, 0.050), Cue::Brace => (0.55, 1, 0.070),
        Cue::On | Cue::Off => (0.17, 1, 0.031), Cue::Ping => (0.80, 1, 0.046), Cue::Drop => (1.10, 1, 0.120), Cue::Grab => (0.80, 1, 0.085),
        Cue::Cheer => (0.60, 1, 0.070), Cue::Split => (0.42, 1, 0.055), Cue::Tick => (0.05, 1, 0.032),
        Cue::Arrive => (1.60, 1, 0.100), Cue::Win => (2.90, 1, 0.130), Cue::Lose => (1.50, 1, 0.095),
        Cue::Move => (0.035, 1, 0.017), Cue::Select => (0.08, 1, 0.028), Cue::Refuse => (0.17, 1, 0.042), Cue::Boot => (0.24, 1, 0.028),
        Cue::Tally => (0.055, 4, 0.026), Cue::Rank => (1.70, 1, 0.135), Cue::Medal => (1.10, 1, 0.080),
    }
}

pub(crate) const TAKES: usize = 8;
const KINDS: usize = Cue::ALL.len();
static BANK: [[OnceLock<Box<[f32]>>; TAKES]; KINDS] = [const { [const { OnceLock::new() }; TAKES] }; KINDS];

/// c の take 番目の作り。左右交互
pub(crate) fn wave(c: Cue, take: usize) -> &'static [f32] {
    let c = if let Cue::Step(s) = c { Cue::Step(s.min(1)) } else { c };
    let k = Cue::ALL.iter().position(|x| *x == c).expect("ALL lists every cue");
    let take = take % spec(c).1;
    BANK[k][take].get_or_init(|| bake(c, take, (k * 97 + take * 7919 + 1) as u32))
}
/// まだ作っていない波形を1つだけ作る。全部済んでいたら false
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn warm() -> bool {
    let next = Cue::ALL.iter().enumerate().flat_map(|(k, &c)| (0..spec(c).1).map(move |t| (k, c, t))).find(|&(k, _, t)| BANK[k][t].get().is_none());
    if let Some((_, c, t)) = next { wave(c, t); }
    next.is_some()
}

/// 聞こえの大きさ。小さなスピーカーと耳は低音に鈍いので、150Hz から下を割り引いた(1オクターブで 12dB) 60ms 実効値の最大
pub(crate) fn heard(w: &[f32]) -> f32 {
    let n = (SR * 0.06) as usize;
    let (mut high, mut sum, mut top) = ([Svf::default(); 2], 0.0f64, 0.0f64);
    for s in &mut high { s.set(150.0, 0.7); }
    let mut e = Vec::with_capacity(w.len() / 2);
    for (i, f) in w.chunks_exact(2).enumerate() {
        let mut p = 0.0;
        for k in 0..2 { p += high[k].run(f[k]).2.powi(2) as f64 * 0.5; }
        e.push(p);
        sum += p;
        if i >= n { sum -= e[i - n]; }
        top = top.max(sum);
    }
    (top / n as f64).sqrt() as f32
}

pub(crate) struct Rng(u32);
impl Rng {
    pub fn new(s: u32) -> Rng { Rng(s.wrapping_mul(0x9E37_79B9) | 1) }
    /// 0..1
    pub fn u(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / (1 << 24) as f32 }
    /// -1..1
    pub fn n(&mut self) -> f32 { self.u() * 2.0 - 1.0 }
    fn near(&mut self, x: f32, by: f32) -> f32 { x * (1.0 + self.n() * by) }
}

/// 状態変数フィルタ。締切を動かしながら使っても暴れない
#[derive(Clone, Copy, Default)]
pub(crate) struct Svf { a: f32, b: f32, g: f32, k: f32, d: f32 }
impl Svf {
    pub fn set(&mut self, f: f32, q: f32) { self.g = (PI * f.clamp(10.0, SR * 0.45) / SR).tan(); self.k = 1.0 / q; self.d = 1.0 / (1.0 + self.g * (self.g + self.k)); }
    /// 低域, 帯域, 高域
    pub fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let h = (x - (self.g + self.k) * self.a - self.b) * self.d;
        let b = self.g * h + self.a;
        let l = self.g * b + self.b;
        self.a = self.g * h + b; self.b = self.g * b + l;
        (l, b * self.k, h)
    }
}
#[derive(Clone, Copy)]
enum Pass { Low, Band, High }

/// 値が a から b へ、時定数 t で落ち着く
#[derive(Clone, Copy)]
struct Slide(f32, f32, f32);
impl Slide { fn at(self, t: f32) -> f32 { self.1 + (self.0 - self.1) * (-t / self.2).exp() } }

/// 平均律の音の高さ。69 が 440Hz
fn key(m: f32) -> f32 { 440.0 * 2f32.powf((m - 69.0) / 12.0) }
/// 立ち上がり a 秒、時定数 d 秒の減衰
fn hit(t: f32, a: f32, d: f32) -> f32 { if t < a { 0.5 - 0.5 * (PI * t / a).cos() } else { (-(t - a) / d).exp() } }
/// 角を丸めた鋸波。折り返しの濁りを抑える
fn saw(p: f32, dp: f32) -> f32 {
    let edge = if p < dp { let x = p / dp; x + x - x * x - 1.0 } else if p > 1.0 - dp { let x = (p - 1.0) / dp; x * x + x + x + 1.0 } else { 0.0 };
    2.0 * p - 1.0 - edge
}

/// 厚い鋼板を叩いた時の、整数倍にならない響き
const PLATE: &[f32] = &[1.0, 1.51, 2.27, 3.42, 4.18, 5.63];

struct Take { w: Vec<f32>, rng: Rng }
impl Take {
    /// 層を1枚重ねる。端は必ず滑らかに始まって終わる
    fn put(&mut self, at: f32, dur: f32, pan: f32, mut f: impl FnMut(f32, &mut Rng) -> f32) {
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        let (r, l) = a.sin_cos();
        self.put2(at, dur, |t, g| { let v = f(t, g) * std::f32::consts::SQRT_2; (v * l, v * r) });
    }
    fn put2(&mut self, at: f32, dur: f32, mut f: impl FnMut(f32, &mut Rng) -> (f32, f32)) {
        let (s, n) = ((at * SR) as usize, (dur * SR) as usize);
        let (fi, fo) = (24.0, (dur * 0.25).min(0.012) * SR);
        for i in 0..n.min((self.w.len() / 2).saturating_sub(s)) {
            let e = (i as f32 / fi).min((n - i) as f32 / fo).min(1.0);
            let e = e * e * (3.0 - 2.0 * e);
            let (l, r) = f(i as f32 / SR, &mut self.rng);
            self.w[(s + i) * 2] += l * e;
            self.w[(s + i) * 2 + 1] += r * e;
        }
    }
    /// 腹に響く塊。高さを滑り落とす。低音の出ないスピーカーでも打撃と分かるよう、歪みと早く消える上の成分を足す
    fn boom(&mut self, at: f32, f: Slide, tau: f32, fat: f32, gain: f32, pan: f32) {
        let mut p = 0.0;
        let top = gain / fat.tanh();
        self.put(at, tau * 5.0, pan, |t, _| {
            p += f.at(t) / SR;
            let x = p * TAU;
            (x.sin() * hit(t, 0.003, tau) * fat).tanh() * top + ((x * 2.63).sin() * hit(t, 0.002, tau * 0.55) * 0.42 + (x * 5.08).sin() * hit(t, 0.0015, tau * 0.32) * 0.26) * gain
        });
    }
    /// 濾した雑音。狭く濾すほど痩せるので、締切に応じて補い、gain を聞こえの大きさに揃える
    #[allow(clippy::too_many_arguments)]
    fn air(&mut self, at: f32, pass: Pass, f: Slide, q: f32, a: f32, tau: f32, gain: f32, pan: f32) {
        let (mut s, mut fit, mut i) = (Svf::default(), 1.0, 0u32);
        self.put(at, a + tau * 5.0, pan, |t, g| {
            if i % 8 == 0 { let f = f.at(t); s.set(f, q); fit = if let Pass::High = pass { 1.0 } else { (4000.0 / f).sqrt().min(5.0) }; }
            i += 1;
            let (l, b, h) = s.run(g.n());
            (match pass { Pass::Low => l, Pass::Band => b, Pass::High => h }) * hit(t, a, tau) * gain * fit
        });
    }
    /// 鋼板の響き。高い成分ほど早く消える
    fn plate(&mut self, at: f32, base: f32, tau: f32, gain: f32, pan: f32) {
        for (i, r) in PLATE.iter().enumerate() {
            let (f, d, g) = (self.rng.near(base * r, 0.025), tau / r.powf(0.8), gain * 0.5 / (1.0 + i as f32 * 0.45));
            // 減衰する正弦を漸化式で進める。枚数が多いので、毎回 sin と exp を引くと重い
            let (o, q) = (f as f64 * std::f64::consts::TAU / SR as f64, (-1.0 / (d as f64 * SR as f64)).exp());
            let (k1, k2, mut y1, mut y2) = (2.0 * q * o.cos(), q * q, 0.0f64, -o.sin() / q);
            self.put(at, d * 5.0, pan + (i as f32 - 2.5) * 0.08, |t, _| {
                let y = y1;
                (y1, y2) = (k1 * y1 - k2 * y2, y1);
                y as f32 * (t * 1000.0).min(1.0) * g
            });
        }
    }
    /// 破片。小さな金属片が散って落ちる
    fn debris(&mut self, at: f32, span: f32, n: usize, base: f32, gain: f32) {
        for _ in 0..n {
            let u = self.rng.u();
            let (f, p, g) = (self.rng.near(base, 0.45), self.rng.n() * 0.7, gain * (1.0 - u * 0.8));
            self.plate(at + span * u, f, 0.035, g, p);
        }
    }
    #[allow(clippy::too_many_arguments)]
    /// 端末の短い音。丸い矩形波で、f0 から f1 へ滑る
    fn blip(&mut self, at: f32, dur: f32, f0: f32, f1: f32, gain: f32) {
        let mut p = 0.0;
        self.put(at, dur, 0.0, |t, _| {
            p += (f0 + (f1 - f0) * t / dur) / SR;
            let x = p * TAU;
            (x.sin() + (x * 3.0).sin() * 0.22 + (x * 5.0).sin() * 0.06) * hit(t, 0.002, dur * 0.7) * gain
        });
    }
    /// 80年代の合成金管。鋸波2本を少しずらし、濾波器を開いて閉じる
    fn horn(&mut self, at: f32, dur: f32, f: f32, bright: f32, gain: f32, pan: f32) {
        for (k, det) in [(-1.0, 0.9965), (1.0, 1.0035)] {
            let (mut p, mut s, f, mut i) = (0.25, Svf::default(), f * det, 0u32);
            self.put(at, dur, pan + k * 0.3, |t, _| {
                let e = hit(t, 0.014, dur * 0.75);
                p = (p + f / SR) % 1.0;
                if i % 8 == 0 { s.set((f * (1.2 + bright * e * (0.45 + 0.55 * (-t / 0.12).exp()))).min(5200.0), 0.8); }
                i += 1;
                s.run(saw(p, f / SR)).0 * e * gain * 0.6
            });
        }
    }
    /// 油圧の作動。モーターの唸りと油の流れる音
    fn whir(&mut self, at: f32, dur: f32, f0: f32, f1: f32, gain: f32, pan: f32) {
        let (mut p, mut s, mut n, mut i) = (0.0, Svf::default(), Svf::default(), 0u32);
        self.put(at, dur, pan, |t, g| {
            let (u, f) = (t / dur, f0 + (f1 - f0) * (t / dur).powf(0.7));
            p = (p + f / SR) % 1.0;
            if i % 8 == 0 { s.set(f * 4.5, 1.2); n.set(f * 7.0, 1.4); }
            i += 1;
            (s.run(saw(p, f / SR)).0 * 0.55 + n.run(g.n()).1 * 0.8) * (u * PI).sin().powf(0.45) * gain
        });
    }
    /// 重い留め金が噛む
    fn clunk(&mut self, at: f32, base: f32, gain: f32, pan: f32) {
        self.heave(at, base * 0.42, 0.003, 0.040, Slide(base * 6.0, base * 2.2, 0.014), gain * 0.34, 2.4, pan);
        self.slab(at, base * 1.3, 0.055, gain * 0.36, pan);
        self.air(at, Pass::Band, Slide(base * 9.0, base * 5.0, 0.01), 0.7, 0.0008, 0.010, gain * 0.30, pan);
    }
    /// 操作盤の小さなブザー。1つの高さで鳴り、鐘のように余韻を引かない。電源の揺れが乗る
    fn panel(&mut self, at: f32, dur: f32, f: f32, gain: f32) {
        let (mut p, mut lo, mut hi) = (0.0, Svf::default(), Svf::default());
        lo.set(2400.0, 0.7); hi.set(480.0, 0.7);
        self.put(at, dur, 0.0, |t, g| {
            p = (p + f / SR) % 1.0;
            let x = saw(p, f / SR) - saw((p + 0.38) % 1.0, f / SR) + g.n() * 0.10;
            let x = lo.run((x * 1.6).tanh()).0;
            hi.run(x).2 * (0.82 + 0.18 * (t * 100.0 * TAU).sin()) * gain
        });
    }
    /// 印字機。活字が紙と台を叩く
    fn print(&mut self, at: f32, n: usize, gain: f32) {
        for i in 0..n {
            let (t, g) = (at + i as f32 * 0.031 + self.rng.u() * 0.004, self.rng.near(gain, 0.25));
            self.air(t, Pass::Band, Slide(1500.0, 800.0, 0.004), 0.8, 0.0008, 0.007, g, 0.0);
            self.slab(t, 260.0, 0.012, g * 0.5, 0.0);
        }
    }
    /// 継電器の小さな接点
    fn click(&mut self, at: f32, gain: f32) { self.air(at, Pass::Band, Slide(2100.0, 1300.0, 0.004), 1.1, 0.0006, 0.005, gain, 0.0); }

    /// 重い物が降りる塊。高さは滑らせず、整った倍音も足さない。低音の周期で雑音を揺すり、低音の出ないスピーカーにも重さを伝える
    #[allow(clippy::too_many_arguments)]
    fn heave(&mut self, at: f32, f: f32, a: f32, tau: f32, grit: Slide, gain: f32, rough: f32, pan: f32) {
        let (mut p, mut s, mut i) = (0.0, [Svf::default(); 2], 0u32);
        let mut wob = 0.0;
        self.put(at, a + tau * 5.0, pan, |t, g| {
            // 高さは1割だけ揺らぐ。1オクターブ滑ると太鼓や水滴になる
            wob += (g.n() - wob) * 0.004;
            p += f * (1.0 + 0.12 * (-t / 0.05).exp() + wob * 0.3) / SR;
            if i % 8 == 0 { let c = grit.at(t); s[0].set(c, 0.6); s[1].set(c * 1.6, 0.6); }
            i += 1;
            let sub = (p * TAU).sin();
            let x = s[0].run(g.n()).0;
            let n = s[1].run(x).0 * (3000.0 / grit.at(t)).sqrt();
            (sub * 1.5).tanh() * hit(t, a, tau) * gain + n * (0.55 + 0.45 * sub) * hit(t, a * 0.5, tau * 0.8) * gain * rough
        });
    }
    /// 厚い板の唸り。響きを密に散らし、1つの高さに聞こえないようにする
    fn slab(&mut self, at: f32, base: f32, tau: f32, gain: f32, pan: f32) {
        for i in 0..24 {
            let r = 1.0 + i as f32 * 0.29;
            // いちばん低い数枚が勝つと太鼓や鐘になるので、そこを控える
            let low = 0.45 + 0.55 * (i as f32 / 5.0).min(1.0);
            let (f, g) = (self.rng.near(base * r, 0.09), gain * 0.34 * low * self.rng.near(1.0, 0.30) / r.powf(0.75));
            let (d, ph, p) = (self.rng.near(tau, 0.20) / r.powf(0.40), self.rng.u() * TAU, pan + self.rng.n() * 0.25);
            // plate と同じ漸化式。毎回 sin と exp を引くと、作るのに4倍かかる
            let (o, q) = (f as f64 * std::f64::consts::TAU / SR as f64, (-1.0 / (d as f64 * SR as f64)).exp());
            let (k1, k2, mut y1, mut y2) = (2.0 * q * o.cos(), q * q, (ph as f64).sin(), (ph as f64 - o).sin() / q);
            self.put(at, d * 5.0, p, |t, _| {
                let y = y1;
                (y1, y2) = (k1 * y1 - k2 * y2, y1);
                y as f32 * (t * 250.0).min(1.0) * g
            });
        }
    }
    /// 砂利と床の潰れ。粒の揃わない雑音
    fn crush(&mut self, at: f32, f: Slide, a: f32, tau: f32, gain: f32, pan: f32) {
        let (mut s, mut e, mut i) = (Svf::default(), 0.0f32, 0u32);
        self.put(at, a + tau * 5.0, pan, |t, g| {
            if i % 8 == 0 { s.set(f.at(t), 0.6); }
            i += 1;
            if g.u() < 260.0 / SR { e = g.u(); }
            e *= 1.0 - 1.0 / (0.006 * SR);
            s.run(g.n()).1 * (0.35 + 1.6 * e) * hit(t, a, tau) * gain * (4000.0 / f.at(t)).sqrt().min(5.0)
        });
    }

    /// 残響。secs は 60dB 落ちるまで
    fn room(&mut self, secs: f32, damp: f32, wet: f32) {
        for ch in 0..2 {
            let n = self.w.len() / 2;
            let mut sum = vec![0.0f32; n];
            for len in [1215, 1293, 1390, 1476].map(|l| l + ch * 23) {
                let (mut line, mut low, g, mut j) = (vec![0.0f32; len], 0.0, 10f32.powf(-3.0 * len as f32 / (SR * secs)), 0);
                for (f, s) in self.w.chunks_exact(2).zip(&mut sum) {
                    let y = line[j];
                    low = y + (low - y) * damp;
                    line[j] = f[ch] + low * g;
                    *s += y * 0.25;
                    j = if j + 1 == len { 0 } else { j + 1 };
                }
            }
            for len in [605, 480, 371].map(|l| l + ch * 23) {
                let (mut line, mut j) = (vec![0.0f32; len], 0);
                for s in &mut sum { let y = line[j]; let x = *s + y * 0.5; line[j] = x; *s = y - x * 0.5; j = if j + 1 == len { 0 } else { j + 1 }; }
            }
            for i in 0..n { self.w[i * 2 + ch] += sum[i] * wet; }
        }
    }
    /// 左右へ跳ね返るこだま
    fn echo(&mut self, gap: f32, g: f32) {
        let d = (gap * SR) as usize * 2;
        for i in d..self.w.len() { self.w[i] += self.w[(i - d) ^ 1] * g; }
    }
    /// 全体を軽く潰して、塊にする
    fn drive(&mut self, k: f32) {
        let top = self.w.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
        for x in &mut self.w { *x = (*x / top * k).tanh(); }
    }
    fn done(mut self, level: f32) -> Box<[f32]> {
        // 直流と、機械を揺らすだけで聞こえない 20Hz 以下を落とす
        for ch in 0..2 { let mut s = Svf::default(); s.set(22.0, 0.7); for f in self.w.chunks_exact_mut(2) { f[ch] = s.run(f[ch]).2; } }
        let n = self.w.len() / 2;
        let (a, z) = (24.0, (n as f32 * 0.2).min(SR * 0.12));
        let peak = self.w.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
        // 大きい音の山は、小さくする代わりに丸めて密度を残す
        let g = (level / heard(&self.w).max(1e-6)).min(1.7 / peak);
        let round = |x: f32| if x.abs() < 0.55 { x } else { (0.55 + 0.35 * ((x.abs() - 0.55) / 0.35).tanh()).copysign(x) };
        for (i, f) in self.w.chunks_exact_mut(2).enumerate() {
            let e = (i as f32 / a).min((n - 1 - i) as f32 / z).min(1.0);
            let e = e * e * (3.0 - 2.0 * e);
            for x in f { *x = round(*x * g) * e; }
        }
        self.w.into()
    }
}

fn bake(c: Cue, take: usize, seed: u32) -> Box<[f32]> {
    use Pass::*;
    let (secs, _, level) = spec(c);
    let mut k = Take { w: vec![0.0; (secs * SR) as usize * 2], rng: Rng::new(seed) };
    for _ in 0..8 { k.rng.u(); }
    match c {
        Cue::Step(s) => {
            // 踵が降り、足裏が潰し、機体が沈む。切れ目を作らず1つの塊にする
            let (pan, tone) = if s == 0 { (-0.32, 0.95) } else { (0.32, 1.05) };
            let (f, late, w) = (k.rng.near(tone, 0.04), k.rng.near(0.050, 0.20), k.rng.near(1.0, 0.20));
            k.heave(0.0, 48.0 * f, 0.007, 0.110, Slide(1000.0 * f, 420.0, 0.050), 0.42, 1.9, pan);
            k.crush(0.004, Slide(1300.0 * f, 520.0, 0.06), 0.010, 0.060, 0.13, pan);
            k.air(late, Low, Slide(760.0 * f, 300.0, 0.08), 0.6, 0.018, 0.100, 0.22 * w, pan * 0.7);
            k.slab(0.010, 118.0 * f, 0.16, 0.08, pan);
            k.air(0.13 + late, Band, Slide(1200.0 * f, 650.0, 0.12), 0.6, 0.050, 0.075, 0.028 / w, pan * 1.3);
            k.room(0.55, 0.65, 0.35);
        }
        Cue::Gun120 => {
            // 破裂だけを潰す。低音ごと潰すと中域が痩せて、小さなスピーカーで軽くなる
            let f = k.rng.near(1.0, 0.03);
            k.air(0.0, High, Slide(1400.0, 700.0, 0.01), 0.7, 0.0004, 0.011, 1.0, 0.0);
            k.air(0.0, Low, Slide(5200.0, 560.0, 0.065), 0.8, 0.0008, 0.120, 1.7, -0.25);
            k.air(0.004, Low, Slide(3900.0, 430.0, 0.080), 0.8, 0.002, 0.140, 1.5, 0.25);
            k.drive(2.6);
            k.boom(0.0, Slide(150.0 * f, 41.0 * f, 0.050), 0.300, 2.6, 0.58, 0.0);
            k.boom(0.008, Slide(260.0 * f, 92.0 * f, 0.045), 0.170, 2.4, 0.55, 0.0);
            k.air(0.05, Low, Slide(620.0, 210.0, 0.5), 0.7, 0.05, 0.420, 0.22, 0.0);
            k.room(2.4, 0.45, 0.75);
            // 砲身が戻り、尾栓が開く
            k.whir(0.30, 0.42, 150.0, 84.0, 0.055, 0.1);
            k.clunk(0.74, 128.0 * f, 0.20, 0.15);
            k.plate(0.76, 212.0 * f, 0.22, 0.07, 0.2);
        }
        Cue::Gun75 => {
            let f = k.rng.near(1.0, 0.04);
            k.air(0.0, High, Slide(1700.0, 900.0, 0.01), 0.7, 0.0004, 0.008, 1.0, 0.12);
            k.air(0.0, Low, Slide(5600.0, 520.0, 0.034), 0.8, 0.0008, 0.060, 1.7, 0.12);
            k.drive(2.2);
            k.boom(0.0, Slide(210.0 * f, 64.0 * f, 0.032), 0.125, 2.4, 0.75, 0.08);
            k.room(1.2, 0.42, 0.50);
            k.clunk(0.40, 176.0 * f, 0.20, 0.2);
        }
        Cue::Burst => {
            for i in 0..10 {
                let (at, f, g) = (i as f32 * 0.068 + k.rng.u() * 0.004, k.rng.near(1.0, 0.06), k.rng.near(0.9, 0.12));
                k.air(at, Low, Slide(5000.0 * f, 700.0, 0.010), 0.8, 0.0006, 0.017, 1.7 * g, -0.2);
                k.boom(at, Slide(230.0 * f, 92.0 * f, 0.012), 0.026, 2.0, 0.9 * g, -0.15);
            }
            k.drive(1.5);
            k.room(0.7, 0.45, 0.40);
            k.debris(0.45, 0.45, 7, 1250.0, 0.035);
        }
        Cue::Smoke => {
            for (i, p) in [-0.55, 0.0, 0.55].into_iter().enumerate() {
                let at = i as f32 * 0.085;
                k.boom(at, Slide(330.0, 96.0, 0.022), 0.045, 1.4, 0.85, p);
                k.air(at, Band, Slide(620.0, 1500.0, 0.12), 0.7, 0.012, 0.150, 0.75, p);
            }
            k.air(0.20, Band, Slide(1700.0, 760.0, 0.30), 0.6, 0.10, 0.190, 0.55, 0.0);
            k.room(0.6, 0.5, 0.25);
        }
        Cue::Struck => {
            let f = k.rng.near(1.0, 0.07);
            k.air(0.0, Low, Slide(4600.0, 520.0, 0.030), 0.9, 0.0005, 0.055, 1.5, -0.1);
            k.slab(0.0, 128.0 * f, 0.40, 1.5, 0.1);
            k.slab(0.006, 205.0 * f, 0.24, 0.9, -0.2);
            k.drive(2.2);
            k.boom(0.0, Slide(105.0 * f, 46.0 * f, 0.035), 0.170, 2.6, 0.80, 0.0);
            k.debris(0.09, 0.55, 9, 860.0, 0.12);
            k.room(1.1, 0.55, 0.38);
        }
        Cue::NearMiss => {
            // 弾が耳元を抜け、後ろの地面に刺さる
            let (side, mut s) = (if take % 2 == 0 { 1.0 } else { -1.0 }, Svf::default());
            let f = k.rng.near(1.0, 0.08);
            k.put2(0.0, 0.24, |t, g| {
                let u = t / 0.24;
                s.set(f * (650.0 + 2050.0 / (1.0 + ((u - 0.42) * 11.0).exp())), 2.6);
                let v = s.run(g.n()).1 * (-((u - 0.45) / 0.20).powi(2)).exp() * 3.6;
                let p = (side * (u * 2.2 - 1.1)).clamp(-0.9, 0.9);
                (v * (1.0 - p), v * (1.0 + p))
            });
            k.boom(0.17, Slide(120.0 * f, 50.0 * f, 0.035), 0.120, 2.2, 0.55, side * 0.5);
            k.air(0.17, Low, Slide(1900.0, 260.0, 0.05), 0.7, 0.002, 0.075, 1.0, side * 0.5);
            k.debris(0.27, 0.35, 6, 640.0, 0.035);
            k.room(0.9, 0.55, 0.35);
        }
        Cue::Broke => {
            // 遠くで板が裂け、部品が落ちる。音階は使わない
            let f = k.rng.near(1.0, 0.05);
            k.air(0.0, Low, Slide(3800.0, 600.0, 0.02), 0.9, 0.0005, 0.036, 1.5, 0.0);
            k.slab(0.002, 190.0 * f, 0.20, 1.2, 0.15);
            k.drive(2.0);
            k.boom(0.0, Slide(120.0 * f, 60.0 * f, 0.025), 0.090, 2.2, 0.70, 0.0);
            k.crush(0.09, Slide(1900.0, 700.0, 0.10), 0.015, 0.070, 0.45, 0.1);
            k.debris(0.08, 0.40, 9, 900.0, 0.13);
            k.room(0.8, 0.50, 0.32);
        }
        Cue::Kill => {
            // 撃ち抜かれ、中で燃え、崩れ落ちる。勝ち名乗りは無い
            let f = k.rng.near(1.0, 0.04);
            k.air(0.0, Low, Slide(5000.0, 380.0, 0.050), 0.8, 0.0006, 0.110, 1.7, -0.1);
            k.slab(0.004, 122.0 * f, 0.34, 0.9, 0.15);
            k.drive(2.3);
            k.boom(0.0, Slide(130.0 * f, 45.0 * f, 0.045), 0.200, 2.6, 0.80, 0.0);
            k.air(0.20, Low, Slide(1500.0, 260.0, 0.12), 0.7, 0.020, 0.190, 0.75, 0.25);
            k.heave(0.62, 44.0 * f, 0.010, 0.140, Slide(900.0, 240.0, 0.06), 0.42, 2.0, 0.2);
            k.slab(0.63, 150.0 * f, 0.22, 0.45, 0.25);
            k.debris(0.14, 0.80, 12, 760.0, 0.09);
            k.room(1.4, 0.50, 0.42);
        }
        Cue::Lock => k.panel(0.0, 0.075, 1180.0, 1.0),
        Cue::Danger => for (at, d, m) in [(0.0, 0.17, 63.0), (0.20, 0.25, 58.0)] { k.horn(at, d, key(m), 3.4, 1.0, 0.0); k.blip(at, d, key(m), key(m), 0.45); },
        Cue::Alarm => {
            for i in 0..3 { k.blip(i as f32 * 0.225, 0.19, 430.0, 800.0, 0.8); k.horn(i as f32 * 0.225, 0.19, 215.0, 4.0, 0.35, 0.0); }
            k.room(0.35, 0.5, 0.18);
        }
        Cue::Caution => { k.panel(0.0, 0.11, 690.0, 1.0); k.panel(0.17, 0.11, 690.0, 1.0); k.click(0.0, 0.3); }
        Cue::Fall => {
            // 膝、胴、腕の順に落ちる
            const FALLS: [(f32, f32, f32); 3] = [(0.0, 0.62, 1.25), (0.17, 1.2, 0.88), (0.43, 0.55, 1.08)];
            for (at, g, f) in FALLS {
                k.air(at, Low, Slide(3400.0, 380.0, 0.045), 0.8, 0.001, 0.085, 1.5 * g, (f - 1.0) * 1.5);
                k.plate(at, 143.0 * f, 0.38, 1.0 * g, (1.0 - f) * 1.5);
            }
            k.drive(2.2);
            for (at, g, f) in FALLS { k.boom(at, Slide(130.0 * f, 42.0 * f, 0.045), 0.190, 2.6, 0.72 * g, 0.0); }
            // 装甲が地面を擦る
            let mut s = Svf::default();
            k.put(0.24, 0.75, -0.1, |t, g| { s.set(520.0 - 260.0 * t, 2.2); s.run(g.n()).1 * (0.5 + 0.5 * (t * 31.0 * TAU).sin()) * (1.0 - t / 0.75) * 0.34 });
            k.debris(0.30, 0.90, 12, 690.0, 0.075);
            k.room(1.6, 0.55, 0.50);
        }
        Cue::Stand => {
            k.air(0.0, Band, Slide(900.0, 1700.0, 0.3), 0.8, 0.10, 0.180, 0.30, 0.0);
            k.whir(0.02, 0.84, 62.0, 138.0, 0.9, -0.15);
            k.whir(0.10, 0.76, 94.0, 206.0, 0.45, 0.2);
            k.clunk(0.86, 118.0, 1.0, 0.0);
            k.air(0.90, Band, Slide(2300.0, 1000.0, 0.10), 0.8, 0.02, 0.060, 0.25, 0.1);
            k.room(0.5, 0.5, 0.20);
        }
        Cue::GearUp | Cue::GearDown => {
            let up = c == Cue::GearUp;
            let (a, b) = if up { (150.0, 205.0) } else { (205.0, 138.0) };
            k.clunk(0.0, a, 0.75, -0.08);
            k.clunk(0.085, b, 1.0, 0.08);
            k.whir(0.03, 0.24, a * 0.6, b * 0.6, 0.22, 0.0);
        }
        Cue::Brace => {
            k.air(0.0, Band, Slide(1500.0, 800.0, 0.06), 0.8, 0.012, 0.050, 0.55, 0.0);
            k.whir(0.0, 0.17, 170.0, 92.0, 0.7, 0.0);
            k.clunk(0.135, 122.0, 1.15, -0.25);
            k.clunk(0.165, 134.0, 1.05, 0.25);
            k.air(0.21, Band, Slide(2200.0, 1200.0, 0.08), 0.9, 0.015, 0.055, 0.22, 0.0);
            k.room(0.35, 0.5, 0.18);
        }
        Cue::On => { k.click(0.0, 0.9); k.clunk(0.030, 330.0, 0.9, 0.0); k.whir(0.035, 0.13, 96.0, 122.0, 0.35, 0.0); }
        Cue::Off => { k.click(0.0, 0.7); k.clunk(0.012, 235.0, 1.0, 0.0); k.whir(0.02, 0.14, 110.0, 58.0, 0.35, 0.0); }
        Cue::Ping => {
            k.put(0.0, 0.42, 0.0, |t, _| { let f = 1010.0 + 26.0 * (-t / 0.02).exp(); (t * f * TAU).sin() * hit(t, 0.004, 0.085) });
            k.blip(0.0, 0.07, 505.0, 505.0, 0.3);
            k.echo(0.165, 0.32);
            k.room(0.9, 0.4, 0.40);
        }
        Cue::Drop => {
            // 爆砕ボルト、滑り落ちる間、地面
            for (at, p) in [(0.0, -0.3), (0.028, 0.3)] { k.air(at, Low, Slide(5200.0, 900.0, 0.008), 0.8, 0.0005, 0.018, 1.2, p); k.boom(at, Slide(260.0, 110.0, 0.012), 0.030, 1.8, 0.6, p); }
            k.air(0.06, Band, Slide(1500.0, 700.0, 0.12), 0.8, 0.03, 0.080, 0.35, 0.0);
            k.boom(0.40, Slide(125.0, 44.0, 0.040), 0.150, 2.6, 0.75, 0.0);
            k.air(0.40, Low, Slide(2400.0, 300.0, 0.03), 0.8, 0.001, 0.060, 1.2, 0.0);
            k.plate(0.402, 182.0, 0.24, 0.75, 0.1);
            k.plate(0.52, 214.0, 0.14, 0.28, -0.15);
            k.room(0.8, 0.5, 0.30);
        }
        Cue::Grab => {
            k.whir(0.0, 0.34, 118.0, 176.0, 0.7, -0.2);
            k.whir(0.03, 0.33, 126.0, 188.0, 0.55, 0.25);
            k.clunk(0.33, 142.0, 1.1, -0.3);
            k.clunk(0.40, 128.0, 1.2, 0.3);
            k.plate(0.41, 247.0, 0.14, 0.30, 0.0);
            k.air(0.47, Band, Slide(2000.0, 1000.0, 0.08), 0.8, 0.02, 0.055, 0.25, 0.0);
            k.room(0.45, 0.5, 0.22);
        }
        Cue::Cheer => { k.click(0.0, 0.4); k.panel(0.012, 0.055, 880.0, 0.8); k.panel(0.100, 0.055, 880.0, 0.8); k.print(0.20, 11, 0.30); k.room(0.25, 0.5, 0.15); }
        Cue::Split => { k.panel(0.0, 0.070, 590.0, 0.7); k.print(0.12, 8, 0.45); k.room(0.25, 0.5, 0.15); }
        Cue::Tick => { k.click(0.0, 1.0); k.slab(0.0, 420.0, 0.012, 0.8, 0.0); }
        Cue::Arrive => {
            // 回収船の汽笛が遠くで1度。足元では舫いが張る
            k.horn(0.0, 1.05, key(38.0), 6.0, 0.60, -0.2);
            k.horn(0.02, 1.05, key(45.0), 4.0, 0.45, 0.2);
            k.horn(0.03, 1.05, key(50.0), 4.0, 0.36, 0.0);
            k.air(0.0, Low, Slide(700.0, 500.0, 0.3), 0.7, 0.05, 0.300, 0.07, 0.0);
            k.clunk(0.62, 105.0, 0.55, 0.3);
            k.room(1.8, 0.60, 0.60);
        }
        Cue::Win => {
            // 係留され、主機が落ち、静かになる。低い汽笛が1度だけ応える
            k.clunk(0.0, 112.0, 1.0, -0.3);
            k.clunk(0.19, 104.0, 0.9, 0.3);
            for (m, g, p) in [(38.0, 0.50, 0.0), (45.0, 0.50, -0.3), (50.0, 0.42, 0.3), (57.0, 0.30, 0.0)] { k.horn(0.42, 1.90, key(m), 5.0, g, p); }
            k.whir(0.42, 2.10, 128.0, 34.0, 0.26, 0.0);
            k.air(1.55, Band, Slide(1500.0, 520.0, 0.35), 0.6, 0.12, 0.220, 0.16, 0.1);
            k.room(1.8, 0.60, 0.45);
        }
        Cue::Lose => {
            for (at, d, m) in [(0.0, 0.24, 65.0), (0.24, 0.24, 61.0), (0.48, 0.80, 57.0)] { k.horn(at, d, key(m), 2.4, 0.8, -0.1); k.horn(at, d, key(m - 12.0), 2.6, 0.6, 0.1); }
            // 主機が止まる
            k.whir(0.45, 0.85, 120.0, 38.0, 0.42, 0.0);
            k.boom(0.48, Slide(92.0, 40.0, 0.06), 0.170, 1.8, 0.6, 0.0);
            k.room(1.0, 0.6, 0.30);
        }
        Cue::Move => k.blip(0.0, 0.030, 640.0, 600.0, 1.0),
        Cue::Select => { k.click(0.0, 0.8); k.panel(0.012, 0.060, 740.0, 0.7); }
        Cue::Refuse => { k.blip(0.0, 0.15, 236.0, 196.0, 1.0); k.air(0.0, Low, Slide(520.0, 260.0, 0.03), 0.7, 0.002, 0.030, 0.8, 0.0); }
        Cue::Boot => { k.click(0.0, 1.0); k.clunk(0.035, 300.0, 0.7, 0.0); k.panel(0.110, 0.095, 740.0, 0.5); }
        Cue::Tally => k.print(0.0, 1, 1.0),
        Cue::Rank => {
            // 判を押す一撃と、低く開いた5度
            k.boom(0.0, Slide(110.0, 46.0, 0.032), 0.150, 2.6, 0.80, 0.0);
            k.air(0.0, Low, Slide(3000.0, 380.0, 0.022), 0.8, 0.0006, 0.050, 1.3, 0.0);
            k.slab(0.0, 190.0, 0.16, 0.45, 0.0);
            for (m, p) in [(38.0, 0.0), (45.0, -0.4), (50.0, 0.4), (57.0, 0.0)] { k.horn(0.10, 1.05, key(m), 4.0, 0.30, p); }
            k.room(1.3, 0.55, 0.38);
        }
        Cue::Medal => { k.print(0.0, 14, 0.35); k.clunk(0.50, 210.0, 1.0, 0.0); k.panel(0.60, 0.14, 740.0, 0.35); k.room(0.7, 0.5, 0.35); }
    }
    k.done(level)
}
