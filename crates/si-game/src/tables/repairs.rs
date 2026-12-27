//! 修理。収支の請求と、契約の修理画面が同じ表を使う。
use crate::{fx::Fx, mech::*};

pub struct RepairDef { pub id: &'static str, pub name: &'static str, pub price: i32, pub fx: &'static [Fx],
    /// 直す所があるか
    pub needed: fn(&Wear) -> bool,
    /// 同時に選べない組(同じ膝の応急と交換)
    pub group: u32,
    /// 任務中に新しく要るようになったら収支へ載せるか
    pub billed: bool }
pub static REPAIRS: &[RepairDef] = &[
    RepairDef { id: "knee_r", name: "右膝 シリンダ交換", price: 780, fx: &[Fx::Knee { side: Side::R, add: 1.0, lim: 1.0 }], needed: |w| w.knee[1] < 0.9, group: 1, billed: true },
    RepairDef { id: "patch_r", name: "右膝 応急処置", price: 300, fx: &[Fx::Knee { side: Side::R, add: 0.13, lim: 0.85 }], needed: |w| w.knee[1] < 0.85, group: 1, billed: false },
    RepairDef { id: "knee_l", name: "左膝 シリンダ交換", price: 780, fx: &[Fx::Knee { side: Side::L, add: 1.0, lim: 1.0 }], needed: |w| w.knee[0] < 0.9, group: 2, billed: true },
    RepairDef { id: "patch_l", name: "左膝 応急処置", price: 300, fx: &[Fx::Knee { side: Side::L, add: 0.13, lim: 0.85 }], needed: |w| w.knee[0] < 0.85, group: 2, billed: false },
    RepairDef { id: "pipe_a", name: "A系 配管", price: 240, fx: &[Fx::Leak { side: Side::L, rate: 0.0, cap: 100.0 }], needed: |w| w.leak[0] > 0.0, group: 3, billed: true },
    RepairDef { id: "pipe_b", name: "B系 配管", price: 240, fx: &[Fx::Leak { side: Side::R, rate: 0.0, cap: 100.0 }], needed: |w| w.leak[1] > 0.0, group: 4, billed: true },
    RepairDef { id: "head", name: "頭部センサー", price: 220, fx: &[Fx::Noise { add: -1.0, lim: 0.05 }], needed: |w| w.noise > 0.12, group: 5, billed: true },
    RepairDef { id: "gyro", name: "ジャイロ 1基", price: 300, fx: &[Fx::Gyro(1)], needed: |w| w.gyro < GYROS, group: 6, billed: true },
    RepairDef { id: "arm_l", name: "左腕 駆動部", price: 420, fx: &[Fx::ArmL(true)], needed: |w| !w.arm_l, group: 7, billed: true },
    RepairDef { id: "gun", name: "主砲 再装着", price: 900, fx: &[Fx::Arm { slot: 0, on: true }], needed: |w| !w.arms[0], group: 8, billed: false },
    RepairDef { id: "mg", name: "30mm機関砲 再装着", price: 250, fx: &[Fx::Arm { slot: 1, on: true }], needed: |w| !w.arms[1], group: 9, billed: false },
];
