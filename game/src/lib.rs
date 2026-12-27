//! STEEL IGNITION 本編。規則は `si-game`、描画は `si-render` にあり、ここは場面・キー・計器・端末を受け持つ。
#[macro_use]
pub mod i18n;
pub mod app;
pub mod bench;
pub mod command;
pub mod demo;
pub mod headless;
pub mod keys;
pub mod oracle;
pub mod session;
pub mod sound;
pub mod store;
pub mod term;
pub mod ui;
