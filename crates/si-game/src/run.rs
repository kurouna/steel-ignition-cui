//! 任務1本の進行。`apply` で操作を受け、`tick` で 0.01 秒ずつ進む。
//!
//! 同じ種と同じ操作の列なら、画面の速さや先読みの有無に関わらず同じ結果になる。
use crate::{action::*, foe::*, fx::Fx, mech::*, tables::*, text::*};
use si_sim::{balance::*, exact::{atan2, cos, sin}, lidar::World, plant::BURN, Rng};
use std::f64::consts::PI;
use std::sync::OnceLock;

/// 進行の刻み。先読みと同じでなければ予告がずれる
pub const DT: f64 = si_sim::foresight::DT;
/// 期限を過ぎてから回収船が出るまで [秒]
pub const GRACE: f64 = 60.0;
/// 回収船に着いたとみなす距離 [m]
pub const PORT: f64 = 9.0;
/// 荷物に手が届く距離 [m]
pub const GRAB: f64 = 6.0;

/// 床の限界を 1t 超えるごとに増える、着地点のばらつき [m]
pub const SAG: f64 = 0.06;

/// 短縮起動で浮く期限 [秒]
pub const QUICK: f64 = 25.0;

/// 未帰還の理由
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Loss { Stuck, Left, Power, Quit }
impl Loss {
    pub fn why(self) -> &'static str {
        match self { Loss::Stuck => "起き上がれない。ジャイロか油圧が残っていない", Loss::Left => "回収船が出た。期限を60秒過ぎた", Loss::Power => "燃料もバッテリーも尽きた。もう動けない", Loss::Quit => "救難信号を出し、機体を置いて退いた" }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome { Home, Lost(Loss) }

pub fn wrap(a: f64) -> f64 { (a + PI).rem_euclid(2.0 * PI) - PI }
fn unit(a: f64) -> V2 { [sin(a), cos(a)] }

#[derive(Clone)]
pub struct Run {
    pub m: Mission,
    pub mech: Mech,
    pub map: World,
    pub foes: Vec<Foe>,
    /// 狙っている敵の番号
    pub target: usize,
    pub t: f64,
    ticks: u64,
    // ── 指令 ──
    pub gear: usize,
    pub hdg: f64,
    pub brace: bool,
    pub torso: f64,
    pub torso_cmd: f64,
    pub pitch: f64,
    pub weapon: usize,
    pub part: usize,
    pub sensor: Sensor,
    // ── 一時の状態 ──
    pub reload: f64,
    /// 操作の荒さ。大きいほど足の着く場所が乱れる
    pub jolt: f64,
    /// 照準の揺れ [ミル](横, 縦)
    pub sway: V2,
    ou: V2,
    pub smoke: f64,
    gusts: Vec<(f64, f64)>,
    /// 発砲で目立っている残り, 強スキャンの残り秒, 次に使えるまで
    pub flare: f64,
    pub ping: f64,
    pub ping_wait: f64,
    /// 指令からの速度のずれ。1歩ごとの揺れを均したもの
    drift: V2,
    pub brace_at: f64,
    pub fall_t: Option<f64>,
    pub fall_side: f64,
    pub recover: u8,
    pub recover_n: u8,
    // ── 任務 ──
    /// 期限までの残りと、過ぎた秒
    pub left: f64,
    pub late: f64,
    /// 計時。止まるのは停止中だけで、コマンド入力の減速中も実時間で進む
    pub clock: f64,
    /// 道のりの 1/4, 2/4, 3/4 を通った時刻
    pub splits: [Option<f64>; 3],
    pub cargo_at: Option<V2>,
    pub fetched: bool,
    /// 捨てた物 (DROPS の番号, 重さ [t], 請求額)
    pub dropped: Vec<(usize, f64, i32)>,
    pub used: [u32; 3],
    pub burnt: f64,
    pub falls: u32,
    /// 脚に受けて請求が増えた数と、当たった弾の全部
    pub hits: u32,
    pub struck: u32,
    /// 一度でも狙いを付けられたか
    pub spotted: bool,
    pub home: bool,
    pub outcome: Option<Outcome>,
    cues: Vec<Cue>,
    /// 練習で、周りの街を作ってある区画
    lot: Option<(i32, i32)>,
    /// 出発時の損傷。請求は、ここから増えた分だけ
    pub start: Wear,
    /// 訓練。敵は撃たず、潮も満ちず、負けもない
    pub calm: bool,
    events: Vec<Event>,
    // 風・命中・敵・揺れで乱数を分ける。1つの判定が増えても、他の並びは変わらない
    wind: Rng,
    dice: Rng,
    foe_rng: Rng,
    sway_rng: Rng,
}

/// 着弾の表示に使う、固定の散らばり
fn gauss() -> &'static [V2] {
    static G: OnceLock<Vec<V2>> = OnceLock::new();
    G.get_or_init(|| { let mut r = Rng::new(20_84); (0..512).map(|_| [r.n(), r.n()]).collect() })
}

