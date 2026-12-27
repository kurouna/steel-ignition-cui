//! 遊んだ人の指摘から足した試験。分からない・見えない・続けられない、を戻さない。
use crossterm::event::KeyCode::*;
use si_game::{profile::*, tables::*, Lv};
use si_render::Canvas;
use std::{cell::RefCell, rc::Rc};
use steel_ignition::{app::*, command, headless::*, ui};

/// 閉じて開き直しても同じ中身を返す置き場所
#[derive(Clone, Default)]
struct Disk(Rc<RefCell<String>>);
impl Store for Disk { fn load(&mut self) -> Profile { Profile::parse(&self.0.borrow()) } fn save(&mut self, p: &Profile) -> Result<(), &'static str> { *self.0.borrow_mut() = p.text(); Ok(()) } }
fn open(d: &Disk) -> App { app(Box::new(d.clone()), false) }
fn pick(a: &mut App, i: Item) { a.menu = menu().iter().position(|x| *x == i).unwrap(); a.press(Enter); }
fn solo(k: usize) -> App { let mut a = open(&Disk::default()); pick(&mut a, Item::Solo(k)); a.press(Enter); wait(&mut a, 0.6); a }
fn text(a: &App, w: usize, h: usize) -> String { let mut cv = Canvas::new(w, h); ui::draw(&mut cv, a); cv.to_text() }
fn run(a: &mut App) -> &mut si_game::Run { &mut a.play.as_mut().unwrap().run }
fn print(a: &App) -> u64 { a.play.as_ref().unwrap().run.fingerprint() }
fn eye(a: &App) -> f32 { a.play.as_ref().unwrap().cam(1.2).p[2] }
const SIZES: [(usize, usize); 4] = [(180, 50), (200, 56), (240, 60), (280, 72)];

/// レーダー・目的地・期限は、どの大きさの、どの計器の頁でも消えない
#[test]
fn radar_and_goal_are_always_visible() {
    for k in 0..MISSIONS.len() {
        let mut a = solo(k);
        for (w, h) in SIZES { for page in 0..3 {
            a.opts.page = page;
            let t = text(&a, w, h);
            for s in ["TACTICAL", "MISSION", "回収船まで あと", "T 敵へ向く"] { assert!(t.contains(s), "{w}x{h} {page}: {s}\n{t}"); }
        } }
    }
}
/// 目的地が正面に無い時は、どちらへ何度曲がるかと、そのキーを出す
#[test]
fn the_goal_says_which_way_to_turn() {
    let mut a = solo(0);
    let (p, c) = (run(&mut a).goal().0, run(&mut a).mech.st.c);
    let h = (p[0] - c[0]).atan2(p[1] - c[1]);
    run(&mut a).hdg = h - 0.6;
    assert!(text(&a, 240, 60).contains("右へ 34° [D]"));
    run(&mut a).hdg = h + 0.6;
    assert!(text(&a, 240, 60).contains("左へ 34° [A]"));
    run(&mut a).hdg = h;
    assert!(text(&a, 240, 60).contains("正面"));
}
/// 踏ん張ると目の高さが下がり、解くと戻る。膝をつくともっと下がる
#[test]
fn the_eye_follows_the_posture() {
    let mut a = solo(0);
    a.press(Char('x')); wait(&mut a, 6.0);
    let up = eye(&a);
    a.press(Char('b')); wait(&mut a, 3.0);
    let low = eye(&a);
    assert!(up - low > 0.8, "{up} {low}");
    a.press(Char('b')); wait(&mut a, 4.0);
    assert!((eye(&a) - up).abs() < 0.2);
    let r = run(&mut a);
    r.mech.st = si_sim::balance::State::new([0.0, 2.0], r.mech.st.yaw);
    wait(&mut a, 0.2);
    a.press(Char('k')); wait(&mut a, 2.0);
    assert!(a.play.as_ref().unwrap().run.won() && eye(&a) < up - 2.0, "{}", eye(&a));
}
/// 起き上がる時は、手順を進めるごとに目が上がり、立った後もすぐには戻らない
#[test]
fn getting_up_is_seen() {
    let mut a = open(&Disk::default());
    a.choose(Item::Fall);
    a.scene = Scene::Play(Cockpit::default());
    wait(&mut a, 3.0);
    let mut last = eye(&a);
    assert!(last < 2.2);
    for k in ["f", "jjj", "k"] { keys(&mut a, k); wait(&mut a, 1.5); assert!(eye(&a) >= last - 0.01, "{k}"); last = eye(&a); }
    assert!(last > 3.0);
    for _ in 0..200 { if !a.play.as_ref().unwrap().run.down() { break; } a.press(Char(' ')); wait(&mut a, 0.1); }
    wait(&mut a, 0.1);
    assert!(eye(&a) < 5.5, "{}", eye(&a));
    wait(&mut a, 4.0);
    assert!(eye(&a) > 6.5);
}
/// K が効かない時は、なぜかとあと何mかを、視線の先に出す
#[test]
fn a_useless_kneel_explains_itself() {
    let mut a = solo(0);
    a.press(Char('k')); wait(&mut a, 0.1);
    let q = a.play.as_ref().unwrap().rec.cheer.as_ref().expect("何も出ない");
    assert!(q.lv == Lv::Caution && !q.msg.args.is_empty());
    assert!(text(&a, 200, 56).contains("膝をつくのは回収船に着いてから"));
}
/// 押し続けた秒ごとの、向きの変わった量 [度]。街の壁に当たって止まらないよう、建物は除く。
/// 30分の1秒ごとに1回押す(キーの自動連打と同じ)
fn hold(a: &mut App, k: char, sec: usize) -> Vec<f64> {
    let yaw = |a: &mut App| run(a).mech.st.yaw;
    (0..sec).map(|_| { let y = yaw(a); for _ in 0..30 { a.press(Char(k)); a.update(1.0 / 30.0); run(a).map.blocks.clear(); } (yaw(a) - y).to_degrees() }).collect()
}
/// 押している間は同じ向きへ回り続け、離せば間もなく止まる。止まっていても歩いていても、どちら回りでも同じ
#[test]
fn holding_a_turn_key_keeps_turning_that_way() {
    for (pre, least) in [("x", 6.0), ("", 10.0), ("w", 10.0)] { for (k, sign) in [('d', 1.0), ('a', -1.0)] {
        let mut a = open(&Disk::default());
        pick(&mut a, Item::Ride);
        a.profile.quiet = true;
        keys(&mut a, pre); wait(&mut a, 3.0);
        let v = hold(&mut a, k, 14);
        assert!(v[1..].iter().all(|d| d * sign > least), "{pre:?} {k}: {v:.0?}");
        assert!(run(&mut a).roughness(1.0) < 0.2, "押すだけで足元が荒れ続ける");
        let y = run(&mut a).mech.st.yaw;
        wait(&mut a, 6.0);
        let more = ((run(&mut a).mech.st.yaw - y) * sign).to_degrees();
        assert!((0.0..=36.0).contains(&more), "離しても回り続ける: {more}");
        // 逆のキーは、溜まった分を待たずに効く
        assert!(hold(&mut a, if k == 'd' { 'a' } else { 'd' }, 3)[2] * sign < -5.0);
    } }
}
/// 踏ん張っていると曲がれない。黙って無視しない
#[test]
fn a_braced_machine_says_why_it_cannot_turn() {
    let mut a = solo(0);
    a.press(Char('b')); wait(&mut a, 0.5);
    let to = run(&mut a).hdg;
    a.press(Char('d')); wait(&mut a, 0.1);
    assert_eq!(run(&mut a).hdg, to, "解いた途端に曲がり出す");
    assert!(text(&a, 200, 56).contains("踏ん張っている間は曲がれない"));
}
/// 本当に壁へ当たった時は、視線の先で言う
#[test]
fn hitting_a_wall_is_announced_in_view() {
    let mut a = solo(0);
    let r = run(&mut a);
    r.map = si_sim::lidar::World { blocks: vec![si_sim::lidar::Block { lo: [-90.0, r.mech.st.c[1] as f32 - 12.0, 0.0], hi: [90.0, r.mech.st.c[1] as f32 - 6.0, 8.0], heat: 0.1 }], tags: vec![], shore_x: 1e6 };
    for _ in 0..80 { wait(&mut a, 0.1); if a.play.as_ref().unwrap().rec.cheer.is_some() { break; } }
    let q = a.play.as_ref().unwrap().rec.cheer.as_ref().expect("記録にしか出ない");
    assert!(q.lv == Lv::Caution && q.msg.key.contains("障害物に接触"));
}
/// 途中で終えても、閉じて開き直せば同じ所から続く。続きの結果も、中断しなかった時と同じになる
#[test]
fn a_mission_resumes_where_it_stopped() {
    for i in [Item::Solo(1), Item::Random] {
        let d = Disk::default();
        let mut a = open(&d);
        a.seed = 777;
        pick(&mut a, i); a.press(Enter);
        keys(&mut a, "www......bb..l..d....");
        let (p, c, t) = (print(&a), run(&mut a).clock, run(&mut a).t);
        a.press(Esc); a.press(Char('q'));
        assert!(a.quit);
        let mut b = open(&d);
        // 起動のたびに引く新しい番号で、続きの番号を消さない
        b.deal(999);
        assert_eq!((b.item(), if i == Item::Random { b.seed } else { 777 }), (i, 777), "続きのある任務が選ばれている");
        assert!(text(&b, 200, 56).contains("続きから再開"));
        b.press(Enter);
        assert!(matches!(b.overlay, Overlay::Pause { .. }), "いきなり動き出さない");
        assert_eq!((print(&b), run(&mut b).t), (p, t));
        assert!((run(&mut b).clock - c).abs() < 0.02);
        a.quit = false;
        for a in [&mut a, &mut b] { a.press(Esc); }
        // 画面の刻みの端数だけがずれるので、同じ時刻まで揃えてから比べる
        assert!(b.overlay == Overlay::None);
        let end = t + 8.0;
        for a in [&mut a, &mut b] { if a.play.is_none() { continue; } let s = a.play.as_mut().unwrap(); while s.run.t < end { s.run.tick(); } }
        if a.play.is_some() { assert_eq!(print(&a), print(&b)); }
    }
}
/// 契約の出撃を中断しても点を失わず、同じ所から続く
#[test]
fn a_contract_leg_resumes_without_a_penalty() {
    let d = Disk::default();
    let mut a = open(&d);
    pick(&mut a, Item::Contract(0));
    a.press(Enter); a.press(Enter);
    keys(&mut a, "ww....i..");
    let (p, points) = (print(&a), a.profile.ongoing.as_ref().unwrap().points());
    a.press(Esc); a.press(Char('m'));
    let mut b = open(&d);
    pick(&mut b, Item::Contract(0));
    assert!(matches!(b.scene, Scene::Play(_)));
    assert_eq!(print(&b), p);
    let c = b.profile.ongoing.as_ref().unwrap();
    assert_eq!((c.points(), c.breaks, c.out), (points, 0, true));
    // 窓をいきなり閉じても、少し前から続けられる
    b.press(Esc); wait(&mut b, 25.0);
    let mut c = open(&d);
    pick(&mut c, Item::Contract(0));
    assert!(matches!(c.scene, Scene::Play(_)) && c.profile.ongoing.as_ref().unwrap().breaks == 0);
    assert!(b.play.as_ref().unwrap().run.t - c.play.as_ref().unwrap().run.t < 11.0);
}
/// 終えた任務に続きは残らない。やり直しは最初から始まる
#[test]
fn a_finished_mission_leaves_nothing_to_resume() {
    let d = Disk::default();
    let mut a = open(&d);
    pick(&mut a, Item::Solo(0)); a.press(Enter);
    wait(&mut a, 5.0); a.press(Esc); a.press(Char('m'));
    assert_eq!(open(&d).profile.parked.len(), 1);
    pick(&mut a, Item::Solo(0));
    a.press(Char('r'));
    assert!(run(&mut a).t < 0.2 && a.overlay == Overlay::None);
    wait(&mut a, 5.0);
    a.press(Esc); a.press(Char('u')); a.press(Enter); wait(&mut a, 4.0);
    assert!(run(&mut a).over());
    assert!(open(&d).profile.parked.is_empty());
}
/// 壊れた続きは捨てて、最初から始める
#[test]
fn a_broken_bookmark_starts_over() {
    let d = Disk::default();
    let mut a = open(&d);
    pick(&mut a, Item::Solo(0)); a.press(Enter);
    wait(&mut a, 5.0); a.press(Esc); a.press(Char('m'));
    let mut b = open(&d);
    b.profile.parked[0].run.print ^= 1;
    pick(&mut b, Item::Solo(0));
    assert!(b.overlay == Overlay::Brief && b.notice.is_some() && b.profile.parked.is_empty() && run(&mut b).t == 0.0);
}
/// コマンドの欄は、何も打たないうちから、打てる物とその意味を全部見せる
#[test]
fn the_command_line_lists_what_it_accepts() {
    for (w, h) in SIZES {
        let mut a = solo(0);
        a.press(Char(':'));
        let t = text(&a, w, h);
        for c in command::TABLE { assert!(t.contains(c.usage) && t.contains(c.what), "{w}x{h} {}\n{t}", c.usage); }
        // 打ち始めたら、合う物だけに絞る
        keys(&mut a, "du");
        let t = text(&a, w, h);
        assert!(t.contains("dump gun") && !t.contains("stance brace|free"));
    }
    for w in command::WORDS { assert!(command::TABLE.iter().any(|c| c.usage.split(' ').next() == w.split(' ').next()), "{w}"); }
}
/// 修理画面は、いま何をすればよいかを順に示す
#[test]
fn the_shop_says_what_to_do_now() {
    let mut a = open(&Disk::default());
    pick(&mut a, Item::Contract(0));
    for (w, h) in SIZES { let t = text(&a, w, h); for s in ["1 直す所を選ぶ", "2 行き先を選ぶ", "3 出撃する", "[Enter]"] { assert!(t.contains(s), "{w}x{h} {s}\n{t}"); } }
    assert!(text(&a, 200, 56).contains("1本目は直せない。[Enter] で出撃"));
    let c = a.profile.ongoing.as_mut().unwrap();
    c.legs = vec![si_game::contract::Leg { id: "MSN01".into(), points: 4_000, home: true, ontime: true, left: 3_000 }];
    c.budget = 3_000;
    assert!(text(&a, 200, 56).contains("[Space] で ▶ の行を直す"));
    a.press(Char(' '));
    assert!(text(&a, 200, 56).contains("1か所を直す"));
}
