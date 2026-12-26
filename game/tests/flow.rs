//! キーだけで、始まりから終わりまでたどる。端末は使わない。
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
use si_game::{bot::Pilot, profile::*, tables::*};
use std::{cell::RefCell, rc::Rc};
use steel_ignition::{app::*, headless::*, i18n, session::Kind};

/// 保存の回数と中身が外から見える置き場所
#[derive(Clone, Default)]
struct Spy(Rc<RefCell<(usize, Profile)>>);
impl Store for Spy { fn load(&mut self) -> Profile { self.0.borrow().1.clone() } fn save(&mut self, p: &Profile) -> Result<(), &'static str> { let mut s = self.0.borrow_mut(); s.0 += 1; s.1 = p.clone(); Ok(()) } }
fn new() -> (App, Spy) { let s = Spy::default(); (app(Box::new(s.clone()), false), s) }
fn pick(a: &mut App, i: Item) { a.menu = menu().iter().position(|x| *x == i).unwrap(); a.press(Enter); }
fn id(a: &App) -> String { a.play.as_ref().unwrap().run.m.id.to_string() }
fn clock(a: &App) -> f64 { a.play.as_ref().unwrap().run.t }
/// 自動操縦に任せて、検証画面が出るまで進める
fn autopilot(a: &mut App, plan: usize) {
    let mut p = Pilot::new(plan);
    a.play.as_mut().unwrap().scan = false;
    for _ in 0..9000 { if let Some(s) = a.play.as_mut().filter(|s| !s.run.over()) { p.think(&mut s.run); } a.update(0.1); if !matches!(a.scene, Scene::Play(_)) { return; } }
    panic!("終わらない");
}

/// タイトルで選んだ任務がそのまま始まり、やり直しても変わらない
#[test]
fn menu_starts_the_chosen_mission() {
    for (i, want) in [(Item::Solo(0), "MSN01"), (Item::Solo(1), "MSN04"), (Item::Solo(2), "MSN07"), (Item::Solo(3), "MSN10"), (Item::Random, "#00321")] {
        let (mut a, _) = new();
        a.seed = 321;
        pick(&mut a, i);
        assert_eq!(id(&a), want);
        keys(&mut a, "ww..");
        a.press(Esc); a.press(Char('r'));
        assert_eq!(id(&a), want);
        assert!(clock(&a) < 0.2 && a.overlay == Overlay::None);
        a.press(Esc); a.press(Char('m'));
        assert!(matches!(a.scene, Scene::Title));
    }
}
/// 帰還すると記録が残り、タイトルへ戻ると見える。2回目は届かなければ残らない
#[test]
fn a_win_is_recorded_once() {
    let (mut a, s) = new();
    pick(&mut a, Item::Solo(0));
    autopilot(&mut a, 0);
    let p = a.play.as_ref().unwrap();
    assert!(p.run.won() && p.fresh.score && p.fresh.time);
    assert_eq!(s.0.borrow().0, 1);
    let best = s.0.borrow().1.score("MSN01").unwrap().points;
    for _ in 0..30 { a.update(0.1); }
    assert_eq!(s.0.borrow().0, 1, "1本につき1回");
    a.press(Enter);
    assert!(matches!(a.scene, Scene::Title) && a.profile.score("MSN01").unwrap().points == best);
    pick(&mut a, Item::Solo(0));
    assert_eq!(a.play.as_ref().unwrap().top, Some(best));
    assert!(a.play.as_ref().unwrap().rival.is_some());
}
/// 例を見ても、記録にも自己最高にも触れない
#[test]
fn examples_never_touch_the_record() {
    for i in [Item::Fall, Item::Home] {
        let (mut a, s) = new();
        pick(&mut a, i);
        assert!(matches!(a.scene, Scene::Review { peek: false }));
        let p = a.play.as_ref().unwrap();
        assert_eq!(p.kind, Kind::Example);
        if i == Item::Fall { assert!(p.run.down() && p.ahead.redo.iter().all(|q| q.1.is_some())); } else { assert!(p.run.won()); }
        a.press(Char('r')); a.press(Enter);
        assert!(matches!(a.scene, Scene::Title) && s.0.borrow().0 == 0 && a.profile.scores.is_empty());
    }
}
/// 3本の契約を最後まで。修理の結果が次へ渡り、記録は契約として残る
#[test]
fn a_contract_runs_to_its_end() {
    let (mut a, s) = new();
    pick(&mut a, Item::Contract(0));
    let mut wear = vec![];
    for (i, plan) in [0, 1, 3].into_iter().enumerate() {
        assert!(matches!(a.scene, Scene::Shop(_)));
        if i == 1 {
            // 直せるものを1つ直し、2つある行き先の2番目を選ぶ
            assert!(!a.contract.as_ref().unwrap().needs().is_empty());
            keys(&mut a, " >");
        }
        let budget = a.contract.as_ref().unwrap().budget;
        a.press(Enter);
        assert_eq!(id(&a), ["MSN01", "MSN07", "MSN10"][i]);
        if i == 1 { assert!(a.contract.as_ref().unwrap().budget < budget); }
        wear.push(a.play.as_ref().unwrap().run.start);
        // 契約の途中ではやり直せない
        a.press(Esc); a.press(Char('r'));
        assert!(matches!(a.overlay, Overlay::Pause { .. }));
        a.press(Esc);
        autopilot(&mut a, plan);
        assert!(a.play.as_ref().unwrap().run.won(), "{i}本目");
        a.press(Enter);
    }
    let c = a.contract.as_ref().unwrap();
    assert!(c.over() && c.complete() && wear[1] != wear[0]);
    assert_eq!(s.0.borrow().1.tours.len(), 1);
    assert_eq!(s.0.borrow().1.tours[0].points, c.points());
    assert!(s.0.borrow().1.scores.is_empty(), "契約の1本は単発の記録に混ぜない");
    a.press(Enter);
    assert!(matches!(a.scene, Scene::Title) && a.contract.is_none());
}
/// 契約の合間にタイトルへ戻っても、続きから始まる。途中の任務を捨てた時だけ破棄する
#[test]
fn a_contract_survives_a_visit_to_the_title() {
    let (mut a, _) = new();
    pick(&mut a, Item::Contract(0));
    a.press(Enter);
    autopilot(&mut a, 0);
    a.press(Enter);
    a.press(Esc); a.press(Char('m'));
    assert_eq!(a.contract.as_ref().unwrap().legs.len(), 1);
    pick(&mut a, Item::Contract(0));
    assert_eq!(a.contract.as_ref().unwrap().legs.len(), 1);
    a.press(Enter); a.press(Esc); a.press(Char('m'));
    assert!(a.contract.is_none());
}
/// 停止・操作一覧・日本語入力・焦点外れの間は、時間が止まる
#[test]
fn time_stops_when_it_should() {
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    wait(&mut a, 0.5);
    for k in [Esc, Char('h'), Char('あ')] {
        let t = clock(&a);
        a.press(k); wait(&mut a, 1.0);
        assert_eq!(clock(&a), t, "{k:?}");
        a.press(Esc); wait(&mut a, 0.2);
        assert!(clock(&a) > t && a.overlay == Overlay::None, "{k:?}");
    }
    a.blur();
    let t = clock(&a); wait(&mut a, 1.0); assert_eq!(clock(&a), t);
    a.press(Esc);
    // 命令を打つ間と投棄を選ぶ間は 1/4
    for k in [':', 'j'] { a.press(Char(k)); let t = clock(&a); wait(&mut a, 2.0); let d = clock(&a) - t; assert!((d - 0.5).abs() < 0.05, "{k}: {d}"); a.press(Esc); }
}
/// 減速しても、記録の時計は実時間で進む
#[test]
fn slowing_down_does_not_buy_time() {
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    a.press(Char(':'));
    wait(&mut a, 2.0);
    let r = &a.play.as_ref().unwrap().run;
    assert!((r.clock - 2.0).abs() < 0.1 && r.t < 0.7, "{} {}", r.clock, r.t);
}
/// 命令行で打った文字は、操縦のキーとして働かない
#[test]
fn typing_does_not_fly_the_machine() {
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    let g = a.play.as_ref().unwrap().run.gear;
    keys(&mut a, ":wwhl");
    assert_eq!(a.play.as_ref().unwrap().run.gear, g);
    assert_eq!(a.overlay, Overlay::None);
    a.press(Esc);
    keys(&mut a, ":gear 0\n");
    assert_eq!(a.play.as_ref().unwrap().run.gear, 0);
}
/// 倒れたら原因を覗いて戻り、手順どおりに起きられる
#[test]
fn falling_is_not_the_end() {
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    a.play.as_mut().unwrap().run.foes.clear();
    wait(&mut a, 4.0);
    for _ in 0..40 { if a.play.as_ref().unwrap().run.down() { break; } a.play.as_mut().unwrap().run.push(40_000.0); wait(&mut a, 0.5); }
    assert!(a.play.as_ref().unwrap().run.down());
    wait(&mut a, 2.0);
    a.press(F(5));
    assert!(matches!(a.scene, Scene::Review { peek: true }));
    let t = clock(&a); wait(&mut a, 1.0); assert_eq!(clock(&a), t);
    a.press(F(5));
    // 隔離していれば解いて圧を待つ
    for _ in 0..30 { keys(&mut a, "fjjjk ."); if !a.play.as_ref().unwrap().run.down() { return; } }
    panic!("起き上がれない: {:?}", a.play.as_ref().unwrap().run.mech.plant.press);
}
/// 救難信号は、別のキーで確定して初めて出る。押しっぱなしでは出ない
#[test]
fn abandoning_needs_two_presses() {
    let (mut a, s) = new();
    pick(&mut a, Item::Solo(0));
    a.press(Esc);
    for _ in 0..20 { a.press(Char('u')); a.update(0.03); }
    assert!(!a.play.as_ref().unwrap().run.over());
    a.press(Enter);
    assert!(a.play.as_ref().unwrap().run.over());
    wait(&mut a, 4.0);
    assert!(matches!(a.scene, Scene::Review { peek: false }));
    assert!(s.0.borrow().1.scores.is_empty());
}
/// 訓練を終えると覚えていて、次からは任務が先に選ばれる
#[test]
fn finishing_training_is_remembered() {
    let (mut a, s) = new();
    assert_eq!(a.item(), Item::Training);
    a.press(Enter);
    for _ in 0..6 { wait(&mut a, 0.2); a.press(Char('n')); }
    a.press(Enter);
    assert!(matches!(a.scene, Scene::Title) && s.0.borrow().1.trained);
    let b = app(Box::new(s.clone()), false);
    assert_ne!(b.item(), Item::Training);
}
/// 整備で選んだ装備のまま出撃する
#[test]
fn the_hangar_choice_is_what_walks() {
    let (mut a, _) = new();
    pick(&mut a, Item::Full);
    a.press(Right); // 右腕 → 75mm
    a.press(Down); a.press(Right); // 弾薬 → 28発
    a.press(Enter); a.press(Char('a')); a.press(Enter);
    let m = &a.play.as_ref().unwrap().run.mech;
    assert_eq!((m.gun, m.ammo[0], m.carry), (1, 28, false));
}
/// 言語は選んだ時に保存され、次に起動した時も同じ
#[test]
fn language_is_kept() {
    let (mut a, s) = new();
    i18n::set(0);
    a.press(Char('l'));
    let code = i18n::langs()[i18n::current()].code;
    assert_ne!(code, "ja");
    i18n::set(0);
    app(Box::new(s), false).pick_language();
    assert_eq!(i18n::langs()[i18n::current()].code, code);
    i18n::set(0);
}
#[test]
fn ctrl_c_always_quits() { for s in ["", "h", "\n", "\n:"] { let (mut a, _) = new(); keys(&mut a, s); a.key(KeyEvent::new(Char('c'), KeyModifiers::CONTROL)); assert!(a.quit); } }
/// でたらめなキーを押し続けても落ちず、描け、状態が壊れない
#[test]
fn random_keys_never_break_it() {
    let mut r = si_sim::Rng::new(9);
    let pool: Vec<char> = "wsxadqectzb 123\tfjliorvgkp:h\n\u{1b}^<>~%$ymnu09\u{8}あ".chars().collect();
    for round in 0..6 {
        let (mut a, _) = new();
        for _ in 0..1500 {
            a.press(keycode(pool[(r.u() * pool.len() as f64) as usize % pool.len()]));
            a.update(1.0 / 15.0);
            if a.quit { a.quit = false; }
            if let Some(s) = &a.play { assert!(s.run.sane(), "{round}"); }
        }
        let mut cv = si_render::Canvas::new(200, 55);
        steel_ignition::ui::draw(&mut cv, &a);
    }
}
/// 記録した操作をなぞると、同じ結果になる
#[test]
fn the_tape_replays_exactly() {
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    keys(&mut a, "ww..at..b... ..xl.w..");
    let s = a.play.as_ref().unwrap();
    let mut r = si_game::Run::new(&MISSIONS[0], s.seed);
    let mut i = 0;
    for t in 0..=s.ticks { while i < s.tape.len() && s.tape[i].0 == t { let _ = r.apply(s.tape[i].1); i += 1; } if t < s.ticks { r.tick(); } }
    assert_eq!(r.fingerprint(), s.run.fingerprint());
}
/// 終わった1本の検証画面からタイトルへ戻っても、契約は続きから遊べる
#[test]
fn leaving_after_a_leg_keeps_the_contract() {
    let (mut a, _) = new();
    pick(&mut a, Item::Contract(0));
    a.press(Enter);
    autopilot(&mut a, 0);
    assert!(matches!(a.scene, Scene::Review { peek: false }));
    a.press(Esc); a.press(Char('m'));
    assert_eq!(a.contract.as_ref().unwrap().legs.len(), 1);
}
/// 武器を替えたり物を捨てたりした直後に、前の答えを見せない
#[test]
fn old_forecast_is_not_shown_after_a_change() {
    use si_game::{forecast::What, Action};
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    wait(&mut a, 2.0);
    let s = a.play.as_mut().unwrap();
    assert!(s.ahead.p(What::Fire).is_some());
    s.act(Action::Weapon(1)).unwrap();
    assert!(s.ahead.p(What::Fire).is_none() && s.ahead.p(What::Keep).is_some());
    s.act(Action::Drop(0)).unwrap();
    assert!(s.ahead.p(What::Keep).is_none());
}
/// 倒れた直後に原因を見ても、比較は最後まで埋まる
#[test]
fn comparison_fills_in_while_looking() {
    let mut a = app(Box::new(Memory::default()), true);
    pick(&mut a, Item::Solo(0));
    wait(&mut a, 4.0);
    a.play.as_mut().unwrap().run.push(300e3);
    while !a.play.as_ref().unwrap().run.down() { a.update(0.033); }
    a.update(0.033);
    a.press(F(5));
    let t = std::time::Instant::now();
    while a.play.as_ref().unwrap().ahead.busy() { a.update(0.033); std::thread::sleep(std::time::Duration::from_millis(5)); assert!(t.elapsed().as_secs() < 60, "埋まらない"); }
    assert_eq!(a.play.as_ref().unwrap().ahead.redo.len(), 5);
}
/// 保存できない時は、黙っていない
#[test]
fn failed_save_is_reported() {
    struct Bad;
    impl Store for Bad { fn load(&mut self) -> Profile { Profile::default() } fn save(&mut self, _: &Profile) -> Result<(), &'static str> { Err("記録を保存できなかった。次の機会にもう一度試す") } }
    let mut a = app(Box::new(Bad), false);
    a.press(Char('l'));
    assert!(a.notice.is_some());
}