impl Run {
    pub fn new(m: &Mission, seed: u64) -> Run { Run::with(m, None, seed) }
    /// 整備で組んだ装備で出る
    pub fn with(m: &Mission, kit: Option<Kit>, seed: u64) -> Run {
        let key = m.id.bytes().fold(seed.wrapping_mul(0x9E37_79B9), |h, b| h.wrapping_mul(131).wrapping_add(b as u64));
        let rng = |k: u64| { let mut r = Rng::new(key.wrapping_mul(8).wrapping_add(k)); for _ in 0..8 { r.u(); } r };
        let homeward = m.goal == Goal::Home;
        let (at, yaw) = if homeward { ([0.0, m.dist], PI) } else { ([0.0, 0.0], 0.0) };
        let mut mech = Mech::new(m.wear, at, yaw);
        mech.plant.fuel = m.fuel;
        mech.tune = m.tune;
        mech.ammo = [m.shells, 180, m.smoke];
        if let Some(k) = kit { k.fit(&mut mech); }
        if homeward {
            // 帰り道は、既に歩いて熱を持った状態から始まる
            mech.carry = true;
            mech.plant.oil = 92.0;
            mech.plant.knee = [96.0, 101.0];
            for k in 0..2 { if mech.wear.leak[k] > 0.0 { mech.plant.reservoir[k] = 54.0; mech.plant.press[k] = 28.0; } }
        }
        mech.env.gust = m.gust;
        mech.env.mu = m.mu;
        mech.settle();
        let foes: Vec<Foe> = m.foes.iter().enumerate().map(|(i, s)| Foe::new(i + 1, s, at, 0.0)).collect();
        // 後ろから追う敵は脚を、道を塞ぐ敵は砲を止める
        let blocked = m.foes.first().is_some_and(|s| matches!(s.place, Place::Block { .. }));
        let gun = foes.first().and_then(|f| f.def.parts.iter().position(|p| p.role == if homeward && !blocked { Role::Leg } else { Role::Gun })).unwrap_or(0);
        let mut r = Run {
            map: (get(MAPS, m.map).build)(&mut Rng::new(m.number as u64 * 31 + m.draw as u64)),
            foes, target: 0, t: 0.0, ticks: 0, gear: if homeward { 2 } else { STOP }, hdg: yaw, brace: false, torso: 0.0, torso_cmd: 0.0, pitch: -0.02, weapon: 0, part: gun, sensor: Sensor::Fusion,
            reload: 0.0, jolt: 0.0, sway: [0.0; 2], ou: [0.0; 2], smoke: 0.0, gusts: vec![], flare: 0.0, ping: 0.0, ping_wait: 0.0, drift: [0.0; 2], brace_at: -9.0, fall_t: None, fall_side: 1.0, recover: 0, recover_n: 0,
            left: m.limit + if kit.is_some_and(|k| k.quick) { QUICK } else { 0.0 }, late: 0.0, clock: 0.0, splits: [None; 3], cargo_at: match m.goal { Goal::Fetch { at } => Some(at), Goal::Home => None }, fetched: homeward, dropped: vec![], used: [0; 3], burnt: 0.0, falls: 0, hits: 0, struck: 0, spotted: false,
            home: false, outcome: None, cues: m.cues.to_vec(), lot: None, start: mech.wear, calm: false, events: vec![], wind: rng(1), dice: rng(2), foe_rng: rng(3), sway_rng: rng(4), m: m.clone(), mech,
        };
        if homeward { r.say("ARM", Lv::Good, "荷物 1.8t を抱えた。回収船まで帰る"); }
        r.say("OPS", Lv::Radio, m.hint);
        r
    }
    pub fn training(seed: u64) -> Run { let mut r = Run::new(&TRAINING, seed); r.calm = true; r }
    /// 敵も期限も無い練習
    pub fn ride(hurt: bool, seed: u64) -> Run {
        let mut r = Run::new(&Mission { wear: if hurt { Wear::HURT } else { Wear::NEW }, ..RIDE.clone() }, seed);
        r.calm = true;
        if !hurt { r.mech.carry = false; r.mech.settle(); r.events.retain(|e| !matches!(e, Event::Log("ARM", ..))); }
        r
    }

    // ───────── 読み取り ─────────

