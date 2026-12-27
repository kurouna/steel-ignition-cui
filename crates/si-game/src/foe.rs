//! 敵の1機。探す → 捉える → 狙う(3秒) → 撃つ → 装填、を繰り返す。
use crate::tables::*;
use si_sim::{balance::*, exact::sin};

/// 狙い始めてから撃つまで [秒]
pub const AIM: f64 = 3.0;
/// 捕捉がこれ以上になると撃てる
pub const LOCK: f64 = 0.60;

#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub id: usize,
    pub def: &'static FoeDef,
    pub place: Place,
    pub p: V2,
    pub v: V2,
    /// こちらを捉えている度合い 0..1
    pub track: f64,
    /// 前の射撃から後の、捕捉の最大値
    pub peak: f64,
    /// 壊れた部位(番号ごとのビット)
    pub broken: u32,
    pub down: bool,
    /// 射線が通っているか
    pub los: bool,
    pub fire_at: f64,
    pub shots: u32,
    /// この射撃を既に外させたか
    pub dodged: bool,
}
impl Foe {
    pub fn new(id: usize, s: &Spawn, me: V2, now: f64) -> Foe {
        let p = match s.place { Place::Behind { gap, x } => [x, me[1] + gap], Place::Block { at } => at };
        Foe { id, def: get(FOES, s.foe), place: s.place, p, v: [0.0; 2], track: 0.45, peak: 0.0, broken: 0, down: false, los: true, fire_at: now + s.first, shots: 0, dodged: false }
    }
    pub fn is_broken(&self, part: usize) -> bool { self.broken >> part & 1 == 1 }
    /// ある役割の部位がいくつ壊れているか
    pub fn lost(&self, r: Role) -> usize { self.def.parts.iter().enumerate().filter(|(i, p)| p.role == r && self.is_broken(*i)).count() }
    pub fn can_fire(&self) -> bool { !self.down && self.lost(Role::Gun) == 0 }
    /// 部位を壊す。動けなくなったら down
    pub fn smash(&mut self, part: usize) {
        self.broken |= 1 << part;
        let legs = self.def.parts.iter().filter(|p| p.role == Role::Leg).count();
        self.down |= self.lost(Role::Core) > 0 || self.lost(Role::Leg) == legs;
    }
    /// 次に居たい場所
    fn want(&self, t: f64, me: V2) -> V2 {
        match self.place {
            Place::Behind { x, .. } => [x * 0.8 - 7.0 + 11.0 * sin(t * 0.11), me[1] + 120.0],
            Place::Block { at } => [at[0] + 3.0 * sin(t * 0.2), at[1]],
        }
    }
    pub fn walk(&mut self, t: f64, dt: f64, me: V2) {
        let d = sub(self.want(t, me), self.p);
        let l = len(d).max(0.1);
        let goal = mul(d, self.def.speed[self.lost(Role::Leg).min(2)] * (l / 4.0).min(1.0) / l);
        self.v = add(self.v, mul(sub(goal, self.v), dt * 0.8));
        self.p = add(self.p, mul(self.v, dt));
    }
    /// 見えていれば shown へ近づき、見えなければ早く薄れる。目が潰れていると半分しか捉えられない
    pub fn look(&mut self, dt: f64, sees: bool, shown: f64) {
        let eye = if self.lost(Role::Eye) > 0 { 0.5 } else { 1.0 };
        let goal = if sees { shown * eye } else { 0.0 };
        self.track = (self.track + (goal - self.track).clamp(-0.45 * dt, 0.12 * dt)).clamp(0.0, 1.0);
        self.peak = self.peak.max(self.track);
    }
}
