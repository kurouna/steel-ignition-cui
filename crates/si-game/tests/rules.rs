//! 規則が守るべき性質。ここは実装より先に書き、規則を変える時も先に直す。
use si_game::{action::*, bot, contract::*, forecast::*, fx::Fx, mech::*, profile::*, random, recorder::*, run::*, score, tables::*, training::*};
use si_sim::Rng;

fn every_mission() -> Vec<Mission> { MISSIONS.iter().chain([&FULL]).cloned().chain((1..=4).map(|s| random::candidate(s * 1009, 0))).collect() }
/// 何でも起こりうる操作
fn garbage(r: &mut Rng) -> Action {
    let bad = [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, 0.0, 0.3, -0.7, 6.0];
    let x = bad[(r.u() * 9.0) as usize];
    let k = (r.u() * 9.0) as usize;
    let on = r.u() < 0.5;
    let side = if on { Side::L } else { Side::R };
    match (r.u() * 26.0) as usize {
        0 => Action::Gear([i32::MIN, -1, 0, 1, i32::MAX][k % 5]), 1 => Action::GearTo(k), 2 => Action::Turn(x), 3 => Action::Head(x), 4 => Action::Torso(x), 5 => Action::Center, 6 => Action::Pitch(x), 7 => Action::Face,
        8 => Action::NextFoe, 9 => Action::NextPart, 10 => Action::Part(k), 11 => Action::Weapon(k), 12 | 13 => Action::Fire, 14 => Action::Set(Switch::Lights, on), 15 => Action::Set(Switch::Radiator, on), 16 => Action::Set(Switch::Boost, on),
        17 => Action::Set(Switch::Brace, on), 18 => Action::Set(Switch::Bus(k), on), 19 => Action::Set(Switch::Isolate(side), on), 20 => Action::Sensor([Sensor::Fusion, Sensor::Lidar, Sensor::Thermal][k % 3]), 21 => Action::Ping, 22 => Action::Drop(k), 23 => Action::Kneel, _ => Action::Recover(k as u8 % 5),
    }
}

