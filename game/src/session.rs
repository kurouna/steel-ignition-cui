//! 遊んでいる1本。規則(Run)に、記録係・先読み・スキャン・訓練を付けて進める。
use crate::{i18n, sound::Ear};
use si_game::{action::*, forecast::*, profile::*, mech::*, recorder::*, replay::*, run::*, score, tables::*, training::*, Msg};
use si_render::Cam;
use si_sim::{balance::*, lidar::Cloud, Rng};
use std::f64::consts::PI;

/// どこから始めた1本か。終わった後の行き先と、記録に残すかが変わる
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Solo, Contract, Training, Ride, Example, Replay }

/// 危険が迫った時に、考える時間を作る [秒] と、次に働くまでの間
const FOCUS: (f64, f64) = (1.6, 10.0);
/// 曲がるキーで、機体の向きより先へ送れる目標の角度 [rad]。離した後に回り続けるのは、この分まで。
/// 視界に入る [CMD] の印から外れない広さにする
const LEAD: f64 = PI / 6.0;
/// 立った時の目の高さ [m]
const EYE: f64 = 7.0;

pub struct Session {
    pub kind: Kind,
    pub run: Run,
    pub kit: Option<Kit>,
    pub rec: Recorder,
    pub ahead: Foresight,
    pub training: Option<Training>,
    pub cloud: Cloud,
    /// スキャンを動かすか。早送りの間は止める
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
    /// この1本で新しく手に入れた称号
    pub feats: Vec<&'static str>,
    /// 出発前の説明を閉じたか
    pub launched: bool,
    /// 次の一手を出し、危ない時に時間を遅くするか
    pub assist: bool,
    /// 遅くしている残りの秒
    pub focus: f64,
    rest: f64,
    hot: bool,
    met: bool,
    pub ear: Ear,
    /// 今日の任務なら、その日付
    pub day: Option<String>,
    /// 再生する操作の列と、次に行う番号、再生の速さ
    pub script: Option<Replay>,
    cue: usize,
    pub speed: f64,
    /// 目の高さ [m] と横の傾き、膝を沈めておく残りの秒。見え方だけで、進行には使わない
    eye: f64,
    tilt: f64,
    bow: f64,
    /// 終わった時の (刻み, 指紋)
    pub end: Option<(u64, u64)>,
}
impl Session {
    pub fn new(kind: Kind, m: &Mission, kit: Option<Kit>, seed: u64, p: &Profile, oracle: Box<dyn Oracle>) -> Session {
        let run = match kind { Kind::Training => Run::training(seed), Kind::Ride => Run::ride(m.wear == Wear::HURT, seed), _ => Run::with(m, kit, seed) };
        let id = run.m.id.to_string();
        Session { kind, kit, rec: Recorder::default(), ahead: Foresight::default(), training: (kind == Kind::Training).then(Training::default), cloud: Cloud::new(60_000), scan: true, oracle, tape: vec![], seed, ticks: 0, acc: 0.0, look: Rng::new(77),
            rival: p.best(&id, true).or(p.best(&id, false)).cloned(), top: p.score(&id).map(|s| s.points), fresh: Fresh::default(), after: 0.0, settled: false, feats: vec![], launched: false, assist: !p.quiet, focus: 0.0, rest: 0.0, hot: false, met: false, ear: Ear::default(), day: None, script: None, cue: 0, speed: 1.0, eye: EYE, tilt: 0.0, bow: 0.0, end: None, run }
    }
    pub fn act(&mut self, a: Action) -> Result<Msg, Msg> {
        self.tape.push((self.ticks, a));
        let (gun, drops) = (self.run.weapon, self.run.dropped.len());
        let r = self.run.apply(a);
        // 前の武器や前の重さで出した答えを、いまの値として見せない
        if self.run.dropped.len() != drops { self.ahead.reset(); } else if self.run.weapon != gun { self.ahead.rearm(); }
        if a == Action::Kneel {
            match &r { Ok(_) => self.bow = 1.6, Err(m) => self.warn(m.clone()) }
        }
        self.finish();
        r
    }
    /// 効かなかった理由を、視線の先に出す
    fn warn(&mut self, msg: Msg) { self.rec.cheer = Some(Cheer { t: self.run.t, lv: si_game::Lv::Caution, msg }); }
    /// キーからの操作。
    /// 曲がるキーは押し続けると機体より速く送られてくるので、目標の向きを先へ行かせすぎない。
    /// 半周より先へ行くと近い側、つまり逆へ回り出し、行ったり来たりしていつまでも曲がれない
    pub fn press(&mut self, a: Action) -> Result<Msg, Msg> {
        let Action::Turn(d) = a else { return self.act(a) };
        if self.run.brace && !self.run.down() {
            let m = Msg::from("踏ん張っている間は曲がれない。[B] で解いてから");
            self.warn(m.clone());
            return Err(m);
        }
        if (wrap(self.run.hdg - self.run.mech.st.yaw) + d) * d.signum() > LEAD { return Ok(Msg::default()); }
        self.act(a)
    }
    /// 終わった瞬間を控える
    fn finish(&mut self) { if self.end.is_none() && self.run.over() { self.end = Some((self.ticks, self.run.fingerprint())); } }
    /// 再生する操作のうち、いまの刻みの分を行う
    fn follow(&mut self) {
        while let Some(a) = self.script.as_ref().and_then(|p| p.tape.get(self.cue)).filter(|q| q.0 <= self.ticks).map(|q| q.1) { self.cue += 1; let _ = self.act(a); }
    }
    /// 共有できる形。契約・訓練・例と、まだ終わっていない1本は None
    pub fn replay(&self) -> Option<Replay> {
        if self.kind == Kind::Replay { return self.script.clone(); }
        let (ticks, print) = self.end.filter(|_| self.kind == Kind::Solo)?;
        Replay::of(&self.run, self.kit, self.seed, &self.tape, ticks, print)
    }
    /// 再生の結果が、コードに入っていた結果と同じか。再生でないか途中なら None
    pub fn verdict(&self) -> Option<bool> { let (p, e) = (self.script.as_ref()?, self.end?); Some(e.1 == p.print && p.points == score::points(&self.run, false) && p.home == self.run.won()) }
    /// 実時間 dt だけ進める。slow の間は、機体の時間だけが 1/4 になる
    pub fn update(&mut self, dt: f64, slow: bool) {
        // 自分で遅くした分は、記録の時計では得にならない。自動で遅くなった分は、損にもならない
        let dt = dt * self.speed;
        let auto = self.focus > 0.0 && !slow;
        self.run.real(if auto { dt * 0.25 } else { dt });
        let step = if slow || auto { dt * 0.25 } else { dt };
        self.acc += step;
        while self.acc >= DT {
            self.acc -= DT;
            self.follow();
            self.ticks += 1;
            self.run.tick();
            self.finish();
            self.rec.watch(&mut self.run, &mut self.ahead);
        }
        self.follow();
        // 計時は遊んだ人の時計。ゆっくりにした分も入っているので、再生では数え直せない
        if let Some(p) = self.script.as_ref().filter(|_| self.run.over()) { self.run.clock = self.run.clock.max(p.clock); }
        if self.run.over() { self.after += dt; }
        self.posture(if self.run.over() { dt } else { step });
        if self.ahead.turn(&self.run, self.oracle.as_mut()) { self.rec.judge(&self.run, &self.ahead); }
        self.think(dt);
        if let Some(t) = &mut self.training { if t.watch(&mut self.run, self.ahead.p(What::Keep)) { self.ahead.reset(); } }
        if self.scan && self.run.mech.plant.bus[2] { let c = self.cam(1.2); self.cloud.scan(&self.run.map, c.p, c.yaw, 0.72, 2880, self.run.t as f32, self.run.dropout(), &mut self.look); }
    }
    /// 倒れそうになった時と、初めて狙われた時だけ、少しの間ゆっくりにする
    fn think(&mut self, dt: f64) {
        (self.focus, self.rest) = ((self.focus - dt).max(0.0), (self.rest - dt).max(0.0));
        let hot = self.ahead.p(What::Keep).is_some_and(|p| p > 0.5);
        let aimed = self.run.aimed_at().is_some();
        let call = hot && !self.hot || aimed && !self.met;
        self.hot = hot;
        self.met |= aimed;
        if self.run.down() || self.run.over() || !self.assist { self.focus = 0.0; }
        else if call && self.rest <= 0.0 && !self.run.calm { (self.focus, self.rest) = FOCUS; }
    }
    /// 姿勢に合わせて目の高さを動かす。踏ん張りと膝つきで沈み、起き上がると少しずつ戻る
    fn posture(&mut self, dt: f64) {
        self.bow = (self.bow - dt).max(0.0);
        let (r, s) = (&self.run, &self.run.mech.st);
        if let Some(f) = r.fall_t {
            let k = ((r.t - f) / 1.1).clamp(0.0, 1.0).powi(2);
            if k < 1.0 { (self.eye, self.tilt) = (self.eye.min(EYE - 5.2 * k), r.fall_side * 1.28 * k); return; }
        }
        let (z, roll) = if r.down() { let k = r.recover.min(3) as usize; ([1.8, 1.8, 2.6, 3.8][k], r.fall_side * [1.28, 1.28, 0.8, 0.4][k]) }
            else if r.won() { (3.2, 0.0) }
            else if self.bow > 0.0 { (4.4, 0.0) }
            else if r.brace || s.mode == Mode::Brace { (5.6, 0.0) }
            else { (EYE, 0.0) };
        // 起きた直後の横の傾きは、目の高さより先に戻す
        self.eye += (z - self.eye) * (1.0 - (-dt * if z < self.eye { 3.0 } else { 1.4 }).exp());
        self.tilt += (roll - self.tilt) * (1.0 - (-dt * 2.5).exp());
    }
    /// 栞の所まで早送りする。同じ結果にならなければ偽
    pub fn restore(&mut self, p: &Parked) -> bool {
        let c = &p.run;
        let mut i = 0;
        loop {
            while let Some(q) = c.tape.get(i).filter(|q| q.0 <= self.ticks) { let _ = self.run.apply(q.1); i += 1; }
            if self.ticks >= c.ticks || self.run.over() { break; }
            self.ticks += 1;
            self.run.tick();
            self.rec.watch(&mut self.run, &mut self.ahead);
        }
        if self.run.over() || self.run.fingerprint() != c.print { return false; }
        (self.tape, self.run.clock, self.run.splits, self.day) = (c.tape.clone(), c.clock, p.splits, p.day.clone());
        // 早送りの間の音・光・一言は出さない
        self.rec.heard.clear();
        (self.rec.cheer, self.rec.shake, self.rec.flash) = (None, 0.0, 0.0);
        self.ahead.reset();
        for _ in 0..60 { self.posture(0.1); }
        self.launched = true;
        true
    }
    /// 操縦席からの視点。歩く揺れと傾きを足す
    pub fn cam(&self, fov: f32) -> Cam {
        let (r, s) = (&self.run, &self.run.mech.st);
        let (mut roll, mut pitch, mut z) = (self.tilt, r.pitch, self.eye);
        if s.mode == Mode::Walk {
            let k = (s.t / step_time(s.vcmd) * PI).sin();
            z += 0.10 * k;
            roll += if s.stance == 0 { -0.010 } else { 0.010 } * k;
        }
        roll += 0.012 * s.body(sub(s.c, s.cop))[0].clamp(-2.0, 2.0);
        pitch += self.rec.shake * 0.02 * (r.t * 61.0).sin();
        if let Some(f) = r.fall_t {
            let k = ((r.t - f) / 1.1).clamp(0.0, 1.0).powi(2);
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
        let end = if r.over() { t!("{0}  評価 {1}  {2}点", (if r.won() { "帰還" } else { "未帰還" }), score::rank(p, &score::RANKS), p) } else { i18n::tr("任務の途中").to_string() };
        let day = self.day.as_ref().map_or(String::new(), |d| format!("{} {d}\n", i18n::tr("今日の任務")));
        let mut s = format!("STEEL IGNITION / {} {}\n{day}{end}\n{bar}\n", r.m.id, i18n::tr(r.m.name));
        s += &format!("TIME {}:{:05.2}  {}\n", (r.clock / 60.0) as i32, r.clock % 60.0, i18n::tr(if score::clean(r) { "完全帰還" } else { "制限なし" }));
        s += &t!("残り {0}秒  収支 {1}  転倒 {2}回\n", format!("{:.0}", r.left), format!("{:+}", score::total(r, self.contract())), r.falls);
        if let Some(q) = self.rec.plays.iter().max_by(|a, b| (a.a - a.b).total_cmp(&(b.a - b.b))) { s += &t!("好判断: {0}  {1} {2}%→{3}%\n", (i18n::say(&q.what)), q.kind, format!("{:.0}", q.a * 100.0), format!("{:.0}", q.b * 100.0)); }
        s + "#STEELIGNITION"
    }
}
