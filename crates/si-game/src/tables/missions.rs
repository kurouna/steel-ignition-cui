//! 任務と契約。数字だけを変えて、得な作戦が入れ替わるようにする。
use super::*;
use crate::mech::*;
use std::borrow::Cow;

/// 何をしたら終わりか
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    /// 荷物を抱えた状態から回収船へ帰る
    Home,
    /// 整備と起動から始め、at にある荷物を取って帰る
    Fetch { at: [f64; 2] },
}
/// 途中の出来事。道のりの割合 at に来たら、表 INCIDENTS の what が起きる
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cue { pub at: f64, pub what: &'static str }


#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    /// 記録の鍵。変えると古い記録と繋がらなくなる
    pub id: Cow<'static, str>,
    pub name: &'static str,
    /// 何が厳しい任務か(1行)
    pub hint: &'static str,
    pub map: &'static str,
    pub goal: Goal,
    /// 期限 [秒] と、回収船までの距離 [m]
    pub limit: f64,
    pub dist: f64,
    pub gust: f64,
    pub mu: f64,
    /// スキャンが霧で戻らない割合
    pub fog: f64,
    /// これより重いと道全体がたわみ、足場が乱れる [t]
    pub deck: Option<f64>,
    /// 敵の再装填 [秒] と、隠れても残る見つかりやすさ
    pub reload: f64,
    pub seen: f64,
    pub fuel: f64,
    pub shells: u32,
    pub smoke: u32,
    pub foes: Cow<'static, [Spawn]>,
    pub cues: Cow<'static, [Cue]>,
    pub zones: Cow<'static, [Zone]>,
    /// 出発時の損傷。契約では、持ち越した損傷で置き換える
    pub wear: Wear,
    /// 歩行の調整(TUNES)。契約だけが変える
    pub tune: usize,
    /// 想定する最善の作戦(0 巡航とスモーク, 1 軽くして急ぐ, 2 隠れて歩く, 3 先に撃つ)。釣り合いの試験が照合する
    pub best: Option<usize>,
    /// ランダム任務の番号と、その中の候補番号。固定の任務は 0
    pub number: u32,
    pub draw: u32,
}
const DOG: &str = "watchdog";
const fn behind(gap: f64, x: f64, first: f64) -> Spawn { Spawn { foe: DOG, place: Place::Behind { gap, x }, first } }
const BASE: Mission = Mission {
    id: Cow::Borrowed(""), name: "", hint: "", map: "pier", goal: Goal::Home, limit: 60.0, dist: 130.0, gust: 0.30, mu: 0.45, fog: 0.0, deck: None, reload: 24.0, seen: 0.0, fuel: 0.8, shells: 9, smoke: 2,
    foes: Cow::Borrowed(&[]), cues: Cow::Borrowed(&[]), zones: Cow::Borrowed(&[]), wear: Wear::HURT, tune: 0, best: None, number: 0, draw: 0,
};
impl Default for Mission { fn default() -> Mission { BASE } }

