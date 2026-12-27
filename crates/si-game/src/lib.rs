//! STEEL IGNITION の規則。
//!
//! 操作は [`Action`](action::Action) だけで受け取り、起きたことは [`Event`](action::Event) で返す。
//! 先読みの結果は進行([`Run`](run::Run))へ戻さない。計算の速さで勝敗が変わらないようにするため。
//!
//! 中身を増やす時は `tables/` の表に1行足す。
#[macro_use]
pub mod text;
pub mod action;
pub mod bot;
pub mod coach;
pub mod contract;
pub mod feats;
pub mod foe;
pub mod forecast;
pub mod fx;
pub mod mech;
pub mod profile;
pub mod random;
pub mod recorder;
pub mod replay;
pub mod run;
pub mod score;
pub mod tables;
pub mod training;

pub use action::{Action, Event, Switch};
pub use mech::{Mech, Side, Wear};
pub use run::{Loss, Outcome, Run};
pub use text::{Lv, Msg};
