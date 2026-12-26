#[macro_use]
mod i18n;
mod bot;
mod game;
mod mission;
mod save;
mod ui;
use crossterm::{cursor, event::*, execute, style::Print, terminal::*};
use game::*;
use mission::*;
use si_render::Canvas;
use std::io::{stdout, Write};
use std::time::{Duration, Instant};

/// 今日の番号。日付だけで決まるので、同じ日なら誰でも同じ任務になる
fn today() -> u32 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as u32;
    1 + d.wrapping_mul(48_271) % 99_999
}

/// 画面番号から、その場面の状態を作る
fn scene(n: usize, m: Option<Mission>) -> Game {
    let mut g = Game::new(3);
    let run = |g: &mut Game, sec: f64, f: &mut dyn FnMut(&mut Game, f64)| { for i in 0..(sec * 30.0) as usize { f(g, i as f64 / 30.0); g.update(1.0 / 30.0); if g.down() || (g.home && g.st.speed().abs() < 0.3) { break; } } };
    match n {
        0 => { g.screen = Screen::Title; }
        8 => { g.screen = Screen::Cockpit; g.set_training(); run(&mut g, 1.0, &mut |_, _| {}); }
        15 => g.screen = Screen::Repair,
        2 => { g.screen = Screen::Hangar; g.update(0.03); g.update(0.03); g.update(0.03); }
        3 => { g.screen = Screen::Cockpit; g.gear = 3; g.fan_n = 256; run(&mut g, 3.0, &mut |_, _| {}); g.fan_n = 2048; run(&mut g, 0.2, &mut |_, _| {}); }
        4 | 5 => {
            g.screen = Screen::Cockpit;
            g.gear = 3;
            g.scan = false; // 早送りの間は測距を省く
            g.fan_n = 256;
            run(&mut g, 60.0, &mut |g, t| if t > 24.0 && g.gear == 3 { g.gear = 5; g.say("DRV", Lv::Caution, "速度段 強行 を指令"); });
            g.scan = true;
            for _ in 0..45 { g.update(1.0 / 30.0); }
            g.fan_n = 2048;
            if n == 5 { g.screen = Screen::Review; }
        }
        6 | 10..=14 => { g.screen = Screen::Cockpit; g.set_mission(m.unwrap_or_else(|| MISSIONS[n.saturating_sub(10).min(3)])); g.fan_n = 256; run(&mut g, 2.0, &mut |_, _| {}); g.fan_n = 2048; run(&mut g, 0.2, &mut |_, _| {}); }
        // 帰還の例: 巡航で距離を稼ぎ、油圧が落ちたら隔離して微速へ落とす
        7 => {
            g.screen = Screen::Cockpit;
            g.set_mission(MISSIONS[0]);
            g.scan = false;
            g.fan_n = 64;
            shift(&mut g, 1);
            run(&mut g, 160.0, &mut |g, _| {
                if g.home { if g.gear != 1 { g.gear = 1; } return; }
                if g.fans[0].p() > 0.35 && g.gear > 2 { shift(g, -1); }
                if g.gear == 2 && g.plant.reservoir[1] < 34.0 && !g.plant.isolated[1] { g.exec("iso b"); }
                if g.enemy.fire_at - g.t < AIM && g.smoke <= 0.0 && g.ammo[2] > 0 && g.track > LOCK { g.weapon = 2; g.fire(); g.weapon = 0; }
            });
            g.fan_n = 2048;
            if g.home { finish(&mut g); }
            g.screen = Screen::Review;
        }
        _ => { g.fan_n = 2048; let t = Instant::now(); let c = g.cmd(); si_sim::foresight::predict(&g.st, &c, &g.env, None, g.fan_n, 1); g.fan_ms = t.elapsed().as_secs_f64() * 1000.0; }
    }
    g
}

/// 膝をつき、主機を止めて任務を終える
fn finish(g: &mut Game) {
    g.kneel = 1.0;
    g.stamp();
    let p = g.points();
    let parts = { let s = g.score(); [s[0].1, s[1].1, s[2].1, s[3].1] };
    if g.drill { g.scored = g.save.rate(save::Score { code: g.ms().label(), points: p, parts, time: g.clock, clean: g.class() == 1 }); }
    if p > g.save.best { g.save.best = p; }
    g.say("OPS", Lv::Radio, "篝、着艀を確認。よく連れて帰った");
    g.screen = Screen::Review;
}
fn shift(g: &mut Game, d: i32) {
    g.jerk(0.25, 0.9);
    if let Some((n, _)) = GEARS.get((g.gear as i32 + d) as usize) { g.note(format!("{}→{n}", GEARS[g.gear].0)); }
    shift_to(g, d);
}
fn shift_to(g: &mut Game, d: i32) { let k = (g.gear as i32 + d).clamp(0, 5) as usize; if k != g.gear || g.brace { g.gear = k; g.brace = false; g.say("DRV", if k == 5 && g.health[1] < 0.9 { Lv::Caution } else { Lv::Info }, t!("速度段 {0} を指令", (GEARS[k].0))); } }

