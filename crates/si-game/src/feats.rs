//! 称号。帰り方の幅を見せ、次に試したくなることを作る。得点には入れない。
use crate::{recorder::*, run::*, score, tables::*};

/// 帰還した1本が条件を満たせば付く
pub struct Feat { pub id: &'static str, pub name: &'static str, pub how: &'static str, pub got: fn(&Run, &Recorder) -> bool }
/// 評価S の称号だけは、契約と単発で点の数え方が違うので別に見る
const ACE: &str = "ace";
pub static FEATS: &[Feat] = &[
    Feat { id: "clean", name: "完全帰還", how: "荷物あり・転倒なし・捨てた物なしで帰る", got: |r, _| score::clean(r) },
    Feat { id: "untouched", name: "無傷", how: "敵のいる帰り道を、1発も受けずに帰る", got: |r, _| !r.foes.is_empty() && r.struck == 0 },
    Feat { id: "ghost", name: "影", how: "敵に一度も狙われずに帰る", got: |r, _| !r.foes.is_empty() && !r.spotted },
    Feat { id: "silent", name: "沈黙", how: "敵がいても、1発も撃たずに帰る", got: |r, _| !r.foes.is_empty() && r.used == [0; 3] },
    Feat { id: "disarm", name: "砲封じ", how: "敵の主砲を壊して帰る", got: |r, _| r.foes.iter().any(|e| e.lost(Role::Gun) > 0) },
    Feat { id: "brink", name: "紙一重", how: "転倒率80%から、倒れずに立て直して帰る", got: |r, c| r.falls == 0 && c.hist.iter().any(|s| s.p_fall >= 0.8) },
    Feat { id: "phoenix", name: "七転び八起き", how: "2回倒れても、起き上がって帰る", got: |r, _| r.falls >= 2 },
    Feat { id: "tide", name: "潮際", how: "期限の残り5秒以内に帰る", got: |r, _| r.left > 0.0 && r.left <= 5.0 },
    Feat { id: "bare", name: "身ひとつ", how: "武器を全部捨て、荷物を持って帰る", got: |r, _| r.mech.carry && !r.mech.wear.arms[0] && !r.mech.wear.arms[1] },
    Feat { id: ACE, name: "達人", how: "評価S で帰る", got: |_, _| false },
];
pub fn find(id: &str) -> Option<&'static Feat> { FEATS.iter().find(|f| f.id == id) }
/// この1本で条件を満たした称号
pub fn earned(r: &Run, c: &Recorder, contract: bool) -> Vec<&'static str> { if r.calm || !r.won() { return vec![]; } let s = score::rank(score::points(r, contract), &score::RANKS) == 'S'; FEATS.iter().filter(|f| (f.got)(r, c) || f.id == ACE && s).map(|f| f.id).collect() }
