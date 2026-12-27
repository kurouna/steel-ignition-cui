//! 速度段・武器・捨てられる物・整備で選ぶ装備。
use crate::mech::*;
use si_sim::balance::V2;

/// 速度段 (名前, m/s)
pub const GEARS: [(&str, f64); 6] = [("後退", -1.2), ("停止", 0.0), ("徐行", 1.6), ("巡航", 3.2), ("早足", 4.0), ("全速", 4.8)];
pub const STOP: usize = 1;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Shell, Burst, Smoke }
pub struct WeaponDef {
    pub id: &'static str, pub name: &'static str, pub note: &'static str, pub kind: Kind,
    pub reload: f64, /// 1回に使う弾
    pub burst: u32, /// 反動 [N·s]
    pub kick: f64, pub heat: f64, /// 発砲で増える発見度
    pub flare: f64, pub shake: f64, pub price: i32, /// 残弾の呼び名
    pub round: &'static str, /// 厚い部位を抜けるか
    pub pierce: bool, pub mass: f64,
}
/// 主砲の種類。機体の `gun` が番号
pub static GUNS: [WeaponDef; 2] = [
    WeaponDef { id: "gun120", name: "120mm砲 徹甲", note: "反動 30kN·s", kind: Kind::Shell, reload: 6.0, burst: 1, kick: 30_000.0, heat: 38.0, flare: 0.45, shake: 1.6, price: 90, round: "120mm弾", pierce: true, mass: 2.6 },
    WeaponDef { id: "gun75", name: "75mm砲 徹甲", note: "反動 14kN·s", kind: Kind::Shell, reload: 4.0, burst: 1, kick: 14_000.0, heat: 22.0, flare: 0.35, shake: 0.9, price: 45, round: "75mm弾", pierce: false, mass: 1.4 },
];
pub static MG30: WeaponDef = WeaponDef { id: "mg30", name: "30mm機関砲", note: "照準を乱す", kind: Kind::Burst, reload: 1.2, burst: 10, kick: 2_700.0, heat: 9.0, flare: 0.25, shake: 0.4, price: 1, round: "30mm弾", pierce: false, mass: 0.6 };
pub static SMOKE: WeaponDef = WeaponDef { id: "smoke", name: "スモーク弾", note: "双方の目隠し", kind: Kind::Smoke, reload: 3.0, burst: 1, kick: 0.0, heat: 0.0, flare: 0.0, shake: 0.0, price: 40, round: "スモーク弾", pierce: false, mass: 0.0 };
/// 操作の 1 / 2 / 3 に当たる武器
pub fn weapon(m: &Mech, slot: usize) -> &'static WeaponDef { match slot { 0 => &GUNS[m.gun], 1 => &MG30, _ => &SMOKE } }

/// 途中で捨てられる物
pub struct DropDef {
    pub id: &'static str, pub name: &'static str, pub lost: &'static str,
    /// いま積んでいる重さ [t] と、捨てれば軽くなる重さ。後者が 0 なら捨てられない
    pub carried: fn(&Mech) -> f64, pub loose: fn(&Mech) -> f64,
    /// 重心のずれ(機体座標)[m]
    pub shift: fn(&Mech) -> V2,
    /// 積んである高さ [m]
    pub z: f64,
    pub off: fn(&mut Mech),
    /// 収支から引く額
    pub fee: fn(&Mech) -> i32,
}
fn on(b: bool, v: f64) -> f64 { if b { v } else { 0.0 } }
pub static DROPS: &[DropDef] = &[
    // 右腕の主砲は、左腕で抱える荷物と釣り合う重りでもある
    DropDef { id: "gun", name: "主砲", lost: "主砲が撃てない", carried: |m| on(m.wear.arms[0], GUNS[m.gun].mass), loose: |m| on(m.wear.arms[0], GUNS[m.gun].mass),
        shift: |m| if m.wear.arms[0] { [0.0; 2] } else { [-0.05, -0.03] }, z: 6.0, off: |m| { m.wear.arms[0] = false; m.plant.gun = false; }, fee: |_| 900 },
    DropDef { id: "mg", name: "30mm機関砲", lost: "機関砲が撃てない", carried: |m| on(m.wear.arms[1], MG30.mass), loose: |m| on(m.wear.arms[1], MG30.mass),
        shift: |m| if m.wear.arms[1] { [0.0; 2] } else { [0.03, 0.0] }, z: 5.0, off: |m| m.wear.arms[1] = false, fee: |_| 250 },
    DropDef { id: "fuel", name: "燃料", lost: "約80秒ぶんだけ残す", carried: |m| m.plant.fuel, loose: |m| { let f = m.plant.fuel - FUEL_KEEP; on(f > 0.05, f) },
        shift: |_| [0.0; 2], z: 4.0, off: |m| m.plant.fuel = m.plant.fuel.min(FUEL_KEEP), fee: |m| ((m.plant.fuel - FUEL_KEEP).max(0.0) * 400.0) as i32 },
    DropDef { id: "cargo", name: "荷物", lost: "回収報酬を失う", carried: |m| on(m.carry, CARGO_T), loose: |m| on(m.carry, CARGO_T),
        shift: |m| if m.carry { [-0.11 - m.slip, 0.06] } else { [0.0; 2] }, z: 4.6, off: |m| m.carry = false, fee: |_| 0 },
];
/// 荷物の番号
pub const CARGO: usize = 3;

