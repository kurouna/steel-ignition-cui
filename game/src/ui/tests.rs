//! 全画面を、全言語・5つの大きさで描いて、はみ出し・重なり・未訳を探す。
use super::*;
use crate::{headless::*, i18n, session::Kind};
use si_game::{contract::*, forecast::What, profile::*, tables::*, training, Action};
use si_sim::foresight::Fan;
const SIZES: [(usize, usize); 5] = [(180, 50), (200, 55), (240, 60), (280, 72), (320, 90)];

struct Check { lang: usize, bad: std::collections::BTreeMap<String, String>, shots: usize, alien: Vec<char> }
impl Check {
    fn look(&mut self, a: &App, what: &str) { for s in SIZES { self.one(a, what, s); } }
    fn one(&mut self, a: &App, what: &str, (w, h): (usize, usize)) {
        let code = i18n::langs()[self.lang].code;
        let mut cv = Canvas::new(w, h);
        cv.faults = Some(vec![]);
        draw(&mut cv, a);
        self.shots += 1;
        let mut f = cv.faults.take().unwrap();
        // 言語名だけは、どの言語でもそのまま
        let text = cv.to_text().replace("日本語", "").replace("简体中文", "");
        let left = |c: char| match code { "ja" => false, "zh" => matches!(c, '\u{3041}'..='\u{30FA}') || self.alien.contains(&c), _ => matches!(c, '\u{3041}'..='\u{30FA}' | '\u{4E00}'..='\u{9FFF}') };
        for l in text.lines().filter(|l| l.chars().any(left)) { f.push(format!("原文が残っている: {}", l.split("  ").filter(|s| s.chars().any(left)).collect::<Vec<_>>().join(" / "))); }
        for m in f {
            // 数字違いは同じ指摘とみなす
            let k: String = m.chars().filter(|c| !c.is_ascii_digit()).collect();
            self.bad.entry(k).or_insert_with(|| format!("{code} {what} {w}x{h}: {m}"));
        }
    }
    /// 1つ押すごとに見る
    fn press(&mut self, a: &mut App, s: &str, what: &str) { for c in s.chars() { keys(a, &c.to_string()); wait(a, 0.1); self.look(a, &format!("{what} [{}]", c.escape_debug())); } }
    fn pages(&mut self, a: &mut App, what: &str) { for p in 0..3 { a.opts.page = p; self.look(a, what); } a.opts.page = 0; }
}
fn fresh() -> App { app(Box::new(Memory::default()), false) }
fn solo(k: usize) -> App { let mut a = fresh(); a.solo(&MISSIONS[k]); wait(&mut a, 0.6); a }
fn run(a: &mut App) -> &mut si_game::Run { &mut a.play.as_mut().unwrap().run }

