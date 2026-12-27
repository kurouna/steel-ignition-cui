//! 境界を越えるもの。入ってくる操作と、出ていく出来事。
use crate::{mech::Side, run::Outcome, text::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sensor { Fusion, Lidar, Thermal }

/// 入り切りするもの
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Switch { Lights, Radiator, Boost, Brace, Bus(usize), Isolate(Side) }

/// 操縦者にできることの全部。人も自動操縦もこれだけを使い、同じ代償を払う
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    /// 速度段を上下する / 直接指定する
    Gear(i32),
    GearTo(usize),
    /// 機体の方位を変える [rad] / 直接指定する [rad]
    Turn(f64),
    Head(f64),
    /// 胴体の向きを変える [rad] / 正面へ戻す
    Torso(f64),
    Center,
    Pitch(f64),
    /// 狙っている敵へ向く / 次の敵 / 次の部位 / 武器
    Face,
    NextFoe,
    NextPart,
    Part(usize),
    Weapon(usize),
    Fire,
    Set(Switch, bool),
    Sensor(Sensor),
    Ping,
    /// 表 `tables::DROPS` の番号
    Drop(usize),
    /// 荷物を抱える。回収船に着いていれば膝をついて終える
    Kneel,
    /// 起き上がる手順を進める(0 武器格納, 1 腕, 2 脚, 3 押し上げ)
    Recover(u8),
    /// 救難信号を出し、任務を諦める
    Abandon,
}

/// 起きたこと。記録係と画面の演出が読む
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Log(&'static str, Lv, Msg),
    /// 記録係が、直前の転倒率と比べて「好判断」を探す操作
    Move(Msg),
    /// 敵のロックを外した。直前の捕捉の度合い
    Evaded(Msg, f64, f64),
    Fell,
    Stood,
    Shot { weapon: usize, shake: f64 },
    Struck,
    /// 敵の弾が外れた
    Missed,
    /// 敵の部位を壊した。down なら敵が止まった
    Broke { part: &'static str, id: usize, down: bool },
    Shock(f64),
    Split(usize),
    Over(Outcome),
}
