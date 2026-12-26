//! モックの進行。機体の平衡は si-sim の実計算。敵は簡単な捕捉モデルで撃ち、最初の被弾箇所(右膝)だけが台本。
use std::sync::mpsc::{channel, Receiver, Sender};
use si_render::Cam;
use si_sim::{balance::*, foresight::*, lidar::*, plant::*, Rng};
use crate::{i18n::tr, mission::*, save::*};
use std::collections::VecDeque;

pub const GEARS: [(&str, f64); 6] = [("後進", -1.2), ("停止", 0.0), ("微速", 1.6), ("巡航", 3.2), ("速歩", 4.0), ("強行", 4.8)];
pub const PARTS: [(&str, f64, f64, f64); 5] = [("動力部", 0.0, -0.2, 0.75), ("砲塔センサ", 0.1, 1.7, 0.40), ("主砲基部", 0.0, 0.9, 0.50), ("右前膝", 1.9, -1.5, 0.45), ("左前膝", -1.9, -1.5, 0.45)];
pub const GUN_IMPULSE: f64 = 30_000.0;
/// 本編と先読みは同じ刻みで解く。ここが違うと予告がずれる
pub const DT_SIM: f64 = DT;
/// 回収する容器
pub const CARGO_T: f64 = 1.8;
/// 120mm弾を受けた時の力積 [N·s]
pub const HIT: f64 = 9_000.0;
/// 狙い始めてから撃つまで [秒]
pub const AIM: f64 = 3.0;
/// 貫通された右膝の健全度
pub const HURT: f64 = 0.72;
/// 燃料を捨てても残す量 [t]
pub const FUEL_KEEP: f64 = 0.2;
/// 敵がこれ以上こちらを捉えると撃てる
pub const LOCK: f64 = 0.60;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen { Title, Boot, Hangar, Cockpit, Review, Repair }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sensor { Fusion, Lidar, Thermal }
#[derive(Clone, Copy, PartialEq)]
pub enum Lv { Info, Good, Caution, Warn, Radio }
pub struct Log { pub t: f64, pub sys: &'static str, pub msg: String, pub lv: Lv }
#[derive(Clone, Copy)]
pub struct Sample { pub t: f64, pub margin: f64, pub p_fall: f64, pub speed: f64, pub vcmd: f64, pub knee: f64, pub load: f64 }
#[derive(Clone, Copy)]
pub struct Snap { pub t: f64, pub st: State, pub cmd: Cmd, pub env: Env }

/// 好判断の記録。a から b へ転倒率(または敵の捕捉)が下がった
pub struct Play { pub t: f64, pub what: String, pub kind: &'static str, pub a: f64, pub b: f64 }

pub struct Enemy { pub id: usize, pub track: f64, pub post: f64, pub p: V2, pub v: V2, pub down: bool, pub broken: [bool; 5], pub los: bool, pub fire_at: f64, pub shots: u32 }

pub struct Game {
    pub screen: Screen,
    pub t: f64,
    pub st: State,
    pub env: Env,
    pub gear: usize,
    pub hdg: f64,
    pub brace: bool,
    pub torso: f64,
    pub torso_cmd: f64,
    pub aim: f64,
    pub plant: Plant,
    pub world: World,
    pub cloud: Cloud,
    /// 狙っている敵と、それ以外の敵
    pub enemy: Enemy,
    pub others: Vec<Enemy>,
    pub zones: Vec<Zone>,
    ticks: u32,
    pub part: usize,
    pub weapon: usize,
    pub ammo: [u32; 3],
    pub reload: f64,
    pub sensor: Sensor,
    pub log: Vec<Log>,
    pub hist: VecDeque<Sample>,
    pub snaps: VecDeque<Snap>,
    pub fans: [Fan; 4],
    pub events: Vec<(f64, Incident)>,
    squall: f64,
    slip: f64,
    ping_wait: f64,
    burnt: f64,
    fan_ix: usize,
    pub fan_n: usize,
    pub impacts: Vec<V2>,
    pub p_hit: f64,
    pub sigma: f64,
    pub trail: VecDeque<V2>,
    pub noise: f64,
    pub shake: f64,
    pub flash: f64,
    pub fall_t: Option<f64>,
    pub fall_side: f64,
    pub recover: usize,
    pub recover_n: u32,
    pub cmdline: Option<String>,
    pub cmd_hist: Vec<String>,
    pub reply: String,
    pub boot: usize,
    pub boot_t: f64,
    pub hangar_row: usize,
    /// 修理画面: 選んだ行と、直す項目
    pub fix_row: usize,
    pub fix: [bool; 8],
    pub leg: usize,
    pub loadout: [usize; 5],
    pub whatif: Vec<(&'static str, f64)>,
    pub paused: bool,
    pub ime: bool,
    pub quit: bool,
    /// 部品の健全度。脚の実際の力(env.knee)は、これに油圧と熱を掛けたもの
    pub health: [f64; 2],
    pub gyro: u32,
    pub arm_l: bool,
    pub carry: bool,
    pub cargo_at: Option<V2>,
    pub smoke: f64,
    /// 敵がこちらを捉えている度合い 0..1
    pub track: f64,
    /// 浅瀬が閉じるまでの秒
    pub tide: f64,
    pub plays: Vec<Play>,
    pub used: [u32; 3],
    pub falls: u32,
    /// 脚への追加の被弾
    pub hits: u32,
    pub home: bool,
    pub kneel: f64,
    pub diag: bool,
    pub blocks: bool,
    pub slow: bool,
    pub page: usize,
    pub help: bool,
    pub menu: usize,
    /// ランダム任務の番号
    pub seed: u32,
    pub save: Save,
    pub m: Mission,
    /// 帰路の計時。止まるのは停止中だけで、命令入力の減速中も実時間で進む
    pub drill: bool,
    pub clock: f64,
    /// 期限を過ぎた秒数
    pub late: f64,
    pub splits: [Option<f64>; 3],
    pub dumped: bool,
    /// 着いた時の (区分, 記録更新か, それまでの記録)
    pub result: Option<(usize, bool, Option<f64>)>,
    /// 進行専用の乱数。画面の更新回数に左右されず、同じ操作なら同じ結果になる
    mrng: Rng,
    /// 主砲, 機関砲 を積んでいるか
    pub arms: [bool; 2],
    /// 投棄の選択中なら、それぞれを捨てた場合の転倒率
    pub drops: Option<[f64; 4]>,
    /// 発砲で目立っている残り, 強い測距の残り秒
    pub flare: f64,
    pub ping: f64,
    /// 操作の荒さ。大きいほど足の着く場所が乱れる
    pub jolt: f64,
    /// 照準の揺れ [ミル](横, 縦)
    pub sway: V2,
    ou: V2,
    /// 操作訓練の手順。None なら本番
    pub tut: Option<usize>,
    tut_seen: bool,
    tut_shot: bool,
    pub notice: Option<(f64, String)>,
    pub scored: bool,
    /// 計測用。先読みと測距を省き、進行だけを回す
    pub headless: bool,
    pub scan: bool,
    /// 踏ん張りを切り替えた時刻
    pub brace_at: f64,
    was_brace: bool,
    /// 指令からの速度のずれ。1歩ごとの揺れを均したもの
    drift: V2,
    pub hit_hist: VecDeque<f32>,
    pend: Option<(f64, String, f64)>,
    p_unbraced: f64,
    reply_age: f64,
    seen: String,
    pub sim_ms: f64,
    /// 整備画面で計算を終えた装備と、残りの種類の数
    pub fitted: ([usize; 5], usize),
    /// 先読み1回(1種類)の計算時間
    pub fan_ms: f64,
    /// 無ければ、その場で計算する(試験と撮影)
    pub worker: Option<Worker>,
    pub draw_ms: f64,
    pub bytes: usize,
    pub fps: f64,
    pub rollouts: u64,
    rng: Rng,
    lrng: Rng,
    acc: f64,
    samp: f64,
}

pub fn rank_of(p: i32) -> char { match p { 4700.. => 'S', 3900.. => 'A', 3200.. => 'B', 2200.. => 'C', _ => 'D' } }
/// 次の評価までの点
pub fn to_next(p: i32) -> Option<(char, i32)> { [(2200, 'C'), (3200, 'B'), (3900, 'A'), (4700, 'S')].into_iter().find(|q| p < q.0).map(|q| (q.1, q.0 - p)) }
pub fn wrap(a: f64) -> f64 { (a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI }

/// 試験では画面の文字だけを見るので、未来の数を減らす
fn forecast(s: &State, c: &Cmd, e: &Env, q: Option<Shot>, n: usize, seed: u64) -> Fan {
    if !cfg!(test) { return predict(s, c, e, q, n, seed); }
    let mut f = predict(s, c, e, q, n.min(16), seed);
    (f.falls, f.n) = (f.falls * n / f.n.max(1), n);
    f
}
/// 先読みを描画と別の流れで計算する。計算が遅いPCでも操作と画面は止まらない
pub struct Worker { tx: Sender<Job>, rx: Receiver<(usize, Fan, f64)>, busy: bool }
type Job = (usize, State, Cmd, Env, Option<Shot>, usize, u64);
impl Worker {
    pub fn new() -> Worker {
        let (tx, jobs) = channel::<Job>();
        let (done, rx) = channel();
        // Game が捨てられると tx が閉じ、この流れも終わる
        std::thread::spawn(move || for (k, s, c, e, q, n, seed) in jobs {
            let t = std::time::Instant::now();
            let f = forecast(&s, &c, &e, q, n, seed);
            if done.send((k, f, t.elapsed().as_secs_f64() * 1000.0)).is_err() { break; }
        });
        Worker { tx, rx, busy: false }
    }
}
impl Game {
    pub fn new(seed: u64) -> Game {
        let mut g = Game {
            screen: Screen::Boot, t: 0.0, st: State::new([0.0, 0.0], 0.0), env: Env::default(), gear: 1, hdg: 0.0, brace: false,
            torso: 0.0, torso_cmd: 0.0, aim: -0.02, plant: Plant::default(), world: World::pier(), cloud: Cloud::new(60_000),
            enemy: Enemy { id: 1, track: 0.5, post: 0.0, p: [-9.0, 186.0], v: [0.0; 2], down: false, broken: [false; 5], los: true, fire_at: 21.0, shots: 0 }, others: vec![], zones: vec![], ticks: 0, part: 3, weapon: 0, ammo: [14, 180, 4], reload: 0.0,
            sensor: Sensor::Fusion, log: vec![], hist: VecDeque::new(), snaps: VecDeque::new(), fans: Default::default(), events: vec![], squall: 0.0, slip: 0.0, ping_wait: 0.0, burnt: 0.0, fan_ix: 0, fan_n: 2048, impacts: vec![], p_hit: 0.0, sigma: 0.3,
            trail: VecDeque::new(), noise: 0.0, shake: 0.0, flash: 0.0, fall_t: None, fall_side: 1.0, recover: 0, recover_n: 0, cmdline: None, cmd_hist: vec![], reply: String::new(),
            boot: 0, boot_t: 0.0, hangar_row: 0, fix_row: 0, fix: [false; 8], leg: 0, loadout: [0, 1, 0, 0, 1], whatif: vec![], paused: false, ime: false, quit: false,
            health: [1.0; 2], gyro: 3, arm_l: true, carry: false, cargo_at: None, smoke: 0.0, track: 0.5, tide: 760.0, plays: vec![], used: [0; 3], falls: 0, hits: 0, home: false, kneel: 0.0,
            diag: false, blocks: false, slow: true, worker: None, fan_ms: 0.0, fitted: ([9; 5], 0), page: 0, help: false, menu: 0, seed: 1, save: Save::default(), m: MISSIONS[0], drill: false, clock: 0.0, late: 0.0, splits: [None; 3], dumped: false, result: None, mrng: Rng::new(seed ^ 991), arms: [true; 2], drops: None, flare: 0.0, ping: 0.0, jolt: 0.0, sway: [0.0; 2], ou: [0.0; 2], tut: None, tut_seen: false, tut_shot: false, notice: None, scored: false, headless: false, scan: true, brace_at: -9.0, was_brace: false, drift: [0.0; 2], hit_hist: VecDeque::new(), pend: None, p_unbraced: 0.0, reply_age: 0.0, seen: String::new(), sim_ms: 0.0, draw_ms: 0.0, bytes: 0, fps: 0.0, rollouts: 0,
            rng: Rng::new(seed), lrng: Rng::new(seed ^ 77), acc: 0.0, samp: 0.0,
        };
        g.say("OPS", Lv::Radio, "篝、桟橋Cは耐荷重20t。君は24tだ。浅瀬を回れ");
        g
    }
    pub fn say(&mut self, sys: &'static str, lv: Lv, m: impl Into<String>) { self.log.push(Log { t: self.t, sys, msg: tr(&m.into()).to_string(), lv }); }
    pub fn cmd(&self) -> Cmd {
        let e = wrap(self.hdg - self.st.yaw);
        let lim = if self.gear == 1 { 0.12 } else { 0.20 };
        let yr = (e * 0.8).clamp(-lim, lim);
        Cmd { speed: if self.brace { 0.0 } else { GEARS[self.gear].1 }, yaw_rate: if self.brace || e.abs() < 0.02 { 0.0 } else { yr }, brace: self.brace, aim: self.aim_yaw() }
    }
    pub fn aim_yaw(&self) -> f64 { self.st.yaw + self.torso }
    pub fn recoil(&self) -> V2 { let a = self.aim_yaw(); mul([a.sin(), a.cos()], -GUN_IMPULSE) }
    pub fn range(&self) -> f64 { len(sub(self.enemy.p, self.st.c)) }
    pub fn bearing(&self) -> f64 { let d = sub(self.enemy.p, self.st.c); d[0].atan2(d[1]) }
    pub fn down(&self) -> bool { self.st.mode == Mode::Down }
    pub fn cam(&self, fov: f32) -> Cam {
        let (mut roll, mut pitch, mut z) = (0.0f64, self.aim, 7.0f64);
        if self.st.mode == Mode::Walk {
            // 視点の上下動は歩容の位相から出る
            let ph = self.st.t / step_time(self.st.vcmd);
            z += 0.10 * (ph * std::f64::consts::PI).sin();
            let side = if self.st.stance == 0 { -1.0 } else { 1.0 };
            roll += side * 0.010 * (ph * std::f64::consts::PI).sin();
        }
        roll += 0.02 * self.st.body(sub(self.st.c, self.st.cop))[0].clamp(-2.0, 2.0) * 0.6;
        pitch += self.shake * 0.02 * (self.t * 61.0).sin();
        if let Some(f) = self.fall_t {
            let k = ((self.t - f) / 1.1).clamp(0.0, 1.0).powi(2);
            roll = self.fall_side * 1.28 * k;
            z = 7.0 - 5.2 * k;
            pitch -= 0.10 * k;
        }
        Cam { p: [self.st.c[0] as f32, self.st.c[1] as f32, z as f32], yaw: self.aim_yaw() as f32, pitch: pitch as f32, roll: roll as f32, fov }
    }
    /// 風もばらつきも無い場合の、これから踏む足跡
    pub fn plan(&self, n: usize) -> Vec<(V2, f64, usize)> {
        let mut s = self.st;
        let e = Env { gust: 0.0, rough: 0.0, ..self.env };
        let c = self.cmd();
        let mut r = Rng::new(1);
        let (mut out, mut k) = (vec![], s.steps);
        if s.mode != Mode::Walk && c.speed == 0.0 { return out; }
        for _ in 0..1600 {
            s.step(0.01, &c, &e, &mut r);
            if s.steps != k { k = s.steps; out.push((s.feet[s.stance], s.yaw, s.stance)); if out.len() == n { break; } }
        }
        out
    }

    pub fn update(&mut self, dt: f64) {
        if self.paused || self.ime { return; }
        // 命令を打つ間は時間を 1/4 にする(slow off で実時間)
        if self.drill && self.screen == Screen::Cockpit && !self.home { self.clock += dt; }
        let dt = if self.slowed() { dt * 0.25 } else { dt };
        // 命令行の返答は数秒で消す。古い返答は嘘になる
        if self.reply != self.seen { self.seen = self.reply.clone(); self.reply_age = 0.0; }
        self.reply_age += dt;
        if self.reply_age > 4.0 { self.reply.clear(); self.seen.clear(); }
        let t0 = std::time::Instant::now();
        self.boot_t += dt;
        if self.notice.as_ref().is_some_and(|n| self.boot_t > n.0) { self.notice = None; }
        if self.screen == Screen::Hangar { self.predict_hangar(); }
        if self.screen == Screen::Cockpit {
            self.acc += dt;
            while self.acc >= DT_SIM { self.acc -= DT_SIM; self.tick(DT_SIM); }
            let loss = (0.10 + 0.5 * self.noise + self.ms().fog).min(0.9) + if self.plant.active { 0.0 } else { 0.05 };
            let c = self.cam(1.2);
            if self.headless { if self.brace { self.solve_fire(); } return; }
            if self.plant.bus[2] && self.scan && !cfg!(test) { self.cloud.scan(&self.world, c.p, c.yaw, 0.72, 2880, self.t as f32, loss, &mut self.lrng); }
            if !self.down() { self.foresee(); }
            self.solve_fire();
            self.train();
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.sim_ms += (ms - self.sim_ms) * 0.1;
    }
    /// 4種類の未来を1種類ずつ順に計算する
    fn foresee(&mut self) {
        if let Some(w) = &mut self.worker {
            match w.rx.try_recv() { Ok((k, f, ms)) => { w.busy = false; self.foreseen(k, f, ms); } Err(_) if w.busy => return, Err(_) => {} }
        }
        let c = self.cmd();
        // 操作の荒さは1秒ほどで収まるので、5秒先までは平均して効かせる
        let env = Env { rough: self.roughness(0.4), mu: self.env.mu + self.ground(false).1 - self.ground(true).1, ..self.env };
        let shot = |d, braced| Some(Shot { delay: d, impulse: self.recoil(), count: 1, interval: 1.0, spread: 0.0, braced });
        let hit = { let d = sub(self.st.c, self.enemy.p); mul(d, HIT / RECOIL_LEVER / len(d).max(1.0)) };
        let k = self.fan_ix;
        let (c, q) = match k {
            3 => (c, Some(Shot { delay: 0.05, impulse: hit, count: 1, interval: 1.0, spread: 0.7, braced: false })),
            0 => (c, None),
            1 => (c, shot(0.05, false)),
            _ => (Cmd { speed: 0.0, yaw_rate: 0.0, brace: true, ..c }, shot(0.5, true)),
        };
        let job = (k, self.st, c, env, q, self.paths(), (self.t * 1000.0) as u64);
        self.fan_ix = (k + 1) % 4;
        if let Some(w) = &mut self.worker { w.busy = w.tx.send(job).is_ok(); return; }
        let t = std::time::Instant::now();
        let f = forecast(&job.1, &job.2, &job.3, job.4, job.5, job.6);
        self.foreseen(k, f, t.elapsed().as_secs_f64() * 1000.0);
    }
    fn foreseen(&mut self, k: usize, f: Fan, ms: f64) {
        self.rollouts += f.n as u64;
        self.fans[k] = f;
        self.fan_ms += (ms - self.fan_ms) * if self.fan_ms == 0.0 { 1.0 } else { 0.1 };
        // 遅いPCでは通り数を減らし、更新の間隔を保つ。減らした数は画面に出る
        if self.worker.is_some() {
            let n = if self.fan_ms > 70.0 && self.fan_n > 512 { self.fan_n / 2 } else if self.fan_ms < 25.0 && self.fan_n < 2048 { self.fan_n * 2 } else { self.fan_n };
            if n != self.fan_n { self.fan_ms *= n as f64 / self.fan_n as f64; self.fan_n = n; }
        }
        if k == 0 { self.judge(); }
    }
    /// 1秒あたりに先読みできる回数。画面の更新(30回)より速くは回さない
    pub fn fan_rate(&self) -> f64 { (1000.0 / self.fan_ms.max(1.0)).min(30.0) }
    /// 計算できる未来の数。センサの電源と姿勢計の数で決まる
    pub fn paths(&self) -> usize { if !self.plant.bus[2] { 64 } else if self.gyro < 3 { self.fan_n / 4 } else { self.fan_n } }
    /// 操作の直前の転倒率を控えておく。下がったら好判断として残す
    pub fn note(&mut self, what: impl Into<String>) {
        let p = self.fans[0].p();
        let old = self.pend.take().filter(|q| self.t - q.0 < 2.0).map_or(0.0, |q| q.2);
        self.pend = Some((self.t, what.into(), p.max(old)));
    }
    fn judge(&mut self) {
        let Some((t, what, a)) = self.pend.clone() else { return };
        let b = self.fans[0].p();
        if self.t - t > 4.0 { self.pend = None; }
        else if self.t - t > 0.2 && a - b > 0.30 && b < 0.10 {
            self.pend = None;
            self.praise(t, what, "転倒率", a, b);
        }
    }
    fn praise(&mut self, t: f64, what: String, kind: &'static str, a: f64, b: f64) {
        self.say("OPS", Lv::Good, t!("好判断 {0}  {1} {2}→{3}%", what, kind, format!("{:.0}", a * 100.0), format!("{:.0}", b * 100.0)));
        self.plays.push(Play { t, what, kind, a, b });
    }
    /// 命中しない・撃てない理由と、その直し方
    pub fn why_not(&self) -> Option<(String, &'static str)> {
        let e = &self.enemy;
        if self.weapon < 2 && !self.arms[self.weapon] { return Some((if self.weapon == 0 { "主砲 投棄済" } else { "機関砲 投棄済" }.into(), "発射不可")); }
        if self.weapon == 0 && self.down() { return Some((if self.fall_side > 0.0 { "右腕 下敷き" } else { "転倒中" }.into(), "発射不可")); }
        if self.weapon == 1 && !self.arm_l { return Some(("左腕 停止".into(), "[1] 主砲")); }
        if e.down { return Some(("行動停止".into(), "射撃不要")); }
        if e.broken[self.part] { return Some((t!("{0} 破損済", (PARTS[self.part].0)), "[Tab] 次の部位")); }
        if self.smoke > 0.0 && self.ping <= 0.0 { return Some(("発煙中".into(), "[F] 強測距なら見える")); }
        if !e.los { return Some(("遮蔽中".into(), "移動して射線を開く")); }
        let off = wrap(self.bearing() - self.aim_yaw());
        if (off * self.range()).abs() >= 12.0 {
            let need = wrap(self.bearing() - self.st.yaw);
            let fix = if need.abs() > 1.6 { if need > 0.0 { "[D] 機体ごと右へ" } else { "[A] 機体ごと左へ" } } else { "[T] 敵へ向ける" };
            return Some((t!("射線外 {0}°", format!("{:.0}", off.to_degrees().abs())), fix));
        }
        None
    }
    /// 敵へ砲を向ける。胴体で足りなければ機体の方位も変える
    pub fn face(&mut self) {
        let need = wrap(self.bearing() - self.st.yaw);
        self.torso_cmd = need.clamp(-1.6, 1.6);
        if need.abs() > 1.6 { self.hdg = self.st.yaw + need - need.signum() * 1.3; }
    }
    /// 任務の収支。金額は企画書の仮置き
    pub fn ledger(&self) -> Vec<(String, i32)> {
        let mut v = vec![];
        if self.carry { v.push(("回収報酬".into(), 2400)); }
        if self.carry && self.tide > 0.0 { v.push(("期限内の加算".into(), 600)); }
        for (i, (n, c)) in [("120mm弾", 90), ("30mm弾", 1), ("発煙弾", 40)].iter().enumerate() { if self.used[i] > 0 { v.push((t!("{0} x{1}", n, self.used[i]), -(self.used[i] as i32 * c))); } }
        if !self.arms[0] { v.push(("120mm砲 投棄".into(), -900)); }
        if !self.arms[1] { v.push(("30mm砲 投棄".into(), -250)); }
        if self.dumped && self.plant.fuel <= FUEL_KEEP { v.push(("燃料 投棄".into(), -((self.m.fuel - self.burnt - self.plant.fuel).max(0.0) * 400.0) as i32)); }
        v.push(("燃料".into(), -(self.burnt * 400.0) as i32));
        let had = self.drill;
        if self.health[1] < 0.9 && !had { v.push(("右膝 シリンダ".into(), -780)); }
        if self.health[0] < 0.9 { v.push(("左膝 シリンダ".into(), -780)); }
        if self.hits > 0 { v.push((t!("脚部 被弾 x{0}", self.hits), -240 * self.hits as i32)); }
        if self.plant.leak[1] > 0.0 && !had { v.push(("B系 配管".into(), -240)); }
        if self.noise > if had { 0.12 } else { 0.05 } { v.push(("頭部センサ".into(), -220)); }
        if !self.arm_l { v.push(("左腕 駆動部".into(), -420)); }
        if self.falls > 0 { v.push((t!("転倒の外板 x{0}", self.falls), -350 * self.falls as i32)); }
        v
    }
    pub fn total(&self) -> i32 { self.ledger().iter().map(|x| x.1).sum() }
    /// B系の作動油が尽きるまでの秒
    pub fn oil_left(&self) -> Option<f64> { let p = &self.plant; (p.leak[1] > 0.0 && !p.isolated[1]).then(|| p.reservoir[1] * 1.8 / p.leak[1]) }
    pub fn ms(&self) -> Mission { self.m }
    /// 帰路をどこまで来たか 0..1
    pub fn progress(&self) -> f64 { 1.0 - (len(self.st.c) - 9.0) / (self.m.dist - 9.0) }
    /// 次の敵を狙う
    pub fn next_target(&mut self) { if !self.others.is_empty() { let n = self.others.remove(0); self.others.push(std::mem::replace(&mut self.enemy, n)); } }
    /// 最も早く撃ってくる敵の (残り秒, 捕捉の度合い)
    pub fn threat(&self) -> (f64, f64) {
        self.others.iter().chain([&self.enemy]).filter(|e| !e.down && !e.broken[2]).map(|e| (e.fire_at - self.t, e.track)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((1e9, 0.0))
    }
    /// 足元と、数歩先の地面のうち最も悪いもの。(ばらつきの増分, 摩擦の減り)
    fn ground(&self, ahead: bool) -> (f64, f64) {
        let mut w = (0.0f64, 0.0f64);
        for k in 0..if ahead { 4 } else { 1 } {
            let p = add(self.st.c, mul(self.st.v, k as f64 * 0.8));
            for z in self.zones.iter().filter(|z| z.has(p)) {
                let (a, b) = match z.kind { Ground::Mud => (0.02, 0.12), Ground::Rubble => (0.07, 0.0), Ground::Weak => ((self.weight() - WEAK_T).max(0.0) * 0.06, 0.0) };
                w = (w.0.max(a), w.1.max(b));
            }
        }
        w
    }
    pub fn slowed(&self) -> bool { (self.cmdline.is_some() && self.slow) || self.drops.is_some() }
    fn set_cargo(&mut self, on: bool) { self.carry = on; self.weigh(); }
    /// いまの全備重量 [t]
    pub fn weight(&self) -> f64 { 24.0 - FUEL_MAX + self.plant.fuel - if self.arms[0] { 0.0 } else { 2.6 } - if self.arms[1] { 0.0 } else { 0.6 } + if self.carry { CARGO_T } else { 0.0 } }
    /// 重さと重心のずれを平衡計算へ渡す
    fn weigh(&mut self) {
        self.env.load = self.weight() / 24.0;
        // 容器は左腕で抱える。右腕の主砲は、それと釣り合う重りでもある
        let mut s = [0.0, 0.0];
        if self.carry { s = add(s, [-0.11 - self.slip, 0.06]); }
        if !self.arms[0] { s = add(s, [-0.05, -0.03]); }
        if !self.arms[1] { s = add(s, [0.03, 0.0]); }
        self.env.shift = s;
    }
    /// 捨てられる物: (名前, 軽くなる重さ, 失うもの)。捨てられないものは None
    pub fn droppable(&self, i: usize) -> Option<(&'static str, f64, &'static str)> {
        let f = (self.plant.fuel - FUEL_KEEP).max(0.0);
        match i {
            0 if self.arms[0] => Some(("120mm砲", 2.6, "主砲が撃てない")),
            1 if self.arms[1] => Some(("30mm機関砲", 0.6, "機関砲が撃てない")),
            2 if f > 0.05 => Some(("燃料", f, "約80秒ぶんだけ残す")),
            3 if self.carry => Some(("容器", CARGO_T, "回収報酬を失う")),
            _ => None,
        }
    }
    /// 投棄の選択を開く。捨てた後の転倒率を、いまの操作のまま計算して並べる
    pub fn open_drop(&mut self) {
        let (keep_arms, keep_carry, keep_fuel, env) = (self.arms, self.carry, self.plant.fuel, self.env);
        let mut p = [0.0; 4];
        for (i, q) in p.iter_mut().enumerate() {
            if self.droppable(i).is_none() { continue; }
            self.unload(i);
            *q = forecast(&self.st, &self.cmd(), &self.env, None, 1024, 5).p();
            (self.arms, self.carry, self.plant.fuel, self.env) = (keep_arms, keep_carry, keep_fuel, env);
        }
        self.drops = Some(p);
    }
    fn unload(&mut self, i: usize) {
        match i { 0 | 1 => self.arms[i] = false, 2 => self.plant.fuel = self.plant.fuel.min(FUEL_KEEP), _ => self.carry = false }
        self.weigh();
        self.env.rough = self.roughness(0.4);
    }
    pub fn jettison(&mut self, i: usize) {
        let Some((n, w, lost)) = self.droppable(i) else { return };
        self.note(t!("{0} を投棄した", n));
        self.dumped = true;
        if i == 3 { self.cargo_at = Some(self.st.c); }
        if i < 2 { self.plant.gun = i != 0 && self.plant.gun; }
        self.unload(i);
        self.say("ARM", Lv::Caution, t!("{0} 投棄  -{1}t  {2}", n, format!("{:.1}", w), lost));
    }
    pub fn set_lights(&mut self, on: bool) { self.plant.lights = on; self.say("PWR", Lv::Info, if on { "灯火 点灯" } else { "灯火 消灯。足元は見えにくい" }); }
    pub fn set_sensor(&mut self, s: Sensor) { self.sensor = s; self.plant.active = s != Sensor::Thermal; }
    /// 強い電波で測る。6秒だけよく当たるが、こちらの居場所も教える
    pub fn range_find(&mut self) { if self.ping_wait > 0.0 { self.reply = t!("強測距 充電中 {0}秒", format!("{:.0}", self.ping_wait)); } else if self.plant.bus[2] { self.ping = 6.0; self.ping_wait = 24.0; self.say("SNS", Lv::Caution, "強測距。6秒は精密、ただし見つかる"); } }
    /// 記録の区分。1 = 完全(荷物あり・転倒なし・投棄なし), 0 = 制限なし
    pub fn class(&self) -> usize { (self.carry && self.falls == 0 && !self.dumped) as usize }
    /// 比べる相手の記録。いまの区分が無ければ、もう一方
    pub fn rival(&self) -> Option<&Run> { let c = self.ms().label(); self.save.run(&c, self.class()).or_else(|| self.save.run(&c, 1 - self.class())) }
    /// 最後に通った区間での、記録との差 [秒]
    pub fn delta(&self) -> Option<(usize, f64)> { let r = self.rival()?; (0..3).rev().find_map(|i| self.splits[i].map(|s| (i + 1, s - r.splits[i]))) }
    /// 着いた時の記録。完全帰還は「制限なし」の記録にもなる
    pub fn stamp(&mut self) {
        if !self.drill || self.result.is_some() { return; }
        let (k, code) = (self.class(), self.ms().label());
        let old = self.save.run(&code, k).map(|r| r.time);
        let s = self.splits.map(|x| x.unwrap_or(self.clock));
        let mut new = false;
        for c in (0..=k).rev() { let u = self.save.record(Run { code: code.clone(), class: c, time: self.clock, splits: s }); if c == k { new = u; } }
        self.result = Some((k, new, old));
    }
    /// 操作の荒さを足す。足が宙にある時の操作ほど乱れる
    pub fn jerk(&mut self, base: f64, air: f64) {
        if self.st.mode != Mode::Walk { return; }
        let ph = (self.st.t / step_time(self.st.vcmd)).clamp(0.0, 1.0);
        self.jolt = (self.jolt + base + air * (ph * std::f64::consts::PI).sin()).min(2.0);
    }
    /// 着地点のばらつき [m]。k は操作の荒さの効かせ方
    fn roughness(&self, k: f64) -> f64 {
        let m = self.ms();
        0.10 + self.ground(k < 1.0).0 + if self.plant.lights { 0.0 } else { 0.03 } + if self.plant.active && self.plant.bus[2] { 0.0 } else { 0.03 } + 0.09 * self.jolt * k + if m.deck > 0.0 && self.weight() > m.deck { 0.06 * (self.weight() - m.deck) } else { 0.0 }
    }
    /// 見つかりやすさの内訳: 熱, 灯火, 測距, 動き, 発砲
    pub fn exposure(&self) -> [f64; 5] {
        let p = &self.plant;
        [if p.radiator { 0.26 } else { 0.08 }, if p.lights { 0.14 } else { 0.0 }, (if p.active && p.bus[2] { 0.12 } else { 0.0 }) + if self.ping > 0.0 { 0.35 } else { 0.0 }, 0.06 * self.st.speed().abs(), self.flare]
    }
    fn wobble(&mut self, dt: f64) {
        // 歩くと砲口は足取りに合わせて振れ、風と荒い操作で不規則に揺れる
        let v = self.st.speed().abs();
        let still = self.st.braced();
        let ph = if self.st.mode == Mode::Walk { (self.st.t / step_time(self.st.vcmd)).min(1.0) } else { 0.0 };
        let a = if still { 0.0 } else { 1.1 * v };
        let sd = if still { 0.25 } else { 0.5 + 0.25 * v + self.env.gust + 2.0 * self.jolt };
        let q = (2.0 * dt / 0.5f64).sqrt() * sd;
        for i in 0..2 { self.ou[i] += -self.ou[i] * dt / 0.5 + q * self.mrng.n(); }
        let side = if self.st.stance == 0 { -1.0 } else { 1.0 };
        let pi = std::f64::consts::PI;
        self.sway = [a * side * (ph * pi).sin() + self.ou[0], 0.55 * a * (2.0 * ph * pi).sin() + 0.6 * self.ou[1]];
    }
    /// 帰路の場面: 傷んだ脚で容器を抱え、期限までに艀へ戻る。条件は任務ごとに違う
    pub fn set_mission(&mut self, m: Mission) {
        self.m = m;
        self.drill = true;
        self.events = m.events();
        if m.seed > 0 { self.world = World::yard(&mut Rng::new(m.seed as u64 * 31 + m.draw as u64)); self.zones = m.zones(); }
        self.st = State::new([0.0, m.dist], std::f64::consts::PI);
        self.hdg = std::f64::consts::PI;
        self.t = 868.0;
        self.health[1] = HURT;
        self.noise = 0.10;
        self.ammo = [9, 180, m.smoke];
        self.used = [0; 3];
        self.plant.leak[1] = 1.8;
        self.plant.reservoir[1] = 54.0;
        self.plant.press[1] = 28.0;
        self.plant.knee = [96.0, 101.0];
        self.plant.oil = 92.0;
        self.plant.fuel = m.fuel;
        self.env.gust = m.gust;
        self.env.mu = m.mu;
        self.enemy.p = if m.ahead { [5.0, 45.0] } else { [-5.0, m.dist + 118.0] };
        self.enemy.track = 0.5;
        self.enemy.broken[3] = !m.ahead;
        self.enemy.down = m.foes == 0;
        self.enemy.shots = 1;
        self.enemy.fire_at = self.t + if m.ahead { 20.0 } else { 16.0 };
        self.part = if m.ahead { 2 } else { 4 };
        self.others = (1..m.foes).map(|i| { let s = if i % 2 == 1 { 1.0 } else { -1.0 }; Enemy { id: i as usize + 1, track: 0.4, post: s * 11.0, p: [s * 11.0, m.dist + 118.0 + 14.0 * i as f64], v: [0.0; 2], down: false, broken: [false, false, false, true, false], los: true, fire_at: self.t + 16.0 + i as f64 * m.reload / m.foes as f64, shots: 1 } }).collect();
        self.tide = m.tide;
        self.set_cargo(true);
        self.gear = 2;
        self.log.clear();
        self.say("ARM", Lv::Good, "容器 1.8t 把持。艀まで帰る");
        self.say("OPS", Lv::Radio, m.hint);
    }
    /// 訓練を始める。敵は撃たず、潮も満ちない
    pub fn set_training(&mut self) {
        self.tut = Some(0);
        self.enemy.p = [28.0, 120.0];
        self.log.clear();
        self.say("OPS", Lv::Radio, "訓練だ。敵は撃ってこない。落ち着いてやれ");
    }
    pub fn tut_enter(&mut self, n: usize) {
        self.tut = Some(n);
        self.tut_seen = false;
        self.tut_shot = false;
        if n == 2 { self.health[1] = HURT; self.gear = 3; self.brace = false; self.say("OPS", Lv::Radio, "訓練用に右膝を弱くした。速歩から上は危ない"); }
        if n == 3 { self.gear = 1; }
        if n == 4 { self.brace = false; self.gear = 3; }
        if n == 5 && !self.down() { self.brace = false; let j = self.st.world([150e3, 0.0]); self.st.impulse(j, 1.0, &self.env); self.say("OPS", Lv::Radio, "横から押して倒した。起こしてみろ"); }
    }
    /// 手順の達成を見て、次へ進める
    fn train(&mut self) {
        let Some(n) = self.tut else { return };
        let v = self.st.speed().abs();
        let p = self.fans[0].p();
        let done = match n {
            0 => self.gear >= 3 && v > 2.2,
            1 => v < 0.35 && self.st.mode != Mode::Walk && self.st.steps > 0,
            2 => { if p > 0.5 { self.tut_seen = true; } if self.down() { self.stand_up(); self.gear = 3; self.gyro = 3; self.falls = 0; self.tut_seen = false; } self.tut_seen && p < 0.05 && self.gear <= 3 }
            3 => self.tut_shot,
            4 => !self.plant.lights,
            5 => self.falls > 0 && !self.down(),
            _ => false,
        };
        if done { self.tut_enter(n + 1); }
    }
    /// 得点。帰ることが中心で、急いだ分と稼いだ分が上に積まれる。好判断は点にしない(危険を自作して稼げるため)
    pub fn score(&self) -> Vec<(&'static str, i32)> {
        let won = self.kneel > 0.0;
        let on = |v: f64| if won { v as i32 } else { 0 };
        vec![("帰還", on((3000.0 - 60.0 * self.late).max(500.0))), ("残り時間", on({ let r = self.tide / self.m.tide; (r * 2500.0).clamp(0.0, 1000.0) + (r - 0.4).max(0.0) * 1000.0 })), ("収支", on({ let t = self.total() as f64; (t - 1200.0).clamp(0.0, 1500.0) / 1.5 + (t - 2700.0).clamp(0.0, 300.0) })), ("転倒", -500 * self.falls.min(3) as i32)]
    }
    pub fn points(&self) -> i32 { self.score().iter().map(|x| x.1).sum::<i32>().max(0) }
    pub fn rank(&self) -> char { rank_of(self.points()) }
    /// 任務中の転倒率の山を n 区間で(0 安全, 1 注意, 2 危険)
    pub fn risk(&self, n: usize) -> Vec<u8> {
        let m = self.hist.len().max(1);
        (0..n).map(|i| { let p = self.hist.iter().skip(i * m / n).take((m / n).max(1)).map(|s| s.p_fall).fold(0.0, f64::max); if p > 0.5 { 2 } else if p > 0.05 { 1 } else { 0 } }).collect()
    }
    /// 貼り付けて共有できる結果カード。絵文字の列は転倒率の山
    pub fn card(&self) -> String {
        let bar: String = self.risk(12).iter().map(|k| ['🟩', '🟨', '🟥'][*k as usize]).collect();
        let head = if self.kneel > 0.0 { "帰還" } else { "未帰還" };
        let mut s = t!("STEEL IGNITION / {0} {1}\n{2}  評価 {3}  {4}点\n{5}\n", (self.ms().label()), (self.ms().name), head, self.rank(), self.points(), bar);
        if self.drill { s += &format!("TIME {}:{:05.2}  {}\n", (self.clock / 60.0) as i32, self.clock % 60.0, ["制限なし", "完全帰還"][self.class()]); }
        s += &t!("残り {0}秒  収支 {1}  転倒 {2}回\n", format!("{:.0}", self.tide), format!("{:+}", self.total()), self.falls);
        if let Some(p) = self.plays.iter().max_by(|a, b| (a.a - a.b).total_cmp(&(b.a - b.b))) { s += &t!("好判断: {0}  {1} {2}%→{3}%\n", p.what, p.kind, format!("{:.0}", p.a * 100.0), format!("{:.0}", p.b * 100.0)); }
        s + "#STEELIGNITION"
    }
    pub fn tell(&mut self, s: impl Into<String>) { self.notice = Some((self.boot_t + 3.0, s.into())); }
    fn solve_fire(&mut self) {
        // 散布: 砲の固有値 + 機体の揺れ + 砲身の熱だれ
        let v = self.st.speed().abs();
        let mil = 0.7 + 0.12 * v + if self.plant.active { 0.0 } else { 0.6 } + 0.010 * (self.plant.barrel - 40.0).max(0.0) + if self.st.braced() { -0.25 } else { 0.0 };
        let mil = if self.ping > 0.0 { mil * 0.55 } else { mil };
        self.sigma = mil * self.range() / 1000.0;
        let off = wrap(self.bearing() - self.aim_yaw()) * self.range();
        let (_, px, py, pr) = PARTS[self.part];
        // 照準は追尾装置が部位へ寄せる。旋回の残差だけが外れになる
        let bias = if off.abs() < 12.0 { 0.0 } else { off };
        // 揺れは平均されない。撃った瞬間の揺れが、そのまま外れになる
        let k = self.range() / 1000.0;
        let (ox, oy) = (px + bias + self.sway[0] * k, py + self.sway[1] * k);
        self.impacts = (0..512).map(|_| [ox + self.lrng.n() * self.sigma, oy + self.lrng.n() * self.sigma]).collect();
        let blocked = self.why_not().is_some();
        self.p_hit = if blocked { 0.0 } else { self.impacts.iter().filter(|q| len(sub(**q, [px, py])) < pr).count() as f64 / 512.0 };
        if self.hit_hist.len() >= 300 { self.hit_hist.pop_front(); }
        self.hit_hist.push_back(if blocked { f32::NAN } else { self.p_hit as f32 });
    }

    /// 重心の偏り。荷の重さと、反動や風で押された分(機体座標、m)
    pub fn bias(&self) -> V2 { [self.env.shift[0] + self.drift[0] / OMEGA, self.env.shift[1] + self.drift[1] / OMEGA] }

    fn tick(&mut self, dt: f64) {
        self.t += dt;
        if self.brace != self.was_brace { self.was_brace = self.brace; self.brace_at = self.t; }
        let v = self.st.body(self.st.v);
        for (i, e) in [v[0], v[1] - self.st.vcmd].into_iter().enumerate() { self.drift[i] += (e - self.drift[i]) * dt / 0.8; }
        let c = self.cmd();
        let was = self.st.mode;
        self.st.step(dt, &c, &self.env, &mut self.rng);
        if was != Mode::Down && self.st.mode == Mode::Down {
            self.fall_t = Some(self.t);
            let b = self.st.body(self.st.v);
            self.fall_side = if b[0] >= 0.0 { 1.0 } else { -1.0 };
            self.recover = 0;
            self.falls += 1;
            self.gyro = 2;
            if self.carry { self.cargo_at = Some(self.st.c); }
            self.recover_n = 0;
            self.noise = 0.35;
            self.gear = 1;
            self.brace = false;
            self.say("BAL", Lv::Warn, "転倒。支えられる足場がない");
            if !self.headless { self.make_whatif(); }
        }
        // B系は腰の旋回も受け持つ。隔離すると砲が回らない
        let lim = if self.plant.isolated[1] { 0.18 } else { 0.55 } * dt;
        self.torso += (self.torso_cmd - self.torso).clamp(-lim, lim);
        let v = self.st.speed();
        let work = 180.0 * len(sub(self.st.c, self.st.cop)).max(0.0) * (self.st.mode == Mode::Walk) as i32 as f64;
        self.plant.step(dt, v, work, self.health, self.env.load);
        self.weigh();
        self.wobble(dt);
        self.jolt *= 1.0 - dt / 1.2;
        self.env.rough = self.roughness(1.0);
        self.flare = (self.flare - dt * 0.05).max(0.0);
        self.ping = (self.ping - dt).max(0.0);
        for k in 0..2 { self.env.knee[k] = self.health[k] * self.plant.strength(k); }
        if self.tut.is_none() && !self.home { if self.tide <= 0.0 { self.late += dt; } self.tide = (self.tide - dt).max(0.0); }
        self.smoke = (self.smoke - dt).max(0.0);
        // 潮と嵐: 最後の2分で足元が滑り、風が強まる
        let late = (1.0 - self.tide / 120.0).clamp(0.0, 1.0);
        self.env.mu = (self.ms().mu - 0.10 * late - self.ground(false).1).max(0.16);
        self.squall = (self.squall - dt).max(0.0);
        self.env.gust = self.ms().gust + 0.12 * late + if self.squall > 0.0 { 0.14 } else { 0.0 };
        self.ping_wait = (self.ping_wait - dt).max(0.0);
        self.burnt += self.plant.supply * BURN * dt;
        // 帰路は荷を捨てても着ける(報酬は出ない)
        self.home = self.home || ((self.carry || self.drill) && len(self.st.c) < 9.0 && !self.down());
        if self.drill {
            let done = self.progress();
            for i in 0..3 { if self.splits[i].is_none() && done >= (i + 1) as f64 * 0.25 { self.splits[i] = Some(self.clock); } }
        }
        self.reload = (self.reload - dt).max(0.0);
        self.shake *= 1.0 - 3.0 * dt;
        self.flash = (self.flash - dt * 4.0).max(0.0);
        self.ticks += 1;
        // 照準中の敵も含め、全機を同じ規則で動かす
        for i in 0..=self.others.len() {
            if i > 0 { std::mem::swap(&mut self.enemy, &mut self.others[i - 1]); }
            self.enemy_ai(dt);
            if i > 0 { std::mem::swap(&mut self.enemy, &mut self.others[i - 1]); }
        }
        self.track = self.enemy.track;
        self.contact();
        self.samp += dt;
        if self.samp >= 0.1 {
            self.samp = 0.0;
            let s = Sample { t: self.t, margin: self.st.margin(&self.env), p_fall: if self.down() { 1.0 } else { self.fans[0].p() }, speed: v, vcmd: c.speed, knee: self.plant.knee[1], load: self.plant.demand };
            self.hist.push_back(s);
            if self.hist.len() > 900 { self.hist.pop_front(); }
            self.trail.push_back(self.st.c);
            if self.trail.len() > 300 { self.trail.pop_front(); }
            if !self.down() {
                self.snaps.push_back(Snap { t: self.t, st: self.st, cmd: c, env: self.env });
                if self.snaps.len() > 80 { self.snaps.pop_front(); }
            }
        }
    }
    /// 建物や荷に当たったら止まる。勢いが残っていれば倒れることもある
    fn contact(&mut self) {
        // 途中の出来事
        if let (true, Some(&(at, ev))) = (self.drill, self.events.first()) {
            if self.progress() >= at {
                self.events.remove(0);
                let s = match ev {
                    Incident::LeakA => { self.plant.leak[0] = 1.1; self.plant.reservoir[0] = self.plant.reservoir[0].min(62.0); "A系にも漏れ。左脚の力が落ちていく" }
                    Incident::Gyro => { self.gyro -= 1; "姿勢計1基 停止。先読みが粗くなる" }
                    Incident::Squall => { self.squall = 14.0; "突風が来る。14秒" }
                    Incident::Ambush => {
                        let id = self.others.len() + 2;
                        let y = self.st.c[1] + 105.0;
                        self.others.push(Enemy { id, track: 0.2, post: 12.0, p: [14.0, y], v: [0.0; 2], down: false, broken: [false, false, false, true, false], los: true, fire_at: self.t + 12.0, shots: 1 });
                        "後方に新しい反応。もう1機いる"
                    }
                    Incident::Shift => { self.slip = if self.carry { 0.10 } else { 0.0 }; "容器がずれた。左へ傾く" }
                };
                self.say("EVT", Lv::Warn, s);
                self.shake = 0.6;
            }
        }
        let c = self.st.c;
        let hit = self.world.blocks.iter().any(|b| b.hi[2] > 2.0 && b.lo[2] < 6.0 && c[0] > b.lo[0] as f64 - 1.4 && c[0] < b.hi[0] as f64 + 1.4 && c[1] > b.lo[1] as f64 - 1.4 && c[1] < b.hi[1] as f64 + 1.4);
        if hit && self.gear != 0 && self.st.speed() > 0.2 { self.st.v = mul(self.st.v, -0.25); self.gear = 1; self.shake = 1.0; self.say("NAV", Lv::Caution, "障害物に接触。後進か旋回で離れる"); }
    }
    fn enemy_ai(&mut self, dt: f64) {
        let shown: f64 = self.exposure().iter().sum();
        let e = &mut self.enemy;
        if e.down || self.tut.is_some() { e.fire_at = self.t + 60.0; e.los = true; return; }
        let hurt = e.broken[3] as i32 + e.broken[4] as i32;
        let m = self.m;
        let sp = [1.8, 0.7, 0.0][hurt as usize];
        let want = if m.ahead { [5.0 + 3.0 * (self.t * 0.2).sin(), 45.0] } else { [-7.0 + e.post + 11.0 * (self.t * 0.11).sin(), self.st.c[1] + 120.0] };
        let d = sub(want, e.p);
        let l = len(d).max(0.1);
        let goal = mul(d, sp * (l / 4.0).min(1.0) / l);
        e.v = add(e.v, mul(sub(goal, e.v), dt * 0.8));
        e.p = add(e.p, mul(e.v, dt));
        if self.ticks % 10 == 0 { e.los = self.world.visible([self.st.c[0] as f32, self.st.c[1] as f32, 7.0], [e.p[0] as f32, e.p[1] as f32, 4.0]); }
        // 捕捉: 熱(放熱器)と動きで見つかる。煙と遮蔽で外れる
        let see = e.los && self.smoke <= 0.0;
        let v = self.st.speed().abs();
        let goal = if see { 0.10 + m.seen + shown } else { 0.0 };
        e.track = (e.track + (goal - e.track).clamp(-0.45 * dt, 0.12 * dt)).clamp(0.0, 1.0);
        if self.t <= e.fire_at - AIM || e.broken[2] { return; }
        if e.track < LOCK {
            // 捉えていなければ狙えない。狙いは最初からやり直しになる
            e.fire_at = self.t + AIM;
            // 煙や放熱器の操作が効いた瞬間だけ記録する
            if e.shots < 100 { e.shots += 100; let b = e.track; let w = if self.smoke > 0.0 { "発煙で照準を外した" } else if !self.plant.radiator { "熱を隠してやり過ごした" } else { "遮蔽に入った" }; self.praise(self.t, w.into(), "敵の捕捉", 0.75, b); }
            return;
        }
        if self.t <= e.fire_at { return; }
        let e = &mut self.enemy;
        e.shots = e.shots % 100 + 1;
        let slow = e.broken[3] || e.broken[4];
        let wait = if self.drill { m.reload } else if slow { 24.0 } else { 16.0 };
        e.fire_at = self.t + wait;
        let (n, from, lock) = (e.shots, e.p, e.track);
        self.shake = 1.0;
        // 遅いほど、よく捉えられているほど当たる
        let hit = n == 1 || self.mrng.u() < (lock - 0.30) * (1.7 - 0.16 * v);
        if !hit { self.say("SNS", Lv::Caution, t!("至近弾。再装填 {0}秒、今のうちに動ける", format!("{:.0}", wait))); return; }
        let d = sub(self.st.c, from);
        let j = mul(d, HIT / len(d).max(1.0));
        self.st.impulse(j, 1.0, &self.env);
        if self.health[1] > 0.9 {
            self.health[1] = HURT;
            self.plant.leak[1] = 1.8;
            self.noise = self.noise.max(0.10);
            self.say("DMG", Lv::Warn, "右膝 貫通。シリンダ2本中1本喪失");
            self.say("HYD", Lv::Caution, "B系 漏れ 1.8 L/s。隔離は iso b");
            self.say("OPS", Lv::Radio, "篝、右膝をやられたな。速歩から上は使うな");
        } else if self.arm_l && !self.carry { self.arm_l = false; self.say("DMG", Lv::Warn, "左腕 駆動部 停止。30mm 使用不可"); }
        else if self.health[0] > 0.9 { self.health[0] = 0.70; self.say("DMG", Lv::Warn, "左膝 被弾。脚の力が落ちた"); }
        else if self.drill && self.health[0] > 0.45 { let k = (self.health[0] > self.health[1]) as usize ^ 1; self.health[k] -= 0.12; self.hits += 1; self.say("DMG", Lv::Warn, "脚部 被弾。脚の力がさらに落ちた"); }
        else { self.noise = (self.noise + 0.15).min(0.6); self.say("DMG", Lv::Warn, "頭部 被弾。測距の欠落が増えた"); }
    }
    pub fn fire(&mut self) {
        if self.down() { self.reply = "転倒中は撃てません".into(); return; }
        if self.weapon < 2 && !self.arms[self.weapon] { self.reply = "その武器は投棄した".into(); return; }
        if !self.plant.bus[1] { self.reply = "火器バスが切れています: bus b on".into(); return; }
        if self.reload > 0.0 { self.reply = t!("装填中 あと{0}秒", format!("{:.1}", self.reload)); return; }
        let w = self.weapon;
        if w == 1 && !self.arm_l { self.reply = "左腕は使えません".into(); return; }
        let use_n = [1, 10, 1][w].min(self.ammo[w]);
        if use_n == 0 { self.reply = "弾切れ".into(); return; }
        self.ammo[w] -= use_n;
        self.used[w] += use_n;
        self.reload = [6.0, 1.2, 3.0][w];
        if w == 2 { self.smoke = 14.0; self.say("WPN", Lv::Info, "発煙弾 展開。14秒間、双方の照準を遮る"); return; }
        if w == 0 && self.st.braced() && self.p_unbraced > 0.20 && self.fans[1].p() < 0.05 { let (a, b) = (self.p_unbraced, self.fans[1].p()); self.p_unbraced = 0.0; self.praise(self.t, "構えてから撃った".into(), "転倒率", a, b); }
        let j = if w == 0 { self.recoil() } else { mul(self.recoil(), 0.09) };
        self.st.impulse(j, RECOIL_LEVER, &self.env);
        self.plant.barrel += [38.0, 9.0][w];
        self.shake = [1.6, 0.4][w];
        self.flare = [0.45, 0.25][w];
        self.flash = 1.0;
        if self.st.braced() { self.tut_shot = true; }
        let hit = self.mrng.u() < self.p_hit && self.enemy.los;
        let name = PARTS[self.part].0;
        if w == 0 && hit {
            self.enemy.broken[self.part] = true;
            self.say("FCS", Lv::Good, t!("命中 {0} 貫通{1}", name, (["。停止", "。目を潰した", "。もう撃てない", "。旋回と装填が遅くなる", "。旋回と装填が遅くなる"][self.part])));
            if self.enemy.broken[0] || (self.enemy.broken[3] && self.enemy.broken[4]) { self.enemy.down = true; self.say("FCS", Lv::Good, "番犬 行動停止"); }
        } else if w == 1 && hit { self.enemy.track = (self.enemy.track - 0.35).max(0.0); self.say("FCS", Lv::Good, "機関砲 命中。敵の照準が乱れた"); }
        else { self.say("FCS", Lv::Info, if hit { "命中 効果なし" } else { "外れ" }.to_string()); }
    }
    pub fn set_brace(&mut self, on: bool) {
        if on { self.p_unbraced = self.fans[1].p(); self.note("踏ん張った"); self.gear = 1; }
        self.brace = on;
    }
    pub fn stand_up(&mut self) {
        let c = self.st.c;
        let yaw = self.st.yaw;
        self.st = State::new(c, yaw);
        self.fall_t = None;
        self.noise = self.noise.max(0.12);
        // 容器はその場に残る。grab で抱え直す
        if self.cargo_at.is_some() { self.set_cargo(false); }
        self.hdg = yaw;
        self.snaps.clear();
        self.say("BAL", Lv::Good, "起立。姿勢制御 復帰");
    }
    /// 転倒の数秒前に戻り、別の操作をした場合の転倒確率を計算し直す
    fn make_whatif(&mut self) {
        let Some(last) = self.snaps.back() else { return };
        let at = last.t - 3.0;
        let Some(s) = self.snaps.iter().find(|s| s.t >= at).copied() else { return };
        let r = |c: Cmd| forecast(&s.st, &c, &s.env, None, 4000, 11).p();
        let mk = |v: f64, brace| Cmd { speed: v, brace, ..s.cmd };
        self.whatif = vec![("実際の操作を続ける", r(s.cmd)), ("速歩(4.0)へ減速", r(mk(4.0, false))), ("巡航(3.2)へ減速", r(mk(3.2, false))), ("停止する", r(mk(0.0, false))), ("踏ん張る [B]", r(mk(0.0, true)))];
    }
    pub fn mass(&self) -> f64 {
        const M: [[f64; 3]; 5] = [[2.6, 1.4, 0.0], [0.3, 0.6, 1.2], [0.0, 0.7, 1.5], [0.0, 1.8, 3.6], [0.8, 1.6, 2.4]];
        18.9 + (0..5).map(|i| M[i][self.loadout[i]]).sum::<f64>()
    }
    pub fn gun(&self) -> f64 { [30.0, 14.0, 0.0][self.loadout[0]] }
    fn predict_hangar(&mut self) {
        // 装備を替えた時だけ計算する
        if self.fitted.0 != self.loadout { self.fitted = (self.loadout, 3); }
        if self.fitted.1 == 0 { return; }
        self.fitted.1 -= 1;
        let t0 = std::time::Instant::now();
        let env = Env { knee: [1.0, 0.60], load: self.mass() / 24.0, ..Env::default() };
        let i = self.fan_ix;
        let (v, br) = [(3.2, false), (4.0, false), (0.0, true)][i];
        let mut s = State::new([0.0; 2], 0.0);
        let c = Cmd { speed: v, yaw_rate: 0.0, brace: br, aim: std::f64::consts::FRAC_PI_2 };
        for _ in 0..600 { s.step(0.01, &c, &env, &mut self.rng); }
        self.fans[i] = forecast(&s, &c, &env, Some(Shot { delay: 0.1, impulse: [-self.gun() * 1000.0, 0.0], count: 1, interval: 1.0, spread: 1.0, braced: false }), self.fan_n, 5);
        self.fan_ix = (i + 1) % 3;
        self.fan_ms = t0.elapsed().as_secs_f64() * 1000.0;
    }
    /// いま最も重い警告と、その対処
    pub fn caution(&self) -> Option<(Lv, String)> {
        let p = &self.plant;
        let f = self.fans[0].p();
        if self.down() { return Some((Lv::Warn, "転倒 DOWN   起立手順を実行".into())); }
        if f > 0.20 { return Some((Lv::Warn, t!("このままでは転倒 {0}%   減速 [S] / 踏ん張り [B]", format!("{:.0}", f * 100.0)))); }
        if p.fuel <= 0.0 { return Some((Lv::Warn, t!("燃料切れ  蓄電で残り{0}秒", format!("{:.0}", p.battery * 1000.0 / p.demand.max(1.0))))); }
        if self.ms().deck > 0.0 && self.weight() > self.ms().deck { return Some((Lv::Caution, t!("床の限界 {0}t を超過 {1}t   [J] 投棄", format!("{:.0}", self.ms().deck), format!("{:.1}", self.weight())))); }
        if p.battery < 6.0 { return Some((Lv::Warn, "蓄電 残少   bus d off".into())); }
        if self.home { return Some((Lv::Good, if self.st.speed().abs() < 0.3 { "艀に着いた   [K] 膝をつき、主機を止める".into() } else { "艀に着いた   [X] 停止".into() })); }
        if self.st.mode == Mode::Brace && self.st.off_axis(self.aim_yaw()) > 0.6 { return Some((Lv::Caution, "構えと射線がずれている   [B] を2回で踏み直し".into())); }
        if let Some(s) = self.oil_left() { return Some((Lv::Caution, t!("油圧B系 漏れ 空まで{0}秒   [I] 隔離(右脚の力85%)", format!("{:.0}", s)))); }
        if p.knee[1] > 105.0 { return Some((Lv::Caution, "右膝 過熱   減速 [S]".into())); }
        if f > 0.03 { return Some((Lv::Caution, t!("姿勢余裕 低下  転倒 {0}%", format!("{:.0}", f * 100.0)))); }
        None
    }

    pub fn exec(&mut self, line: &str) {
        let a: Vec<&str> = line.split_whitespace().collect();
        self.reply = match a.as_slice() {
            ["gear", n] | ["throttle", n] => match n.parse::<usize>() { Ok(k) if k < 6 => { self.jerk(0.25, 0.9); self.gear = k; self.brace = false; t!("速度段 {0} を指令", (GEARS[k].0)) } _ => "gear 0-5".into() },
            ["hdg", n] => match n.parse::<f64>() { Ok(d) if d.is_finite() => { self.jerk(0.25, 0.4); self.hdg = d.to_radians(); t!("方位 {0} を指令", format!("{:03.0}", d)) } _ => "hdg 000-359".into() },
            ["stance", s] => { self.set_brace(*s == "brace"); t!("構え {0}", s) }
            ["grab"] => match self.cargo_at { Some(p) if len(sub(p, self.st.c)) < 6.0 => { self.cargo_at = None; self.set_cargo(true); "容器 把持".into() } _ => "近くに容器がありません".into() },
            ["drop"] => { if self.carry { self.cargo_at = Some(self.st.c); self.set_cargo(false); } "容器を降ろした".into() }
            ["slow", s] => { self.slow = *s == "on"; t!("命令中の減速 {0}", s) }
            ["rad", s] => { self.plant.radiator = *s == "open"; t!("放熱器 {0}", s) }
            ["iso", s] => { let Some(k) = ["a", "b"].iter().position(|x| x == s) else { self.reply = "iso a|b".into(); return; }; self.note("系統を隔離"); self.plant.isolated[k] ^= true; t!("油圧{0}系 {1}", (["A", "B"][k]), (if self.plant.isolated[k] { "隔離。漏れ停止、脚力85% 腰の旋回が遅い" } else { "復帰" })) }
            ["bus", b, s] => match "abcd".find(*b) { Some(k) if b.len() == 1 => { self.plant.bus[k] = *s == "on"; t!("バス{0} {1}", b.to_uppercase(), s) } _ => "bus a|b|c|d on|off".into() },
            ["light", s] => { self.set_lights(*s == "on"); t!("灯火 {0}", s) }
            ["boost", s] => { self.plant.boost = *s == "on"; t!("脚への電力 {0}", s) }
            ["ping"] => { self.range_find(); "強測距".into() }
            ["dump", s] => match ["gun", "mg", "fuel", "cargo"].iter().position(|x| x == s) { Some(i) if self.droppable(i).is_some() => { self.jettison(i); t!("投棄 {0}", s) } _ => "dump gun|mg|fuel|cargo".into() },
            ["sensor", s] => { self.set_sensor(match *s { "ir" => Sensor::Thermal, "lidar" => Sensor::Lidar, _ => Sensor::Fusion }); t!("センサ {0}", s) }
            ["fire"] => { self.fire(); self.reply.clone() }
            ["push", n] => { let k = n.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(30.0).clamp(-200.0, 200.0) * 1000.0; let j = self.st.world([k, 0.0]); self.st.impulse(j, 1.0, &self.env); t!("試験: 横から {0} kN·s", format!("{:.0}", k / 1000.0)) }
            ["help"] => "gear hdg stance rad iso bus sensor fire ping dump light boost grab drop slow".into(),
            [] => String::new(),
            _ => t!("不明な命令: {0}   help で一覧", line),
        };
        if !line.trim().is_empty() { self.cmd_hist.push(line.into()); }
    }
    pub const WORDS: [&'static str; 29] = ["boost off", "boost on", "bus a off", "bus b off", "bus c off", "bus d off", "drop", "dump cargo", "dump fuel", "dump gun", "dump mg", "fire", "gear 3", "grab", "hdg 000", "help", "iso b", "light off", "light on", "ping", "push 60", "rad close", "rad open", "sensor fusion", "sensor ir", "sensor lidar", "slow off", "slow on", "stance brace"];
    pub fn complete(s: &str) -> Vec<&'static str> { Self::WORDS.iter().filter(|w| w.starts_with(s) && !s.is_empty()).copied().collect() }
}