/// 場面を切り替える。設定と計測値は引き継ぐ
fn go(g: &mut Game, n: usize) {
    if n == 5 && g.falls > 0 && g.tut.is_none() { g.screen = Screen::Review; return; }
    // F6 は直前の任務をやり直す。14 は番号から作るランダム任務
    let m = match n { 6 if g.drill => Some(g.m), 14 => Some(bot::make(g.seed)), _ => None };
    let old = std::mem::replace(g, scene(n, m));
    g.seed = old.seed;
    // 任務を始める場面は、選んだ任務のまま
    if !matches!(n, 6 | 7 | 10..=14) && !old.drill || n == 0 { g.m = old.m; }
    (g.fps, g.draw_ms, g.bytes) = (old.fps, old.draw_ms, old.bytes);
    (g.diag, g.blocks, g.slow, g.page) = (old.diag, old.blocks, old.slow, old.page);
    let (best, scored) = (g.save.best, g.scored);
    g.save = old.save;
    if n == 7 { g.result = None; }
    if best > g.save.best && scored && n != 7 { g.save.best = best; }
}

fn key(g: &mut Game, k: KeyEvent) {
    use KeyCode::*;
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == Char('c') { g.quit = true; return; }
    // 全角文字が届いたら日本語入力がONとみなす
    if let Char(c) = k.code { if si_render::cw(c) == 2 { g.ime = true; return; } g.ime = false; }
    if k.code == F(9) { g.diag ^= true; return; }
    if let F(n @ 1..=7) = k.code { go(g, n as usize); return; }
    if g.help { g.help = false; return; }
    if let Some(mut s) = g.cmdline.take() {
        match k.code {
            Esc => return,
            Enter => { g.exec(&s); return; }
            Backspace => { s.pop(); }
            Tab => if let Some(c) = Game::complete(&s).first() { s = c.to_string(); },
            Up => if let Some(c) = g.cmd_hist.last() { s = c.clone(); },
            Char(c) if s.len() < 40 => s.push(c),
            _ => {}
        }
        g.cmdline = Some(s);
        return;
    }
    if g.drops.take().is_some() {
        if let Char(c @ '1'..='4') = k.code { g.jettison(c as usize - '1' as usize); }
        return;
    }
    let lower = if let Char(c) = k.code { Char(c.to_ascii_lowercase()) } else { k.code };
    if lower == Esc { g.paused ^= true; return; }
    if g.paused { if lower == Char('q') { g.quit = true; } if lower == Char('m') { go(g, 0); } return; }
    if lower == Char('h') { g.help = true; return; }
    if let (Some(n), Char('n')) = (g.tut, lower) { if g.down() && n == 5 { g.stand_up(); } g.tut_enter((n + 1).min(ui::TUT.len() - 1)); return; }
    match g.screen {
        Screen::Title => match lower {
            Char('l') => { i18n::set(i18n::current() + 1); g.save.lang = i18n::langs()[i18n::current()].code.into(); g.save.store(); }
            Left | Right if ui::MENU[g.menu].2 == 14 => { let n = 99_999; g.seed = if lower == Left { (g.seed + n - 2) % n + 1 } else { g.seed % n + 1 }; }
            Char('r') if ui::MENU[g.menu].2 == 14 => g.seed = 1 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.subsec_nanos() / 100) % 99_999,
            Up => g.menu = (g.menu + ui::MENU.len() - 1) % ui::MENU.len(),
            Down => g.menu = (g.menu + 1) % ui::MENU.len(),
            Enter | Char(' ') => match ui::MENU[g.menu].2 { 9 => g.quit = true, n => go(g, n) },
            _ => {}
        },
        Screen::Repair => match lower {
            Up => g.fix_row = (g.fix_row + 7) % 8,
            Down => g.fix_row = (g.fix_row + 1) % 8,
            Char(' ') => ui::toggle_fix(g),
            Left | Right => g.leg ^= 1,
            Enter => { let n = 11 + g.leg; go(g, n); }
            _ => {}
        },
        Screen::Boot => match lower {
            Enter | Char(' ') => if g.boot < ui::STEPS.len() { g.boot += 1; } else { go(g, 3); },
            Char('a') => g.boot = ui::STEPS.len(),
            _ => {}
        },
        Screen::Hangar => match lower {
            Up => g.hangar_row = (g.hangar_row + 4) % 5,
            Down => g.hangar_row = (g.hangar_row + 1) % 5,
            Left => { let r = g.hangar_row; g.loadout[r] = (g.loadout[r] + 2) % 3; }
            Right => { let r = g.hangar_row; g.loadout[r] = (g.loadout[r] + 1) % 3; }
            Enter => go(g, 1),
            _ => {}
        },
        Screen::Review => match lower {
            Char('y') => { let ok = save::copy(&g.card()); g.tell(if ok { "結果カードをコピーした。SNSやチャットに貼れます" } else { "コピーできなかった" }); }
            Char('p') => g.page = (g.page + 1) % 3,
            Enter => go(g, 0),
            _ => {}
        },
        Screen::Cockpit if g.tut.is_some_and(|n| n >= ui::TUT.len() - 1) => match lower {
            Enter | Char(' ') => { g.save.trained = true; g.save.store(); go(g, 2); }
            _ => {}
        },
        Screen::Cockpit if g.down() => match (lower, g.recover) {
            (Char('f'), 0) => g.recover = 1,
            (Char('j'), 1) => { g.recover_n += 1; if g.recover_n >= 3 { g.recover = 2; } }
            (Char('k'), 2) => g.recover = 3,
            (Char(' '), 3) => if g.plant.press[0] > 21.0 { g.stand_up(); },
            (Char(':'), _) => g.cmdline = Some(String::new()),
            _ => {}
        },
        Screen::Cockpit => match lower {
            Char('w') => shift(g, 1),
            Char('s') => shift(g, -1),
            Char('k') if g.home && g.st.speed().abs() < 0.3 => { finish(g); g.save.store(); }
            Char('t') => g.face(),
            Char('z') => g.next_target(),
            Char('g') => g.blocks ^= true,
            Char('p') => g.page = (g.page + 1) % 3,
            Char('x') => { g.jerk(0.3, 0.6); g.note("停止"); g.gear = 1; g.brace = false; }
            Char('a') => { g.jerk(0.10, 0.10); g.hdg -= 5f64.to_radians(); }
            Char('d') => { g.jerk(0.10, 0.10); g.hdg += 5f64.to_radians(); }
            Char('q') | Left => g.torso_cmd = (g.torso_cmd - 5f64.to_radians()).max(-1.6),
            Char('e') | Right => g.torso_cmd = (g.torso_cmd + 5f64.to_radians()).min(1.6),
            Char('c') => g.torso_cmd = 0.0,
            Up => g.aim = (g.aim + 0.02).min(0.3),
            Down => g.aim = (g.aim - 0.02).max(-0.35),
            Tab => g.part = (g.part + 1) % PARTS.len(),
            Char(c @ '1'..='3') => g.weapon = c as usize - '1' as usize,
            Char(' ') => g.fire(),
            Char('b') => { let on = !g.brace; g.set_brace(on); }
            Char('r') => g.plant.radiator ^= true,
            Char('l') => g.set_lights(!g.plant.lights),
            Char('i') => { let k = g.plant.leak[0] > 0.0 && !g.plant.isolated[0] && g.plant.isolated[1]; g.exec(if k { "iso a" } else { "iso b" }); }
            Char('o') => { g.plant.boost ^= true; let on = g.plant.boost; g.note("余力を脚へ回した"); g.say("PWR", Lv::Info, if on { "浮いた電力を脚へ" } else { "電力配分 標準" }); }
            Char('f') => g.range_find(),
            Char('j') => g.open_drop(),
            Char('v') => { let s = match g.sensor { Sensor::Fusion => Sensor::Lidar, Sensor::Lidar => Sensor::Thermal, Sensor::Thermal => Sensor::Fusion }; g.set_sensor(s); }
            Char(':') | Char(';') => g.cmdline = Some(String::new()),
            _ => {}
        },
    }
}

