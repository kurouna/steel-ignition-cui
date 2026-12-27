//! 決まった作戦で任務を通す自動操縦。人と同じ [`Action`] だけを使い、任務の釣り合いとランダム任務の可否を調べる。
use crate::{action::*, contract::*, foe::*, mech::*, run::*, score, tables::*};
use si_sim::balance::{sub, Mode};

/// (帰還した割合, 平均点, 平均秒, 期限内に帰った割合)
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally { pub home: f64, pub points: f64, pub sec: f64, pub ontime: f64 }

/// 1回の通しで取った操作。[`replay`] で同じ結果を再現できる
pub type Tape = Vec<(u64, Action)>;

pub struct Pilot { plan: usize, after: f64, pub tape: Tape, n: u64 }
impl Pilot {
    pub fn new(plan: usize) -> Pilot { Pilot { plan, after: 0.0, tape: vec![], n: 0 } }
    fn act(&mut self, r: &mut Run, a: Action) -> bool { self.tape.push((self.n, a)); r.apply(a).is_ok() }
    fn gear(&mut self, r: &mut Run, k: usize) {
        // 長い任務では、膝が焼ける前に速さを落とす
        let hot = r.mech.plant.knee[1].max(r.mech.plant.knee[0]);
        let k = if r.m.dist > 200.0 && k > 2 && (hot > 138.0 || r.gear == 2 && hot > 118.0) { 2 } else { k };
        // 冷えた脚では急がない
        let k = if r.mech.plant.thin() < 0.95 { k.min(2) } else { k };
        if r.gear != k { self.act(r, Action::GearTo(k)); }
    }
    fn set(&mut self, r: &mut Run, s: Switch, on: bool) { self.act(r, Action::Set(s, on)); }
    /// 漏れている系統を止める
    fn seal(&mut self, r: &mut Run) { for s in [Side::L, Side::R] { let k = s.ix(); if r.mech.wear.leak[k] > 0.0 && !r.mech.plant.isolated[k] && !r.mech.plant.isolated[1 - k] { self.set(r, Switch::Isolate(s), true); } } }
    fn start(&mut self, r: &mut Run) {
        // 撃つ作戦では、砲を回し終えるまでB系を生かしておく
        if self.plan != 3 { self.seal(r); }
        match self.plan {
            1 => { for i in 0..CARGO { self.act(r, Action::Drop(i)); } self.set(r, Switch::Lights, false); self.set(r, Switch::Boost, true); self.gear(r, 4); }
            2 => { self.set(r, Switch::Lights, false); self.act(r, Action::Sensor(Sensor::Thermal)); self.set(r, Switch::Radiator, false); self.gear(r, 2); }
            3 => self.gear(r, STOP),
            _ => self.gear(r, 3),
        }
    }
    /// 0.1秒ごとに考えて操作する
    pub fn think(&mut self, r: &mut Run) {
        const DT: f64 = 0.1;
        self.n = (r.t / si_sim::foresight::DT).round() as u64;
        if self.n == 0 { self.start(r); }
        if r.down() { return self.get_up(r); }
        if r.home { self.gear(r, STOP); if r.mech.st.speed().abs() < 0.3 { self.act(r, Action::Kneel); } return; }
        // 荷物を取りに行く。倒れて落とした時も、止まって抱え直す
        if let Some(q) = r.cargo_at.filter(|_| !r.mech.carry) {
            let d = si_sim::balance::len(sub(q, r.mech.st.c));
            if d < GRAB - 1.0 { self.gear(r, STOP); if r.mech.st.speed().abs() < 0.3 && self.act(r, Action::Kneel) { self.gear(r, [3, 4, 2, 3][self.plan]); } return; }
            if d < 26.0 { self.gear(r, 2); return self.steer_to(r, q); }
        }
        let mut fighting = false;
        if self.plan == 3 {
            let done = |r: &Run| r.foe().is_none_or(|e| !e.can_fire());
            if self.after >= 1.0 {
                self.seal(r);
                if wrap(r.hdg - r.mech.st.yaw).abs() < 0.4 && !r.brace { self.gear(r, 3); }
            } else if { if done(r) { self.act(r, Action::NextFoe); } done(r) } || r.mech.ammo[0] == 0 || !r.mech.wear.arms[0] || r.t > 45.0 {
                fighting = self.after < 0.5;
                if r.reload < 3.0 {
                    if r.brace { self.set(r, Switch::Brace, false); }
                    if r.torso_cmd != 0.0 { self.act(r, Action::Center); }
                    self.after += DT;
                    fighting = self.after < 0.5;
                }
            } else {
                fighting = true;
                let gun = r.foe().and_then(|e| e.def.parts.iter().position(|p| p.role == Role::Gun)).unwrap_or(0);
                if r.part != gun { self.act(r, Action::Part(gun)); }
                self.act(r, Action::Face);
                let braced = r.mech.st.mode == Mode::Brace;
                if !r.brace && wrap(r.bearing() - r.aim_yaw()).abs() < 0.03 { self.set(r, Switch::Brace, true); }
                else if braced && r.mech.st.braced() && wrap(r.bearing() - r.mech.st.yaw).abs() > 1.65 { self.set(r, Switch::Brace, false); }
                if r.mech.st.braced() && r.reload <= 0.0 && r.hit_rate(r.part).is_some_and(|p| p > 0.6) { self.act(r, Action::Fire); }
            }
        } else if self.plan == 1 && r.mech.plant.knee[1].max(r.mech.plant.knee[0]) > 122.0 { self.gear(r, 3); }
        else if self.plan == 0 && r.smoke <= 0.0 && r.mech.ammo[2] > 0 && r.threat().is_some_and(|(s, k)| s < AIM && k > LOCK * 0.8) {
            self.act(r, Action::Weapon(2));
            self.act(r, Action::Fire);
            self.act(r, Action::Weapon(0));
        }
        if (r.gear == STOP || r.m.dist > 200.0 && r.gear == 2 && r.mech.plant.thin() >= 0.95) && !fighting && self.plan != 3 && !r.brace { let g = [3, 4, 2][self.plan]; self.gear(r, g); }
        self.steer(r, fighting);
    }
    /// 進路は人と同じように、ずれが目立ってから直す
    fn steer(&mut self, r: &mut Run, fighting: bool) {
        if fighting || r.brace { return; }
        self.steer_to(r, r.goal().0);
    }
    fn steer_to(&mut self, r: &mut Run, p: si_sim::balance::V2) {
        let d = sub(p, r.mech.st.c);
        let want = si_sim::exact::atan2(d[0], d[1]);
        if wrap(want - r.hdg).abs() > 0.05 { self.act(r, Action::Head(want)); }
    }
    /// 起き上がる手順。遮断で油圧が足りなければ、生きている系を戻す
    fn get_up(&mut self, r: &mut Run) {
        if r.recover == 3 && r.mech.lift() < LIFT { for s in [Side::L, Side::R] { if r.mech.plant.isolated[s.ix()] && r.mech.plant.ceiling(s.ix()) > LIFT { self.set(r, Switch::Isolate(s), false); } } }
        // 1手に約0.7秒かける
        if self.n % 70 < 10 { self.act(r, Action::Recover(r.recover)); }
    }
}
/// 最後まで通す
pub fn fly(r: &mut Run, plan: usize) -> Tape {
    let mut p = Pilot::new(plan);
    let mut k = 0u32;
    while !r.over() && r.t < 900.0 {
        if k % 10 == 0 { p.think(r); }
        r.tick();
        r.real(DT);
        r.drain();
        k += 1;
    }
    p.tape
}
/// 記録した操作をなぞる
pub fn replay(r: &mut Run, tape: &Tape) {
    let (mut i, mut n) = (0, 0u64);
    while !r.over() && r.t < 900.0 {
        while tape.get(i).is_some_and(|x| x.0 == n) { let _ = r.apply(tape[i].1); i += 1; }
        r.tick();
        r.drain();
        n += 1;
    }
}
/// 作戦 plan で1回通した結果
pub fn play(m: &Mission, plan: usize, seed: u64) -> (bool, i32, f64, bool) {
    let mut r = Run::new(m, seed);
    fly(&mut r, plan);
    (r.won(), score::points(&r, false), r.t, r.won() && r.late <= 0.0)
}
/// 仕事 0..jobs を全コアに分け、番号順に返す
pub fn share<T: Send>(jobs: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).min(12).min(jobs.max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut v: Vec<(usize, T)> = std::thread::scope(|s| {
        let h: Vec<_> = (0..cores).map(|_| s.spawn(|| { let mut o = vec![]; loop { let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if j >= jobs { return o; } o.push((j, f(j))); } })).collect();
        h.into_iter().flat_map(|x| x.join().unwrap()).collect()
    });
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}
/// 4つの作戦を n 回ずつ通す
pub fn trial(m: &Mission, n: usize) -> [Tally; 4] {
    let r = share(4 * n, |j| play(m, j % 4, 100 + (j / 4) as u64));
    let mut t = [Tally::default(); 4];
    let f = 1.0 / n as f64;
    for (j, (a, b, c, d)) in r.into_iter().enumerate() { let q = &mut t[j % 4]; q.home += a as i32 as f64 * f; q.points += b as f64 * f; q.sec += c * f; q.ontime += d as i32 as f64 * f; }
    t
}
pub fn best(t: &[Tally; 4]) -> usize { (0..4).max_by(|a, b| t[*a].points.total_cmp(&t[*b].points)).unwrap() }

