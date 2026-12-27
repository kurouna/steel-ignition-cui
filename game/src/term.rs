//! 端末。何が起きても、抜ける時は元の状態へ戻す。
use crate::{app::*, i18n, oracle, store::*, ui};
use crossterm::{cursor, event::*, execute, queue, style::Print, terminal::*};
use si_audio::Speaker;
use si_game::replay::Replay;
use si_render::{to_ascii, Canvas};
use std::{io::{stdout, Write}, time::{Duration, Instant}};

const FRAME: Duration = Duration::from_millis(33);

/// 捨てられる時に端末を戻す。早期の戻りでも異常終了でも働く
struct Guard;
fn restore() {
    let mut o = stdout();
    // 途中で切れた色や同期の指定が残らないようにする
    let _ = o.write_all(b"\x1b[?2026l\x1b[0m");
    let _ = execute!(o, DisableFocusChange, cursor::Show, LeaveAlternateScreen);
    let _ = disable_raw_mode();
}
impl Guard {
    fn new() -> std::io::Result<Guard> {
        // 異常終了の文は、画面を戻してから出す。先読みの流れが倒れた時は黙って作り直す
        let old = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |e| { if std::thread::current().name() == Some("main") { restore(); old(e); } }));
        enable_raw_mode()?;
        let g = Guard;
        execute!(stdout(), EnterAlternateScreen, cursor::Hide, EnableFocusChange, SetTitle("STEEL IGNITION"))?;
        Ok(g)
    }
}
impl Drop for Guard { fn drop(&mut self) { restore(); } }

/// 東アジアの端末では、フォントや設定によって2桁になる記号
const SYMBOLS: &str = "¨°±²·×μξσω…℃←↑→↓↖↗↘↙√─━│┊┌┏┐┓└┗┘┛├┤┬┴┼═║╔╗╚╝▀▁▂▃▄▅▆▇█▉▊▋▌▍▎▏▒■□▣▲▶▼◀◆◇○●";
/// 点描を代表して測る字
const DOTS: char = '⣿';
/// 実際に書いてみて、2桁になった記号を集める。1桁のつもりで書くと、その行がずれるため
fn measure(out: &mut impl Write) -> std::io::Result<Vec<char>> {
    let mut v = vec![];
    for c in SYMBOLS.chars().chain([DOTS]) {
        execute!(out, cursor::MoveTo(0, 0), Print(c))?;
        // 位置を答えない端末なら、普通の幅とみなして先へ進む
        match cursor::position() { Ok(p) => if p.0 > 1 { v.push(c); }, Err(_) => break }
    }
    Ok(v)
}

pub fn play(replay: Option<Replay>) -> std::io::Result<()> {
    let _guard = Guard::new()?;
    let mut out = stdout();
    let wide = measure(&mut out)?;
    let swap = |c: char| if !c.is_ascii() && (wide.contains(&c) || wide.contains(&DOTS) && matches!(c, '\u{2800}'..='\u{28FF}')) { to_ascii(c) } else { c };
    let mut a = App::new(Box::new(FileStore::new(path())), || Box::new(oracle::Thread::new()));
    a.pick_language();
    // ランダム任務は毎回違う番号から。全員同じなのは「今日の任務」
    a.seed = daily(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32));
    a.day = today();
    if let Some(p) = replay { a.watch(p); }
    let mut voice = Voice::new();
    let mut prev: Option<Canvas> = None;
    let mut last = Instant::now();
    while !a.quit {
        let start = Instant::now();
        while poll(Duration::ZERO)? {
            match read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => a.key(k),
                Event::Resize(..) => prev = None,
                Event::FocusLost => a.blur(),
                _ => {}
            }
        }
        let dt = last.elapsed().as_secs_f64().min(0.1);
        last = start;
        a.day = today();
        a.meter.fps += (1.0 / dt.max(0.001) - a.meter.fps) * 0.1;
        let t = Instant::now();
        a.update(dt);
        voice.play(&mut a);
        a.meter.sim_ms += (t.elapsed().as_secs_f64() * 1000.0 - a.meter.sim_ms) * 0.1;
        let (w, h) = size()?;
        let t = Instant::now();
        let mut cv = Canvas::new(w as usize, h as usize);
        ui::draw(&mut cv, &a);
        let s = cv.diff(prev.as_ref(), swap);
        a.meter.draw_ms += (t.elapsed().as_secs_f64() * 1000.0 - a.meter.draw_ms) * 0.1;
        a.meter.bytes = s.len();
        queue!(out, Print(&s))?;
        out.flush()?;
        prev = Some(cv);
        if let Some(d) = FRAME.checked_sub(start.elapsed()) { std::thread::sleep(d); }
    }
    Ok(())
}
/// 音の出口。装置を開くのに時間がかかることがあるので、別の流れで開き、開くまでは黙っている
struct Voice { wait: std::sync::mpsc::Receiver<Option<Speaker>>, out: Option<Speaker>, on: bool }
impl Voice {
    fn new() -> Voice {
        let (tx, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || { let _ = tx.send(Speaker::open()); });
        Voice { wait, out: None, on: true }
    }
    fn play(&mut self, a: &mut App) {
        if let Ok(s) = self.wait.try_recv() { self.out = s; }
        let (cues, bed) = a.sounds();
        let Some(s) = &self.out else { return };
        let on = !a.profile.mute;
        if !on { if std::mem::take(&mut self.on) { s.hush(); } return; }
        self.on = true;
        s.bed(bed);
        for c in cues { s.play(c); }
    }
}
/// 端末が使えなかった時の説明
pub fn failed(e: std::io::Error) -> String { i18n::set(i18n::find(&i18n::system_locale())); t!("端末を初期化できません: {0}", e) }

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_width::UnicodeWidthChar;
    /// 画面に出しうる「幅が端末次第の記号」は全部測り、測るものには必ず代わりの字がある
    #[test]
    fn every_ambiguous_symbol_is_measured() {
        let ambiguous = |c: char| c.width() == Some(1) && c.width_cjk() == Some(2);
        let text = i18n::SOURCES.iter().chain(i18n::FILES.iter().map(|f| &f.1));
        let miss: std::collections::BTreeSet<char> = text.flat_map(|s| s.chars()).filter(|c| ambiguous(*c) && !SYMBOLS.contains(*c)).collect();
        assert!(miss.is_empty(), "{miss:?}");
        let bare: Vec<char> = SYMBOLS.chars().chain([DOTS]).filter(|c| !to_ascii(*c).is_ascii()).collect();
        assert!(bare.is_empty(), "{bare:?}");
    }
}