fn play() -> std::io::Result<()> {
    let mut out = stdout();
    enable_raw_mode()?;
    execute!(out, EnterAlternateScreen, cursor::Hide, SetTitle("STEEL IGNITION"))?;
    // 罫線が2桁で表示される端末かどうかを実測する
    execute!(out, cursor::MoveTo(0, 0), Print("═"))?;
    let ascii = cursor::position().map(|p| p.0 != 1).unwrap_or(false);
    let r = run(&mut out, ascii);
    execute!(out, cursor::Show, LeaveAlternateScreen)?;
    disable_raw_mode()?;
    r
}
fn run(out: &mut impl Write, ascii: bool) -> std::io::Result<()> {
    let frame = Duration::from_millis(33);
    let mut g = scene(0, None);
    g.seed = today();
    g.save = save::Save::load();
    // 言語: 利用者が選んだもの、無ければ OS の表示言語
    let l = g.save.lang.clone();
    i18n::set(i18n::find(&if l.is_empty() { i18n::system_locale() } else { l }));
    // 初めての人には訓練を、経験者には任務を先に勧める
    g.menu = g.save.trained as usize;
    let mut prev: Option<Canvas> = None;
    let mut last = Instant::now();
    while !g.quit {
        let start = Instant::now();
        while poll(Duration::ZERO)? {
            match read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => key(&mut g, k),
                Event::Resize(..) => prev = None,
                Event::FocusLost => g.paused = true,
                _ => {}
            }
        }
        if g.worker.is_none() { g.worker = Some(Worker::new()); }
        let dt = last.elapsed().as_secs_f64().min(0.1);
        last = start;
        g.fps += (1.0 / dt.max(0.001) - g.fps) * 0.1;
        g.update(dt);
        let (w, h) = size()?;
        let t = Instant::now();
        let mut cv = Canvas::new(w as usize, h as usize);
        ui::draw(&mut cv, &g);
        let s = cv.diff(prev.as_ref(), |c| if ascii { si_render::to_ascii(c) } else { c });
        g.draw_ms += (t.elapsed().as_secs_f64() * 1000.0 - g.draw_ms) * 0.1;
        g.bytes = s.len();
        out.write_all(s.as_bytes())?;
        out.flush()?;
        prev = Some(cv);
        if let Some(d) = frame.checked_sub(start.elapsed()) { std::thread::sleep(d); }
    }
    Ok(())
}

