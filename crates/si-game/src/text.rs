//! 未翻訳の文。原文(日本語)を鍵のまま運び、訳すのは描く時だけにする。
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Msg { pub key: &'static str, pub args: Vec<String> }
impl From<&'static str> for Msg { fn from(key: &'static str) -> Msg { Msg { key, args: vec![] } } }

/// `msg!("残り{0}秒", 12)`。値も訳の対象になる(部位名など)
#[macro_export]
macro_rules! msg {
    ($k:expr $(, $a:expr)* $(,)?) => { $crate::text::Msg { key: $k, args: vec![$($a.to_string()),*] } };
}

/// 記録の重さ。色に対応する
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lv { Info, Good, Caution, Warn, Radio }
