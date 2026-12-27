//! 機体。バランス・設備・損傷・積荷をまとめて持つ。
use crate::tables::*;
use si_sim::{balance::*, plant::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { L, R }
impl Side { pub fn ix(self) -> usize { self as usize } }

pub const GYROS: u32 = 3;
/// 回収する荷物 [t]
pub const CARGO_T: f64 = 1.8;
/// 燃料を捨てても残す量 [t]
pub const FUEL_KEEP: f64 = 0.2;
/// 捨てられない部分の重心の高さ [m]
pub const DRY_Z: f64 = 4.202;

/// 任務をまたいで残る損傷。契約が持ち越すのは、これと修理予算だけ
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wear {
    /// 左右の膝の力 0..1
    pub knee: [f64; 2],
    /// A系(左脚と腕), B系(右脚と腰) の漏れ [L/s]
    pub leak: [f64; 2],
    pub gyro: u32,
    /// スキャンが戻らない割合
    pub noise: f64,
    pub arm_l: bool,
    /// 主砲, 機関砲
    pub arms: [bool; 2],
}
impl Wear {
    pub const NEW: Wear = Wear { knee: [1.0; 2], leak: [0.0; 2], gyro: GYROS, noise: 0.0, arm_l: true, arms: [true; 2] };
    /// 右膝をやられ、B系が漏れている。多くの帰り道はここから始まる
    pub const HURT: Wear = Wear { knee: [1.0, 0.72], leak: [0.0, 1.8], noise: 0.10, ..Wear::NEW };
}
impl Default for Wear { fn default() -> Wear { Wear::NEW } }

#[derive(Clone, Debug)]
pub struct Mech {
    pub st: State,
    pub env: Env,
    pub plant: Plant,
    pub wear: Wear,
    pub carry: bool,
    /// 荷物がずれた量 [m]
    pub slip: f64,
    /// 捨てられない部分の重さ [t]
    pub dry: f64,
    /// 主砲の種類(tables::GUNS)
    pub gun: usize,
    pub armor: usize,
    /// スキャン強化。散布がこの倍率になる
    pub optics: f64,
    /// 主砲, 機関砲, スモーク弾
    pub ammo: [u32; 3],
    /// 歩行の調整(tables::TUNES)
    pub tune: usize,
}
impl Mech {
    pub fn new(wear: Wear, p: V2, yaw: f64) -> Mech {
        let mut m = Mech { st: State::new(p, yaw), env: Env::default(), plant: Plant::default(), wear, carry: false, slip: 0.0, dry: 18.8, gun: 0, armor: 0, optics: 1.0, ammo: [9, 180, 2], tune: 0 };
        m.plant.gun = wear.arms[0];
        m.settle();
        m
    }
    pub fn down(&self) -> bool { self.st.mode == Mode::Down }
    /// 損傷を設備へ、積荷をバランス計算へ渡す。損傷か積荷を変えたら必ず呼ぶ
    pub fn settle(&mut self) {
        self.plant.leak = self.wear.leak;
        self.env.load = self.weight() / 24.0;
        self.env.shift = DROPS.iter().fold([0.0; 2], |s, d| add(s, (d.shift)(self)));
        self.env.high = self.height();
        let t = &TUNES[self.tune];
        self.env.lag = LAG * self.plant.thick() * t.lag;
        self.plant.pump = t.pump;
        self.st.w = self.env.omega();
        let k = [0, 1].map(|k| self.wear.knee[k] * self.plant.strength(k));
        // 強い脚の力を弱い脚へ回す
        let d = (k[0] - k[1]) * t.even;
        self.env.knee = if d > 0.0 { [k[0] - d, k[1] + d * PASS] } else { [k[0] - d * PASS, k[1] + d] };
    }
    /// いまの全備重量 [t]
    pub fn weight(&self) -> f64 { self.dry + DROPS.iter().map(|d| (d.carried)(self)).sum::<f64>() }
    /// 全備の重心の高さ [m]。全部積んだ新品の機体で COM_H になる
    pub fn height(&self) -> f64 { (self.dry * DRY_Z + DROPS.iter().map(|d| (d.carried)(self) * d.z).sum::<f64>()) / self.weight() }
    /// 番号 i の物を捨てた後の機体。捨てられないなら None
    pub fn without(&self, i: usize) -> Option<Mech> {
        let d = DROPS.get(i)?;
        if (d.loose)(self) <= 0.0 { return None; }
        let mut m = self.clone();
        (d.off)(&mut m);
        m.settle();
        Some(m)
    }
    /// 起立に使える油圧 [MPa]。生きている系のうち高い方
    pub fn lift(&self) -> f64 { self.plant.press[0].max(self.plant.press[1]) }
    /// 起き上がれる見込みがあるか。遮断は戻せるので、油量と漏れで判断する
    pub fn can_rise(&self) -> bool { self.wear.gyro > 0 && (0..2).any(|k| self.plant.ceiling(k) > LIFT) }
}
/// 強い脚から弱い脚へ回した力のうち、届く割合
const PASS: f64 = 0.7;
/// 起立に要る油圧 [MPa]
pub const LIFT: f64 = 21.0;