pub static MISSIONS: [Mission; 5] = [
    Mission { id: Cow::Borrowed("MSN01"), name: "灰浜第三埠頭", hint: "潮が早い。急ぎたいが、膝がもたない", limit: 55.0,
        foes: Cow::Borrowed(&[behind(118.0, 0.0, 16.0)]), cues: Cow::Borrowed(&[Cue { at: 0.50, what: "shift" }]), best: Some(0), ..BASE },
    Mission { id: Cow::Borrowed("MSN04"), name: "霧の操車場", hint: "時間はある。見つかれば、必ず撃たれる", map: "railyard", limit: 170.0, gust: 0.15, fog: 0.55, reload: 7.0, seen: 0.20, smoke: 1,
        foes: Cow::Borrowed(&[behind(118.0, 0.0, 16.0)]), cues: Cow::Borrowed(&[Cue { at: 0.55, what: "gyro" }]),
        wear: Wear { noise: 0.25, ..Wear::HURT }, best: Some(2), ..BASE },
    Mission { id: Cow::Borrowed("MSN07"), name: "強風の高架", hint: "床は23tまで。敵はいない。重さと風が敵だ", map: "viaduct", limit: 45.0, gust: 0.36, mu: 0.50, deck: Some(23.0), reload: 99.0, fuel: 0.9, smoke: 3,
        cues: Cow::Borrowed(&[Cue { at: 0.40, what: "squall" }]), best: Some(1), ..BASE },
    Mission { id: Cow::Borrowed("MSN10"), name: "封鎖線の突破", hint: "番犬が道を塞ぐ。見通しがよく、隠れきれない", map: "blockade", limit: 85.0, dist: 150.0, gust: 0.15, mu: 0.48, reload: 8.0, seen: 0.42, fuel: 1.2, smoke: 1,
        foes: Cow::Borrowed(&[Spawn { foe: DOG, place: Place::Block { at: [5.0, 45.0] }, first: 20.0 }]), cues: Cow::Borrowed(&[Cue { at: 0.60, what: "leak_a" }]), best: Some(3), ..BASE },
    // 何もしなくても歩き着く。まず1度帰ってもらうための任務なので、釣り合いの比較には入れない
    Mission { id: Cow::Borrowed("MSN00"), name: "はじめての帰り道", hint: "急がなくていい。回収船まで歩き、膝をつけば成功", map: "yard", limit: 100.0, dist: 100.0, gust: 0.15, mu: 0.50, reload: 45.0, smoke: 4,
        foes: Cow::Borrowed(&[behind(118.0, 0.0, 30.0)]), wear: Wear { knee: [1.0, 0.85], ..Wear::NEW }, ..BASE },
];
/// 整備と起動から始める通しの任務
pub static FULL: Mission = Mission { id: Cow::Borrowed("FULL01"), name: "灰浜第三埠頭 往復", hint: "荷物を取りに行き、歩いて帰る。帰り道で追ってくる", goal: Goal::Fetch { at: [-8.0, 262.0] }, limit: 330.0, dist: 262.0, fuel: 1.6, reload: 28.0,
    foes: Cow::Borrowed(&[Spawn { foe: DOG, place: Place::Block { at: [24.0, 205.0] }, first: 45.0 }]), cues: Cow::Borrowed(&[Cue { at: 0.56, what: "ambush" }, Cue { at: 0.72, what: "shift" }, Cue { at: 0.86, what: "squall" }]), wear: Wear::NEW, ..BASE };
/// 操縦訓練。敵は撃たず、潮も満ちない
pub static TRAINING: Mission = Mission { id: Cow::Borrowed("TRAIN"), name: "操作訓練", hint: "敵は撃ってこない。落ち着いてやれ", limit: 760.0, dist: 300.0, fuel: 1.6, shells: 14, smoke: 4,
    foes: Cow::Borrowed(&[Spawn { foe: DOG, place: Place::Block { at: [28.0, 120.0] }, first: 1e9 }]), wear: Wear::NEW, ..BASE };

/// 敵も期限も無い練習。傷んだ機体と荷物で歩くかは、始める時に選ぶ
pub static RIDE: Mission = Mission { id: Cow::Borrowed("RIDE"), name: "フリーライド", hint: "敵も期限も無い。好きなだけ歩き、撃ち、倒れていい", limit: 600.0, dist: 200.0, fuel: 1.6, shells: 14, smoke: 4, ..BASE };

/// 契約。帰り道を何本か続け、損傷と修理予算を持ち越す
pub struct ContractDef {
    pub id: &'static str, pub name: &'static str,
    /// 1本ごとの行き先の候補(任務の id)
    pub legs: &'static [&'static [&'static str]],
    /// 修理予算の始まりと、期限内に帰るたびの加算、未帰還の回収費
    pub budget: i32, pub ontime: i32, pub salvage: i32,
    /// 全部帰った時の加点
    pub bonus: i32,
    /// 評価 S, A, B, C の下限
    pub ranks: [i32; 4],
}
pub static CONTRACTS: [ContractDef; 1] = [ContractDef { id: "CON1", name: "灰浜の三本", legs: &[&["MSN01"], &["MSN04", "MSN07"], &["MSN10"]], budget: 1840, ontime: 600, salvage: 1200, bonus: 1000, ranks: [18_500, 16_000, 12_000, 8_000] }];
/// 固定の任務を id で引く
pub fn mission(id: &str) -> &'static Mission { MISSIONS.iter().chain([&FULL, &TRAINING, &RIDE]).find(|m| m.id == id).unwrap_or_else(|| panic!("unknown mission: {id}")) }
