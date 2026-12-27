//! 契約。帰り道を何本か続け、直しきれなかった損傷と修理予算だけを次へ渡す。
use crate::{mech::*, run::*, score, tables::*};

/// 出撃の途中で抜けるたびに、契約の得点から引く。転倒1回と同じ
pub const BREAK: i32 = 500;
/// 終えた1本。left はその直後の修理予算
#[derive(Clone, Debug, PartialEq)]
pub struct Leg { pub id: String, pub points: i32, pub home: bool, pub ontime: bool, pub left: i32 }

#[derive(Clone)]
pub struct Contract {
    pub def: &'static ContractDef,
    pub legs: Vec<Leg>,
    pub budget: i32,
    pub wear: Wear,
    /// 直した数。1本ごとの修理は1回だけ確定できる
    pub mended: usize,
    /// 出撃中か。この印が付いたまま読み戻したら、途中で抜けたとみなす
    pub out: bool,
    /// 途中で抜けた回数
    pub breaks: u32,
    /// 歩行の調整。何度でも、ただで変えられる
    pub tune: usize,
}
impl PartialEq for Contract { fn eq(&self, o: &Contract) -> bool { self.def.id == o.def.id && self.text() == o.text() } }
impl std::fmt::Debug for Contract { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{} {}", self.def.id, self.text()) } }
impl Contract {
    pub fn new(def: &'static ContractDef) -> Contract { Contract { def, legs: vec![], budget: def.budget, wear: mission(def.legs[0][0]).wear, mended: 0, out: false, breaks: 0, tune: 0 } }
    /// 次の1本の行き先の候補。もう無ければ空
    pub fn options(&self) -> &'static [&'static str] { if self.bust() { &[] } else { self.def.legs.get(self.legs.len()).copied().unwrap_or(&[]) } }
    /// 修理予算が赤字になった
    pub fn bust(&self) -> bool { self.budget < 0 }
    pub fn over(&self) -> bool { self.options().is_empty() }
    pub fn homes(&self) -> usize { self.legs.iter().filter(|l| l.home).count() }
    pub fn complete(&self) -> bool { self.homes() == self.def.legs.len() }
    /// 次の任務。条件は単発と同じで、出発時の損傷だけが違う
    pub fn mission(&self, pick: usize) -> Option<Mission> { let o = self.options(); o.get(pick.min(o.len().max(1) - 1)).map(|id| Mission { wear: self.wear, tune: self.tune, ..mission(id).clone() }) }
    /// 1本を終える。損傷を引き取り、予算を動かす
    pub fn settle(&mut self, r: &Run) {
        let ontime = r.won() && r.left > 0.0;
        self.budget += if ontime { self.def.ontime } else { 0 } - if r.won() { 0 } else { self.def.salvage };
        self.legs.push(Leg { id: r.m.id.to_string(), points: score::points(r, true), home: r.won(), ontime, left: self.budget });
        self.out = false;
        self.wear = r.mech.wear;
        // 回収された機体は、少なくとも立てるところまでは直して返される
        self.wear.gyro = self.wear.gyro.max(1);
    }
    /// 出撃する。帰るか諦めるまで印を残す
    pub fn depart(&mut self) { self.out = true; }
    /// 出撃の途中で抜けた。出撃前の状態から続けられるが、点を失う
    pub fn interrupt(&mut self) { if std::mem::take(&mut self.out) { self.breaks += 1; } }
    /// 直せる項目の番号
    pub fn needs(&self) -> Vec<usize> { (0..REPAIRS.len()).filter(|i| (REPAIRS[*i].needed)(&self.wear)).collect() }
    /// 選んだ修理をまとめて行う。予算を超える・組で重なる・直す所が無いなら、何も変えない
    pub fn repair(&mut self, picks: &[usize]) -> Result<(), &'static str> {
        if self.over() || self.mended >= self.legs.len() { return Err("いまは直せない"); }
        let mut g: Vec<u32> = vec![];
        for i in picks {
            let Some(d) = REPAIRS.get(*i) else { return Err("無い項目") };
            if !(d.needed)(&self.wear) { return Err("直す所が無い"); }
            if g.contains(&d.group) { return Err("同じ場所を二重に直せない"); }
            g.push(d.group);
        }
        let c = score::cost(picks);
        if c > self.budget { return Err("修理予算が足りない"); }
        self.budget -= c;
        self.wear = score::mended(&self.wear, picks);
        self.mended = self.legs.len();
        Ok(())
    }
    pub fn points(&self) -> i32 { (self.legs.iter().map(|l| l.points).sum::<i32>() + self.budget.max(0) + if self.complete() { self.def.bonus } else { 0 } - BREAK * self.breaks as i32).max(0) }
    pub fn rank(&self) -> char { score::rank(self.points(), &self.def.ranks) }
    pub fn route(&self) -> String { self.legs.iter().map(|l| l.id.trim_start_matches("MSN")).collect::<Vec<_>>().join("→") }
    /// 保存する1行の中身
    pub fn text(&self) -> String {
        let (w, b) = (&self.wear, |v: bool| v as u8);
        let mut s = format!("{},{},{},{},{},{},{},{},{},{},{},{},{}", self.budget, self.mended, b(self.out), self.breaks, w.knee[0], w.knee[1], w.leak[0], w.leak[1], w.gyro, w.noise, b(w.arm_l), b(w.arms[0]), b(w.arms[1]));
        // 標準のままなら書かない。前の版のゲームでも続きを読める
        if self.tune > 0 { s += &format!(",t{}", self.tune); }
        for l in &self.legs { s += &format!(",{}:{}:{}:{}:{}", l.id, l.points, b(l.home), b(l.ontime), l.left); }
        s
    }
    /// 1行から戻す。1つでもおかしければ None。壊れた機体で始めさせない
    pub fn parse(id: &str, f: &[&str]) -> Option<Contract> {
        let mut c = Contract::new(CONTRACTS.iter().find(|c| c.id == id)?);
        let bit = |s: &str| match s { "0" => Some(false), "1" => Some(true), _ => None };
        let part = |s: &str, max: f64| s.parse::<f64>().ok().filter(|v| (0.0..=max).contains(v));
        if f.len() < 13 { return None; }
        (c.budget, c.mended, c.out, c.breaks) = (f[0].parse().ok()?, f[1].parse().ok()?, bit(f[2])?, f[3].parse::<u32>().ok().filter(|n| *n < 1000)?);
        c.wear = Wear { knee: [part(f[4], 1.0)?, part(f[5], 1.0)?], leak: [part(f[6], 5.0)?, part(f[7], 5.0)?], gyro: f[8].parse().ok().filter(|g| (1..=GYROS).contains(g))?, noise: part(f[9], 1.0)?, arm_l: bit(f[10])?, arms: [bit(f[11])?, bit(f[12])?] };
        let mut rest = &f[13..];
        if let Some(t) = rest.first().and_then(|s| s.strip_prefix('t')) { c.tune = t.parse().ok().filter(|t| (1..TUNES.len()).contains(t))?; rest = &rest[1..]; }
        for (s, o) in rest.iter().zip(c.def.legs.iter().map(Some).chain(std::iter::repeat(None))) {
            let q: Vec<&str> = s.split(':').collect();
            if q.len() != 5 || !o?.contains(&q[0]) { return None; }
            c.legs.push(Leg { id: q[0].into(), points: q[1].parse().ok()?, home: bit(q[2])?, ontime: bit(q[3])?, left: q[4].parse().ok()? });
        }
        (c.mended <= c.legs.len()).then_some(c)
    }
}
