//! 二足機のバランス。線形倒立振子 + バランス点(DCM)による着地点計画。
//!
//! x¨ = ω²(x − p) + a_ext,  ω = √(g/z),  バランス点 ξ = x + v/ω
//!
//! 転倒の台本は無い。脚が届く範囲に次の足を置けなくなった時に倒れる。
use crate::{exact, Rng};

pub type V2 = [f64; 2];
pub fn add(a: V2, b: V2) -> V2 { [a[0] + b[0], a[1] + b[1]] }
pub fn sub(a: V2, b: V2) -> V2 { [a[0] - b[0], a[1] - b[1]] }
pub fn mul(a: V2, k: f64) -> V2 { [a[0] * k, a[1] * k] }
pub fn len(a: V2) -> f64 { exact::hypot(a[0], a[1]) }

pub const MASS: f64 = 24_000.0;
/// 足幅がこの差まで戻れば、歩き出せる [m]
pub const CLOSE: f64 = 0.35;
/// バランス点が両足の中央からこれより離れている間は、広げた足を閉じない [m]
pub const SWAY: f64 = 0.9;
/// 脚の安全弁が開き始める力積と、開き切る力積 [N·s]。機関砲や被弾では開かない
pub const RELIEF: (f64, f64) = (9_000.0, 30_000.0);
/// 開き切った時に、次の一歩が止まる時間 [s]
pub const STALL: f64 = 0.55;
pub const COM_H: f64 = 4.4;
pub const OMEGA: f64 = 1.493; // √(9.81/4.4)
/// 砲口が重心より上にあることによる、反動の割り増し(6.03m / 4.4m)
pub const RECOIL_LEVER: f64 = 1.37;
/// 足裏の半分の大きさ(左右, 前後)[m]。片足 約1.9m²
pub const FOOT: V2 = [0.50, 0.95];
/// 股関節の左右の張り出し [m]
pub const HIP: f64 = 0.95;
/// 重心の真下から足を置ける水平距離 [m]
pub const REACH: f64 = 2.30;
/// 重心が支持足からこれ以上離れると支えきれない [m]
pub const LIMIT: f64 = 2.60;

/// 足裏の圧力中心が指令に追いつく時定数(油圧の応答)[s]
pub const LAG: f64 = 0.14;
/// 振り出しのこの割合を過ぎると着地点を変えられない
pub const COMMIT: f64 = 0.62;
/// 足先を振り出せる平均速度の上限 [m/s]
pub const SWING: f64 = 10.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Stand, Brace, Walk, Down }