/// 歩行の調整。機体の癖に合わせて、同じ部品のまま足取りを変える。タダだが、どれも何かを失う
pub struct TuneDef {
    pub id: &'static str, pub name: &'static str, pub note: &'static str,
    /// 弁の遅れ、脚の消費電力と発熱、左右の脚力をならす割合
    pub lag: f64, pub pump: f64, pub even: f64,
}
pub static TUNES: &[TuneDef] = &[
    TuneDef { id: "std", name: "標準", note: "出荷時の設定", lag: 1.0, pump: 1.0, even: 0.0 },
    TuneDef { id: "quick", name: "機敏", note: "弁を速く動かす。踏み直しが間に合うが、少し熱くなる", lag: 0.5, pump: 1.12, even: 0.0 },
    TuneDef { id: "cool", name: "温存", note: "弁を穏やかに動かす。膝が冷えるが、踏み直しが遅れる", lag: 1.6, pump: 0.86, even: 0.0 },
    TuneDef { id: "even", name: "均等", note: "強い脚の余力を弱い脚へ回す。左右の差が大きいほど得で、差が無ければ熱いだけ", lag: 1.0, pump: 1.12, even: 0.22 },
];

/// 整備で選ぶ装備。(名前, 重さ [t], 効き目)
pub struct Choice { pub name: &'static str, pub mass: f64, pub fit: fn(&mut Mech) }
pub struct Bay { pub name: &'static str, pub options: &'static [Choice], /// 途中で減る(捨てる・燃える)物は、機体の重さに含めず別に数える
    pub loose: bool }
/// 装備の欄の数
pub const NBAYS: usize = 6;
pub static BAYS: [Bay; NBAYS] = [
    Bay { name: "右腕 主砲", options: &[Choice { name: "120mm砲 2.6t", mass: 2.6, fit: |m| m.gun = 0 }, Choice { name: "75mm砲 1.4t", mass: 1.4, fit: |m| m.gun = 1 }, Choice { name: "なし", mass: 0.0, fit: |m| { m.wear.arms[0] = false; m.plant.gun = false; } }], loose: true },
    Bay { name: "弾薬", options: &[Choice { name: "7発 0.3t", mass: 0.3, fit: |m| m.ammo[0] = 7 }, Choice { name: "14発 0.6t", mass: 0.6, fit: |m| m.ammo[0] = 14 }, Choice { name: "28発 1.2t", mass: 1.2, fit: |m| m.ammo[0] = 28 }], loose: false },
    Bay { name: "肩", options: &[Choice { name: "空き", mass: 0.0, fit: |m| m.ammo[2] = 2 }, Choice { name: "スモーク弾 0.7t", mass: 0.7, fit: |m| m.ammo[2] = 8 }, Choice { name: "スキャン強化 1.5t", mass: 1.5, fit: |m| { m.ammo[2] = 2; m.optics = 0.6; } }], loose: false },
    Bay { name: "増加装甲", options: &[Choice { name: "なし", mass: 0.0, fit: |m| m.armor = 0 }, Choice { name: "脚部 1.8t", mass: 1.8, fit: |m| m.armor = 1 }, Choice { name: "全身 3.6t", mass: 3.6, fit: |m| m.armor = 2 }], loose: false },
    Bay { name: "燃料", options: &[Choice { name: "1/3 0.8t", mass: 0.8, fit: |m| m.plant.fuel = 0.8 }, Choice { name: "2/3 1.6t", mass: 1.6, fit: |m| m.plant.fuel = 1.6 }, Choice { name: "満載 2.4t", mass: 2.4, fit: |m| m.plant.fuel = 2.4 }], loose: true },
    Bay { name: "歩行調整", options: &[Choice { name: "標準", mass: 0.0, fit: |m| m.tune = 0 }, Choice { name: "機敏", mass: 0.0, fit: |m| m.tune = 1 }, Choice { name: "温存", mass: 0.0, fit: |m| m.tune = 2 }, Choice { name: "均等", mass: 0.0, fit: |m| m.tune = 3 }], loose: false },
];
/// 装備を組んだ機体の、捨てられない部分の重さ
const FRAME_T: f64 = 18.3;
/// 装備と起動のしかた。quick なら暖機を省き、期限に余裕を残す代わりに、油が冷えたまま歩き出す
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kit { pub bays: [usize; NBAYS], pub quick: bool }
impl Default for Kit { fn default() -> Kit { Kit { bays: [0, 1, 0, 0, 1, 0], quick: false } } }
impl Kit {
    pub fn fit(&self, m: &mut Mech) {
        for (b, k) in BAYS.iter().zip(self.bays) { (b.options[k].fit)(m); }
        m.dry = FRAME_T + BAYS.iter().zip(self.bays).filter(|q| !q.0.loose).map(|(b, k)| b.options[k].mass).sum::<f64>();
        if self.quick { m.plant.chill(); }
        m.settle();
    }
}
