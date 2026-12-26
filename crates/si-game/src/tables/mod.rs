//! 増やす中身の表。1行足せば、進行・画面・試験のすべてに現れる。
//!
//! 名前と文は日本語の原文で書き、訳は `game/lang/` に置く(`python tools/lang.py` が不足を出す)。
mod foes;
mod gear;
mod incidents;
mod maps;
mod missions;
mod repairs;

pub use foes::*;
pub use gear::*;
pub use incidents::*;
pub use maps::*;
pub use missions::*;
pub use repairs::*;

/// 表から id で引く
pub trait Named { fn id(&self) -> &'static str; }
macro_rules! named { ($($t:ty),*) => { $(impl Named for $t { fn id(&self) -> &'static str { self.id } })* } }
named!(FoeDef, WeaponDef, DropDef, IncidentDef, MapDef, GroundDef, RepairDef);
pub fn find<T: Named>(table: &'static [T], id: &str) -> Option<&'static T> { table.iter().find(|x| x.id() == id) }
/// 表の中に必ずあるもの。表どうしの参照切れは試験 `tables_are_closed` が見つける
pub fn get<T: Named>(table: &'static [T], id: &str) -> &'static T { find(table, id).unwrap_or_else(|| panic!("unknown id: {id}")) }
