//! 契約。帰路を何本か続け、直しきれなかった損傷と修理予算だけを次へ渡す。
use crate::{mech::*, run::*, score, tables::*};

/// 終えた1本
#[derive(Clone, Debug, PartialEq)]
pub struct Leg { pub id: String, pub points: i32, pub home: bool, pub ontime: bool }

#[derive(Clone)]
pub struct Contract {
    pub def: &'static ContractDef,
    pub legs: Vec<Leg>,
    pub budget: i32,
    pub wear: Wear,
    /// 直した数。1本ごとの修理は1回だけ確定できる
    pub mended: usize,
}
impl Contract {
    pub fn new(def: &'static ContractDef) -> Contract { Contract { def, legs: vec![], budget: def.budget, wear: mission(def.legs[0][0]).wear, mended: 0 } }
    /// 次の1本の行き先の候補。もう無ければ空
    pub fn options(&self) -> &'static [&'static str] { if self.bust() { &[] } else { self.def.legs.get(self.legs.len()).copied().unwrap_or(&[]) } }
    /// 修理予算が赤字になった
    pub fn bust(&self) -> bool { self.budget < 0 }
    pub fn over(&self) -> bool { self.options().is_empty() }
    pub fn homes(&self) -> usize { self.legs.iter().filter(|l| l.home).count() }
    pub fn complete(&self) -> bool { self.homes() == self.def.legs.len() }
    /// 次の任務。条件は単発と同じで、出発時の損傷だけが違う
    pub fn mission(&self, pick: usize) -> Option<Mission> { let o = self.options(); o.get(pick.min(o.len().max(1) - 1)).map(|id| Mission { wear: self.wear, ..mission(id).clone() }) }
    /// 1本を終える。損傷を引き取り、予算を動かす
    pub fn settle(&mut self, r: &Run) {
        let ontime = r.won() && r.left > 0.0;
        self.legs.push(Leg { id: r.m.id.to_string(), points: score::points(r, true), home: r.won(), ontime });
        self.budget += if ontime { self.def.ontime } else { 0 } - if r.won() { 0 } else { self.def.salvage };
        self.wear = r.mech.wear;
        // 回収された機体は、少なくとも立てるところまでは直して返される
        self.wear.gyro = self.wear.gyro.max(1);
    }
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
    pub fn points(&self) -> i32 { (self.legs.iter().map(|l| l.points).sum::<i32>() + self.budget.max(0) + if self.complete() { self.def.bonus } else { 0 }).max(0) }
    pub fn rank(&self) -> char { score::rank(self.points(), &self.def.ranks) }
    pub fn route(&self) -> String { self.legs.iter().map(|l| l.id.trim_start_matches("MSN")).collect::<Vec<_>>().join("→") }
}