#[test]
fn same_actions_same_result() {
    for m in every_mission().iter().take(4) { for plan in 0..4 {
        let (mut a, mut b) = (Run::new(m, 7), Run::new(m, 7));
        let tape = bot::fly(&mut a, plan);
        bot::replay(&mut b, &tape);
        assert_eq!((a.fingerprint(), a.outcome), (b.fingerprint(), b.outcome), "{} 作戦{plan}", m.id);
        let mut c = Run::new(m, 8);
        bot::fly(&mut c, plan);
        assert_ne!(a.fingerprint(), c.fingerprint(), "種が効いていない");
    } }
}
/// 画面が 10fps でも 144fps でも、同じ時刻に同じ操作をすれば同じ結果になる
#[test]
fn frame_rate_does_not_matter() {
    let go = |fps: f64| {
        let mut r = Run::new(&MISSIONS[0], 3);
        let (mut acc, mut n) = (0.0, 0u32);
        for _ in 0..(20.0 * fps) as usize + 2 {
            acc += 1.0 / fps;
            while acc >= DT && n < 1900 { acc -= DT; match n { 100 => { let _ = r.apply(Action::Gear(1)); } 700 => { let _ = r.apply(Action::Fire); } _ => {} } r.tick(); n += 1; }
        }
        assert_eq!(n, 1900);
        r.fingerprint()
    };
    assert_eq!(go(10.0), go(30.0));
    assert_eq!(go(30.0), go(144.0));
}
/// 先読みと記録係を付けても付けなくても、進行は1ビットも変わらない
#[test]
fn forecast_never_touches_the_run() {
    let go = |with: bool| {
        let mut r = Run::new(&MISSIONS[3], 5);
        let (mut f, mut c, mut o) = (Foresight::default(), Recorder::default(), Inline::new(32));
        for k in 0..2500 {
            match k { 50 => { let _ = r.apply(Action::Gear(2)); } 900 => { let _ = r.apply(Action::Drop(1)); } 1200 => { let _ = r.apply(Action::Fire); } _ => {} }
            r.tick();
            if with { c.watch(&mut r, &mut f); if k % 3 == 0 && f.turn(&r, &mut o) { c.judge(&r, &f); } caution(&r, &f); r.hit_rate(r.part); r.footprints(4); } else { r.drain(); }
        }
        if with { assert!(f.solved > 0 && c.hist.len() == 250); }
        r.fingerprint()
    };
    assert_eq!(go(true), go(false));
}
/// 先読みは本編と同じ式・同じ刻みで解く。風もばらつきも無ければ、予告どおりの場所へ着く
#[test]
fn forecast_uses_the_same_step() {
    assert_eq!(si_game::run::DT, si_sim::foresight::DT);
    let mut r = Run::new(&MISSIONS[0], 1);
    let a = ask(&r, What::Keep, 2048, 0).unwrap();
    assert_eq!((a.env.load, a.env.shift, a.env.knee), (r.mech.env.load, r.mech.env.shift, r.mech.env.knee));
    // 風とばらつきを消して5秒。膝の熱などで変わる分だけは、毎回本編の値に合わせる
    let (mut s, mut wind) = (r.mech.st, Rng::new(1));
    for _ in 0..500 {
        (r.mech.env.gust, r.mech.env.rough) = (0.0, 0.0);
        let e = r.mech.env;
        s.step(DT, &r.cmd(), &e, &mut wind);
        r.tick();
        assert_eq!((s.c, s.v, s.steps), (r.mech.st.c, r.mech.st.v, r.mech.st.steps), "{:.2}秒", r.t);
    }
}
#[test]
fn every_action_survives_garbage() {
    let ms = every_mission();
    bot::share(48, |j| {
        let mut g = Rng::new(900 + j as u64);
        let mut r = Run::new(&ms[j % ms.len()], j as u64);
        for k in 0..12_000 {
            if k % 7 == 0 { let _ = r.apply(garbage(&mut g)); }
            r.tick();
            if k % 50 == 0 { assert!(r.sane(), "数値が壊れた: 種{j} 刻み{k}"); let _ = (r.why_not(), r.hit_rate(r.part), r.exposure(), r.oil_left(), r.shown(), r.bias()); }
            r.drain();
        }
    });
}
/// 何もしなくても、でたらめに操作しても、必ずいつか終わる
#[test]
fn every_run_ends() {
    for m in every_mission() {
        for mess in [false, true] {
            let mut r = Run::new(&m, 2);
            let mut g = Rng::new(4);
            let cap = m.limit + GRACE + 1.0;
            // 艀に着いた後は、膝をつくまで待っていてよい
            while !r.over() && !r.home && r.t < cap { if mess && (r.t * 100.0) as u64 % 40 == 0 { let _ = r.apply(garbage(&mut g)); } r.tick(); }
            assert!(r.over() || r.home, "{} が終わらない", m.id);
        }
    }
}
/// 未帰還になるのは、本当に打つ手が無い時だけ
#[test]
fn lost_only_when_nothing_can_be_done() {
    let fall = |r: &mut Run| { r.push(200e3); for _ in 0..400 { r.tick(); if r.down() { break; } } assert!(r.down(), "倒れない"); };
    let rise = |r: &mut Run| { for k in [0, 1, 1, 1, 2, 3] { let _ = r.apply(Action::Recover(k)); } !r.down() };
    // 1回目の転倒は起き上がれ、姿勢計は戻らない
    let mut r = Run::new(&MISSIONS[1], 1);
    fall(&mut r);
    assert_eq!((r.mech.wear.gyro, r.over()), (2, false));
    for _ in 0..200 { r.tick(); }
    assert!(rise(&mut r));
    assert_eq!(r.mech.wear.gyro, 2, "起き上がっても姿勢計は直らない");
    fall(&mut r);
    assert!(rise(&mut r));
    fall(&mut r);
    r.tick();
    assert_eq!(r.outcome, Some(Outcome::Lost(Loss::Stuck)), "3基とも壊れたら終わり");
    // A系を隔離して倒れても、隔離を戻せば起き上がれる
    let mut r = Run::new(&MISSIONS[1], 1);
    r.apply(Action::Set(Switch::Isolate(Side::L), true)).unwrap();
    r.mech.wear.leak[1] = 9.0;
    fall(&mut r);
    for _ in 0..500 { r.tick(); }
    assert!(!r.over(), "戻せる隔離で詰みにしない");
    for k in [0, 1, 1, 1, 2] { r.apply(Action::Recover(k)).unwrap(); }
    assert!(r.apply(Action::Recover(3)).is_err(), "油圧が無いうちは起きられない");
    r.apply(Action::Set(Switch::Isolate(Side::L), false)).unwrap();
    for _ in 0..500 { r.tick(); }
    assert!(r.apply(Action::Recover(3)).is_ok() && !r.down());
    // 燃料と蓄電
    let mut r = Run::new(&MISSIONS[1], 1);
    (r.mech.plant.fuel, r.mech.plant.battery) = (0.0, 0.0);
    r.mech.plant.supply = 0.0;
    r.tick();
    assert_eq!(r.outcome, Some(Outcome::Lost(Loss::Power)));
    let mut r = Run::new(&MISSIONS[0], 1);
    r.apply(Action::Abandon).unwrap();
    assert_eq!(r.outcome, Some(Outcome::Lost(Loss::Quit)));
    assert_eq!(score::points(&r, false), 0);
}
#[test]
fn walls_stop_both_ways_and_let_go() {
    for back in [false, true] {
        let mut r = Run::new(&MISSIONS[0], 1);
        r.map = si_sim::lidar::World { blocks: vec![si_sim::lidar::Block { lo: [-9.0, 110.0, 0.0], hi: [9.0, 112.0, 8.0], heat: 0.1 }], tags: vec![], shore_x: 1e6 };
        r.mech.st = si_sim::balance::State::new([0.0, 118.0], if back { 0.0 } else { std::f64::consts::PI });
        r.hdg = r.mech.st.yaw;
        r.gear = if back { 0 } else { 3 };
        for _ in 0..1500 { r.tick(); if r.gear == STOP { break; } }
        assert_eq!(r.gear, STOP, "壁で止まらない (後進={back})");
        for _ in 0..500 { r.tick(); }
        assert!(r.mech.st.c[1] > 111.0, "壁を抜けた (後進={back})");
        let y = r.mech.st.c[1];
        if r.down() { continue; }
        r.apply(Action::GearTo(if back { 2 } else { 0 })).unwrap();
        for _ in 0..500 { r.tick(); }
        assert!(r.down() || r.mech.st.c[1] > y + 0.5, "壁から離れられない (後進={back})");
    }
}
#[test]
fn carry_over_is_only_wear_and_money() {
    let mut c = Contract::new(&CONTRACTS[0]);
    let mut r = Run::new(&c.mission(0).unwrap(), 9);
    bot::fly(&mut r, 0);
    let w = r.mech.wear;
    c.settle(&r);
    let n = c.mission(1).unwrap();
    let base = mission("MSN07");
    assert_eq!(n.wear, Wear { gyro: w.gyro.max(1), ..w });
    assert_eq!(Mission { wear: base.wear, ..n.clone() }, *base, "損傷のほかは単発と同じ");
    let r = Run::new(&n, 9);
    assert_eq!((r.mech.plant.fuel, r.mech.ammo[0], r.mech.ammo[2]), (base.fuel, base.shells, base.smoke), "燃料と弾は補充される");
}
#[test]
fn repair_then_bill_is_consistent() {
    let mut c = Contract::new(&CONTRACTS[0]);
    assert!(c.repair(&[0]).is_err(), "1本目の前には直せない");
    let mut r = Run::new(&c.mission(0).unwrap(), 9);
    bot::fly(&mut r, 0);
    c.settle(&r);
    let (b, w) = (c.budget, c.wear);
    let find = |id: &str| REPAIRS.iter().position(|q| q.id == id).unwrap();
    assert_eq!(c.repair(&[find("knee_r"), find("patch_r")]), Err("同じ場所を二重に直せない"));
    assert_eq!(c.repair(&[99]), Err("無い項目"));
    assert_eq!((c.budget, c.wear), (b, w), "断った時は何も変えない");
    let p = [find("knee_r"), find("pipe_b")];
    c.repair(&p).unwrap();
    assert_eq!(c.budget, b - 780 - 240);
    assert_eq!((c.wear.knee[1], c.wear.leak[1]), (1.0, 0.0));
    assert!(c.repair(&[]).is_err(), "同じ区間で二度は直せない");
    // 出発前からの損傷は請求しない
    let r = Run::new(&MISSIONS[0], 1);
    assert!(score::ledger(&r, false).iter().all(|x| !REPAIRS.iter().any(|q| q.name == x.0.key)));
}
#[test]
fn contract_ends_when_broke() {
    let mut c = Contract::new(&CONTRACTS[0]);
    while !c.over() { let mut r = Run::new(&c.mission(0).unwrap(), 1); r.apply(Action::Abandon).unwrap(); c.settle(&r); }
    assert_eq!((c.legs.len(), c.bust(), c.points()), (2, true, 0));
}
#[test]
fn dropped_things_never_come_back() {
    let mut r = Run::new(&MISSIONS[0], 1);
    for i in 0..DROPS.len() {
        let (w, s) = (r.mech.weight(), r.mech.env.shift);
        r.apply(Action::Drop(i)).unwrap();
        assert!(r.mech.weight() < w - 0.05, "{} を捨てても軽くならない", DROPS[i].id);
        assert!(i == 2 || r.mech.env.shift != s, "{} を捨てても偏りが変わらない", DROPS[i].id);
        assert!(r.apply(Action::Drop(i)).is_err(), "{} を2回捨てられる", DROPS[i].id);
    }
    assert!(r.apply(Action::GearTo(STOP)).is_ok());
    for _ in 0..400 { r.tick(); }
    assert!(r.apply(Action::Kneel).is_err(), "捨てた容器は拾えない");
    r.apply(Action::Weapon(0)).unwrap();
    assert!(r.apply(Action::Fire).is_err());
}
#[test]
fn tables_are_closed() {
    fn ids<T: Named>(t: &'static [T], what: &str) { for (i, a) in t.iter().enumerate() { assert!(t[..i].iter().all(|b| b.id() != a.id()), "{what} {} が重なっている", a.id()); } }
    ids(FOES, "敵"); ids(DROPS, "投棄"); ids(INCIDENTS, "出来事"); ids(MAPS, "地図"); ids(GROUNDS, "地面"); ids(REPAIRS, "修理"); ids(&GUNS, "武器");
    assert_eq!(DROPS[CARGO].id, "cargo");
    let spawn = |s: &Spawn| { get(FOES, s.foe); };
    for m in every_mission().iter().chain([&TRAINING]) {
        get(MAPS, m.map);
        for q in m.cues.iter() { get(INCIDENTS, q.what); assert!(q.at > 0.0 && q.at < 1.0); }
        for z in m.zones.iter() { get(GROUNDS, z.ground); }
        m.foes.iter().for_each(spawn);
        assert!(!m.name.is_empty() && !m.hint.is_empty());
    }
    for d in INCIDENTS { for f in d.fx { if let Fx::Foe(s) = f { spawn(s); } } }
    for c in &CONTRACTS { for l in c.legs { assert!(!l.is_empty()); for id in *l { mission(id); } } }
    for f in FOES { for r in [Role::Core, Role::Gun, Role::Leg] { assert!(f.parts.iter().any(|p| p.role == r), "{} に {r:?} が無い", f.id); } }
    // 固定任務の道は、どの地図でも歩ける
    for m in &MISSIONS { let w = (get(MAPS, m.map).build)(&mut Rng::new(1)); for b in w.blocks.iter().filter(|b| b.lo[2] < 6.0 && b.hi[2] > 2.0) { assert!(b.hi[0] < -4.0 || b.lo[0] > 4.0 || b.lo[1] > m.dist as f32 + 9.0, "{} の道が塞がれている", m.map); } }
}
#[test]
fn every_incident_changes_something() {
    for d in INCIDENTS {
        let mut r = Run::new(&Mission { wear: Wear::NEW, ..MISSIONS[1].clone() }, 1);
        assert!((d.ok)(&r.mech), "{} は無傷の帰路で起きない", d.id);
        let key = |r: &Run| (r.mech.wear, r.mech.slip, r.foes.len(), r.mech.env.shift);
        let a = key(&r);
        let g = r.mech.env.gust;
        for f in d.fx { r.fx(f); }
        let b = key(&r);
        r.tick();
        assert!(a != b || r.mech.env.gust > g + 0.05, "{} は何も変えない", d.id);
    }
}
/// 被弾の表は、どんな状態でも必ずどれかに当てはまる
#[test]
fn hits_always_land_somewhere() {
    assert!((HITS.last().unwrap().ok)(&Run::new(&MISSIONS[0], 1).mech));
    let mut m = Mech::new(Wear::NEW, [0.0; 2], 0.0);
    let mut seen = vec![];
    for _ in 0..40 { let i = HITS.iter().position(|h| (h.ok)(&m)).unwrap(); seen.push(i); for f in HITS[i].fx { f.on_wear(&mut m.wear); } }
    seen.sort(); seen.dedup();
    assert_eq!(seen.len(), HITS.len(), "起きない被弾がある");
}
/// ランダム任務の中身は番号だけで決まる。並びが変わったら規則の版を上げる
#[test]
fn random_draws_are_frozen() {
    let mut h = 0u64;
    for s in 1..=200 { let m = random::candidate(s, 0); assert_eq!(m, random::candidate(s, 0)); for b in format!("{m:?}").bytes() { h = h.rotate_left(7) ^ (b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15); } }
    assert_eq!(h, FROZEN, "番号の中身が変わった。random::DRAWS を上げてから書き換える: {h:#x}");
}
const FROZEN: u64 = 0xdd28_9fe9_a402_1cb7;
#[test]
fn save_survives_damage() {
    let mut p = Profile { lang: "ko".into(), trained: true, ..Profile::default() };
    p.scores.push(Score { id: "MSN04".into(), points: 5180, parts: [3000, 1180, 1000, 0], time: 81.5, clean: true });
    p.runs.push(Best { id: "MSN07".into(), clean: true, time: 41.25, splits: [9.5, 20.0, 30.75] });
    p.tours.push(Tour { id: "CON1".into(), points: 13_200, homes: 3, money: 420, route: "01→04→10".into() });
    let t = p.text();
    assert_eq!(Profile::parse(&t), p);
    // どこで切れても落ちず、切れる前の行は残る
    for k in 0..t.len() { let q = Profile::parse(&String::from_utf8_lossy(&t.as_bytes()[..k])); if k > t.find("run=").unwrap() { assert_eq!(q.scores, p.scores); } }
    // 1行壊れても他は残る
    let q = Profile::parse(&t.replace("41.25", "xx"));
    assert!(q.runs.is_empty() && q.scores == p.scores && q.tours == p.tours && q.rest.len() == 1);
}
#[test]
fn save_keeps_unknown_lines() {
    let t = "steel-ignition 2\nlang=ja\nscore=r999,MSN01,9999,3000,0,0,0,1.00,1\nfuture=abc\n";
    let p = Profile::parse(t);
    assert!(p.scores.is_empty(), "規則の版が違う得点は競わせない");
    assert!(p.text().contains("score=r999,MSN01,9999") && p.text().contains("future=abc"), "消さずに書き戻す");
    assert_eq!(Profile::parse(&p.text()), p);
}
#[test]
fn records_only_move_forward() {
    let mut p = Profile::default();
    let mut r = Run::new(&MISSIONS[0], 1);
    while !r.won() && r.t < 1.0 { r.outcome = Some(Outcome::Home); }
    r.clock = 50.0;
    assert_eq!(p.record(&r), Fresh { score: true, time: true });
    r.clock = 60.0;
    assert_eq!(p.record(&r), Fresh::default(), "遅い記録と同点では書き換えない");
    r.clock = 40.0;
    assert_eq!(p.record(&r), Fresh { score: false, time: true });
    r.outcome = Some(Outcome::Lost(Loss::Left));
    assert_eq!(p.record(&r), Fresh::default(), "未帰還は残さない");
    for s in 1..=60 { r.outcome = Some(Outcome::Home); r.m = random::candidate(s, 0); p.record(&r); }
    assert_eq!(p.scores.iter().filter(|x| x.id.starts_with('#')).count(), 40);
    assert!(p.score("MSN01").is_some() && p.score("#00060").is_some() && p.score("#00001").is_none());
}
/// 答えが無い・まだ届かない問いは None のまま。前の機体の答えも残さない
#[test]
fn unknown_or_late_forecast_stays_unknown() {
    struct Dead;
    impl Oracle for Dead { fn ready(&self) -> bool { false } fn post(&mut self, _: Ask) { panic!() } fn poll(&mut self) -> Option<Answer> { None } fn paths(&self) -> usize { 64 } }
    let mut r = Run::new(&MISSIONS[0], 1);
    let mut f = Foresight::default();
    f.turn(&r, &mut Dead);
    assert!(LIVE.iter().all(|w| f.p(*w).is_none()));
    let mut o = Inline::new(32);
    for _ in 0..6 { f.turn(&r, &mut o); }
    assert!(LIVE.iter().all(|w| f.p(*w).is_some()));
    r.apply(Action::Drop(0)).unwrap();
    f.turn(&r, &mut o);
    assert!(f.p(What::Fire).is_none() && f.p(What::BraceFire).is_none(), "捨てた砲の予告が残っている");
    f.reset();
    f.turn(&r, &mut Dead);
    assert!(f.p(What::Keep).is_none());
    // 反動の予告は、選んだ武器の値になる
    let mut r = Run::new(&MISSIONS[0], 1);
    r.apply(Action::Weapon(1)).unwrap();
    let j = ask(&r, What::Fire, 64, 0).unwrap().shot.unwrap().impulse;
    assert!((si_sim::balance::len(j) - MG30.kick).abs() < 1.0);
}
#[test]
fn a_fall_offers_the_past_again() {
    let mut r = Run::new(&MISSIONS[1], 1);
    let (mut f, mut c, mut o) = (Foresight::default(), Recorder::default(), Inline::new(64));
    for k in 0..900 { if k == 500 { r.push(200e3); } r.tick(); c.watch(&mut r, &mut f); if k % 3 == 0 { f.turn(&r, &mut o); } }
    assert!(r.down());
    assert_eq!(f.redo.len(), 5);
    assert!(!f.busy() && f.redo.iter().all(|q| q.1.is_some()));
    assert!(c.log.iter().any(|l| l.msg.key == "転倒。支えられる足場がない"));
}
#[test]
fn training_can_be_finished() {
    let mut r = Run::training(1);
    let mut t = Training::default();
    let mut seen = vec![0];
    for k in 0..60_000 {
        if k % 20 == 0 {
            match t.step {
                0 => { if r.gear < 3 { let _ = r.apply(Action::Gear(1)); } }
                1 => { let _ = r.apply(Action::GearTo(STOP)); }
                2 => { let _ = r.apply(Action::GearTo(if k % 4000 < 2000 { 5 } else { 3 })); }
                3 => { let _ = r.apply(Action::Face); if !r.brace { let _ = r.apply(Action::Set(Switch::Brace, true)); } if r.mech.st.braced() { let _ = r.apply(Action::Fire); } }
                4 => { let _ = r.apply(Action::Set(Switch::Lights, false)); }
                5 => { if r.down() { let _ = r.apply(Action::Recover(r.recover)); } }
                _ => break,
            }
        }
        r.tick();
        let risk = Some(if r.gear == 5 { 0.9 } else { 0.01 });
        if t.watch(&mut r, risk) { seen.push(t.step); }
    }
    assert_eq!(seen, (0..STEPS).collect::<Vec<_>>());
    assert!(!r.over(), "訓練では負けない");
}
#[test]
fn full_mission_can_be_flown() {
    let ok = bot::share(6, |s| { let mut r = Run::with(&FULL, Some(Kit::default()), s as u64); bot::fly(&mut r, 0); (r.outcome, r.falls, r.t, score::points(&r, false)) });
    println!("全行程: {ok:?}");
    assert!(ok.iter().filter(|x| x.0 == Some(Outcome::Home)).count() >= 4);
}
#[test]
fn every_kit_changes_the_machine() {
    for (b, bay) in BAYS.iter().enumerate() {
        let got: Vec<String> = (0..3).map(|k| { let mut c = Kit::default(); c.0[b] = k; let r = Run::with(&FULL, Some(c), 1); format!("{:.1} {} {} {:?} {:?}", r.mech.weight(), r.mech.gun, r.mech.armor, r.mech.ammo, r.mech.wear.arms) }).collect();
        assert!(got[0] != got[1] && got[1] != got[2] && got[0] != got[2], "{}: {got:?}", bay.name);
    }
}
/// 艀のそばに落とした容器は、[K] で先に拾える。拾わずに終わらせない
#[test]
fn cargo_dropped_at_the_barge_comes_first() {
    let mut r = Run::new(&MISSIONS[0], 1);
    let _ = r.apply(Action::GearTo(3));
    while !r.home { r.tick(); assert!(r.t < 100.0); }
    r.push(300e3);
    while !r.down() { r.tick(); assert!(r.t < 100.0); }
    while r.down() { let _ = r.apply(Action::Recover(r.recover)); r.tick(); assert!(r.t < 120.0); }
    let _ = r.apply(Action::GearTo(STOP));
    for _ in 0..200 { r.tick(); }
    let f = Foresight::default();
    assert!(!r.mech.carry && caution(&r, &f).unwrap().1.key.contains("容器"), "案内は容器が先");
    r.apply(Action::Kneel).unwrap();
    assert!(r.mech.carry && !r.over(), "先に拾う");
    r.apply(Action::Kneel).unwrap();
    assert!(r.won() && score::ledger(&r, false).iter().any(|q| q.1 == score::PAY));
}
/// 帰れなければ報酬は載らない
#[test]
fn lost_run_is_not_paid() {
    let mut r = Run::new(&MISSIONS[0], 1);
    assert!(score::total(&r, false) > 0);
    let _ = r.apply(Action::Abandon);
    assert!(r.over() && score::ledger(&r, false).iter().all(|q| q.1 <= 0));
}
/// 露見の内訳を足すと、表示する合計になる。しきい値は、隠せない分だけ低い
#[test]
fn exposure_adds_up() {
    for m in every_mission() {
        let r = Run::new(&m, 1);
        let (sum, lim) = r.showing();
        assert!((sum - r.exposure().iter().sum::<f64>()).abs() < 1e-9 && lim > 0.0, "{}", m.id);
        assert_eq!(sum >= lim, r.shown() >= si_game::foe::LOCK, "{}", m.id);
    }
}
/// かわしたと褒めるのは、捉えられていて、理由がある時だけ
#[test]
fn evasion_is_praised_only_when_earned() {
    let evaded = |smoke: bool| {
        let mut r = Run::new(&MISSIONS[1], 1);
        let mut got = vec![];
        for _ in 0..4000 {
            if smoke && r.threat().is_some_and(|q| q.0 < AIM && q.1 > LOCK) { let _ = r.apply(Action::Weapon(2)); let _ = r.apply(Action::Fire); }
            r.tick();
            got.extend(r.drain().into_iter().filter_map(|e| if let Event::Evaded(m, a, b) = e { Some((m, a, b)) } else { None }));
        }
        got
    };
    use si_game::foe::{AIM, LOCK};
    let g = evaded(true);
    assert!(!g.is_empty() && g.iter().all(|q| q.1 >= LOCK && q.2 < LOCK), "{g:?}");
    // 捉えられる前に止まっていただけなら、褒めない
    let mut r = Run::new(&Mission { seen: -0.5, ..MISSIONS[0].clone() }, 1);
    for _ in 0..4000 { r.tick(); assert!(!r.drain().iter().any(|e| matches!(e, Event::Evaded(..)))); }
}
/// 頭部の損傷と霧は、命中と着地に響く。直す意味がある
#[test]
fn a_blind_head_costs_something() {
    let clear = Run::new(&MISSIONS[0], 1);
    let worse = |m: Mission| { let r = Run::new(&m, 1); assert!(r.sigma() > clear.sigma() * 1.05 && r.roughness(1.0) > clear.roughness(1.0), "{}", m.fog); };
    worse(Mission { wear: Wear { noise: 0.5, ..Wear::HURT }, ..MISSIONS[0].clone() });
    worse(Mission { fog: 0.5, ..MISSIONS[0].clone() });
}
/// 出来事の表にあるものは、どこかで必ず起きる
#[test]
fn every_incident_is_used() {
    for d in INCIDENTS { assert!(d.random || MISSIONS.iter().chain([&FULL]).any(|m| m.cues.iter().any(|c| c.what == d.id)), "{} は起きない", d.id); }
}
/// 断った操作は、何も変えない
#[test]
fn a_refusal_changes_nothing() {
    let mut g = Rng::new(9);
    let mut refused = 0;
    for m in every_mission() {
        let mut r = Run::new(&m, 3);
        for k in 0..6000 {
            if k % 7 == 0 {
                let (a, was) = (garbage(&mut g), (r.fingerprint(), r.gear, r.weapon, r.part, r.hdg, r.torso_cmd, r.dropped.len(), r.mech.weight()));
                let no = r.apply(a).is_err();
                if no { refused += 1; assert_eq!(was, (r.fingerprint(), r.gear, r.weapon, r.part, r.hdg, r.torso_cmd, r.dropped.len(), r.mech.weight()), "{a:?}"); }
            }
            r.tick();
        }
    }
    assert!(refused > 500);
}
/// 自分で捨てた容器は拾い直せない。倒れている間に捨てても同じ
#[test]
fn jettisoned_cargo_is_gone() {
    let mut r = Run::new(&MISSIONS[0], 1);
    r.push(300e3);
    while !r.down() { r.tick(); }
    r.apply(Action::Drop(CARGO)).unwrap();
    while r.down() { let _ = r.apply(Action::Recover(r.recover)); r.tick(); assert!(r.t < 60.0); }
    assert!(r.apply(Action::Kneel).is_err() && !r.mech.carry && r.cargo_at.is_none());
}
/// 部位の数が違う敵が混ざっても、狙いは範囲を外れない
#[test]
fn foes_may_have_different_parts() {
    static SMALL: FoeDef = FoeDef { id: "small", name: "小型機", speed: [2.0, 1.0, 0.0], hit: 4_000.0, random: false, parts: &[PartDef { name: "胴", at: [0.0; 2], r: 0.8, role: Role::Core, thick: false }, PartDef { name: "脚", at: [0.0, -1.0], r: 0.4, role: Role::Leg, thick: false }] };
    let mut r = Run::new(&MISSIONS[3], 1);
    let mut e = r.foes[0];
    (e.id, e.def) = (2, &SMALL);
    r.foes.push(e);
    let mut g = Rng::new(4);
    for k in 0..12_000 {
        if k % 5 == 0 { let _ = r.apply(match (g.u() * 4.0) as usize { 0 => Action::NextFoe, 1 => Action::NextPart, 2 => Action::Fire, _ => Action::Face }); }
        r.tick();
        assert!(r.part().is_some());
        let _ = (r.why_not(), r.hit_rate(r.part));
    }
}
/// 予告した転倒率と、本編でその操作をした結果を比べる。敵と出来事は予告の対象外なので外す
#[test]
fn forecast_matches_the_real_run() {
    let base = Mission { foes: vec![].into(), cues: vec![].into(), limit: 900.0, dist: 400.0, fuel: 2.0, map: "viaduct", ..MISSIONS[0].clone() };
    let got = bot::share(2400, |i| {
        let mut g = Rng::new(i as u64 * 977 + 5);
        for _ in 0..4 { g.u(); }
        let k = 0.42 + 0.5 * g.u();
        let mut r = Run::new(&Mission { wear: Wear { knee: [1.0, k], leak: [0.0; 2], ..Wear::HURT }, gust: 0.2 + 0.2 * g.u(), ..base.clone() }, i as u64 + 1);
        let _ = r.apply(Action::GearTo(if g.u() < 0.6 { 3 } else { 4 }));
        let _ = r.apply(Action::Torso(if g.u() < 0.5 { 1.5 } else { -1.5 }));
        for _ in 0..(500.0 + 300.0 * g.u()) as usize { r.tick(); }
        if r.falls > 0 { return None; }
        let what = if i % 2 == 0 { What::Keep } else { What::Fire };
        let p = ask(&r, what, 400, 0)?.solve().p();
        if what == What::Fire { r.apply(Action::Fire).ok()?; }
        for _ in 0..500 { r.tick(); }
        Some((i % 2, p, (r.falls > 0) as u32 as f64))
    });
    for (w, name) in ["このまま", "今撃つ"].iter().enumerate() {
        for (a, b) in [(0.0, 0.1), (0.1, 0.35), (0.35, 0.65), (0.65, 0.9), (0.9, 1.01)] {
            let v: Vec<_> = got.iter().flatten().filter(|q| q.0 == w && q.1 >= a && q.1 < b).collect();
            let n = v.len() as f64;
            let (p, q) = (v.iter().map(|x| x.1).sum::<f64>() / n.max(1.0), v.iter().map(|x| x.2).sum::<f64>() / n.max(1.0));
            println!("{name}  予告{:3.0}%  実際{:3.0}%  {n}場面", p * 100.0, q * 100.0);
            // 場面の数から来る誤差を除いて、12ポイント以内
            if n > 20.0 { assert!((p - q).abs() < 0.12 + 1.5 * (p * (1.0 - p) / n).sqrt(), "{name}: 予告{p:.2} 実際{q:.2} {n}場面"); }
        }
    }
}
/// 契約ごとに上位を残し、互いに押し出さない
#[test]
fn contracts_keep_their_own_records() {
    let mk = |id: &str, points| format!("contract=r{},{id},{points},3,100,01→04→10\n", score::RULES);
    let s: String = (0..7).map(|i| mk("CON1", 15_000 + i)).chain([mk("CON2", 900)]).collect();
    let p = Profile::parse(&s);
    assert_eq!((p.tours.iter().filter(|t| t.id == "CON1").count(), p.tours.iter().filter(|t| t.id == "CON2").count()), (5, 1));
}