/// 契約の修理方針。試験で「いつも同じ直し方が得」になっていないかを調べる
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fix { Nothing, All, Knees, Pipes, Cheap }
impl Fix {
    pub const ALL: [Fix; 5] = [Fix::Nothing, Fix::All, Fix::Knees, Fix::Pipes, Fix::Cheap];
    pub fn picks(self, c: &Contract) -> Vec<usize> {
        let mut v: Vec<usize> = vec![];
        let mut left = c.budget;
        for i in c.needs() {
            let d = &REPAIRS[i];
            let want = match self { Fix::Nothing => false, Fix::All => !d.id.starts_with("patch"), Fix::Knees => d.id.starts_with("knee"), Fix::Pipes => d.id.starts_with("pipe"), Fix::Cheap => d.price <= 300 };
            if want && d.price <= left && !v.iter().any(|j| REPAIRS[*j].group == d.group) { left -= d.price; v.push(i); }
        }
        v
    }
}
/// 契約を1つ通す。plans は1本ごとの作戦、pick は2本目の行き先
pub fn tour(def: &'static ContractDef, plans: [usize; 3], pick: usize, fix: Fix, tune: usize, seed: u64) -> Contract {
    let mut c = Contract::new(def);
    c.tune = tune;
    while let Some(m) = c.mission(pick) {
        let mut r = Run::new(&m, seed);
        fly(&mut r, plans[c.legs.len().min(2)]);
        c.settle(&r);
        let p = fix.picks(&c);
        let _ = c.repair(&p);
    }
    c
}