/// 記録のある状態。桁の多い値を混ぜる
fn veteran() -> App {
    let mut a = fresh();
    a.profile.trained = true;
    for (id, points, clean) in [("MSN01", 4449, true), ("MSN04", 5180, false), ("FULL01", 2970, true), ("#12345", 3205, true)] {
        a.profile.scores.push(Score { id: id.into(), points, parts: [3000, 449, 1000, -500], time: 145.13, clean });
        a.profile.runs.push(Best { id: id.into(), clean, time: 145.13, splits: [30.0, 60.0, 90.0] });
    }
    for p in [19_536, 15_010] { a.profile.tours.push(Tour { id: "CON1".into(), points: p, homes: 3, money: 2210, route: "01→07→10".into() }); }
    a
}
fn walk(lang: usize) -> Check {
    i18n::set(lang);
    let mut c = Check { lang, bad: Default::default(), shots: 0, alien: i18n::tests::alien("zh") };
    title_and_overlays(&mut c);
    preparation(&mut c);
    lessons(&mut c);
    cockpit_keys(&mut c);
    warnings(&mut c);
    falls_and_reviews(&mut c);
    contracts(&mut c);
    c
}
fn title_and_overlays(c: &mut Check) {
    for mut a in [fresh(), veteran()] { a.seed = 12345; for i in 0..menu().len() { a.menu = i; c.look(&a, "タイトル"); } }
    let mut a = fresh();
    for o in [Overlay::Help, Overlay::Pause { sos: false }, Overlay::Ime] { a.overlay = o; c.look(&a, "重ね表示"); }
    let mut a = solo(0);
    for o in [Overlay::Help, Overlay::Pause { sos: false }, Overlay::Pause { sos: true }, Overlay::Ime] { a.overlay = o; c.look(&a, "操縦の重ね表示"); }
    a.overlay = Overlay::None;
    a.opts.diag = true;
    c.look(&a, "計測値");
    for s in ["結果カードをコピーした。SNSやチャットに貼れます", "コピーできなかった", "修理予算が足りない"] { a.tell(s); c.look(&a, "通知"); }
    c.one(&a, "狭い画面", (170, 40));
}
fn preparation(c: &mut Check) {
    let mut a = fresh();
    a.choose(Item::Full);
    c.look(&a, "整備 計算前");
    for _ in 0..5 { c.press(&mut a, ">>>~", "整備"); }
    c.press(&mut a, "\n", "起動");
    a.opts.diag = true;
    for _ in 0..8 { wait(&mut a, 1.0); c.press(&mut a, "\n", "起動"); }
    c.press(&mut a, "\n.", "出撃");
    // 容器を取る前と後
    let r = run(&mut a);
    let p = r.cargo_at.unwrap();
    r.mech.st = si_sim::balance::State::new([p[0], p[1] - 3.0], 0.0);
    c.press(&mut a, ".k.", "容器");
}
fn lessons(c: &mut Check) {
    let mut a = fresh();
    a.choose(Item::Training);
    for _ in 0..training::STEPS { wait(&mut a, 0.3); c.look(&a, "訓練"); a.press(keycode('n')); }
}
fn cockpit_keys(c: &mut Check) {
    for (k, s) in [(0, "bvvvrlofg123jx"), (1, "tz\t:"), (2, "j1.j2.j3.j4."), (3, "wwt rli")] {
        let mut a = solo(k);
        c.pages(&mut a, "操縦");
        c.press(&mut a, s, "操縦");
    }
    let mut a = solo(0);
    for w in crate::command::WORDS.iter().copied().chain(["zzz", "gear", "hdg x", "dump", "iso", "iso b", "iso a", "bus"]) { keys(&mut a, &format!(":{w}\n")); wait(&mut a, 0.1); c.look(&a, w); if a.play.as_ref().unwrap().run.down() { a = solo(0); } }
    // ランダム任務は、出来事と足場の組が全部出るまで
    for seed in 1..12 { let mut a = fresh(); a.seed = seed; a.choose(Item::Random); wait(&mut a, 0.4); c.one(&a, "ランダム", SIZES[seed as usize % 5]); }
}
/// 起きにくい状態を1つずつ作る
fn warnings(c: &mut Check) {
    type Set = fn(&mut si_game::Run);
    let sets: [(&str, usize, Set); 13] = [
        ("燃料切れ", 0, |r| r.mech.plant.fuel = 0.0), ("蓄電残少", 0, |r| r.mech.plant.battery = 3.0), ("着艀", 0, |r| { r.mech.st = si_sim::balance::State::new([0.0; 2], 0.0); r.gear = STOP; }),
        ("膝過熱", 0, |r| { r.mech.plant.leak = [0.0; 2]; r.mech.plant.knee = [140.0, 171.0]; }), ("床の限界", 2, |_| ()),
        ("狙われる", 0, |r| for f in &mut r.foes { f.track = 1.0; f.fire_at = r.t + 2.0; }), ("姿勢計喪失", 0, |r| { r.mech.wear.gyro = 2; r.mech.settle(); }),
        ("センサ母線切", 0, |r| { r.mech.plant.bus = [true, false, false, false]; r.mech.plant.lights = false; }), ("満身創痍", 0, |r| { r.mech.wear = si_game::mech::Wear { knee: [0.42, 0.42], leak: [0.5, 0.5], gyro: 1, noise: 0.4, arm_l: false, arms: [false; 2] }; r.mech.settle(); }),
        ("超過", 0, |r| r.left = 0.1), ("敵なし", 0, |r| r.foes.clear()), ("敵停止", 0, |r| for f in &mut r.foes { f.down = true; f.broken = (1 << f.def.parts.len()) - 1; }), ("弾切れ", 0, |r| r.mech.ammo = [0; 3])];
    for (n, k, f) in sets { let mut a = solo(k); f(run(&mut a)); wait(&mut a, 0.3); c.pages(&mut a, n); }
    for q in [0.05, 0.6] {
        let mut a = solo(0);
        for f in a.play.as_mut().unwrap().ahead.fans.iter_mut().flatten() { *f = Fan { falls: (f.n as f64 * q) as usize, ..f.clone() }; }
        c.look(&a, "転倒の警告");
    }
    // 計算がまだ1つも届いていない
    let mut a = fresh();
    a.solo(&MISSIONS[0]);
    c.look(&a, "計算前");
    // 事件を1つずつ
    for d in INCIDENTS.iter() { let mut a = solo(0); let m = Mission { cues: vec![Cue { at: 0.0, what: d.id }].into(), ..MISSIONS[0].clone() }; a.begin(Kind::Solo, &m, None, 1); wait(&mut a, 0.4); c.look(&a, d.id); }
    for z in GROUNDS.iter() { let mut a = fresh(); let m = Mission { zones: vec![Zone { lo: [-6.0, 100.0], hi: [6.0, 140.0], ground: z.id }].into(), ..MISSIONS[0].clone() }; a.begin(Kind::Solo, &m, None, 1); wait(&mut a, 0.4); c.look(&a, z.id); }
}
fn falls_and_reviews(c: &mut Check) {
    let mut a = fresh();
    a.choose(Item::Fall);
    c.pages(&mut a, "転倒の例");
    a.scene = Scene::Play(Cockpit::default());
    c.look(&a, "転倒");
    c.press(&mut a, "%", "覗き見");
    c.press(&mut a, "%fjjjk.... ", "起立");
    let mut a = fresh();
    a.choose(Item::Home);
    c.pages(&mut a, "帰還の例");
    // 自分で帰った時。初めて・更新・届かず
    let win = a.play.take().unwrap();
    for (score, time, old) in [(true, true, None), (true, true, Some(130.0)), (false, false, Some(1.0))] {
        let mut a = veteran();
        let mut s = crate::app::example_home();
        s.kind = Kind::Solo;
        s.fresh = Fresh { score, time };
        s.rival = old.map(|t| Best { id: "MSN01".into(), clean: true, time: t, splits: [1.0, 2.0, 3.0] });
        a.play = Some(s);
        a.scene = Scene::Review { peek: false };
        c.pages(&mut a, "帰還");
    }
    drop(win);
    // 退いた時と、記録の無い検証
    let mut a = solo(0);
    let _ = a.play.as_mut().unwrap().act(Action::Abandon);
    a.scene = Scene::Review { peek: false };
    c.pages(&mut a, "未帰還");
    // 未帰還の理由は全部見る
    for l in [si_game::Loss::Stuck, si_game::Loss::Left, si_game::Loss::Power, si_game::Loss::Quit] { run(&mut a).outcome = Some(si_game::Outcome::Lost(l)); c.look(&a, "未帰還の理由"); }
}
fn contracts(c: &mut Check) {
    let mut a = veteran();
    a.choose(Item::Contract(0));
    c.look(&a, "契約の始まり");
    wait(&mut a, 1.0);
    c.look(&a, "契約の見通し");
    let k = a.contract.as_mut().unwrap();
    let leg = |id: &str, home, ontime| Leg { id: id.into(), points: 4_410, home, ontime };
    k.legs = vec![leg("MSN01", true, true)];
    k.wear = si_game::mech::Wear { knee: [0.42, 0.42], leak: [0.5, 0.5], gyro: 1, noise: 0.4, arm_l: false, arms: [false; 2] };
    for s in [" ", "~ ", "~ ~ ~ ~ ~ ", ">", "<"] { c.press(&mut a, s, "修理"); }
    a.menu = 1; a.scene = Scene::Title; c.look(&a, "契約の続き");
    for (homes, budget) in [([true; 3], 900), ([true, false, true], 900), ([false; 3], -1400)] {
        let k = a.contract.as_mut().unwrap();
        k.legs = homes.iter().zip(["MSN01", "MSN07", "MSN10"]).map(|(h, id)| leg(id, *h, false)).collect();
        k.budget = budget;
        a.scene = Scene::Shop(Shop::default());
        c.look(&a, "契約の終わり");
    }
}

