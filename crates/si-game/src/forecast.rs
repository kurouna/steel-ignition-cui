//! 先読みの依頼と答え。計算の置き場所は [`Oracle`] の向こう側にあり、進行は結果を知らない。
use crate::{mech::*, run::*, tables::*};
use si_sim::{balance::*, foresight::{predict, Fan, Shot}, Rng};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What { Keep, Fire, BraceFire, Struck, Drop(usize), Redo(usize), Hangar(usize), Repair(usize) }
/// 1件の依頼。計算に要るものは全部この中にあるので、どの流れで解いてもよい
#[derive(Clone, Copy, Debug)]
pub struct Ask { pub what: What, pub st: State, pub cmd: Cmd, pub env: Env, pub shot: Option<Shot>, pub n: usize, pub seed: u64, pub gen: u32 }
impl Ask { pub fn solve(&self) -> Fan { predict(&self.st, &self.cmd, &self.env, self.shot, self.n.max(1), self.seed) } }
pub struct Answer { pub ask: Ask, pub fan: Fan, pub ms: f64 }

/// 先読みを解く所。別の流れ・その場・固定値を差し替えられる
pub trait Oracle {
    /// 次の依頼を受けられるか
    fn ready(&self) -> bool;
    fn post(&mut self, a: Ask);
    fn poll(&mut self) -> Option<Answer>;
    /// いま1件に割ける通り数
    fn paths(&self) -> usize;
}
/// その場で解く。画面なしの実行と試験で使う。cap で通り数を抑える。
/// live は、操縦中に回し続ける分だけの上限。途中の画面を捨てる時は少なくして、待ち時間を減らす
pub struct Inline { pub cap: usize, pub live: usize, done: VecDeque<Answer> }
impl Inline {
    pub fn new(cap: usize) -> Inline { Inline::quick(cap, cap) }
    pub fn quick(live: usize, cap: usize) -> Inline { Inline { cap, live, done: VecDeque::new() } }
}
impl Oracle for Inline {
    fn ready(&self) -> bool { self.done.is_empty() }
    fn post(&mut self, mut a: Ask) { a.n = a.n.min(if LIVE.contains(&a.what) { self.live } else { self.cap }); let t = std::time::Instant::now(); let fan = a.solve(); self.done.push_back(Answer { ask: a, fan, ms: t.elapsed().as_secs_f64() * 1000.0 }); }
    fn poll(&mut self) -> Option<Answer> { self.done.pop_front() }
    fn paths(&self) -> usize { self.live }
}