/// aim は射線の方位(世界座標)。踏ん張りの足はこの向きに沿って開く
#[derive(Clone, Copy, Debug, Default)]
pub struct Cmd { pub speed: f64, pub yaw_rate: f64, pub brace: bool, pub aim: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Env {
    /// 突風の強さ [m/s²]
    pub gust: f64,
    /// 着地点のばらつき [m]
    pub rough: f64,
    /// 脚の健全度(左, 右)0..1
    pub knee: V2,
    /// 路面の摩擦係数。水平力は μmg を超えられない
    pub mu: f64,
    /// 荷を含む質量の、機体単体(24t)に対する比
    pub load: f64,
    /// 荷による重心のずれ(機体座標)[m]。股関節から見た足の届く範囲が片寄る
    pub shift: V2,
    /// 重心の高さ [m]。積む物と捨てた物で変わる
    pub high: f64,
    /// 圧力中心の遅れ [s]。油が冷えて粘ると延びる
    pub lag: f64,
}
impl Default for Env {
    fn default() -> Env { Env { gust: 0.30, rough: 0.10, knee: [1.0; 2], mu: 0.45, load: 1.0, shift: [0.0; 2], high: COM_H, lag: LAG } }
}
impl Env {
    /// 振り子の速さ ω = √(g/z)。重心が低いほど速く倒れる
    pub fn omega(&self) -> f64 { OMEGA * (COM_H / self.high).sqrt() }
    /// 反動の割り増し。砲口の高さ / 重心の高さ
    pub fn lever(&self) -> f64 { RECOIL_LEVER * COM_H / self.high }
    /// 荷の分だけ脚の余力は減る
    pub fn leg(&self, k: usize) -> f64 { (self.knee[k] / self.load).clamp(0.2, 1.0) }
    fn foot(&self, k: usize) -> V2 { let s = 0.35 + 0.65 * self.leg(k); [FOOT[0] * s, FOOT[1] * s] }
}

#[derive(Clone, Copy, Debug)]
pub struct State {
    pub c: V2,
    pub v: V2,
    pub yaw: f64,
    pub mode: Mode,
    /// 左右の足の位置
    pub feet: [V2; 2],
    /// 支持脚 0=左 1=右
    pub stance: usize,
    /// 一歩の経過時間
    pub t: f64,
    /// 実際に出している速度指令(加減速の制限つき)
    pub vcmd: f64,
    pub gust: V2,
    pub cop: V2,
    pub steps: u32,
    /// 足が滑っている量 [m](この一歩の合計)
    pub slip: f64,
    /// 振り出し終盤に確定した着地点
    pub plan: Option<V2>,
    /// 踏ん張りで右足を置く位置(両足の中心から。機体座標)。構えた時の射線で決まる
    pub split: V2,
    /// いまの重心高での ω [1/s]
    pub w: f64,
    /// 逃し弁が開いていて、振り足が進まない残り [s]
    pub stall: f64,
}

/// 足裏を囲む多角形。先読みが1歩ごとに作るので、場所を毎回借りずに済む形で持つ
#[derive(Clone, Copy, Default)]
pub struct Hull { at: [V2; 16], n: usize }
// 頂点を増やす時は at も広げる
impl Hull { fn push(&mut self, p: V2) { debug_assert!(self.n < self.at.len()); self.at[self.n] = p; self.n += 1; } }
impl std::ops::Deref for Hull { type Target = [V2]; fn deref(&self) -> &[V2] { &self.at[..self.n] } }
impl std::ops::DerefMut for Hull { fn deref_mut(&mut self) -> &mut [V2] { &mut self.at[..self.n] } }

/// 一歩の時間。速いほど短い
pub fn step_time(v: f64) -> f64 { (0.72 - 0.045 * v.abs()).clamp(0.42, 0.72) }

impl State {
    pub fn new(p: V2, yaw: f64) -> State {
        let mut s = State { c: p, v: [0.0; 2], yaw, mode: Mode::Stand, feet: [[0.0; 2]; 2], stance: 0, t: 0.0, vcmd: 0.0, gust: [0.0; 2], cop: p, steps: 0, slip: 0.0, plan: None, split: [HIP, 0.0], w: OMEGA, stall: 0.0 };
        s.feet = [add(p, s.world([-HIP, 0.0])), add(p, s.world([HIP, 0.0]))];
        s
    }
    /// 機体座標(右, 前) → 世界座標
    pub fn world(&self, b: V2) -> V2 {
        let (s, c) = exact::sin_cos(self.yaw);
        [b[0] * c + b[1] * s, -b[0] * s + b[1] * c]
    }
    pub fn body(&self, w: V2) -> V2 {
        let (s, c) = exact::sin_cos(self.yaw);
        [w[0] * c - w[1] * s, w[0] * s + w[1] * c]
    }
    pub fn xi(&self) -> V2 { add(self.c, mul(self.v, 1.0 / self.w)) }
    pub fn speed(&self) -> f64 { self.body(self.v)[1] }