    pub fn foe(&self) -> Option<&Foe> { self.foes.get(self.target) }
    pub fn down(&self) -> bool { self.mech.down() }
    pub fn over(&self) -> bool { self.outcome.is_some() }
    pub fn won(&self) -> bool { self.outcome == Some(Outcome::Home) }
    pub fn aim_yaw(&self) -> f64 { self.mech.st.yaw + self.torso }
    pub fn range(&self) -> f64 { self.foe().map_or(0.0, |f| len(sub(f.p, self.mech.st.c))) }
    pub fn bearing(&self) -> f64 { self.foe().map_or(self.aim_yaw(), |f| { let d = sub(f.p, self.mech.st.c); atan2(d[0], d[1]) }) }
    pub fn arm(&self) -> &'static WeaponDef { weapon(&self.mech, self.weapon) }
    pub fn part(&self) -> Option<&'static PartDef> { self.foe().and_then(|f| f.def.parts.get(self.part)) }
    /// 溜まった出来事を受け取る
    pub fn drain(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }
    /// バランス計算への指令
    pub fn cmd(&self) -> Cmd {
        let e = wrap(self.hdg - self.mech.st.yaw);
        let lim = if self.gear == STOP { 0.12 } else { 0.20 };
        Cmd { speed: if self.brace { 0.0 } else { GEARS[self.gear].1 }, yaw_rate: if self.brace || e.abs() < 0.02 { 0.0 } else { (e * 0.8).clamp(-lim, lim) }, brace: self.brace, aim: self.aim_yaw() }
    }
    /// いまの武器の反動 [N·s]。撃てない武器なら None
    pub fn recoil(&self) -> Option<V2> { (self.weapon > 1 || self.mech.wear.arms[self.weapon]).then(|| mul(unit(self.aim_yaw()), -self.arm().kick)) }
    /// 道のりをどこまで来たか 0..1
    pub fn progress(&self) -> f64 {
        let back = 1.0 - (len(self.mech.st.c) - PORT) / (self.m.dist - PORT);
        match self.m.goal {
            Goal::Home => back,
            Goal::Fetch { at } if !self.fetched => 0.5 * (1.0 - len(sub(self.mech.st.c, at)) / len(at)),
            Goal::Fetch { .. } => 0.5 + 0.5 * back,
        }.clamp(0.0, 1.0)
    }
    /// 手の届く所に落ちている荷物
    pub fn cargo_near(&self) -> Option<V2> { self.cargo_at.filter(|p| len(sub(*p, self.mech.st.c)) < GRAB && !self.mech.carry) }
    /// 次に向かう場所と、そこまでの残り [m]
    pub fn goal(&self) -> (V2, f64) { let p = if self.fetched { [0.0; 2] } else { self.cargo_at.unwrap_or([0.0; 2]) }; (p, len(sub(self.mech.st.c, p))) }
    /// 最も早く撃ってくる敵の (残り秒, 捕捉の度合い)
    pub fn threat(&self) -> Option<(f64, f64)> { self.foes.iter().filter(|e| e.can_fire()).map(|e| (e.fire_at - self.t, e.track)).min_by(|a, b| a.0.total_cmp(&b.0)) }
    /// 狙われていて、当てられうる
    pub fn aimed_at(&self) -> Option<f64> { self.threat().filter(|q| q.0 <= AIM && q.1 >= LOCK && !self.calm).map(|q| q.0.max(0.0)) }
    /// その敵がいま撃った場合に当たる割合。遅いほど、よく捉えられているほど当たる
    fn odds_of(&self, e: &Foe) -> f64 { ((e.track - 0.30) * (1.7 - 0.16 * self.mech.st.speed().abs())).clamp(0.0, 1.0) }
    /// 狙っている敵の弾が当たる割合。狙われていなければ None
    pub fn odds(&self) -> Option<f64> { self.foes.iter().filter(|e| e.can_fire() && e.track >= LOCK && e.fire_at - self.t <= AIM && !self.calm).min_by(|a, b| a.fire_at.total_cmp(&b.fire_at)).map(|e| self.odds_of(e)) }
    /// 見つかりやすさの内訳: 熱, ライト, スキャン, 動き, 発砲
    pub fn exposure(&self) -> [f64; 5] {
        let p = &self.mech.plant;
        [if p.radiator { 0.26 } else { 0.08 }, if p.lights { 0.14 } else { 0.0 }, (if p.active && p.bus[2] { 0.12 } else { 0.0 }) + if self.ping > 0.0 { 0.35 } else { 0.0 }, 0.06 * self.mech.st.speed().abs(), self.flare]
    }
    pub fn shown(&self) -> f64 { 0.10 + self.m.seen + self.exposure().iter().sum::<f64>() }
    /// 画面に出す発見度と、そのしきい値。機体の側で変えられない分を両方から除くので、内訳を足すと合計になる
    pub fn showing(&self) -> (f64, f64) { let s: f64 = self.exposure().iter().sum(); (s, LOCK - (self.shown() - s)) }
    /// 作動油が先に尽きる系と、それまでの秒
    pub fn oil_left(&self) -> Option<(usize, f64)> { let p = &self.mech.plant; (0..2).filter(|k| p.leak[*k] > 0.0 && !p.isolated[*k]).map(|k| (k, p.reservoir[k] * 1.8 / p.leak[k])).min_by(|a, b| a.1.total_cmp(&b.1)) }
    pub fn in_smoke(&self) -> bool { self.smoke > 0.0 }
    /// 重心の偏り。荷の重さと、反動や風で押された分(機体座標、m)
    pub fn bias(&self) -> V2 { add(self.mech.env.shift, mul(self.drift, 1.0 / self.mech.st.w)) }
    /// スキャンが戻らない割合
    pub fn dropout(&self) -> f64 { (self.mech.wear.noise + self.m.fog).min(0.9) }
    /// 風もばらつきも無い場合の、これから踏む足跡 (位置, 向き, 脚)
    pub fn footprints(&self, n: usize) -> Vec<(V2, f64, usize)> {
        let (mut s, c) = (self.mech.st, self.cmd());
        let e = Env { gust: 0.0, rough: 0.0, ..self.mech.env };
        let mut r = Rng::new(1);
        let (mut out, mut k) = (vec![], s.steps);
        if s.mode != Mode::Walk && c.speed == 0.0 { return out; }
        for _ in 0..1600 {
            s.step(DT, &c, &e, &mut r);
            if s.steps != k { k = s.steps; out.push((s.feet[s.stance], s.yaw, s.stance)); if out.len() == n { break; } }
        }
        out
    }
    /// 命中しない・撃てない理由と、その直し方
    pub fn why_not(&self) -> Option<(Msg, &'static str)> {
        let w = &self.mech.wear;
        if self.weapon < 2 && !w.arms[self.weapon] { return Some((if self.weapon == 0 { "主砲 なし" } else { "機関砲 なし" }.into(), "発射不可")); }
        if self.down() { return Some((if self.weapon == 0 && self.fall_side > 0.0 { "右腕 下敷き" } else { "転倒中" }.into(), "発射不可")); }
        if self.weapon == 1 && !w.arm_l { return Some(("左腕 停止".into(), "[1] 主砲")); }
        let Some(e) = self.foe() else { return Some(("敵なし".into(), "射撃不要")) };
        if e.down { return Some(("行動停止".into(), "射撃不要")); }
        if e.is_broken(self.part) { return Some((msg!("{0} 破損済", e.def.parts[self.part].name), "[Tab] 次の部位")); }
        if self.weapon == 0 && e.def.parts[self.part].thick && !self.arm().pierce { return Some(("この砲では抜けない".into(), "[Tab] 次の部位")); }
        if self.smoke > 0.0 && self.ping <= 0.0 { return Some(("スモーク中".into(), "[F] 強スキャンなら見える")); }
        if !e.los { return Some(("物陰にいる".into(), "動いて、撃てる位置を探す")); }
        let off = wrap(self.bearing() - self.aim_yaw());
        if (off * self.range()).abs() >= 12.0 {
            let need = wrap(self.bearing() - self.mech.st.yaw);
            let fix = if need.abs() > 1.6 { if need > 0.0 { "[D] 機体ごと右へ" } else { "[A] 機体ごと左へ" } } else { "[T] 敵へ向ける" };
            return Some((msg!("狙いの外 {0}°", format!("{:.0}", off.to_degrees().abs())), fix));
        }
        None
    }
    /// 散布 [m] 1σ。砲の固有値 + 歩行 + 受動スキャン + 砲身の熱だれ
    pub fn sigma(&self) -> f64 {
        let (p, v) = (&self.mech.plant, self.mech.st.speed().abs());
        let mil = 0.7 + 0.12 * v + if p.active { 0.0 } else { 0.6 } + 0.5 * self.dropout() + 0.010 * (p.barrel - 40.0).max(0.0) + if self.mech.st.braced() { -0.25 } else { 0.0 };
        mil * self.mech.optics * if self.ping > 0.0 { 0.55 } else { 1.0 } * self.range() / 1000.0
    }
    /// いま撃った弾の中心(敵の胴の中心から、m)。揺れは平均されず、そのまま外れになる
    fn center(&self) -> Option<V2> {
        let p = self.part()?;
        let off = wrap(self.bearing() - self.aim_yaw()) * self.range();
        // 照準は追尾装置が部位へ寄せる。旋回の残差だけが外れになる
        let bias = if off.abs() < 12.0 { 0.0 } else { off };
        let k = self.range() / 1000.0;
        Some([p.at[0] + bias + self.sway[0] * k, p.at[1] + self.sway[1] * k])
    }
    /// 部位 i に当たる割合。計算できない時は None
    pub fn hit_rate(&self, i: usize) -> Option<f64> {
        if self.why_not().is_some() { return None; }
        let (c, s, p) = (self.center()?, self.sigma(), self.foe()?.def.parts.get(i)?);
        Some(gauss().iter().filter(|g| len(sub(add(c, mul(**g, s)), p.at)) < p.r).count() as f64 / gauss().len() as f64)
    }
    /// 足元と、数歩先の地面のうち最も悪いもの。(ばらつきの増分, 摩擦の減り)
    pub fn ground(&self, ahead: bool) -> (f64, f64) {
        let mut w = (0.0f64, 0.0f64);
        for k in 0..if ahead { 4 } else { 1 } {
            let p = add(self.mech.st.c, mul(self.mech.st.v, k as f64 * 0.8));
            for g in self.m.zones.iter().filter(|z| z.has(p)).map(|z| z.def()) {
                w = (w.0.max(g.rough + g.bears.map_or(0.0, |b| (self.mech.weight() - b).max(0.0) * 0.06)), w.1.max(g.slick));
            }
        }
        w
    }
    /// 着地点のばらつき [m]。k は操作の荒さの効かせ方
    pub fn roughness(&self, k: f64) -> f64 {
        let p = &self.mech.plant;
        let over = self.m.deck.map_or(0.0, |d| (self.mech.weight() - d).max(0.0));
        0.10 + self.ground(k < 1.0).0 + if p.lights { 0.0 } else { 0.03 } + if p.active && p.bus[2] { 0.03 * self.dropout() } else { 0.03 } + 0.09 * self.jolt * k + SAG * over
    }
    /// 状態の指紋。再生や別の画面速度で同じ結果になったかを比べる
    pub fn fingerprint(&self) -> u64 {
        let s = &self.mech.st;
        let p = &self.mech.plant;
        let mut v = vec![self.t, s.c[0], s.c[1], s.v[0], s.v[1], s.yaw, s.t, p.fuel, p.battery, p.oil, p.press[0], p.press[1], p.reservoir[1], self.mech.wear.knee[0], self.mech.wear.knee[1], self.mech.wear.noise, self.left, self.late, self.sway[0], self.jolt, self.falls as f64, self.hits as f64, self.used[0] as f64];
        for f in &self.foes { v.extend([f.p[0], f.p[1], f.track, f.fire_at, f.broken as f64]); }
        v.iter().fold(0xcbf2_9ce4_8422_2325, |h, x| (h ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3).rotate_left(17))
    }
    /// 全部の値が有限か
    pub fn sane(&self) -> bool {
        let (s, p) = (&self.mech.st, &self.mech.plant);
        [s.c[0], s.c[1], s.v[0], s.v[1], s.yaw, s.vcmd, p.fuel, p.battery, p.oil, p.engine, p.barrel, p.press[0], p.press[1], self.hdg, self.torso, self.pitch, self.jolt, self.left, self.mech.weight()].iter().all(|v| v.is_finite())
    }