/// 操縦中に回し続ける4種
pub const LIVE: [What; 4] = [What::Keep, What::Fire, What::BraceFire, What::Struck];
/// センサーの電源とジャイロの数で、使える通り数が減る
pub fn budget(r: &Run, full: usize) -> usize {
    if !r.mech.plant.bus[2] { return full.min(64); }
    match r.mech.wear.gyro { 0 | 1 => full.min(2048) / 16, 2 => full / 4, _ => full }.max(16)
}
/// いまの状態から依頼を作る。撃つ武器が無いなど、答えが無い問いは None
pub fn ask(r: &Run, what: What, full: usize, gen: u32) -> Option<Ask> {
    if r.down() || r.over() { return None; }
    let m = &r.mech;
    // 操作の荒さは1秒ほどで収まるので、5秒先までは平均して効かせる
    let env = |r: &Run| Env { rough: r.roughness(0.4), mu: r.mech.env.mu + r.ground(false).1 - r.ground(true).1, ..r.mech.env };
    let base = Ask { what, st: m.st, cmd: r.cmd(), env: env(r), shot: None, n: budget(r, full), seed: (r.t * 1000.0) as u64, gen };
    let shot = |delay, impulse, spread, braced| Some(Shot { delay, impulse, count: 1, interval: 1.0, spread, braced });
    Some(match what {
        What::Keep => base,
        // 本編は押した瞬間に撃つ。ここを遅らせると、歩みの位相がずれて予告が外れる
        What::Fire => Ask { shot: shot(0.0, r.recoil()?, 0.0, false), ..base },
        What::BraceFire => Ask { shot: shot(0.5, r.recoil()?, 0.0, true), cmd: Cmd { speed: 0.0, yaw_rate: 0.0, brace: true, ..base.cmd }, ..base },
        What::Struck => { let e = r.foe().filter(|e| e.can_fire())?; let d = sub(m.st.c, e.p); Ask { shot: shot(0.05, mul(d, e.def.hit / m.env.lever() / len(d).max(1.0)), 0.7, false), ..base } }
        // 軽くなれば、床の重量超過による足場の乱れも消える
        What::Drop(i) => { let mut after = r.clone(); after.mech = m.without(i)?; Ask { env: env(&after), n: base.n.min(1024), ..base } }
        _ => return None,
    })
}
/// 装備や修理の見通し。ならしてから歩かせ、必要なら横から撃つ・撃たれる
pub fn trial(what: What, m: &Mech, gust: f64, mu: f64, speed: f64, brace: bool, push: f64, n: usize) -> Ask {
    let env = Env { gust, mu, ..m.env };
    let cmd = Cmd { speed, yaw_rate: 0.0, brace, aim: std::f64::consts::FRAC_PI_2 };
    let mut st = State::new([0.0; 2], 0.0);
    let (ok, mut r) = (Env { knee: [1.0; 2], ..env }, Rng::new(5));
    for _ in 0..600 { st.step(DT, &cmd, &ok, &mut r); }
    let shot = (push != 0.0).then_some(Shot { delay: 0.1, impulse: [push, 0.0], count: 1, interval: 1.0, spread: 1.0, braced: false });
    Ask { what, st, cmd, env, shot, n, seed: 5, gen: 0 }
}
/// 修理画面の4つの場面 (速度段, 被弾するか)
pub const REPAIR_ROWS: [(usize, bool); 4] = [(3, false), (4, false), (3, true), (4, true)];
/// 損傷 w のまま次の任務を歩いた場合。漏れた系統は遮断した力で見る
pub fn walk_with(w: &Wear, m: &Mission, row: usize, what: What, n: usize) -> Ask {
    let mut k = Mech::new(*w, [0.0; 2], 0.0);
    k.plant.fuel = m.fuel;
    k.carry = true;
    k.tune = m.tune;
    for i in 0..2 { if w.leak[i] > 0.0 { k.plant.isolated[i] = true; } }
    k.settle();
    // 重すぎれば、床がたわんで足場が乱れる
    k.env.rough += m.deck.map_or(0.0, |d| (k.weight() - d).max(0.0) * SAG);
    let (g, hit) = REPAIR_ROWS[row];
    trial(what, &k, m.gust, m.mu, GEARS[g].1, false, if hit { m.foes.first().map_or(&FOES[0], |f| get(FOES, f.foe)).hit / k.env.lever() } else { 0.0 }, n)
}

