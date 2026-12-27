//! 効果の語彙。途中の出来事・被弾・修理は、どれも「値を書き換える」だけなので、同じ言葉で書く。
use crate::{mech::*, tables::Spawn};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    /// 膝の力を足し引きする。引く時は lim を下回らず、足す時は lim を超えない
    Knee { side: Side, add: f64, lim: f64 },
    /// 漏れる量 [L/s] を決め、油量の上限をかける
    Leak { side: Side, rate: f64, cap: f64 },
    Gyro(i32),
    /// スキャンの欠け率を足し引きする。lim の扱いは Knee と同じ
    Noise { add: f64, lim: f64 },
    ArmL(bool),
    Arm { slot: usize, on: bool },
    /// 突風を sec 秒だけ強める [m/s²]
    Gust { add: f64, sec: f64 },
    /// 抱えた荷物がずれる [m]
    Slip(f64),
    Foe(Spawn),
}
fn toward(v: f64, add: f64, lim: f64) -> f64 { if add < 0.0 { (v + add).max(lim).min(v) } else { (v + add).min(lim).max(v) } }

impl Fx {
    /// 持ち越す損傷に効く分。効いたら真
    pub fn on_wear(&self, w: &mut Wear) -> bool {
        match *self {
            Fx::Knee { side, add, lim } => w.knee[side.ix()] = toward(w.knee[side.ix()], add, lim),
            Fx::Leak { side, rate, .. } => w.leak[side.ix()] = rate,
            Fx::Gyro(n) => w.gyro = (w.gyro as i32 + n).clamp(0, GYROS as i32) as u32,
            Fx::Noise { add, lim } => w.noise = toward(w.noise, add, lim),
            Fx::ArmL(on) => w.arm_l = on,
            Fx::Arm { slot, on } => w.arms[slot] = on,
            _ => return false,
        }
        true
    }
}
