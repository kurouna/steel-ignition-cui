//! 敵。形は描かず、部位の名前・位置・大きさだけを持つ。
use si_sim::balance::V2;

/// 部位が壊れると何が起きるか
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role { Core, Eye, Gun, Leg }
#[derive(Debug)]
pub struct PartDef { pub name: &'static str, pub at: V2, pub r: f64, pub role: Role, /// 徹甲弾(120mm)でしか抜けない
    pub thick: bool }
#[derive(Debug)]
pub struct FoeDef { pub id: &'static str, pub name: &'static str, pub parts: &'static [PartDef], /// 脚が無傷 / 1本 / 2本やられた時の速さ [m/s]
    pub speed: [f64; 3], /// 当てた時にこちらへ与える力積 [N·s]
    pub hit: f64, /// ランダム任務で使うか
    pub random: bool }

pub static FOES: &[FoeDef] = &[FoeDef {
    id: "watchdog", name: "WD-4 番犬", speed: [1.8, 0.7, 0.0], hit: 9_000.0, random: true,
    parts: &[
        PartDef { name: "動力部", at: [0.0, -0.2], r: 0.75, role: Role::Core, thick: true },
        PartDef { name: "砲塔センサー", at: [0.1, 1.7], r: 0.40, role: Role::Eye, thick: false },
        PartDef { name: "主砲基部", at: [0.0, 0.9], r: 0.50, role: Role::Gun, thick: true },
        PartDef { name: "右前膝", at: [1.9, -1.5], r: 0.45, role: Role::Leg, thick: false },
        PartDef { name: "左前膝", at: [-1.9, -1.5], r: 0.45, role: Role::Leg, thick: false },
    ],
}];
/// 部位を壊した時に出す文
pub fn broke(r: Role) -> &'static str { match r { Role::Core => "。停止", Role::Eye => "。目を潰した", Role::Gun => "。もう撃てない", Role::Leg => "。旋回と装填が遅くなる" } }

/// 敵をどこへ、いつ撃てる状態で置くか
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawn { pub foe: &'static str, pub place: Place, /// 最初に撃つまでの秒
    pub first: f64 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// 機体の北側 gap m から追ってくる。x は並びの横ずれ
    Behind { gap: f64, x: f64 },
    /// 決まった場所で道を塞ぐ
    Block { at: V2 },
}
