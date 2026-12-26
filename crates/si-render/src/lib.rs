//! CUI向けの軽量描画エンジン。
//!
//! 目的は描画を安く済ませ、CPUを物理演算と先読みに回すこと。
//! 立体モデルは持たない。描くのは点群・線・文字札・計器だけ。機体の絵は持たない。
pub mod cell;
pub mod math;
pub mod view;
pub use cell::{cw, to_ascii, pal, sw, Canvas, Cell, Dots, Rgb};
pub use view::{Cam, View};
