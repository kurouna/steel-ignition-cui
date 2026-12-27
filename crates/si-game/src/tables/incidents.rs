//! 帰り道の途中で起きること、被弾で壊れる順、踏むと足場が変わる地面。
use super::*;
use crate::{fx::Fx, mech::*};

/// 途中の出来事。出発時の作戦が裏目に出る瞬間を作る
pub struct IncidentDef { pub id: &'static str, pub say: &'static str, pub fx: &'static [Fx], /// 起きてよい条件
    pub ok: fn(&Mech) -> bool, /// ランダム任務で使うか
    pub random: bool }
pub static INCIDENTS: &[IncidentDef] = &[
    IncidentDef { id: "leak_a", say: "A系にも漏れ。左脚の力が落ちていく", fx: &[Fx::Leak { side: Side::L, rate: 1.1, cap: 62.0 }], ok: |m| m.wear.leak[0] == 0.0, random: true },
    IncidentDef { id: "leak_b", say: "B系に漏れ。右脚の力が落ちていく", fx: &[Fx::Leak { side: Side::R, rate: 1.4, cap: 58.0 }], ok: |m| m.wear.leak[1] == 0.0, random: true },
    IncidentDef { id: "gyro", say: "ジャイロ1基 停止。先読みが粗くなる", fx: &[Fx::Gyro(-1)], ok: |m| m.wear.gyro > 1, random: true },
    IncidentDef { id: "squall", say: "突風が来る。14秒", fx: &[Fx::Gust { add: 0.14, sec: 14.0 }], ok: |_| true, random: true },
    IncidentDef { id: "ambush", say: "後方に新しい反応。もう1機いる", fx: &[Fx::Foe(Spawn { foe: "watchdog", place: Place::Behind { gap: 105.0, x: 14.0 }, first: 12.0 })], ok: |_| true, random: true },
    IncidentDef { id: "shift", say: "荷物がずれた。左へ傾く", fx: &[Fx::Slip(0.10)], ok: |m| m.carry && m.slip == 0.0, random: true },
    IncidentDef { id: "dust", say: "粉じん。スキャンの映りが悪くなる", fx: &[Fx::Noise { add: 0.12, lim: 0.45 }], ok: |m| m.wear.noise < 0.4, random: true },
];

/// 被弾で壊れる所。上から順に、条件に合う最初の1つが起きる
pub struct HitDef { pub sys: &'static str, pub say: &'static str, pub fx: &'static [Fx], pub ok: fn(&Mech) -> bool, /// 「脚部 被弾」として数える
    pub legs: bool, /// 続けて出す文
    pub also: &'static [(&'static str, &'static str)] }
pub static HITS: &[HitDef] = &[
    HitDef { sys: "DMG", say: "右膝 貫通。シリンダ2本中1本喪失", fx: &[Fx::Knee { side: Side::R, add: -1.0, lim: 0.72 }, Fx::Leak { side: Side::R, rate: 1.8, cap: 100.0 }, Fx::Noise { add: 0.10, lim: 0.10 }], ok: |m| m.wear.knee[1] > 0.9, legs: false,
        also: &[("HYD", "B系 漏れ 1.8 L/s。[I] で止める"), ("OPS", "カガリ、右膝をやられたな。早足から上は使うな")] },
    HitDef { sys: "DMG", say: "左腕 駆動部 停止。30mm 使用不可", fx: &[Fx::ArmL(false)], ok: |m| m.wear.arm_l && !m.carry && m.armor < 2, legs: false, also: &[] },
    HitDef { sys: "DMG", say: "左膝 被弾。脚の力が落ちた", fx: &[Fx::Knee { side: Side::L, add: -1.0, lim: 0.70 }], ok: |m| m.wear.knee[0] > 0.9, legs: false, also: &[] },
    HitDef { sys: "DMG", say: "左脚 被弾。脚の力がさらに落ちた", fx: &[Fx::Knee { side: Side::L, add: -0.12, lim: 0.30 }], ok: |m| m.wear.knee[0] > 0.45 && m.wear.knee[0] >= m.wear.knee[1], legs: true, also: &[] },
    HitDef { sys: "DMG", say: "右脚 被弾。脚の力がさらに落ちた", fx: &[Fx::Knee { side: Side::R, add: -0.12, lim: 0.30 }], ok: |m| m.wear.knee[1] > 0.45, legs: true, also: &[] },
    HitDef { sys: "DMG", say: "頭部 被弾。スキャンの欠けが増えた", fx: &[Fx::Noise { add: 0.15, lim: 0.60 }], ok: |_| true, legs: false, also: &[] },
];

/// 地面の見せ方
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { Soil, Debris, Danger }
pub struct GroundDef { pub id: &'static str, pub name: &'static str, /// 着地のばらつきの増分 [m] と、摩擦の減り
    pub rough: f64, pub slick: f64, /// 支えられる重さ [t]。超えた1tごとに 0.06m 乱れる
    pub bears: Option<f64>, pub tone: Tone }
pub static GROUNDS: &[GroundDef] = &[
    GroundDef { id: "mud", name: "泥", rough: 0.02, slick: 0.12, bears: None, tone: Tone::Soil },
    GroundDef { id: "rubble", name: "瓦礫", rough: 0.07, slick: 0.0, bears: None, tone: Tone::Debris },
    GroundDef { id: "weak", name: "弱い床 23t", rough: 0.0, slick: 0.0, bears: Some(23.0), tone: Tone::Danger },
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone { pub lo: [f64; 2], pub hi: [f64; 2], pub ground: &'static str }
impl Zone {
    pub fn has(&self, p: [f64; 2]) -> bool { p[0] > self.lo[0] && p[0] < self.hi[0] && p[1] > self.lo[1] && p[1] < self.hi[1] }
    pub fn def(&self) -> &'static GroundDef { get(GROUNDS, self.ground) }
}
