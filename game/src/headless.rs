//! 端末なしで動かす。画面の撮影・録画・試験で使う。
use crate::{app::*, i18n, oracle, store::*, ui};
use crossterm::event::KeyCode::{self, *};
use si_game::{forecast::Inline, profile::*};
use si_render::Canvas;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub fn opt(a: &[String], n: &str) -> Option<String> { a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned() }
/// 記録を読むだけで、書かない置き場所
struct ReadOnly(FileStore);
impl Store for ReadOnly { fn load(&mut self) -> Profile { self.0.load() } fn save(&mut self, _: &Profile) -> Result<(), &'static str> { Ok(()) } }
/// 台本の1文字をキーにする
pub fn keycode(c: char) -> KeyCode { match c { '\n' => Enter, '\t' => Tab, '\u{1b}' => Esc, '\u{8}' => Backspace, '^' => Up, '<' => Left, '>' => Right, '~' => Down, '%' => F(5), '$' => F(9), c => Char(c) } }

/// 端末を持たない App。answers が真なら、先読みを別の流れで解く
pub fn app(store: Box<dyn Store>, live: bool) -> App { App::new(store, if live { || Box::new(oracle::Thread::new()) } else { || Box::new(Inline::new(64)) }) }
pub fn wait(a: &mut App, sec: f64) { for _ in 0..(sec * 30.0).round() as usize { a.update(1.0 / 30.0); } }
/// キーを順に押す。'.' は1秒、',' は0.1秒待つ
pub fn keys(a: &mut App, s: &str) { for c in s.chars() { match c { '.' => wait(a, 1.0), ',' => wait(a, 0.1), c => { a.press(keycode(c)); a.update(1.0 / 30.0); } } } }

/// 撮影で、途中の先読みに使う通り数
static PATHS: AtomicUsize = AtomicUsize::new(64);
/// 1画面を書き出す
pub fn shot(a: &[String]) -> Result<(), String> {
    let (w, h) = match opt(a, "--size") { Some(s) => s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).ok_or("--size WxH")?, None => (280, 72) };
    // 記録は、場所を明示された時だけ読む。書くことはない
    let store: Box<dyn Store> = if std::env::var("STEEL_IGNITION_SAVE").is_ok() { Box::new(ReadOnly(FileStore::new(path()))) } else { Box::new(Memory::default()) };
    // 途中の先読みは捨てるので粗く解き、写す1枚だけを細かく解き直す
    if let Some(n) = opt(a, "--paths") { PATHS.store(n.parse::<usize>().ok().filter(|n| (1..=4096).contains(n)).ok_or("--paths 1..4096")?, Relaxed); }
    let mut g = App::new(store, || Box::new(Inline::quick(PATHS.load(Relaxed), 1024)));
    if let Some(l) = opt(a, "--lang") { i18n::set(i18n::find(&l)); }
    match opt(a, "--seed").and_then(|s| s.parse().ok()) { Some(n) => g.seed = n, None => g.deal(12345) }
    // 撮るたびに変わらないよう、日付は決めておく
    g.day = 20_814;
    keys(&mut g, &opt(a, "--keys").unwrap_or_default().replace("\\n", "\n").replace("\\e", "\u{1b}").replace("\\t", "\t"));
    if matches!(g.scene, Scene::Play(_)) { if let Some(s) = &mut g.play { s.ahead.refine(&s.run, 1024); } }
    let mut cv = Canvas::new(w, h);
    ui::draw(&mut cv, &g);
    match opt(a, "--svg") { Some(p) => std::fs::write(p, cv.to_svg()).map_err(|e| e.to_string())?, None => print!("{}", cv.to_text()) }
    Ok(())
}
