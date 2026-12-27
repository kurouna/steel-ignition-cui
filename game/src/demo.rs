//! 実演の録画。台本どおりに遊び、変わったセルだけを書き出す。動画にするのは tools/record/record.py。
//!
//! 形式: `SIF1`、幅・高さ・毎秒の枚数(u16)。1枚ごとに、件数(u32)と
//! 14バイトのセル(位置 u32、桁数<<24|文字 u32、文字色3、背景色3)。数は全部リトルエンディアン。
//! 音は、画面と同じ長さの WAV(48kHz、16ビット、左右)を隣に置く。
use crate::{app::*, headless::*, i18n, ui};
use crossterm::event::KeyCode::*;
use si_game::{bot::Pilot, forecast::Inline, profile::*, tables::MISSIONS};
use si_audio::{Mixer, RATE};
use si_render::Canvas;
use std::io::Write;

/// 1920x1080 にちょうど収まる桁数
const SIZE: (usize, usize) = (240, 60);
const FPS: u16 = 30;

struct Reel<W: Write> { out: W, prev: Option<Canvas>, left: usize, app: App, mixer: Mixer, pcm: Vec<f32> }
impl<W: Write> Reel<W> {
    /// sec 秒ぶんを撮る。each は1枚ごとに呼ばれ、偽を返すと打ち切る
    fn roll(&mut self, sec: f64, mut each: impl FnMut(&mut App, usize) -> bool) -> std::io::Result<()> {
        for i in 0..(sec * FPS as f64) as usize {
            if self.left == 0 || !each(&mut self.app, i) { break; }
            self.left -= 1;
            self.app.update(1.0 / FPS as f64);
            self.listen();
            self.frame()?;
        }
        Ok(())
    }
    /// 1枚ぶんの音を作る
    fn listen(&mut self) {
        let (cues, bed) = self.app.sounds();
        self.mixer.bed(bed);
        for c in cues { self.mixer.play(c); }
        let n = self.pcm.len();
        self.pcm.resize(n + (RATE / FPS as u32) as usize * 2, 0.0);
        self.mixer.render(&mut self.pcm[n..]);
    }
    fn frame(&mut self) -> std::io::Result<()> {
        let mut cv = Canvas::new(SIZE.0, SIZE.1);
        ui::draw(&mut cv, &self.app);
        let mut b = vec![];
        let mut n = 0u32;
        for (i, c) in cv.cells.iter().enumerate() {
            if c.cont || self.prev.as_ref().is_some_and(|p| p.cells[i] == *c) { continue; }
            n += 1;
            b.extend((i as u32).to_le_bytes());
            b.extend(((si_render::cw(c.ch) as u32) << 24 | c.ch as u32).to_le_bytes());
            b.extend([c.fg.0, c.fg.1, c.fg.2, c.bg.0, c.bg.1, c.bg.2]);
        }
        self.out.write_all(&n.to_le_bytes())?;
        self.out.write_all(&b)?;
        self.prev = Some(cv);
        Ok(())
    }
    fn wait(&mut self, sec: f64) -> std::io::Result<()> { self.roll(sec, |_, _| true) }
    fn press(&mut self, k: crossterm::event::KeyCode, sec: f64) -> std::io::Result<()> { if self.left > 0 { self.app.press(k); } self.wait(sec) }
    /// カーソルを項目まで動かして決める
    fn choose(&mut self, i: Item) -> std::io::Result<()> { while self.left > 0 && self.app.item() != i { self.press(Down, 0.25)?; } self.wait(0.9)?; self.press(Enter, 0.0) }
    /// 自動操縦で、検証の画面が出るまで
    fn fly(&mut self, plan: usize) -> std::io::Result<()> {
        let mut p = Pilot::new(plan);
        self.roll(150.0, |a, i| { if i % 3 == 0 { if let Some(s) = a.play.as_mut().filter(|s| !s.run.over()) { p.think(&mut s.run); } } matches!(a.scene, Scene::Play(_)) })
    }
}
/// 台本: 封鎖線を撃って抜けて帰る → 記録と称号が載る → 床が重さに耐えない高架で主砲を捨て、急ぎすぎて倒れる → 原因を見て、起き上がる
fn script<W: Write>(out: W, frames: usize) -> std::io::Result<(W, usize, Vec<f32>)> {
    let mut app = App::new(Box::new(Memory(Profile { trained: true, ..Profile::default() })), || Box::new(Inline::new(1024)));
    // 撮るたびに変わらないよう、日付は決めておく
    app.day = 20_814;
    let mut r = Reel { out, prev: None, left: frames, app, mixer: Mixer::new(), pcm: vec![] };
    r.out.write_all(b"SIF1")?;
    for v in [SIZE.0 as u16, SIZE.1 as u16, FPS] { r.out.write_all(&v.to_le_bytes())?; }
    r.app.menu = menu().iter().position(|i| matches!(i, Item::Contract(_))).unwrap();
    r.wait(1.6)?;
    r.choose(Item::Solo(MISSIONS.iter().position(|m| m.id == "MSN10").unwrap()))?;
    r.wait(4.0)?;
    r.press(Enter, 0.0)?;
    r.fly(3)?;
    r.wait(6.0)?;
    r.press(Enter, 1.8)?;
    r.app.menu = menu().iter().position(|i| *i == Item::Solo(MISSIONS.iter().position(|m| m.id == "MSN07").unwrap())).unwrap();
    r.wait(1.0)?;
    r.press(Enter, 3.0)?;
    r.press(Enter, 1.5)?;
    r.press(Char('j'), 3.5)?;
    r.press(Char('1'), 1.5)?;
    r.press(Char('w'), 0.6)?;
    r.press(Char('w'), 1.5)?;
    r.press(Char('w'), 0.4)?;
    r.press(Char('w'), 0.0)?;
    r.roll(20.0, |a, _| a.play.as_ref().is_some_and(|s| !s.run.down()))?;
    r.wait(2.5)?;
    r.press(F(5), 5.0)?;
    r.press(F(5), 0.6)?;
    for c in ['f', 'j', 'j', 'j', 'k'] { r.press(Char(c), 0.45)?; }
    // 圧が戻るまで待って立つ
    r.roll(12.0, |a, _| { let up = a.play.as_ref().is_some_and(|s| s.run.mech.lift() > si_game::mech::LIFT + 0.5); if up { a.press(Char(' ')); } !up })?;
    r.wait(2.5)?;
    Ok((r.out, frames - r.left, r.pcm))
}
fn wav(pcm: &[f32]) -> Vec<u8> {
    let n = pcm.len() as u32 * 2;
    let mut b = vec![];
    b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes());
    for v in [1u16, 2] { b.extend(v.to_le_bytes()); }
    for v in [RATE, RATE * 4] { b.extend(v.to_le_bytes()); }
    for v in [4u16, 16] { b.extend(v.to_le_bytes()); }
    b.extend(b"data"); b.extend(n.to_le_bytes());
    for s in pcm { b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
    b
}
pub fn write(a: &[String]) -> Result<(), String> {
    let p = a.get(1).filter(|p| !p.starts_with('-')).ok_or("--demo <file>")?;
    if let Some(l) = opt(a, "--lang") { i18n::set(i18n::find(&l)); }
    let f = std::fs::File::create(p).map_err(|e| format!("{p}: {e}"))?;
    let (_, n, pcm) = script(std::io::BufWriter::new(f), usize::MAX).map_err(|e| e.to_string())?;
    let w = std::path::Path::new(p).with_extension("wav");
    std::fs::write(&w, wav(&pcm)).map_err(|e| format!("{}: {e}", w.display()))?;
    println!("{n} frames, {:.1}s", n as f64 / FPS as f64);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// 書き出した列を読み戻すと、画面と同じ数だけある
    #[test]
    fn frames_can_be_read_back() {
        let (b, n, pcm) = script(vec![], 45).unwrap();
        // 音は画面と同じ長さで、決定の音などが入っている
        assert_eq!((pcm.len(), wav(&pcm).len()), (45 * 1600 * 2, 44 + 45 * 1600 * 4));
        assert!(pcm.iter().all(|s| s.is_finite()));
        assert_eq!((&b[..4], n), (&b"SIF1"[..], 45));
        let (mut i, mut k) = (10, 0);
        while i < b.len() {
            let c = u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
            for q in b[i + 4..i + 4 + c * 14].chunks(14) { assert!((u32::from_le_bytes(q[..4].try_into().unwrap()) as usize) < SIZE.0 * SIZE.1 && char::from_u32(u32::from_le_bytes(q[4..8].try_into().unwrap()) & 0xFF_FFFF).is_some()); }
            i += 4 + c * 14;
            k += 1;
        }
        assert_eq!((i, k), (b.len(), 45));
    }
}
