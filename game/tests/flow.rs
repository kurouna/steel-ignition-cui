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
/// 項目を選び、出発前の説明が出たら閉じる
fn pick(a: &mut App, i: Item) { a.menu = menu().iter().position(|x| *x == i).unwrap(); a.press(Enter); go(a); }
fn go(a: &mut App) { if a.overlay == Overlay::Brief { a.press(Enter); assert_eq!(a.overlay, Overlay::None); } }
fn leg(a: &mut App) { a.press(Enter); assert_eq!(a.overlay, Overlay::Brief); go(a); }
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
    // 途中の控えも書くので、回数は終わった時から数える
    let n = s.0.borrow().0;
    assert!(s.0.borrow().1.parked.is_empty());
    let best = s.0.borrow().1.score("MSN01").unwrap().points;
    for _ in 0..30 { a.update(0.1); }
    assert_eq!(s.0.borrow().0, n, "1本につき1回");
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
            assert!(!a.profile.ongoing.as_ref().unwrap().needs().is_empty());
            keys(&mut a, " >");
        }
        let budget = a.profile.ongoing.as_ref().unwrap().budget;
        leg(&mut a);
        assert_eq!(id(&a), ["MSN01", "MSN07", "MSN10"][i]);
        if i == 1 { assert!(a.profile.ongoing.as_ref().unwrap().budget < budget); }
        wear.push(a.play.as_ref().unwrap().run.start);
        // 契約の途中ではやり直せない
        a.press(Esc); a.press(Char('r'));
        assert!(matches!(a.overlay, Overlay::Pause { .. }));
        a.press(Esc);
        autopilot(&mut a, plan);
        assert!(a.play.as_ref().unwrap().run.won(), "{i}本目");
        a.press(Enter);
    }
    let c = a.profile.ongoing.as_ref().unwrap();
    assert!(c.over() && c.complete() && wear[1] != wear[0]);
    assert_eq!(s.0.borrow().1.tours.len(), 1);
    assert_eq!(s.0.borrow().1.tours[0].points, c.points());
    assert!(s.0.borrow().1.scores.is_empty(), "契約の1本は単発の記録に混ぜない");
    a.press(Enter);
    assert!(matches!(a.scene, Scene::Title) && a.profile.ongoing.is_none());
}
/// 契約の合間にタイトルへ戻っても、続きから始まる。出撃の途中で抜けても、点を失わずに同じ所から続く
#[test]
fn a_contract_survives_a_visit_to_the_title() {
    let (mut a, s) = new();
    pick(&mut a, Item::Contract(0));
    leg(&mut a);
    autopilot(&mut a, 0);
    a.press(Enter);
    a.press(Esc); a.press(Char('m'));
    assert_eq!(a.profile.ongoing.as_ref().unwrap().legs.len(), 1);
    pick(&mut a, Item::Contract(0));
    assert_eq!(a.profile.ongoing.as_ref().unwrap().legs.len(), 1);
    let (p, w) = { let c = a.profile.ongoing.as_ref().unwrap(); (c.points(), c.wear) };
    // 説明を読んだだけなら、抜けても失わない
    a.press(Enter); a.press(Esc); a.press(Char('m'));
    assert_eq!(a.profile.ongoing.as_ref().unwrap().points(), p);
    pick(&mut a, Item::Contract(0));
    leg(&mut a); wait(&mut a, 3.0); a.press(Esc); a.press(Char('m'));
    let c = a.profile.ongoing.as_ref().unwrap();
    assert_eq!((c.points(), c.wear, c.legs.len()), (p, w, 1));
    // 続きの控えが失われていた時だけ、出撃前へ戻る代わりに点を引く
    a.profile.parked.clear();
    s.0.borrow_mut().1.parked.clear();
    a.menu = menu().iter().position(|x| *x == Item::Contract(0)).unwrap(); a.press(Enter);
    let c = a.profile.ongoing.as_ref().unwrap();
    assert!(matches!(a.scene, Scene::Shop(_)));
    assert_eq!((c.points(), c.wear, c.legs.len()), (p - si_game::contract::BREAK, w, 1));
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
    // コマンドを打つ間と投棄を選ぶ間は 1/4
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
/// コマンド欄で打った文字は、操縦のキーとして働かない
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
    // 遮断していれば解いて圧を待つ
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
    // 覚えた手順のまま、最初の1本へ進む
    assert!(id(&a) == FIRST && a.overlay == Overlay::Brief && s.0.borrow().1.trained);
    let b = app(Box::new(s.clone()), false);
    assert!(matches!(b.item(), Item::Solo(k) if MISSIONS[k].id == FIRST));
}
/// 整備で選んだ装備のまま出撃する
#[test]
fn the_hangar_choice_is_what_walks() {
    let (mut a, _) = new();
    pick(&mut a, Item::Full);
    a.press(Right); // 右腕 → 75mm
    a.press(Down); a.press(Right); // 弾薬 → 28発
    a.press(Enter); a.press(Char('a')); a.press(Enter); go(&mut a);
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
    leg(&mut a);
    autopilot(&mut a, 0);
    assert!(matches!(a.scene, Scene::Review { peek: false }));
    a.press(Esc); a.press(Char('m'));
    assert_eq!(a.profile.ongoing.as_ref().unwrap().legs.len(), 1);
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

/// 契約は、ゲームを閉じても続きから遊べる。出撃中に窓を閉じたら、中断として出撃前へ戻る
#[test]
fn a_contract_survives_a_restart() {
    let (mut a, s) = new();
    pick(&mut a, Item::Contract(0));
    leg(&mut a);
    autopilot(&mut a, 0);
    a.press(Enter);
    let c = a.profile.ongoing.clone().unwrap();
    drop(a);
    // 1. 合間に閉じた
    let mut a = app(Box::new(s.clone()), false);
    assert_eq!(a.profile.ongoing.as_ref(), Some(&c));
    pick(&mut a, Item::Contract(0));
    assert_eq!(a.profile.ongoing.as_ref().unwrap().points(), c.points());
    // 2. 直した所も残る
    keys(&mut a, " ");
    leg(&mut a);
    wait(&mut a, 2.0);
    let budget = a.profile.ongoing.as_ref().unwrap().budget;
    assert!(budget < c.budget);
    drop(a);
    // 3. 出撃中に閉じた
    let mut a = app(Box::new(s.clone()), false);
    pick(&mut a, Item::Contract(0));
    let k = a.profile.ongoing.as_ref().unwrap();
    assert_eq!((k.breaks, k.out, k.budget, k.legs.len()), (1, false, budget, 1));
    assert!(a.notice.is_some(), "何が起きたかを伝える");
    // 4. 最初からやり直せる。確かめてから
    a.press(Char('n')); a.press(Esc);
    assert_eq!(a.profile.ongoing.as_ref().unwrap().legs.len(), 1);
    a.press(Char('n')); a.press(Enter);
    assert!(a.profile.ongoing.as_ref().unwrap().legs.is_empty() && matches!(a.scene, Scene::Shop(_)));
}
/// 出発前の説明を読む間は時間が止まり、やり直しでは出ない
#[test]
fn the_briefing_waits_for_you() {
    let (mut a, _) = new();
    a.menu = menu().iter().position(|x| *x == Item::Solo(0)).unwrap();
    a.press(Enter);
    assert_eq!(a.overlay, Overlay::Brief);
    wait(&mut a, 5.0);
    assert_eq!(clock(&a), 0.0);
    // 停止や操作一覧から戻っても、説明に戻る
    for k in [Esc, Char('h')] { a.press(k); assert_ne!(a.overlay, Overlay::Brief); a.press(Esc); assert_eq!(a.overlay, Overlay::Brief); }
    a.press(Char('w'));
    assert_eq!(a.play.as_ref().unwrap().run.gear, si_game::Run::new(&MISSIONS[0], 1).gear, "説明の間のキーで機体は動かない");
    a.press(Enter);
    wait(&mut a, 1.0);
    assert!(clock(&a) > 0.9);
    a.press(Esc); a.press(Char('r'));
    assert_eq!(a.overlay, Overlay::None);
}
/// フリーライドは、いつまでも終わらず、記録に触れない
#[test]
fn a_free_ride_is_just_for_fun() {
    for hurt in [false, true] {
        let (mut a, s) = new();
        a.menu = menu().iter().position(|x| *x == Item::Ride).unwrap();
        if hurt { a.press(Right); }
        a.press(Enter);
        assert_eq!(a.overlay, Overlay::None);
        a.play.as_mut().unwrap().scan = false;
        let r = &a.play.as_ref().unwrap().run;
        assert!(r.foes.is_empty() && r.mech.carry == hurt);
        keys(&mut a, "ww");
        for _ in 0..900 { a.update(0.1); }
        assert!(matches!(a.scene, Scene::Play(_)) && !a.play.as_ref().unwrap().run.over());
        a.press(Esc); a.press(Char('u')); a.press(Enter); a.press(Esc);
        assert!(!a.play.as_ref().unwrap().run.over(), "退く必要が無い");
        a.press(Esc); a.press(Char('r'));
        assert!(clock(&a) < 0.2 && a.play.as_ref().unwrap().run.mech.carry == hurt);
        a.press(Esc); a.press(Char('m'));
        assert!(matches!(a.scene, Scene::Title) && s.0.borrow().0 == 0);
    }
}
/// 短縮起動は、期限に余裕を残し、冷えたまま出る。やり直しても同じ
#[test]
fn a_quick_start_is_offered_and_kept() {
    let (mut a, _) = new();
    pick(&mut a, Item::Full);
    a.press(Right); a.press(Enter); a.press(Char('q')); go(&mut a);
    for _ in 0..2 {
        let r = &a.play.as_ref().unwrap().run;
        assert!(r.left > FULL.limit && r.mech.plant.oil < 20.0 && r.mech.gun == 1);
        a.press(Esc); a.press(Char('r'));
    }
}
/// 音は [M] でも設定でも切り替わり、次に起動した時も覚えている。切っている間は何も鳴らない
#[test]
fn sound_can_be_turned_off() {
    let (mut a, s) = new();
    pick(&mut a, Item::Solo(0));
    keys(&mut a, "w..");
    let (v, bed) = a.sounds();
    assert!(v.iter().any(|c| matches!(c, si_audio::Cue::Step(_))) && bed != Default::default());
    a.press(Char('m'));
    keys(&mut a, "w..");
    assert_eq!(a.sounds(), (vec![], Default::default()));
    assert!(app(Box::new(s.clone()), false).profile.mute);
    // コマンドを打つ間の m は文字
    keys(&mut a, ":m");
    assert!(a.profile.mute);
    a.press(Esc);
    a.press(Esc); a.press(Char('m'));
    pick(&mut a, Item::Setup);
    a.press(Down); a.press(Right);
    assert!(!a.profile.mute && !s.0.borrow().1.mute);
    a.press(Esc);
    assert_eq!(a.overlay, Overlay::None);
}
/// 止めている間は、機体の音も止まる
#[test]
fn a_paused_game_is_quiet() {
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    wait(&mut a, 2.0);
    a.press(Esc); a.update(0.03); a.sounds();
    wait(&mut a, 2.0);
    assert_eq!(a.sounds(), (vec![], Default::default()));
}
/// 帰り着くまでの音に、足音・着回収船・帰還・評価が揃う
#[test]
fn a_run_home_is_heard() {
    use si_audio::Cue;
    let (mut a, _) = new();
    pick(&mut a, Item::Solo(0));
    autopilot(&mut a, 0);
    wait(&mut a, 5.0);
    let v = a.sounds().0;
    for c in [Cue::Step(0), Cue::Step(1), Cue::Arrive, Cue::Win, Cue::Tally, Cue::Rank, Cue::Split] { assert!(v.contains(&c), "{c:?}"); }
    assert_eq!(v.iter().filter(|c| **c == Cue::Win).count(), 1);
}
/// 初めて狙われた時は、考える間だけ時間が遅くなる。「次の一手」を切れば遅くならない
#[test]
fn danger_gives_a_moment_to_think() {
    for quiet in [false, true] {
        let (mut a, _) = new();
        a.profile.quiet = quiet;
        pick(&mut a, Item::Solo(0));
        wait(&mut a, 0.5);
        let r = &mut a.play.as_mut().unwrap().run;
        for f in &mut r.foes { f.track = 1.0; f.fire_at = r.t + 3.0; }
        let (t, c) = (r.t, r.clock);
        wait(&mut a, 1.5);
        let r = &a.play.as_ref().unwrap().run;
        assert_eq!(r.t - t < 0.6, !quiet, "{}", r.t - t);
        assert!((r.clock - c - (r.t - t)).abs() < 0.1, "自動で遅くなった分は、記録を損なわない");
    }
}
/// 2つ同時に開いていても、進んだ方の契約を消さない
#[test]
fn another_window_does_not_erase_the_contract() {
    #[derive(Clone, Default)]
    struct File(std::rc::Rc<std::cell::RefCell<Profile>>);
    impl Store for File {
        fn load(&mut self) -> Profile { Profile::parse(&self.0.borrow().text()) }
        fn save(&mut self, p: &Profile) -> Result<(), &'static str> { let mut p = p.clone(); let old = self.load(); p.merge(old); *self.0.borrow_mut() = p; Ok(()) }
    }
    let f = File::default();
    let (mut a, mut b) = (app(Box::new(f.clone()), false), app(Box::new(f.clone()), false));
    let open = |a: &mut App| a.choose(Item::Contract(0));
    open(&mut a);
    a.press(Enter); a.press(Enter);
    a.play.as_mut().unwrap().run.outcome = Some(si_game::run::Outcome::Home);
    wait(&mut a, 4.0);
    let done = |f: &File| f.clone().load().ongoing.map_or(0, |c| c.legs.len());
    assert_eq!(done(&f), 1);
    // もう一方で契約を開き、保存の走る操作をする
    open(&mut b);
    b.press(Char('m'));
    assert_eq!(done(&f), 1, "進んだ契約が消えた");
    assert_eq!(b.profile.ongoing.as_ref().unwrap().legs.len(), 1, "開いた時に続きが見えない");
}
/// 保存できないことは、ほかの知らせに隠れない
#[test]
fn a_failed_save_is_always_shown() {
    struct Bad;
    impl Store for Bad { fn load(&mut self) -> Profile { Profile::default() } fn save(&mut self, _: &Profile) -> Result<(), &'static str> { Err("書けない") } }
    let mut a = app(Box::new(Bad), false);
    let shown = |a: &App| a.notice.as_ref().is_some_and(|n| n.1.contains("書けない"));
    for k in ['m', 'n'] { a.notice = None; a.press(Char(k)); assert!(shown(&a), "[{k}]"); }
    a.choose(Item::Setup);
    for _ in 0..2 { a.press(Down); a.notice = None; a.press(Enter); assert!(shown(&a), "設定"); }
}
/// 自動操縦の操作を、キーで打ったのと同じように記録へ残しながら最後まで進める
fn taped(a: &mut App, plan: usize) {
    let mut p = Pilot::new(plan);
    a.play.as_mut().unwrap().scan = false;
    for _ in 0..9000 {
        if let Some(s) = a.play.as_mut().filter(|s| !s.run.over()) { let (n, k) = (p.tape.len(), s.ticks); p.think(&mut s.run); s.tape.extend(p.tape[n..].iter().map(|q| (k, q.1))); }
        a.update(0.1);
        if !matches!(a.scene, Scene::Play(_)) { return; }
    }
    panic!("終わらない");
}
fn paste(a: &mut App, s: &str) { for c in s.chars() { a.press(if c == '\n' { Enter } else { Char(c) }); } }
/// 遊んだ1本をコードにして貼り付けると、別の人の画面で同じ結果になる。記録は動かない
#[test]
fn a_shared_run_plays_back_the_same() {
    let (mut a, _) = new();
    pick(&mut a, Item::Daily);
    taped(&mut a, 0);
    let s = a.play.as_ref().unwrap();
    let (code, id0, fp) = (s.replay().expect("共有できる").code(), id(&a), (s.end.unwrap().1, s.run.won()));
    let (mut b, spy) = new();
    pick(&mut b, Item::Replay);
    assert_eq!(b.overlay, Overlay::Paste);
    // 前後に全角や絵文字が付いていても、日本語入力とは取り違えない
    paste(&mut b, &format!("結果🟩 {code}\n"));
    assert!(matches!(b.scene, Scene::Play(_)) && b.overlay == Overlay::None && id(&b) == id0);
    b.play.as_mut().unwrap().scan = false;
    // 見ている間に操縦のキーを押しても、結果は変わらない
    keys(&mut b, "x b.w>>>");
    assert!(b.play.as_ref().unwrap().speed > 1.0);
    for _ in 0..9000 { b.update(0.1); if !matches!(b.scene, Scene::Play(_)) { break; } }
    let s = b.play.as_ref().unwrap();
    assert_eq!(((s.end.unwrap().1, s.run.won()), s.verdict()), (fp, Some(true)));
    assert_eq!((spy.0.borrow().0, b.profile.scores.len()), (0, 0), "他の人の1本は記録しない");
    // 見終わったら、同じ条件で挑戦できる。今度は自分の記録になる
    b.press(Char('t'));
    go(&mut b);
    assert!(b.play.as_ref().unwrap().kind == Kind::Solo && id(&b) == id0);
}
/// 途中で切れたコードは、理由を出して貼り直せる。Esc で戻る
#[test]
fn a_torn_code_can_be_pasted_again() {
    let (mut a, _) = new();
    pick(&mut a, Item::Replay);
    for s in ["\n", "hello\n", "SI1.AAAA\n"] { paste(&mut a, s); assert!(a.overlay == Overlay::Paste && a.trouble.is_some() && a.paste.is_empty(), "{s:?}"); }
    a.press(Esc);
    assert!(a.overlay == Overlay::None && matches!(a.scene, Scene::Title));
}
/// 今日の任務は日付だけで決まり、次の日には変わる。結果カードに日付が入る
#[test]
fn the_daily_mission_is_the_same_for_everyone() {
    assert_eq!(daily(20_814), daily(20_814));
    let v: std::collections::BTreeSet<u32> = (0..365).map(|d| daily(20_454 + d)).collect();
    assert!(v.len() > 360 && v.iter().all(|n| (1..=si_game::random::MAX).contains(n)));
    assert_eq!((date(0), date(20_814), date(19_782)), ("1970-01-01".into(), "2026-12-27".into(), "2024-02-29".into()));
    let (mut a, _) = new();
    a.day = 20_814;
    pick(&mut a, Item::Daily);
    assert_eq!(id(&a), format!("#{:05}", daily(20_814)));
    assert!(a.play.as_ref().unwrap().card().contains("2026-12-27"));
    // やり直しても、日付は付いたまま
    a.press(Esc); a.press(Char('r'));
    assert!(a.play.as_ref().unwrap().card().contains("2026-12-27"));
    // 番号を選んだランダム任務には付かない
    a.press(Esc); a.press(Char('m'));
    pick(&mut a, Item::Random);
    assert!(!a.play.as_ref().unwrap().card().contains("2026"));
}
/// 行き先が2つある時は、両方の転倒率が出そろう。歩行の調整はその場で比べられ、契約に残る
#[test]
fn both_ways_can_be_compared_before_leaving() {
    let (mut a, spy) = new();
    pick(&mut a, Item::Contract(0));
    leg(&mut a);
    autopilot(&mut a, 0);
    a.press(Enter);
    wait(&mut a, 2.0);
    assert!(a.bench.done());
    let odds = |a: &App| (0..2).map(|o| steel_ignition::ui::way(a, o)).collect::<Vec<_>>();
    let v = odds(&a);
    assert!(v.iter().flatten().all(|p| p.is_some()) && v[0] != v[1], "{v:?}");
    a.press(Char('t')); a.press(Char('t')); a.press(Char('t'));
    wait(&mut a, 2.0);
    assert_ne!(odds(&a), v, "調整を変えると見通しも変わる");
    leg(&mut a);
    assert_eq!(a.play.as_ref().unwrap().run.mech.tune, 3);
    assert_eq!(spy.0.borrow().1.ongoing.as_ref().unwrap().tune, 3);
}