/// 全言語・全画面・5つの大きさで、文字が枠を越えず、重ならず、原文が残らない
#[test]
fn every_screen_fits_in_every_language() {
    let r: Vec<Check> = std::thread::scope(|s| (0..i18n::langs().len()).map(|i| s.spawn(move || walk(i))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
    let n: usize = r.iter().map(|c| c.shots).sum();
    let bad: Vec<&String> = r.iter().flat_map(|c| c.bad.values()).collect();
    println!("{}言語 {n}枚を検査、指摘 {}件", r.len(), bad.len());
    assert!(n > 4000 && bad.is_empty(), "{}件\n{}", bad.len(), bad.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
}
/// 計算できていない値を 0% と出さない
#[test]
fn unknown_values_show_dashes() {
    let mut a = fresh();
    a.solo(&MISSIONS[0]);
    let mut cv = Canvas::new(280, 72);
    draw(&mut cv, &a);
    assert!(a.play.as_ref().unwrap().ahead.p(What::Keep).is_none());
    let t = cv.to_text();
    assert!(t.contains("転倒 --%") && !t.contains("転倒   0%"), "{t}");
}
/// 操作一覧には、キーの表の全部の行が載る
#[test]
fn help_lists_every_key() {
    let mut a = fresh();
    a.overlay = Overlay::Help;
    let mut cv = Canvas::new(280, 72);
    draw(&mut cv, &a);
    let t = cv.to_text();
    for r in keys::DRIVE.iter().chain(keys::DOWN) { assert!(t.contains(r.help) && t.contains(r.keys), "{}", r.help); }
}
/// 露見の表示は、内訳の合計と食い違わない。値の隣にしきい値が付く
#[test]
fn exposure_adds_up() {
    for (k, lim) in [(0, 50), (1, 30), (3, 8)] {
        let mut cv = Canvas::new(280, 72);
        draw(&mut cv, &solo(k));
        let t = cv.to_text();
        let l = t.lines().find_map(|l| l.split_once("露見 ")).unwrap().1.split_once(')').unwrap().0;
        let n: Vec<i32> = l.split(|c: char| !c.is_ascii_digit()).filter_map(|s| s.parse().ok()).collect();
        assert_eq!((n.len(), n[1], n[0]), (7, lim, n[2..].iter().sum()), "{l}");
    }
}
/// 機体の絵を出さない。パネルはこの一覧だけ
#[test]
fn panels_are_only_the_agreed_gauges() {
    let a = solo(0);
    let mut cv = Canvas::new(280, 72);
    draw(&mut cv, &a);
    let ok = ["FWD SENSOR", "FORESIGHT", "BALANCE", "TACTICAL", "DRIVE", "LEG LOAD", "SYSTEM", "MISSION", "LOG", "FIRE CONTROL", "WEAPONS", "POWER", "THERMAL", "HYDRAULICS"];
    for p in &cv.panels { assert!(ok.iter().any(|o| p.0.starts_with(o)), "{}", p.0); }
    assert_eq!(cv.panels.len(), ok.len());
}