/// 端末なしで1画面を書き出す: --shot <0-8, 10-13> [--size 280x72] [--keys "..."] [--svg 出力先]
fn shot(a: &[String]) {
    let opt = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    let n = opt("--shot").and_then(|s| s.parse().ok()).unwrap_or(3);
    if let Some(l) = opt("--lang") { i18n::set(i18n::find(&l)); }
    let (w, h) = opt("--size").and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((280, 72));
    let m = opt("--seed").and_then(|s| s.parse().ok()).map(bot::make);
    let mut g = scene(n, m);
    if std::env::var("STEEL_IGNITION_SAVE").is_ok() { g.save = save::Save::load(); }
    g.seed = m.map_or(12345, |m| m.seed);
    for c in opt("--keys").unwrap_or_default().chars() {
        // '.' は1秒待つ
        if c == '.' { for _ in 0..30 { g.update(1.0 / 30.0); } } else { key(&mut g, KeyEvent::new(if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) }, KeyModifiers::NONE)); }
    }
    g.boot_t = 9.0;
    let mut cv = Canvas::new(w, h);
    let mut ms = vec![];
    for _ in 0..20 { let t = Instant::now(); cv = Canvas::new(w, h); ui::draw(&mut cv, &g); ms.push(t.elapsed().as_secs_f64() * 1000.0); }
    ms.sort_by(f64::total_cmp);
    g.draw_ms = ms[10];
    g.fps = 30.0;
    // 差分量は1フレーム進めて測る
    let before = { let mut b = Canvas::new(w, h); b.cells = cv.cells.clone(); b };
    g.update(1.0 / 30.0);
    cv = Canvas::new(w, h);
    ui::draw(&mut cv, &g);
    g.bytes = cv.diff(Some(&before), |c| c).len();
    ui::draw(&mut cv, &g);
    match opt("--svg") { Some(p) => std::fs::write(p, cv.to_svg()).unwrap(), None => print!("{}", cv.to_text()) }
    eprintln!("scene {n} {w}x{h}  draw {:.2}ms  diff {}kB  sim {:.1}ms  foresight {:.1}ms", g.draw_ms, g.bytes / 1000, g.sim_ms, g.fan_ms);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.iter().any(|x| x == "--shot") { return shot(&a); }
    if let Err(e) = play() { eprintln!("{}", t!("端末を初期化できません: {0}", e)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// タイトルで選んだ任務が、そのまま始まる
    #[test]
    fn menu_starts_the_chosen_mission() {
        for (n, want) in [(10, "MSN01"), (11, "MSN04"), (12, "MSN07"), (13, "MSN10"), (14, "#00321")] {
            for before in [0, 2, 12] {
                let mut g = scene(0, None);
                g.seed = 321;
                go(&mut g, before);
                go(&mut g, 0);
                go(&mut g, n);
                assert_eq!(g.m.label(), want);
                go(&mut g, 6);
                assert_eq!(g.m.label(), want, "F6 でやり直し");
            }
        }
    }
}
