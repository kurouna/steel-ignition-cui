//! 遊んでいる1本。規則(Run)に、記録係・先読み・測距・訓練を付けて進める。
use crate::i18n;
use si_game::{action::*, forecast::*, profile::*, recorder::*, run::*, score, tables::*, training::*, Msg};
use si_render::Cam;
use si_sim::{balance::*, lidar::Cloud, Rng};
use std::f64::consts::PI;

/// どこから始めた1本か。終わった後の行き先と、記録に残すかが変わる
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Solo, Contract, Training, Example }

pub struct Session {
    pub kind: Kind,
    pub run: Run,
    pub kit: Option<Kit>,
    pub rec: Recorder,
    pub ahead: Foresight,
    pub training: Option<Training>,
    pub cloud: Cloud,
    /// 測距を動かすか。早送りの間は止める
    pub scan: bool,
    pub oracle: Box<dyn Oracle>,
    /// 取った操作 (刻み, 操作)。同じ種から始めて、なぞれば同じ結果になる
    pub tape: Vec<(u64, Action)>,
    pub seed: u64,
    pub ticks: u64,
    acc: f64,
    look: Rng,
    /// 競う相手になる、これまでの自分の記録
    pub rival: Option<Best>,
    pub top: Option<i32>,
    /// 終わった時に、どの記録を塗り替えたか
    pub fresh: Fresh,
    /// 終わってから過ぎた秒と、記録を済ませたか
    pub after: f64,
    pub settled: bool,
}
impl Session {
    pub fn new(kind: Kind, m: &Mission, kit: Option<Kit>, seed: u64, p: &Profile, oracle: Box<dyn Oracle>) -> Session {
        let run = if kind == Kind::Training { Run::training(seed) } else { Run::with(m, kit, seed) };
        let id = run.m.id.to_string();
        Session { kind, kit, rec: Recorder::default(), ahead: Foresight::default(), training: (kind == Kind::Training).then(Training::default), cloud: Cloud::new(60_000), scan: true, oracle, tape: vec![], seed, ticks: 0, acc: 0.0, look: Rng::new(77),
            rival: p.best(&id, true).or(p.best(&id, false)).cloned(), top: p.score(&id).map(|s| s.points), fresh: Fresh::default(), after: 0.0, settled: false, run }
    }
    pub fn act(&mut self, a: Action) -> Result<Msg, Msg> {
        self.tape.push((self.ticks, a));
        let (gun, drops) = (self.run.weapon, self.run.dropped.len());
        let r = self.run.apply(a);
        // 前の武器や前の重さで出した答えを、いまの値として見せない
        if self.run.dropped.len() != drops { self.ahead.reset(); } else if self.run.weapon != gun { self.ahead.rearm(); }
        r
    }
    /// 実時間 dt だけ進める。slow の間は、機体の時間だけが 1/4 になる
    pub fn update(&mut self, dt: f64, slow: bool) {
        self.run.real(dt);
        self.acc += if slow { dt * 0.25 } else { dt };
        while self.acc >= DT {
            self.acc -= DT;
            self.ticks += 1;
            self.run.tick();
            self.rec.watch(&mut self.run, &mut self.ahead);
        }
        if self.run.over() { self.after += dt; }
        if self.ahead.turn(&self.run, self.oracle.as_mut()) { self.rec.judge(&self.run, &self.ahead); }
        if let Some(t) = &mut self.training { if t.watch(&mut self.run, self.ahead.p(What::Keep)) { self.ahead.reset(); } }
        if self.scan && self.run.mech.plant.bus[2] { let c = self.cam(1.2); self.cloud.scan(&self.run.map, c.p, c.yaw, 0.72, 2880, self.run.t as f32, self.run.dropout(), &mut self.look); }
    }
    /// 操縦席からの視点。歩容と傾きで揺れ、倒れると横倒しになる
    pub fn cam(&self, fov: f32) -> Cam {
        let (r, s) = (&self.run, &self.run.mech.st);
        let (mut roll, mut pitch, mut z) = (0.0f64, r.pitch, 7.0f64);
        if s.mode == Mode::Walk {
            let k = (s.t / step_time(s.vcmd) * PI).sin();
            z += 0.10 * k;
            roll += if s.stance == 0 { -0.010 } else { 0.010 } * k;
        }
        roll += 0.012 * s.body(sub(s.c, s.cop))[0].clamp(-2.0, 2.0);
        pitch += self.rec.shake * 0.02 * (r.t * 61.0).sin();
        if let Some(f) = r.fall_t {
            let k = ((r.t - f) / 1.1).clamp(0.0, 1.0).powi(2);
            roll = r.fall_side * 1.28 * k;
            z = 7.0 - 5.2 * k;
            pitch -= 0.10 * k;
        }
        Cam { p: [s.c[0] as f32, s.c[1] as f32, z as f32], yaw: r.aim_yaw() as f32, pitch: pitch as f32, roll: roll as f32, fov }
    }
    /// 最後に通った区間と、自分の記録との差 [秒]
    pub fn delta(&self) -> Option<(usize, f64)> { let q = self.rival.as_ref()?; (0..3).rev().find_map(|i| self.run.splits[i].map(|s| (i + 1, s - q.splits[i]))) }
    pub fn contract(&self) -> bool { self.kind == Kind::Contract }
    /// 貼り付けて共有できる結果カード。絵文字の列は転倒率の山
    pub fn card(&self) -> String {
        let r = &self.run;
        let bar: String = self.rec.risk(12).iter().map(|k| ['🟩', '🟨', '🟥'][*k as usize]).collect();
        let p = score::points(r, self.contract());
        let mut s = t!("STEEL IGNITION / {0} {1}\n{2}  評価 {3}  {4}点\n{5}\n", r.m.id, r.m.name, (if r.won() { "帰還" } else { "未帰還" }), score::rank(p, &score::RANKS), p, bar);
        s += &format!("TIME {}:{:05.2}  {}\n", (r.clock / 60.0) as i32, r.clock % 60.0, i18n::tr(if score::clean(r) { "完全帰還" } else { "制限なし" }));
        s += &t!("残り {0}秒  収支 {1}  転倒 {2}回\n", format!("{:.0}", r.left), format!("{:+}", score::total(r, self.contract())), r.falls);
        if let Some(q) = self.rec.plays.iter().max_by(|a, b| (a.a - a.b).total_cmp(&(b.a - b.b))) { s += &t!("好判断: {0}  {1} {2}%→{3}%\n", (i18n::say(&q.what)), q.kind, format!("{:.0}", q.a * 100.0), format!("{:.0}", q.b * 100.0)); }
        s + "#STEELIGNITION"
    }
}