/// 先読みの受け渡し。順番を決め、古い答えを捨てる。計算できていないものは None のまま見せる
#[derive(Default)]
pub struct Foresight {
    pub fans: [Option<Fan>; 4],
    pub drops: Vec<Option<f64>>,
    /// 転倒の3秒前からやり直した場合
    pub redo: Vec<(&'static str, Option<f64>)>,
    urgent: VecDeque<Ask>,
    next: usize,
    gen: u32,
    /// 転倒の比較だけの世代。続けて操作しても、頼んだ比較は捨てない
    past: u32,
    /// 1件にかかった時間 [ms] と、解いた通り数の合計
    pub ms: f64,
    pub solved: u64,
}
impl Foresight {
    pub fn p(&self, w: What) -> Option<f64> { LIVE.iter().position(|x| *x == w).and_then(|i| self.fans[i].as_ref()).map(|f| f.p()) }
    pub fn keep(&self) -> Option<&Fan> { self.fans[0].as_ref() }
    /// 状況が変わった。計算中の答えは届いても使わない
    pub fn reset(&mut self) { self.gen += 1; self.fans = Default::default(); self.drops.clear(); self.urgent.retain(|a| matches!(a.what, What::Redo(_))); }
    /// 武器が替わった。撃つ場合の答えだけを捨てる
    pub fn rearm(&mut self) { let k = self.fans[0].take(); self.reset(); self.fans[0] = k; }
    /// 捨てた場合の比較を頼む
    pub fn compare_drops(&mut self, r: &Run, full: usize) {
        self.drops = vec![None; DROPS.len()];
        for i in 0..DROPS.len() { self.urgent.extend(ask(r, What::Drop(i), full, self.gen)); }
    }
    /// 倒れる前の状態から、別の操作をした場合を頼む
    pub fn compare_past(&mut self, s: &Snap) {
        let c = s.cmd;
        let alt: [(&'static str, Cmd); 5] = [("実際の操作を続ける", c), ("早足(4.0)へ減速", Cmd { speed: 4.0, brace: false, ..c }), ("巡航(3.2)へ減速", Cmd { speed: 3.2, brace: false, ..c }), ("停止する", Cmd { speed: 0.0, brace: false, ..c }), ("踏ん張る [B]", Cmd { speed: 0.0, brace: true, ..c })];
        self.past += 1;
        self.urgent.retain(|a| !matches!(a.what, What::Redo(_)));
        self.redo = alt.iter().map(|a| (a.0, None)).collect();
        for (i, a) in alt.iter().enumerate() { self.urgent.push_back(Ask { what: What::Redo(i), st: s.st, cmd: a.1, env: s.env, shot: None, n: 4000, seed: 11, gen: self.past }); }
    }
    /// 届いた答えを受け取り、次を1件頼む。Keep が新しくなったら真
    pub fn turn(&mut self, r: &Run, o: &mut dyn Oracle) -> bool {
        let mut fresh = false;
        while let Some(a) = o.poll() {
            self.ms += (a.ms - self.ms) * if self.ms == 0.0 { 1.0 } else { 0.1 };
            self.solved += a.fan.n as u64;
            if a.ask.gen != if matches!(a.ask.what, What::Redo(_)) { self.past } else { self.gen } { continue; }
            match a.ask.what {
                What::Drop(i) => if let Some(q) = self.drops.get_mut(i) { *q = Some(a.fan.p()); },
                What::Redo(i) => if let Some(q) = self.redo.get_mut(i) { q.1 = Some(a.fan.p()); },
                w => if let Some(i) = LIVE.iter().position(|x| *x == w) { fresh |= i == 0; self.fans[i] = Some(a.fan); },
            }
        }
        // 問い自体が成り立たなくなったものは、古い答えを残さない
        for (i, w) in LIVE.iter().enumerate() { if ask(r, *w, 16, 0).is_none() { self.fans[i] = None; } }
        if !o.ready() { return fresh; }
        if let Some(a) = self.urgent.pop_front() { o.post(a); return fresh; }
        for _ in 0..LIVE.len() {
            let w = LIVE[self.next];
            self.next = (self.next + 1) % LIVE.len();
            if let Some(a) = ask(r, w, o.paths(), self.gen) { o.post(a); break; }
        }
        fresh
    }
    /// いまの状態のまま、画面に出ている先読みだけを細かく解き直す。時間は進めない
    pub fn refine(&mut self, r: &Run, full: usize) {
        let solve = |w| ask(r, w, full, 0).map(|a| a.solve());
        for (i, w) in LIVE.iter().enumerate() { self.fans[i] = solve(*w); }
        for (i, q) in self.drops.iter_mut().enumerate() { *q = solve(What::Drop(i)).map(|f| f.p()); }
    }
    /// 計算中・待ちの比較が残っているか
    pub fn busy(&self) -> bool { !self.urgent.is_empty() || self.redo.iter().any(|q| q.1.is_none()) }
}
/// 倒れる前へ戻るための写し
#[derive(Clone, Copy, Debug)]
pub struct Snap { pub t: f64, pub st: State, pub cmd: Cmd, pub env: Env }