    /// 踏ん張りの構えが完成したか。足幅が開き、揺れが収まっている
    pub fn braced(&self) -> bool {
        self.mode == Mode::Brace && len(self.v) < 0.25 && len(sub(self.xi(), self.mid())) < 0.35
            && len(sub(sub(self.feet[1], self.feet[0]), self.world(mul(self.split, 2.0)))) < 0.35
    }
    /// 射線 a(機体から見た角度)に沿って足を開く。横撃ちなら左右に、正面なら前後に
    fn split_for(a: f64) -> V2 {
        let (s, c) = exact::sin_cos(a);
        [HIP + 0.55 * s.abs(), 1.70 * c * if s < 0.0 { -1.0 } else { 1.0 }]
    }
    /// 両足の足裏を囲む凸多角形(両足の中心から。機体座標、反時計回り)
    fn hull_of(right: V2, env: &Env) -> Hull {
        let mut q = Hull::default();
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            let f = env.foot(k);
            for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { q.push([right[0] * s + f[0] * i, right[1] * s + f[1] * j]); }
        }
        q.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let mut h = Hull::default();
        // 下側を左から、上側を右から囲む。from は、いま囲んでいる側の始まり
        let mut half = |it: &mut dyn Iterator<Item = V2>| {
            let from = h.n;
            for p in it {
                while h.n > from + 1 { let (a, b) = (h[h.n - 2], h[h.n - 1]); if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) <= 1e-9 { h.n -= 1; } else { break; } }
                h.push(p);
            }
            h.n -= 1;
        };
        half(&mut q.iter().copied());
        half(&mut q.iter().rev().copied());
        h
    }
    /// いまの支持多角形(両足の中心から。機体座標)
    pub fn hull(&self, env: &Env) -> Hull { Self::hull_of(self.body(mul(sub(self.feet[1], self.feet[0]), 0.5)), env) }
    /// 射線 aim で踏ん張った場合の支持多角形
    pub fn hull_braced(&self, aim: f64, env: &Env) -> Hull { Self::hull_of(Self::split_for(aim - self.yaw), env) }
    /// 多角形の縁までの距離。内側が正
    fn inside(h: &[V2], p: V2) -> f64 {
        (0..h.len()).map(|i| { let (a, b) = (h[i], h[(i + 1) % h.len()]); let e = sub(b, a); (e[0] * (p[1] - a[1]) - e[1] * (p[0] - a[0])) / len(e) }).fold(f64::MAX, f64::min)
    }
    /// 中心から p へ向かう線を、多角形の縁で止める
    fn clip(h: &[V2], p: V2) -> V2 {
        let mut t = 1.0f64;
        for i in 0..h.len() {
            let (a, b) = (h[i], h[(i + 1) % h.len()]);
            let n = [b[1] - a[1], a[0] - b[0]];
            let d = n[0] * p[0] + n[1] * p[1];
            if d > 0.0 { t = t.min((n[0] * a[0] + n[1] * a[1]) / d); }
        }
        mul(p, t)
    }
    /// 構えた時の射線から、いまの射線がどれだけずれたか [rad]。前後は区別しない
    pub fn off_axis(&self, aim: f64) -> f64 {
        let (w, h) = (Self::split_for(aim - self.yaw), self.split);
        let a = (exact::atan2(w[0], w[1]) - exact::atan2(h[0], h[1])).abs();
        a.min(std::f64::consts::PI - a)
    }
    /// 着地直後のバランス点の、支持足からの望ましいずれ(機体座標)
    fn offset(&self, stance: usize, v: f64, t: f64) -> V2 {
        let e = exact::exp(self.w * t);
        let side = if stance == 0 { 1.0 } else { -1.0 };
        [side * 2.0 * HIP / (e + 1.0), v * t / (e - 1.0)]
    }
    /// 振り出せる最短時間。脚が傷むほど遅い
    fn swing_time(&self, env: &Env) -> f64 {
        let k = env.leg(1 - self.stance);
        step_time(self.vcmd).max(0.40 + 0.42 * (1.0 - k))
    }
    /// 次の着地点(機体座標で制限する前の理想, 制限後)と着地時の重心
    pub fn next_foot(&self, env: &Env) -> (V2, V2, V2) {
        let t = self.swing_time(env);
        let left = (t - self.t).max(0.0) + self.stall;
        let w = self.w;
        let (sh, ch) = exact::sinh_cosh(w * left);
        let r = sub(self.c, self.cop);
        let c = add(self.cop, add(mul(r, ch), mul(self.v, sh / w)));
        let v = add(mul(r, w * sh), mul(self.v, ch));
        let xi = add(c, mul(v, 1.0 / w));
        let next = 1 - self.stance;
        let want = sub(xi, self.world(self.offset(next, self.vcmd, step_time(self.vcmd))));
        let mut b = self.body(sub(want, c));
        let k = env.leg(next);
        let reach = REACH * (0.50 + 0.50 * k);
        // 届く範囲は股関節から測る。荷を持つと重心と股関節がずれる
        let r = add(b, env.shift);
        let l = len(r);
        if l > reach { b = sub(mul(r, reach / l), env.shift); }
        // 脚の交差は許さない
        let st = self.body(sub(self.feet[self.stance], c));
        if next == 1 { b[0] = b[0].max(st[0] + 0.7); } else { b[0] = b[0].min(st[0] - 0.7); }
        // 前の足跡から、振り出しに使える時間で届く範囲まで
        let from = self.feet[next];
        let mut f = add(c, self.world(b));
        let d = sub(f, from);
        let far = SWING * (0.35 + 0.65 * k) * self.t.max(t).min(1.2);
        if len(d) > far { f = add(from, mul(d, far / len(d))); }
        (want, f, c)
    }
    /// バランスの余裕 [m]。負なら、いまの足場では受け止めきれない
    pub fn margin(&self, env: &Env) -> f64 {
        match self.mode {
            Mode::Down => -1.0,
            Mode::Stand | Mode::Brace => {
                let m = self.body(sub(self.xi(), self.mid()));
                Self::inside(&self.hull(env), m)
            }
            Mode::Walk => {
                let (want, _, c) = self.next_foot(env);
                let k = env.leg(1 - self.stance);
                let step = REACH * (0.50 + 0.50 * k) - len(add(self.body(sub(want, c)), env.shift));
                // 摩擦円までの距離。脚の余裕と小さい方が効く
                let grip = env.mu * 9.81 / (self.w * self.w) - len(sub(self.c, self.cop));
                step.min(grip)
            }
        }
    }
    pub fn mid(&self) -> V2 { mul(add(self.feet[0], self.feet[1]), 0.5) }

    /// 力積 [N·s] を受ける。lever は作用点の高さによる回転分の割り増し。
    /// 前後の強い衝撃は膝と足首の油圧に掛かり、逃し弁が開く。閉じるまで次の一歩が進まない。
    /// 踏ん張りは膝を錠で固めるので、弁に掛からない。左右の衝撃は股関節の骨組みが受ける
    pub fn impulse(&mut self, j: V2, lever: f64, env: &Env) {
        if !self.braced() { self.stall = self.stall.max(((self.body(j)[1].abs() - RELIEF.0) / (RELIEF.1 - RELIEF.0)).clamp(0.0, 1.0) * STALL); }
        self.v = add(self.v, mul(j, lever / (MASS * env.load)));
    }

    pub fn step(&mut self, dt: f64, cmd: &Cmd, env: &Env, rng: &mut Rng) {
        self.w = env.omega();
        if self.mode == Mode::Down { self.v = mul(self.v, 0.98); return; }
        // 突風: 相関時間 1.2 秒の揺らぎ
        let k = (dt / 1.2).min(1.0);
        for i in 0..2 { self.gust[i] += -self.gust[i] * k + env.gust * (2.0 * k).sqrt() * (rng.u() - 0.5) * 3.46; }
        self.stall = (self.stall - dt).max(0.0);
        self.vcmd += (cmd.speed - self.vcmd).clamp(-1.5 * dt, 1.1 * dt);
        self.yaw += cmd.yaw_rate * dt;
        let want_walk = cmd.speed.abs() > 0.05 || self.vcmd.abs() > 0.35 || cmd.yaw_rate.abs() > 0.02;
        match self.mode {
            Mode::Stand | Mode::Brace => {
                if cmd.brace && self.mode != Mode::Brace { self.split = Self::split_for(cmd.aim - self.yaw); }
                let b = self.hull(env);
                let m = self.mid();
                let e = self.body(sub(self.xi(), m));
                let g = 1.0 + 1.6 / self.w;
                let p = Self::clip(&b, mul(e, g));
                self.cop = add(self.cop, mul(sub(add(m, self.world(p)), self.cop), (dt / env.lag).min(1.0)));
                let out = Self::inside(&b, e) < 0.0;
                // 広げた足のままでは一歩目が重心に追いつかない。足幅を戻してから歩き出す
                let wide = len(sub(sub(self.feet[1], self.feet[0]), self.world([2.0 * HIP, 0.0]))) > CLOSE;
                if wide && !out { self.vcmd = 0.0; }
                if out || (want_walk && !cmd.brace && !wide) {
                    // 踏み出す。外乱なら倒れる側の脚を出す
                    self.mode = Mode::Walk;
                    self.stance = if e[0] > 0.0 { 0 } else { 1 };
                    self.cop = self.feet[self.stance];
                    self.t = if out { 0.12 } else { 0.0 };
                    self.plan = None;
                } else {
                    self.mode = if cmd.brace { Mode::Brace } else { Mode::Stand };
                    let w = if cmd.brace { self.split } else { [HIP, 0.0] };
                    // 足幅を変える。広げた足は、揺れが収まるまで閉じない
                    let hold = wide && !cmd.brace && len(e) > SWAY;
                    for (i, s) in [-1.0, 1.0].iter().enumerate().filter(|_| !hold) {
                        let goal = add(m, self.world(mul(w, *s)));
                        let d = sub(goal, self.feet[i]);
                        self.feet[i] = add(self.feet[i], mul(d, (dt * 2.2).min(1.0)));
                    }
                }
            }
            Mode::Walk => {
                let foot = self.feet[self.stance];
                let t = step_time(self.vcmd);
                let o = self.offset(self.stance, self.vcmd, t);
                let nominal = add(foot, self.world(mul(o, exact::exp(self.w * self.t))));
                let e = self.body(sub(self.xi(), nominal));
                let ka = env.leg(self.stance);
                let lim = [FOOT[0] * ka * 0.8, FOOT[1] * ka * 0.8];
                let g = 1.0 + 2.0 / self.w;
                let goal = add(foot, self.world([(e[0] * g).clamp(-lim[0], lim[0]), (e[1] * g).clamp(-lim[1], lim[1])]));
                self.cop = add(self.cop, mul(sub(goal, self.cop), (dt / env.lag).min(1.0)));
                if self.stall <= 0.0 { self.t += dt; }
                let ts = self.swing_time(env);
                if self.plan.is_none() && self.t >= ts * COMMIT { self.plan = Some(self.next_foot(env).1); }
                if self.t >= ts {
                    let mut f = self.plan.take().unwrap_or_else(|| self.next_foot(env).1);
                    f = add(f, [rng.n() * env.rough, rng.n() * env.rough]);
                    self.stance = 1 - self.stance;
                    self.feet[self.stance] = f;
                    self.t = 0.0;
                    self.cop = f;
                    self.slip = 0.0;
                    self.steps += 1;
                    let calm = len(self.v) < 0.9 && len(sub(self.xi(), self.mid())) < 0.7;
                    if !want_walk && calm { self.mode = if cmd.brace { self.split = Self::split_for(cmd.aim - self.yaw); Mode::Brace } else { Mode::Stand }; }
                }
                if len(sub(self.c, self.feet[self.stance])) > LIMIT { self.mode = Mode::Down; return; }
            }
            Mode::Down => {}
        }
        self.swing(dt, env);
    }
    /// 重心を dt だけ進める。半陰的オイラー
    pub(crate) fn swing(&mut self, dt: f64, env: &Env) {
        self.w = env.omega();
        let mut f = mul(sub(self.c, self.cop), self.w * self.w);
        let grip = env.mu * 9.81;
        if len(f) > grip {
            // 摩擦が足りない分だけ、荷重のかかった足が滑って逃げる
            let over = len(f) - grip;
            let dir = mul(f, 1.0 / len(f));
            f = mul(dir, grip);
            let d = over * dt * 1.1;
            self.slip += d;
            for k in 0..2 { if self.mode != Mode::Walk || k == self.stance { self.feet[k] = sub(self.feet[k], mul(dir, d)); } }
        }
        let a = add(f, self.gust);
        self.v = add(self.v, mul(a, dt));
        self.c = add(self.c, mul(self.v, dt));
    }
}