    // ───────── 書き換え ─────────

    pub fn say(&mut self, sys: &'static str, lv: Lv, m: impl Into<Msg>) { self.events.push(Event::Log(sys, lv, m.into())); }
    fn note(&mut self, m: impl Into<Msg>) { self.events.push(Event::Move(m.into())); }
    /// 操作の荒さを足す。足が宙にある時の操作ほど乱れる
    fn jerk(&mut self, base: f64, air: f64) {
        let s = &self.mech.st;
        if s.mode != Mode::Walk { return; }
        let ph = (s.t / step_time(s.vcmd)).clamp(0.0, 1.0);
        self.jolt = (self.jolt + base + air * sin(ph * PI)).min(2.0);
    }
    /// 効果を1つ起こす
    pub fn fx(&mut self, f: &Fx) {
        match *f {
            Fx::Gust { add, sec } => self.gusts.push((add, sec)),
            Fx::Slip(d) => self.mech.slip += d,
            Fx::Foe(s) => { let n = self.foes.len() + 1; self.foes.push(Foe::new(n, &s, self.mech.st.c, self.t)); }
            Fx::Knee { side, add, lim } if add < 0.0 && self.mech.armor > 0 => { Fx::Knee { side, add: add * 0.5, lim: 1.0 - (1.0 - lim) * 0.5 }.on_wear(&mut self.mech.wear); }
            _ => { f.on_wear(&mut self.mech.wear); }
        }
        if let Fx::Leak { side, cap, .. } = *f { let r = &mut self.mech.plant.reservoir[side.ix()]; *r = r.min(cap); }
        self.mech.settle();
    }
    /// 実時間の経過を知らせる。計時だけに使い、進行には影響しない
    pub fn real(&mut self, sec: f64) { if !self.home && !self.over() && !self.calm { self.clock += sec; } }

    /// 操作を1つ受ける。できない時は、理由を返して何も変えない
    pub fn apply(&mut self, a: Action) -> Result<Msg, Msg> {
        if self.over() { return Err("任務は終わっている".into()); }
        let ok = |m: Msg| Ok(m);
        let finite = |v: f64| if v.is_finite() { Ok(v) } else { Err(Msg::from("数値が正しくない")) };
        // 倒れている間に動かせるのは、設備と起き上がる手順だけ
        if self.down() && matches!(a, Action::Gear(_) | Action::GearTo(_) | Action::Turn(_) | Action::Head(_) | Action::Torso(_) | Action::Center | Action::Face | Action::Fire | Action::Kneel | Action::Set(Switch::Brace, _)) { return Err(if a == Action::Fire { "転倒中は撃てません" } else { "転倒中。先に起き上がる" }.into()); }
        match a {
            Action::Gear(d) => { let k = (self.gear as i32).saturating_add(d).clamp(0, GEARS.len() as i32 - 1) as usize; self.shift(k) }
            Action::GearTo(k) if k < GEARS.len() => self.shift(k),
            Action::GearTo(_) => Err("gear 0-5".into()),
            Action::Turn(d) => { let d = finite(d)?.clamp(-PI, PI); self.jerk(0.10, 0.10); self.hdg = wrap(self.hdg + d); ok(msg!("向き: {0}", format!("{:03.0}", self.hdg.to_degrees().rem_euclid(360.0)))) }
            Action::Head(d) => { let d = finite(d)?; self.jerk(0.25, 0.4); self.hdg = wrap(d); ok(msg!("向き: {0}", format!("{:03.0}", self.hdg.to_degrees().rem_euclid(360.0)))) }
            Action::Torso(d) => { self.torso_cmd = (self.torso_cmd + finite(d)?).clamp(-1.6, 1.6); ok(Msg::default()) }
            Action::Center => { self.torso_cmd = 0.0; ok(Msg::default()) }
            Action::Pitch(d) => { self.pitch = (self.pitch + finite(d)?).clamp(-0.35, 0.3); ok(Msg::default()) }
            Action::Face => {
                if self.foe().is_none() { return Err("敵はいない".into()); }
                let need = wrap(self.bearing() - self.mech.st.yaw);
                self.torso_cmd = need.clamp(-1.6, 1.6);
                if need.abs() > 1.6 { self.hdg = wrap(self.mech.st.yaw + need - need.signum() * 1.3); }
                ok(Msg::default())
            }
            Action::NextFoe => { if self.foes.len() < 2 { return Err("他に敵はいない".into()); } self.target = (self.target + 1) % self.foes.len();
                // 敵ごとに部位の数が違う
                self.part = self.part.min(self.foes[self.target].def.parts.len().saturating_sub(1)); ok(Msg::default()) }
            Action::NextPart => { let n = self.foe().map_or(1, |f| f.def.parts.len()); self.part = (self.part + 1) % n; ok(Msg::default()) }
            Action::Part(i) => { if self.foe().is_none_or(|f| i >= f.def.parts.len()) { return Err("その部位は無い".into()); } self.part = i; ok(Msg::default()) }
            Action::Weapon(i) if i < 3 => { self.weapon = i; ok(Msg::default()) }
            Action::Weapon(_) => Err("武器は 1-3".into()),
            Action::Fire => self.fire(),
            Action::Set(s, on) => self.set(s, on),
            Action::Sensor(s) => { self.sensor = s; self.mech.plant.active = s != Sensor::Thermal; ok(msg!("センサー {0}", match s { Sensor::Fusion => "総合", Sensor::Lidar => "距離", Sensor::Thermal => "赤外線" })) }
            Action::Ping => {
                if !self.mech.plant.bus[2] { return Err("センサーの電源が切れている: bus c on".into()); }
                if self.ping_wait > 0.0 { return Err(msg!("強スキャン 充電中 {0}秒", format!("{:.0}", self.ping_wait))); }
                (self.ping, self.ping_wait) = (6.0, 24.0);
                self.say("SNS", Lv::Caution, "強スキャン。6秒は精密、ただし見つかる");
                ok("強スキャン".into())
            }
            Action::Drop(i) => self.jettison(i),
            Action::Kneel => self.kneel(),
            Action::Recover(k) => self.rise(k),
            Action::Abandon => { self.end(Outcome::Lost(Loss::Quit)); ok("救難信号を出した".into()) }
        }
    }
    fn shift(&mut self, k: usize) -> Result<Msg, Msg> {
        if k == self.gear && !self.brace { return Err("これ以上は変えられない".into()); }
        self.jerk(if k == STOP { 0.3 } else { 0.25 }, if k == STOP { 0.6 } else { 0.9 });
        self.note(if k == STOP { "停止".into() } else { Msg { key: "{0}→{1}", args: vec![GEARS[self.gear].0.into(), GEARS[k].0.into()] } });
        self.gear = k;
        self.brace = false;
        self.say("DRV", if k == GEARS.len() - 1 && self.mech.wear.knee[1] < 0.9 { Lv::Caution } else { Lv::Info }, msg!("速さ: {0}", GEARS[k].0));
        Ok(msg!("速さ: {0}", GEARS[k].0))
    }
    fn set(&mut self, s: Switch, on: bool) -> Result<Msg, Msg> {
        let p = &mut self.mech.plant;
        match s {
            Switch::Lights => { p.lights = on; let m = if on { "ライト 点灯" } else { "ライト 消灯。足元は見えにくい" }; self.say("PWR", Lv::Info, m); Ok(m.into()) }
            Switch::Radiator => { p.radiator = on; Ok(if on { "ラジエーター 開" } else { "ラジエーター 閉" }.into()) }
            Switch::Boost => { p.boost = on; let m = if on { "浮いた電力を脚へ" } else { "電力配分 標準" }; self.note("余力を脚へ回した"); self.say("PWR", Lv::Info, m); Ok(m.into()) }
            Switch::Bus(k) if k < 4 => { p.bus[k] = on; Ok(msg!(if on { "電源{0} 入" } else { "電源{0} 切" }, ["A", "B", "C", "D"][k])) }
            Switch::Bus(_) => Err("bus a|b|c|d on|off".into()),
            Switch::Isolate(k) => { p.isolated[k.ix()] = on; self.note("油圧を遮断"); Ok(msg!(if on { "油圧{0}系 遮断。漏れ停止、脚の力85%" } else { "油圧{0}系 復帰" }, ["A", "B"][k.ix()])) }
            Switch::Brace => {
                if on == self.brace { return Err("既にその構え".into()); }
                if on { self.note("踏ん張った"); self.gear = STOP; }
                self.brace = on;
                self.brace_at = self.t;
                Ok(if on { "踏ん張る" } else { "構えを解く" }.into())
            }
        }
    }
    fn jettison(&mut self, i: usize) -> Result<Msg, Msg> {
        let Some(next) = self.mech.without(i) else { return Err("捨てられない".into()) };
        let d = &DROPS[i];
        let (w, fee) = ((d.loose)(&self.mech), (d.fee)(&self.mech));
        self.note(msg!("{0} を捨てた", d.name));
        self.mech = next;
        // 自分で捨てた荷物は、倒れた時に落とした物と違って拾い直せない
        if i == CARGO { self.cargo_at = None; }
        self.dropped.push((i, w, fee));
        self.say("ARM", Lv::Caution, msg!("{0} を捨てた  -{1}t  {2}", d.name, format!("{w:.1}"), d.lost));
        Ok(msg!("捨てた: {0}", d.name))
    }
    fn kneel(&mut self) -> Result<Msg, Msg> {
        let still = self.mech.st.speed().abs() < 0.3;
        // 回収船のそばで落とした荷物は、膝をつくより先に拾う
        let Some(p) = self.cargo_near() else {
            if !self.home {
                if self.calm { return Err("ここには拾う物も回収船も無い".into()); }
                return Err(msg!(if self.fetched { "膝をつくのは回収船に着いてから。あと {0}m" } else { "荷物を抱えるのは、そばに着いてから。あと {0}m" }, format!("{:.0}", self.goal().1)));
            }
            if !still { return Err("止まってから膝をつく: [X]".into()); }
            self.end(Outcome::Home);
            return Ok("エンジン停止".into());
        };
        if !still { return Err("止まってから抱える: [X]".into()); }
        if !self.mech.wear.arm_l && !self.fetched { self.say("ARM", Lv::Caution, "左腕が動かない。右腕で引き寄せた"); }
        self.cargo_at = None;
        self.mech.carry = true;
        self.mech.settle();
        if !self.fetched { self.fetched = true; self.say("OPS", Lv::Radio, "荷物を確認。潮が満ちる前に戻れ"); }
        self.say("ARM", Lv::Good, msg!("荷物 1.8t を抱えた。{0}m を戻る", format!("{:.0}", len(p))));
        Ok("荷物を抱えた".into())
    }
    fn rise(&mut self, k: u8) -> Result<Msg, Msg> {
        if !self.down() { return Err("倒れていない".into()); }
        if k != self.recover { return Err("手順が違う".into()); }
        match k {
            1 => { self.recover_n += 1; if self.recover_n >= 3 { self.recover = 2; } }
            3 => {
                if self.mech.lift() < LIFT { return Err(msg!("油圧が足りない {0}/{1} MPa。遮断を戻すか、圧が上がるのを待つ", format!("{:.0}", self.mech.lift()), format!("{LIFT:.0}"))); }
                self.stand();
            }
            _ => self.recover += 1,
        }
        Ok(Msg::default())
    }
    /// 起き上がる。抱えていた荷物はその場に残る
    pub(crate) fn stand(&mut self) {
        let (c, yaw) = (self.mech.st.c, self.mech.st.yaw);
        self.mech.st = State::new(c, yaw);
        self.fall_t = None;
        self.hdg = yaw;
        if self.cargo_at.is_some() { self.mech.carry = false; }
        self.mech.settle();
        self.events.push(Event::Stood);
        self.say("BAL", Lv::Good, "起き上がった。バランス制御 復帰");
        if self.cargo_at.is_some() && self.fetched { self.say("ARM", Lv::Caution, "荷物はそばに落ちている。[K] で抱え直す"); }
    }
    fn end(&mut self, o: Outcome) {
        if self.over() { return; }
        match o { Outcome::Home => self.say("OPS", Lv::Radio, "カガリ、回収船に到着。よく連れて帰った"), Outcome::Lost(l) => self.say("OPS", Lv::Warn, l.why()) }
        self.outcome = Some(o);
        self.events.push(Event::Over(o));
    }
    fn fire(&mut self) -> Result<Msg, Msg> {
        let (w, d) = (self.weapon, self.arm());
        if w < 2 && !self.mech.wear.arms[w] { return Err("その武器は積んでいない".into()); }
        if !self.mech.plant.bus[1] { return Err("武器の電源が切れている: bus b on".into()); }
        if self.reload > 0.0 { return Err(msg!("装填中 あと{0}秒", format!("{:.1}", self.reload))); }
        if w == 1 && !self.mech.wear.arm_l { return Err("左腕は使えません".into()); }
        let n = d.burst.min(self.mech.ammo[w]);
        if n == 0 { return Err("弾切れ".into()); }
        self.mech.ammo[w] -= n;
        self.used[w] += n;
        self.reload = d.reload;
        self.events.push(Event::Shot { weapon: w, shake: d.shake });
        if d.kind == Kind::Smoke { self.smoke = 14.0; self.say("WPN", Lv::Info, "スモーク展開。14秒間、敵も自分も狙えない"); return Ok(msg!("{0} 発射", d.name)); }
        // 着弾は、撃つ瞬間の揺れと進行用の乱数で1発ずつ決める。画面の計算は使わない
        let g = [self.dice.n(), self.dice.n()];
        let shot = if self.why_not().is_some() { None } else { self.center().map(|c| add(c, mul(g, self.sigma()))) };
        let j = mul(unit(self.aim_yaw()), -d.kick);
        self.mech.st.impulse(j, self.mech.env.lever(), &self.mech.env);
        if self.mech.st.stall > 0.2 { self.say("HYD", Lv::Caution, "反動で脚の安全弁が開いた。[B] で踏ん張れば開かない"); }
        self.mech.plant.barrel += d.heat;
        self.flare = d.flare;
        self.land(shot);
        Ok(msg!("{0} 発射", d.name))
    }
    /// 着弾の効果
    fn land(&mut self, at: Option<V2>) {
        let (d, aim) = (self.arm(), self.part);
        let Some(e) = self.foes.get_mut(self.target) else { return };
        let inside = |i: usize| at.is_some_and(|q| len(sub(q, e.def.parts[i].at)) < e.def.parts[i].r);
        // 狙った部位を先に見て、外れたら他の部位に当たったかを見る
        let Some(i) = std::iter::once(aim).chain(0..e.def.parts.len()).find(|i| inside(*i)) else { return self.say("FCS", Lv::Info, "外れ") };
        let p = &e.def.parts[i];
        if d.kind == Kind::Burst { e.track = (e.track - 0.35).max(0.0); return self.say("FCS", Lv::Good, "機関砲 命中。敵の照準が乱れた"); }
        if p.thick && !d.pierce { return self.say("FCS", Lv::Caution, msg!("命中 {0} 抜けない", p.name)); }
        if e.is_broken(i) { return self.say("FCS", Lv::Info, "命中 効果なし"); }
        e.smash(i);
        let (id, down) = (e.id, e.down);
        self.events.push(Event::Broke { part: p.name, id, down });
        self.say("FCS", Lv::Good, msg!("命中 {0} 貫通{1}", p.name, broke(p.role)));
        if down { self.say("FCS", Lv::Good, msg!("T{0} 行動停止", id)); }
    }

    // ───────── 0.01 秒 ─────────

    pub fn tick(&mut self) {
        if self.over() { return; }
        self.t += DT;
        self.ticks += 1;
        let v = self.mech.st.body(self.mech.st.v);
        for (d, e) in self.drift.iter_mut().zip([v[0], v[1] - self.mech.st.vcmd]) { *d += (e - *d) * DT / 0.8; }
        let was = self.mech.st.mode;
        let c = self.cmd();
        self.mech.st.step(DT, &c, &self.mech.env, &mut self.wind);
        if was != Mode::Down && self.down() { self.fell(); }
        // B系は腰の旋回も受け持つ。遮断すると砲が回らない
        let lim = if self.mech.plant.isolated[1] { 0.18 } else { 0.55 } * DT;
        self.torso += (self.torso_cmd - self.torso).clamp(-lim, lim);
        let s = &self.mech.st;
        let work = if s.mode == Mode::Walk { 180.0 * len(sub(s.c, s.cop)) } else { 0.0 };
        let v = s.speed();
        self.mech.plant.step(DT, v, work, self.mech.wear.knee, self.mech.env.load);
        self.burnt += self.mech.plant.supply.max(0.0) * BURN * DT * (self.mech.plant.fuel > 0.0) as i32 as f64;
        self.wobble();
        self.decay();
        self.tide();
        self.mech.settle();
        self.arrive();
        for i in 0..self.foes.len() { self.foe_step(i); }
        self.cues();
        self.scenery();
        self.contact();
        self.check();
    }
    fn fell(&mut self) {
        self.fall_t = Some(self.t);
        self.fall_side = if self.mech.st.body(self.mech.st.v)[0] >= 0.0 { 1.0 } else { -1.0 };
        (self.recover, self.recover_n) = (0, 0);
        self.falls += 1;
        self.gear = STOP;
        self.brace = false;
        if self.mech.carry { self.cargo_at = Some(self.mech.st.c); }
        // 倒れるたびにジャイロが1基壊れ、頭部センサーも傷む
        self.fx(&Fx::Gyro(-1));
        self.fx(&Fx::Noise { add: 0.12, lim: 0.45 });
        self.events.push(Event::Fell);
        self.say("BAL", Lv::Warn, "転倒。支えられる足場がない");
        let g = self.mech.wear.gyro;
        self.say("BAL", Lv::Caution, msg!("ジャイロ 破損 残り{0}基", g));
    }
    fn wobble(&mut self) {
        // 歩くと砲口は足取りに合わせて振れ、風と荒い操作で不規則に揺れる
        let s = &self.mech.st;
        let v = s.speed().abs();
        let still = s.braced();
        let ph = if s.mode == Mode::Walk { (s.t / step_time(s.vcmd)).min(1.0) } else { 0.0 };
        let a = if still { 0.0 } else { 1.1 * v };
        let sd = if still { 0.25 } else { 0.5 + 0.25 * v + self.mech.env.gust + 2.0 * self.jolt };
        let side = if s.stance == 0 { -1.0 } else { 1.0 };
        let q = (2.0 * DT / 0.5f64).sqrt() * sd;
        for i in 0..2 { self.ou[i] += -self.ou[i] * DT / 0.5 + q * self.sway_rng.n(); }
        self.sway = [a * side * sin(ph * PI) + self.ou[0], 0.55 * a * sin(2.0 * ph * PI) + 0.6 * self.ou[1]];
    }
    fn decay(&mut self) {
        self.jolt *= 1.0 - DT / 1.2;
        self.flare = (self.flare - DT * 0.05).max(0.0);
        for v in [&mut self.ping, &mut self.ping_wait, &mut self.smoke, &mut self.reload] { *v = (*v - DT).max(0.0); }
        for g in &mut self.gusts { g.1 -= DT; }
        self.gusts.retain(|g| g.1 > 0.0);
    }
    /// 期限・風・路面
    fn tide(&mut self) {
        if !self.calm && !self.home { if self.left <= 0.0 { self.late += DT; } self.left = (self.left - DT).max(0.0); }
        // 潮と嵐: 最後の2分で足元が滑り、風が強まる
        let late = if self.calm { 0.0 } else { (1.0 - self.left / 120.0).clamp(0.0, 1.0) };
        self.mech.env.mu = (self.m.mu - 0.10 * late - self.ground(false).1).max(0.16);
        self.mech.env.gust = self.m.gust + 0.12 * late + self.gusts.iter().map(|g| g.0).sum::<f64>();
        self.mech.env.rough = self.roughness(1.0);
    }
    fn arrive(&mut self) {
        // 荷を捨てても着ける(報酬は出ない)
        if !self.home && !self.calm && self.fetched && !self.down() && len(self.mech.st.c) < PORT { self.home = true; self.say("NAV", Lv::Good, "回収船に着いた。止まって膝をつけ"); }
        let done = self.progress();
        for i in 0..3 { if self.splits[i].is_none() && done >= (i + 1) as f64 * 0.25 { self.splits[i] = Some(self.clock); self.events.push(Event::Split(i)); } }
    }
    fn cues(&mut self) {
        let Some(&q) = self.cues.first() else { return };
        if self.progress() < q.at { return; }
        self.cues.remove(0);
        let d = get(INCIDENTS, q.what);
        // 条件に合わなければ起きない(荷物を捨てた後に「荷物がずれた」とは言わない)
        if !(d.ok)(&self.mech) { return; }
        for f in d.fx { self.fx(f); }
        self.say("EVT", Lv::Warn, d.say);
        self.events.push(Event::Shock(0.6));
    }
    /// 練習の街は、歩いた先へ作り足す
    fn scenery(&mut self) {
        let at = lot(self.mech.st.c);
        if !self.calm || self.lot == Some(at) { return; }
        let (map, zones) = around(at);
        (self.map, self.m.zones, self.lot) = (map, zones.into(), Some(at));
    }
    /// 建物や荷に当たったら、壁へ向かう分だけ止まる。岸の先も同じ
    fn contact(&mut self) {
        const R: f64 = 1.4;
        let c = self.mech.st.c;
        let hit = self.map.blocks.iter().filter(|b| b.hi[2] > 1.5 && b.lo[2] < 6.0).find_map(|b| {
            let (x0, x1, y0, y1) = (b.lo[0] as f64 - R, b.hi[0] as f64 + R, b.lo[1] as f64 - R, b.hi[1] as f64 + R);
            if c[0] <= x0 || c[0] >= x1 || c[1] <= y0 || c[1] >= y1 { return None; }
            // 最も浅い面から外へ押し出す
            [([-1.0, 0.0], c[0] - x0), ([1.0, 0.0], x1 - c[0]), ([0.0, -1.0], c[1] - y0), ([0.0, 1.0], y1 - c[1])].into_iter().min_by(|a, b| a.1.total_cmp(&b.1))
        });
        let shore = (c[0] > self.map.shore_x as f64 - R).then_some(([-1.0, 0.0], 0.0));
        let (sea, Some((n, _))) = (hit.is_none(), hit.or(shore)) else { return };
        let into = -(self.mech.st.v[0] * n[0] + self.mech.st.v[1] * n[1]);
        if into <= 0.0 || self.down() { return; }
        self.mech.st.v = add(self.mech.st.v, mul(n, into * 1.25));
        let ahead = unit(self.mech.st.yaw);
        let toward = -(ahead[0] * n[0] + ahead[1] * n[1]) * GEARS[self.gear].1;
        if toward > 0.1 && self.gear != STOP { self.gear = STOP; self.events.push(Event::Shock(1.0)); self.say("NAV", Lv::Caution, if sea { "岸の端。この先は海で、歩けない" } else { "障害物に接触。離れる向きへ動かす" }); }
    }
    fn check(&mut self) {
        if self.over() { return; }
        if self.calm {
            // 練習では、尽きた物を戻し、必ず起き上がれるようにする
            for (a, n) in self.mech.ammo.iter_mut().zip([self.m.shells, 180, self.m.smoke]) { if *a == 0 { *a = n; } }
            let p = &mut self.mech.plant;
            if p.fuel <= 0.05 { p.fuel = self.m.fuel; }
            if self.down() { self.mech.wear.gyro = self.mech.wear.gyro.max(1); for q in &mut self.mech.plant.reservoir { *q = q.max(60.0); } }
            return;
        }
        let p = &self.mech.plant;
        if self.down() && !self.mech.can_rise() { self.end(Outcome::Lost(Loss::Stuck)); }
        else if self.late >= GRACE { self.end(Outcome::Lost(Loss::Left)); }
        else if !self.home && p.fuel <= 0.0 && p.battery <= 0.0 { self.end(Outcome::Lost(Loss::Power)); }
    }
    fn foe_step(&mut self, i: usize) {
        let me = self.mech.st.c;
        let mut e = self.foes[i];
        if e.down { return; }
        e.walk(self.t, DT, me);
        if self.ticks % 10 == i as u64 % 10 { e.los = self.map.visible([me[0] as f32, me[1] as f32, 7.0], [e.p[0] as f32, e.p[1] as f32, 4.0]); }
        if self.calm { e.los = true; e.fire_at = self.t + 60.0; self.foes[i] = e; return; }
        e.look(DT, e.los && self.smoke <= 0.0, self.shown());
        self.foes[i] = e;
        if self.t <= e.fire_at - AIM || !e.can_fire() { return; }
        if e.track < LOCK {
            // 捉えていなければ狙えない。狙いは最初からやり直しになる
            let e = &mut self.foes[i];
            e.fire_at = self.t + AIM;
            if !std::mem::replace(&mut e.dodged, true) {
                let (a, b, los) = (std::mem::take(&mut e.peak), e.track, e.los);
                // 一度は捉えられ、そこから外れた時だけ。理由が言えないものは褒めない
                let p = &self.mech.plant;
                let w = if self.smoke > 0.0 { "スモークで照準を外した" } else if !los { "物陰に入った" } else if !p.radiator { "熱を隠してやり過ごした" } else if !p.lights { "ライトを消してやり過ごした" } else { "" };
                if a >= LOCK && !w.is_empty() { self.events.push(Event::Evaded(w.into(), a, b)); }
            }
            return;
        }
        self.spotted = true;
        if self.t <= e.fire_at { return; }
        let wait = self.m.reload * if e.lost(Role::Leg) > 0 { 1.5 } else { 1.0 };
        { let e = &mut self.foes[i]; e.shots += 1; e.dodged = false; e.peak = 0.0; e.fire_at = self.t + wait; }
        self.events.push(Event::Shock(1.0));
        // 初弾も同じ式で決める。画面に出した割合のとおりになる
        if self.foe_rng.u() >= self.odds_of(&e) { self.events.push(Event::Missed); return self.say("SNS", Lv::Caution, msg!("至近弾。再装填 {0}秒、今のうちに動ける", format!("{wait:.0}"))); }
        let d = sub(me, e.p);
        self.mech.st.impulse(mul(d, e.def.hit / len(d).max(1.0)), 1.0, &self.mech.env);
        self.events.push(Event::Struck);
        let h = HITS.iter().find(|h| (h.ok)(&self.mech)).expect("the last row matches anything");
        for f in h.fx { self.fx(f); }
        self.hits += h.legs as u32;
        self.struck += 1;
        self.say(h.sys, Lv::Warn, h.say);
        for (s, m) in h.also { self.say(s, if *s == "OPS" { Lv::Radio } else { Lv::Caution }, *m); }
    }
    /// 横から押す。訓練と試験で使う [N·s]
    pub fn push(&mut self, side: f64) { let j = self.mech.st.world([side, 0.0]); self.mech.st.impulse(j, 1.0, &self.mech.env); }
}
