//! 規則が守るべき性質。ここは実装より先に書き、規則を変える時も先に直す。
use si_game::{action::*, bot, coach, contract::*, feats, forecast::*, fx::Fx, mech::*, profile::*, random, recorder::*, replay::*, run::*, score, tables::*, training::*};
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
            // 回収船に着いた後は、膝をつくまで待っていてよい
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
    // 1回目の転倒は起き上がれ、ジャイロは戻らない
    let mut r = Run::new(&MISSIONS[1], 1);
    fall(&mut r);
    assert_eq!((r.mech.wear.gyro, r.over()), (2, false));
    for _ in 0..200 { r.tick(); }
    assert!(rise(&mut r));
    assert_eq!(r.mech.wear.gyro, 2, "起き上がってもジャイロは直らない");
    fall(&mut r);
    assert!(rise(&mut r));
    fall(&mut r);
    r.tick();
    assert_eq!(r.outcome, Some(Outcome::Lost(Loss::Stuck)), "3基とも壊れたら終わり");
    // A系を遮断して倒れても、遮断を戻せば起き上がれる
    let mut r = Run::new(&MISSIONS[1], 1);
    r.apply(Action::Set(Switch::Isolate(Side::L), true)).unwrap();
    r.mech.wear.leak[1] = 9.0;
    fall(&mut r);
    for _ in 0..500 { r.tick(); }
    assert!(!r.over(), "戻せる遮断で詰みにしない");
    for k in [0, 1, 1, 1, 2] { r.apply(Action::Recover(k)).unwrap(); }
    assert!(r.apply(Action::Recover(3)).is_err(), "油圧が無いうちは起きられない");
    r.apply(Action::Set(Switch::Isolate(Side::L), false)).unwrap();
    for _ in 0..500 { r.tick(); }
    assert!(r.apply(Action::Recover(3)).is_ok() && !r.down());
    // 燃料とバッテリー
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
    assert!(r.apply(Action::Kneel).is_err(), "捨てた荷物は拾えない");
    r.apply(Action::Weapon(0)).unwrap();
    assert!(r.apply(Action::Fire).is_err());
}
#[test]
fn tables_are_closed() {
    fn ids<T: Named>(t: &'static [T], what: &str) { for (i, a) in t.iter().enumerate() { assert!(t[..i].iter().all(|b| b.id() != a.id()), "{what} {} が重なっている", a.id()); } }
    ids(FOES, "敵"); ids(DROPS, "投棄"); ids(INCIDENTS, "出来事"); ids(MAPS, "地図"); ids(GROUNDS, "地面"); ids(REPAIRS, "修理"); ids(&GUNS, "武器");
    assert_eq!(DROPS[CARGO].id, "cargo");
    let spawn = |s: &Spawn| { get(FOES, s.foe); };
    for m in every_mission().iter().chain([&TRAINING, &RIDE]) {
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
        assert!((d.ok)(&r.mech), "{} は無傷の帰り道で起きない", d.id);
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
    for s in 1..=200 { let m = random::candidate(s, 0); assert_eq!(m, random::candidate(s, 0)); for b in format!("{m:?}").replace(", tune: 0", "").bytes() { h = h.rotate_left(7) ^ (b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15); } }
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
    // 射撃の手順は、踏ん張らずに撃っただけでは終わらない
    let mut rash = 0;
    for k in 0..60_000 {
        if k % 20 == 0 {
            match t.step {
                0 => { if r.gear < 3 { let _ = r.apply(Action::Gear(1)); } }
                1 => { let _ = r.apply(Action::GearTo(STOP)); }
                2 => { let _ = r.apply(Action::GearTo(if k % 4000 < 2000 { 5 } else { 3 })); }
                3 if rash == 0 => { if r.apply(Action::Fire).is_ok() { rash = k; } }
                3 if k < rash + 1500 => {}
                3 => { let _ = r.apply(Action::Face); if !r.brace { let _ = r.apply(Action::Set(Switch::Brace, true)); } if r.mech.st.braced() { let _ = r.apply(Action::Fire); } }
                4 => { let _ = r.apply(Action::Set(Switch::Lights, false)); }
                5 => { if r.down() { let _ = r.apply(Action::Recover(r.recover)); } }
                _ => break,
            }
        }
        r.tick();
        let risk = Some(if r.gear == 5 { 0.9 } else { 0.01 });
        if t.watch(&mut r, risk) { assert!(t.step != 4 || k > rash + 1500, "踏ん張らずに撃って次へ進んだ"); seen.push(t.step); }
    }
    assert_eq!(seen, (0..STEPS).collect::<Vec<_>>());
    assert!(!r.over(), "訓練では負けない");
}
#[test]
fn full_mission_can_be_flown() {
    let ok = bot::share(96, |s| { let mut r = Run::with(&FULL, Some(Kit::default()), s as u64); bot::fly(&mut r, 0); (r.outcome, r.falls, r.t, score::points(&r, false)) });
    let home: Vec<_> = ok.iter().filter(|x| x.0 == Some(Outcome::Home)).collect();
    let (t, p) = (home.iter().map(|x| x.2), home.iter().map(|x| x.3));
    println!("全行程: 帰還 {}/96  {:.0}〜{:.0}秒  {}〜{}点", home.len(), t.clone().fold(1e9, f64::min), t.fold(0.0, f64::max), p.clone().min().unwrap(), p.max().unwrap());
    assert!(home.len() >= 48);
}
#[test]
fn every_kit_changes_the_machine() {
    for (b, bay) in BAYS.iter().enumerate() {
        let got: Vec<String> = (0..bay.options.len()).map(|k| { let mut c = Kit::default(); c.bays[b] = k; let r = Run::with(&FULL, Some(c), 1); format!("{} {:.1} {} {} {:?} {:?}", r.mech.tune, r.mech.weight(), r.mech.gun, r.mech.armor, r.mech.ammo, r.mech.wear.arms) }).collect();
        for (i, a) in got.iter().enumerate() { assert!(!got[..i].contains(a), "{}: {got:?}", bay.name); }
    }
}
/// 回収船のそばに落とした荷物は、[K] で先に拾える。拾わずに終わらせない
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
    assert!(!r.mech.carry && caution(&r, &f).unwrap().what.key.contains("荷物"), "案内は荷物が先");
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
/// 発見度の内訳を足すと、表示する合計になる。しきい値は、隠せない分だけ低い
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
/// 自分で捨てた荷物は拾い直せない。倒れている間に捨てても同じ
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
            // 場面の数から来る誤差を除いて、5ポイント以内
            if n > 20.0 { assert!((p - q).abs() < 0.05 + 1.5 * (p * (1.0 - p) / n).sqrt(), "{name}: 予告{p:.2} 実際{q:.2} {n}場面"); }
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
/// 敵の弾は、初弾も同じ式で当たり外れが決まる。速く歩けば避けられることがあり、止まって見つかっていればまず当たる
#[test]
fn the_first_shot_follows_the_same_odds() {
    // (当たった割合, 撃つ直前に見せていた割合の平均)
    let go = |gear: usize, track: f64| {
        let v = bot::share(240, |j| {
            let mut r = Run::new(&Mission { dist: 600.0, limit: 900.0, cues: vec![].into(), wear: Wear::NEW, ..MISSIONS[0].clone() }, j as u64 + 1);
            let _ = r.apply(Action::GearTo(gear));
            for _ in 0..3000 {
                r.foes[0].track = track;
                let odds = r.odds();
                r.tick();
                if r.foes[0].shots > 0 { return (r.drain().iter().any(|e| matches!(e, Event::Struck)) as u32 as f64, odds.expect("狙われている間は割合が出る")); }
                r.drain();
            }
            panic!("撃たれない");
        });
        let n = v.len() as f64;
        (v.iter().map(|x| x.0).sum::<f64>() / n, v.iter().map(|x| x.1).sum::<f64>() / n)
    };
    let (fast, still, caught) = (go(4, 0.65), go(STOP, 0.65), go(STOP, 1.0));
    println!("早足 {fast:?}  停止 {still:?}  停止して丸見え {caught:?}");
    assert!(fast.0 > 0.1 && fast.0 < 0.6 && fast.0 < still.0 && caught.0 > 0.95);
    for q in [fast, still, caught] { assert!((q.0 - q.1).abs() < 0.10, "見せた割合と違う: {q:?}"); }
}
/// 着いた後の「膝をつけ」と、荷物のそばの「抱えろ」は、他の注意に隠れない
#[test]
fn arrival_is_never_hidden_by_other_cautions() {
    let f = Foresight::default();
    for m in every_mission() {
        let mut r = Run::new(&m, 1);
        r.mech.st = si_sim::balance::State::new(r.goal().0, 0.0);
        if m.goal == Goal::Home { r.home = true; }
        r.left = 0.0;
        r.mech.plant.battery = 3.0;
        let k = caution(&r, &f).unwrap().how.unwrap().key;
        assert!(k.contains("[K]"), "{}: {k}", m.id);
    }
}
/// 進行中の契約は、書いて読むと同じ物に戻る。壊れた行からは始めない
#[test]
fn a_contract_can_be_put_down_and_picked_up() {
    let mut c = Contract::new(&CONTRACTS[0]);
    let mut r = Run::new(&c.mission(0).unwrap(), 9);
    bot::fly(&mut r, 0);
    c.settle(&r);
    c.repair(&[c.needs()[0]]).unwrap();
    let p = Profile { ongoing: Some(c.clone()), ..Profile::default() };
    let t = p.text();
    let q = Profile::parse(&t).ongoing.expect("読み戻せる");
    assert_eq!((q.def.id, q.budget, q.wear, q.mended, &q.legs), (c.def.id, c.budget, c.wear, c.mended, &c.legs));
    assert!(q.legs[0].left > c.budget, "直す前の予算が推移として残る");
    // どこで切れても、値を書き換えても、落ちずに断る
    let l = t.lines().find(|l| l.starts_with("ongoing=")).unwrap();
    for k in 0..l.len() { if l.is_char_boundary(k) { let _ = Profile::parse(&l[..k]); } }
    for (a, b) in [("CON1", "CON9"), ("MSN01", "MSN10"), (&*format!(",{},", c.budget), ",x,"), ("ongoing=r", "ongoing=r9")] { let s = l.replace(a, b); assert_ne!(s, l); let q = Profile::parse(&s); assert!(q.ongoing.is_none() && q.rest.len() == 1, "{s}"); }
    // 値の範囲を外れた機体では始まらない
    for bad in ["-1", "7", "NaN", "inf"] { let f: Vec<&str> = l.split(',').collect(); for i in 6..12 { let mut g = f.clone(); g[i] = bad; assert!(Profile::parse(&g.join(",")).ongoing.is_none(), "{i} {bad}"); } }
}
/// 出撃の途中で抜けたら、出撃前から続けられる。代わりに点を失い、何度でもただでやり直せることはない
#[test]
fn leaving_mid_leg_costs_points_not_the_contract() {
    let mut c = Contract::new(&CONTRACTS[0]);
    let mut r = Run::new(&c.mission(0).unwrap(), 9);
    bot::fly(&mut r, 0);
    c.settle(&r);
    let (p, w) = (c.points(), c.wear);
    c.interrupt();
    assert_eq!(c.points(), p, "出撃していなければ減らない");
    c.depart();
    c.interrupt();
    c.interrupt();
    assert_eq!((c.points(), c.breaks, c.wear, c.legs.len(), c.over()), (p - BREAK, 1, w, 1, false));
    c.depart();
    c.settle(&r);
    assert!(!c.out && c.breaks == 1);
}
/// 2つ同時に遊んでも、契約を触っていない側が、触った側の続きを消さない。終えた契約は戻ってこない
#[test]
fn merging_keeps_the_right_contract() {
    let c = Contract::new(&CONTRACTS[0]);
    let disk = Profile { ongoing: Some(c.clone()), ..Profile::default() };
    let mut idle = Profile::default();
    idle.merge(disk.clone());
    assert!(idle.ongoing.is_some());
    let mut done = Profile { held: true, ..Profile::default() };
    done.merge(disk);
    assert!(done.ongoing.is_none());
}
/// 短縮起動は、期限に余裕を残す代わりに、油が冷えている間の脚が弱い。歩けば暖まる
#[test]
fn a_quick_start_trades_legs_for_time() {
    let go = |quick| Run::with(&FULL, Some(Kit { quick, ..Kit::default() }), 1);
    let (warm, mut cold) = (go(false), go(true));
    assert_eq!(cold.left - warm.left, QUICK);
    assert!(cold.mech.env.knee[1] < warm.mech.env.knee[1] * 0.75, "{:?} {:?}", cold.mech.env.knee, warm.mech.env.knee);
    cold.foes.clear();
    let _ = cold.apply(Action::GearTo(2));
    for _ in 0..90 * 100 { cold.tick(); if cold.mech.env.knee[1] >= 0.99 { break; } }
    println!("暖まるまで {:.0}秒", cold.t);
    assert!(cold.t > 20.0 && cold.t < 80.0 && !cold.down());
}
/// どちらの起動も、いつも得にはならない
#[test]
fn neither_start_is_always_better() {
    // 48回では、転倒1回の有無だけで平均が数百点動く
    let v = bot::share(96, |j| { let mut r = Run::with(&FULL, Some(Kit { quick: j % 2 == 1, ..Kit::default() }), (j / 2) as u64); obey(&mut r); (r.won(), score::points(&r, false), r.falls) });
    let of = |k: usize| { let q: Vec<_> = v.iter().skip(k).step_by(2).collect(); let n = q.len() as f64; (q.iter().filter(|x| x.0).count() as f64 / n, q.iter().map(|x| x.1 as f64).sum::<f64>() / n, q.iter().map(|x| x.2 as f64).sum::<f64>() / n) };
    let (a, b) = (of(0), of(1));
    println!("通常 {a:.2?}  短縮 {b:.2?}");
    assert!((a.1 - b.1).abs() < 500.0, "釣り合っていない");
}
/// 最初の任務は、何も操作しなくても回収船まで歩き着く。何が起きたか分からないまま負けない
#[test]
fn the_first_mission_forgives_doing_nothing() {
    let m = mission("MSN00");
    let ok = bot::share(100, |s| { let mut r = Run::new(m, s as u64); while !r.over() && !r.home && r.t < 300.0 { r.tick(); } r.home && r.falls == 0 });
    assert!(ok.iter().filter(|x| **x).count() >= 95, "{ok:?}");
}
/// 最初の任務で見つかりやすいまま歩いていれば、狙われる前に隠れ方を言う。従えば、最初の1発は狙われもしない
#[test]
fn hiding_is_suggested_before_the_first_aim() {
    let walk = |obey: bool| {
        let mut r = Run::new(mission("MSN00"), 1);
        let (mut said, mut aimed) = (None, None);
        r.apply(Action::GearTo(3)).unwrap();
        while !r.over() && !r.home && aimed.is_none() && r.t < 60.0 {
            if r.aimed_at().is_some() { aimed = Some(r.t); }
            if let Some(a) = coach::advice(&r, &Foresight::default()).filter(|a| a.msg.key.contains("隠れる")) { said.get_or_insert(r.t); if obey { r.apply(a.act.unwrap()).unwrap(); } }
            r.tick();
        }
        (said, aimed)
    };
    let (said, aimed) = walk(false);
    assert!(aimed.unwrap() - said.unwrap() > 5.0, "{said:?} {aimed:?}");
    assert!(walk(true).1.is_none_or(|t| t > aimed.unwrap() + 3.0));
}
/// 出発前の説明は、どの任務でも、目的と最初の一手を言う。値は任務の条件と食い違わない
#[test]
fn every_briefing_says_what_to_do_first() {
    for m in every_mission() {
        let r = Run::new(&m, 1);
        let b = coach::brief(&r);
        assert!(!b.goal.is_empty() && !b.first.key.is_empty() && b.risks.len() <= 5, "{}", m.id);
        assert_eq!(b.risks.iter().any(|q| q.0.key.contains("狙われる")), !m.foes.is_empty(), "{}", m.id);
        assert_eq!(b.risks.iter().any(|q| q.0.key.contains("床")), m.deck.is_some_and(|d| r.mech.weight() > d), "{}", m.id);
    }
}
/// 1秒に1回だけ画面を見て、「次の一手」のキーを1つ押す人
fn obey(r: &mut Run) {
    let mut f = Foresight::default();
    let mut k = 0u32;
    while !r.over() && r.t < 400.0 {
        if r.down() { if k % 70 == 0 { let a = Action::Recover(r.recover); let _ = r.apply(a); } }
        else if k % 100 == 50 {
            f.fans[0] = ask(r, What::Keep, 48, 0).map(|q| q.solve());
            if let Some(a) = coach::advice(r, &f).and_then(|q| q.act) { let _ = r.apply(a); }
        }
        r.tick();
        r.drain();
        k += 1;
    }
}
/// 「次の一手」に従うだけの人が、どの任務もおおむね帰れる。助言が嘘でないことの確かめ
#[test]
fn following_the_advice_gets_you_home() {
    let ms: Vec<Mission> = MISSIONS.iter().chain([&FULL]).cloned().collect();
    let n = 12;
    let v = bot::share(ms.len() * n, |j| { let m = &ms[j / n]; let mut r = Run::with(m, matches!(m.goal, Goal::Fetch { .. }).then(Kit::default), (j % n) as u64 + 50); obey(&mut r); (r.won(), score::points(&r, false)) });
    let rate: Vec<f64> = (0..ms.len()).map(|i| v[i * n..][..n].iter().filter(|x| x.0).count() as f64 / n as f64).collect();
    for (i, m) in ms.iter().enumerate() { println!("助言どおり {}  帰還 {:.0}%  平均 {}点", m.id, rate[i] * 100.0, v[i * n..][..n].iter().map(|x| x.1).sum::<i32>() / n as i32); }
    assert!(rate.iter().all(|r| *r > 0.7) && rate[4] > 0.95);
}
/// 称号は、帰った時だけ、条件どおりに付く。どれも取れることがある
#[test]
fn feats_are_earned_and_reachable() {
    let mut r = Run::new(&MISSIONS[0], 1);
    let c = Recorder::default();
    assert!(feats::earned(&r, &c, false).is_empty(), "帰る前には付かない");
    r.outcome = Some(Outcome::Home);
    assert!(feats::earned(&r, &c, false).contains(&"clean"));
    r.falls = 2;
    let v = feats::earned(&r, &c, false);
    assert!(v.contains(&"phoenix") && !v.contains(&"clean"));
    let mut t = Run::training(1);
    t.outcome = Some(Outcome::Home);
    assert!(feats::earned(&t, &c, false).is_empty());
    // 契約の1本では、検証画面と同じ点で評価する
    let split = bot::share(40, |j| {
        let mut q = Run::new(&MISSIONS[j % 4], j as u64);
        bot::fly(&mut q, j / 4 % 4);
        let s = [false, true].map(|contract| q.won() && score::rank(score::points(&q, contract), &score::RANKS) == 'S');
        for (i, s) in s.iter().enumerate() { assert_eq!(feats::earned(&q, &Recorder::default(), i == 1).contains(&"ace"), *s); }
        s[0] != s[1]
    });
    assert!(split.contains(&true), "点の数え方で評価が分かれる場面を含む");
    // 自動操縦でも、多くは手に入る
    let got = bot::share(5 * 4 * 12, |j| { let mut r = Run::new(&MISSIONS[j % 5], j as u64); bot::fly(&mut r, j / 5 % 4); feats::earned(&r, &Recorder::default(), false) });
    let mut s: Vec<_> = got.into_iter().flatten().collect();
    s.sort(); s.dedup();
    println!("自動操縦が取った称号 {s:?} / {}", feats::FEATS.len());
    assert!(s.len() * 2 >= feats::FEATS.len());
    // 知らない称号も消さない
    let p = Profile::parse("feat=clean\nfeat=future\n");
    assert_eq!(p.feats, ["clean", "future"]);
    assert_eq!(Profile::parse(&p.text()), p);
}
/// 敵の部位を壊した時と、弾が外れた時は、画面の中央で伝える
#[test]
fn big_moments_are_announced() {
    let (mut r, mut c, mut f) = (Run::new(&MISSIONS[3], 5), Recorder::default(), Foresight::default());
    let mut p = bot::Pilot::new(3);
    let mut seen = vec![];
    for k in 0..6000 { if k % 10 == 0 { p.think(&mut r); } r.tick(); c.watch(&mut r, &mut f); if let Some(q) = &c.cheer { if seen.last() != Some(&q.msg.key) { seen.push(q.msg.key); } } if r.over() { break; } }
    println!("{seen:?}");
    assert!(seen.iter().any(|k| k.contains("破壊")) && seen.iter().any(|k| k.contains("半分")));
}
/// フリーライド: 敵も期限も無く、何度倒れても、燃料や弾が尽きても終わらない。記録にも残らない
#[test]
fn a_free_ride_never_ends_on_its_own() {
    for hurt in [false, true] {
        let mut r = Run::ride(hurt, 1);
        assert!(r.foes.is_empty() && r.mech.carry == hurt && (r.mech.wear.knee[1] < 0.9) == hurt);
        let left = r.left;
        let mut g = Rng::new(3);
        for k in 0..60_000 {
            if k % 40 == 0 { let a = garbage(&mut g); if a != Action::Abandon { let _ = r.apply(a); } }
            if r.down() && k % 70 == 0 { let _ = r.apply(Action::Set(Switch::Isolate(Side::L), false)); let _ = r.apply(Action::Recover(r.recover)); }
            if k == 9000 { r.push(300e3); }
            r.tick();
        }
        assert!(!r.over() && !r.home && r.left == left && r.mech.can_rise() && r.mech.plant.fuel > 0.0, "{hurt}");
        r.outcome = Some(Outcome::Home);
        assert_eq!(Profile::default().record(&r), Fresh::default());
        assert!(feats::earned(&r, &Recorder::default(), false).is_empty());
    }
}

/// 捨てた物の高さで、重心の高さと倒れる速さが変わる
#[test]
fn dropping_things_moves_the_center_of_mass() {
    let m = Mech::new(Wear::NEW, [0.0; 2], 0.0);
    assert!((m.env.high - si_sim::balance::COM_H).abs() < 0.01, "{}", m.env.high);
    let z = |id: &str| m.without(DROPS.iter().position(|d| d.id == id).unwrap()).unwrap();
    // 肩の主砲は高い所、燃料は低い所にある
    let (gun, fuel) = (z("gun"), z("fuel"));
    println!("重心高 全備 {:.2}m / 主砲なし {:.2}m / 燃料なし {:.2}m", m.env.high, gun.env.high, fuel.env.high);
    assert!(gun.env.high < m.env.high - 0.1 && fuel.env.high > m.env.high);
    assert!(gun.st.w > m.st.w && fuel.st.w < m.st.w && gun.st.w == gun.env.omega());
}
/// 冷えた油は、力だけでなく圧力中心の追従も鈍らせる
#[test]
fn cold_oil_slows_the_valves() {
    let mut m = Mech::new(Wear::NEW, [0.0; 2], 0.0);
    assert_eq!(m.env.lag, si_sim::balance::LAG);
    m.plant.chill();
    m.settle();
    assert!(m.env.lag > si_sim::balance::LAG * 1.3 && m.env.lag <= si_sim::balance::LAG * 1.6, "{}", m.env.lag);
}
fn said(m: &si_game::text::Msg) -> String { m.args.iter().enumerate().fold(m.key.to_string(), |s, (i, a)| s.replace(&format!("{{{i}}}"), a)) }
/// 倒れそうな時の案内は、構えを解かせず、後ろへも歩かせない
#[test]
fn a_crisis_never_asks_to_break_the_stance() {
    let mut f = Foresight::default();
    f.fans[0] = Some(si_sim::foresight::Fan { n: 100, falls: 90, ..Default::default() });
    for (gear, brace) in [(STOP, false), (STOP, true), (2, false), (4, false)] {
        let mut r = Run::new(&MISSIONS[0], 1);
        let _ = r.apply(Action::Set(Switch::Isolate(Side::R), true));
        let _ = r.apply(Action::GearTo(gear));
        if brace { let _ = r.apply(Action::Set(Switch::Brace, true)); }
        for _ in 0..200 { r.tick(); }
        let a = coach::advice(&r, &f).unwrap();
        let c = caution(&r, &f).unwrap();
        let (a, act, c) = (said(&a.msg), a.act, said(&c.how.unwrap()));
        assert!(!a.contains("[W]") && !a.contains("このまま歩く"), "段{gear} 構え{brace}: {a}");
        if brace { assert!(act.is_none() && !c.contains("[S]") && !c.contains("[B]"), "{a} / {c}"); }
        if gear <= STOP { assert!(!c.contains("[S]"), "{c}"); }
    }
}
/// 道を塞ぐ敵は、最初から主砲基部を狙う。主砲が無ければ撃てとは言わない
#[test]
fn the_briefing_is_true_on_the_blockade() {
    let m = MISSIONS.iter().find(|m| m.id == "MSN10").unwrap();
    let r = Run::new(m, 1);
    assert_eq!(r.part().unwrap().role, Role::Gun);
    let text = |r: &Run| coach::brief(r).risks.iter().map(|q| said(&q.1)).collect::<String>();
    assert!(text(&r).contains("主砲基部"));
    let r = Run::new(&Mission { wear: Wear { arms: [false, true], ..m.wear }, ..m.clone() }, 1);
    assert!(!text(&r).contains("主砲基部") && text(&r).contains("スモーク"));
}
/// 片方を遮断している時に、もう片方の遮断は勧めない。両脚の力が失われる
#[test]
fn never_advises_isolating_both_systems() {
    let mut r = Run::new(&Mission { wear: Wear { leak: [1.0, 1.8], ..Wear::HURT }, ..MISSIONS[0].clone() }, 1);
    let _ = r.apply(Action::Set(Switch::Isolate(Side::R), true));
    let f = Foresight::default();
    let c = caution(&r, &f).unwrap();
    let how = said(c.how.as_ref().unwrap());
    assert!(said(&c.what).contains("A系") && !how.contains("[I]"), "{how}");
}
/// 捨てた場合の予告は、実際に捨てた後と同じ条件で計算する
#[test]
fn drop_forecast_matches_the_machine_after_the_drop() {
    for m in &MISSIONS {
        let mut r = Run::new(m, 1);
        for _ in 0..100 { r.tick(); }
        let a = ask(&r, What::Drop(0), 64, 0).unwrap().env;
        r.apply(Action::Drop(0)).unwrap();
        let b = ask(&r, What::Keep, 64, 0).unwrap().env;
        assert_eq!((a.rough, a.mu, a.load, a.high, a.shift), (b.rough, b.mu, b.load, b.high, b.shift), "{}", m.id);
    }
}
/// 助言の速さは往復の道のりで計算し、説明の中で矛盾しない
#[test]
fn speed_advice_is_consistent() {
    let mut r = Run::with(&FULL, None, 1);
    let first = said(&coach::brief(&r).first);
    r.outcome = Some(Outcome::Lost(Loss::Left));
    let next = said(&coach::next_time(&r).unwrap());
    let gear = GEARS.iter().map(|g| g.0).find(|g| first.contains(*g)).unwrap();
    assert!(next.contains(gear), "{first} / {next}");
    // 冷えた油では徐行より上を、傷んだ膝では危ない段を勧めない
    let r = Run::with(&FULL, Some(Kit { quick: true, ..Kit::default() }), 1);
    let s = said(&coach::brief(&r).first);
    assert!(!s.contains("巡航") && !s.contains("早足") && !s.contains("全速"), "{s}");
    for knee in [0.5, 0.6, 0.72, 0.85, 1.0] { for m in &MISSIONS {
        let r = Run::new(&Mission { wear: Wear { knee: [1.0, knee], ..Wear::HURT }, ..m.clone() }, 1);
        let s = said(&coach::brief(&r).first);
        if let Some(g) = (3..GEARS.len()).find(|g| s.contains(GEARS[*g].0)) { assert_eq!(gear_risk(&r, g), 0, "{} 膝{knee}: {s}", m.id); }
    } }
}
/// 踏ん張りから [W] だけで歩き出せる。撃っても撃たなくても、揺れが残っていても、足幅を戻してから踏み出すので倒れない
#[test]
fn walking_out_of_a_brace_is_safe() {
    let m = MISSIONS.iter().find(|m| m.id == "MSN10").unwrap();
    for fire in [false, true] { for wait in [10, 60, 300] {
        let v = bot::share(60, |j| {
            let mut r = Run::new(m, j as u64);
            let _ = r.apply(Action::Face);
            let _ = r.apply(Action::Set(Switch::Brace, true));
            while r.hit_rate(r.part).is_none() || !r.mech.st.braced() { r.tick(); assert!(r.t < 10.0); }
            if fire { r.apply(Action::Fire).unwrap(); }
            for _ in 0..wait { r.tick(); }
            let _ = r.apply(Action::GearTo(3));
            let mut t = 0;
            while t < 700 && r.mech.st.speed() < 1.5 { r.tick(); t += 1; }
            for _ in 0..200 { r.tick(); }
            (r.falls, t < 700)
        });
        assert!(v.iter().filter(|q| q.0 > 0).count() <= 1, "撃つ{fire} 待ち{wait}: {v:?}");
        assert!(v.iter().filter(|q| q.1).count() >= 57, "7秒以内に歩き出す: {v:?}");
    } }
}
/// 封鎖線では、説明も次の一手も、先に主砲基部を撃つ。撃ち終えたら歩き出す
#[test]
fn the_advice_shoots_first_on_the_blockade() {
    let m = MISSIONS.iter().find(|m| m.id == "MSN10").unwrap();
    let v = bot::share(24, |j| {
        let (mut r, mut f, mut k) = (Run::new(m, j as u64 + 50), Foresight::default(), 0u32);
        let mut quiet = None;
        while !r.over() && r.t < 200.0 {
            if r.down() { if k % 70 == 0 { let a = Action::Recover(r.recover); let _ = r.apply(a); } }
            else if k % 50 == 25 { f.fans[0] = ask(&r, What::Keep, 48, 0).map(|q| q.solve()); if let Some(a) = coach::advice(&r, &f).and_then(|q| q.act) { let _ = r.apply(a); } }
            r.tick();
            r.drain();
            if quiet.is_none() && r.foes.iter().all(|e| !e.can_fire()) { quiet = Some(r.t); }
            k += 1;
        }
        (r.won(), r.hits, quiet, score::points(&r, false))
    });
    let n = v.len() as f64;
    let (won, mean) = (v.iter().filter(|q| q.0).count() as f64 / n, v.iter().map(|q| q.3 as f64).sum::<f64>() / n);
    println!("封鎖線 助言どおり 帰還 {won:.2}  平均 {mean:.0}点  砲を止めた時刻 {:?}", v.iter().map(|q| q.2.map(|t| t.round())).collect::<Vec<_>>());
    assert!(won > 0.95 && mean > 4500.0 && v.iter().filter(|q| q.2.is_some_and(|t| t < 25.0)).count() as f64 / n > 0.9);
}
/// 1回のキーで、警告も無いまま倒れる操作が無い。姿勢 × 操作を総当たりで確かめる
#[test]
fn no_single_key_is_a_hidden_trap() {
    let t = 5f64.to_radians();
    let on = |s| vec![Action::Set(s, true)];
    let acts: Vec<(&str, Vec<Action>)> = vec![("W", vec![Action::Gear(1)]), ("S", vec![Action::Gear(-1)]), ("X", vec![Action::GearTo(STOP)]), ("後退", vec![Action::GearTo(0)]), ("B入", on(Switch::Brace)), ("B切", vec![Action::Set(Switch::Brace, false)]),
        ("D4回", vec![Action::Turn(t); 4]), ("A4回", vec![Action::Turn(-t); 4]), ("T", vec![Action::Face]), ("撃つ", vec![Action::Weapon(0), Action::Fire]), ("煙", vec![Action::Weapon(2), Action::Fire]),
        ("捨1", vec![Action::Drop(0)]), ("捨2", vec![Action::Drop(1)]), ("捨3", vec![Action::Drop(2)]), ("捨4", vec![Action::Drop(3)]), ("I", on(Switch::Isolate(Side::R)))];
    let poses = [("停止", STOP, false), ("徐行", 2, false), ("巡航", 3, false), ("早足", 4, false), ("後退", 0, false), ("踏張", STOP, true)];
    for m in MISSIONS.iter().filter(|m| ["MSN00", "MSN01"].contains(&m.id.as_ref())) { for (pose, gear, brace) in poses { for (name, a) in &acts {
        let v: Vec<bool> = bot::share(24, |j| {
            let mut r = Run::new(m, j as u64);
            r.foes.iter_mut().for_each(|f| f.fire_at = 1e9);
            let _ = r.apply(Action::GearTo(gear));
            if brace { let _ = r.apply(Action::Set(Switch::Brace, true)); }
            for _ in 0..600 + j * 7 { r.tick(); }
            if r.falls > 0 { return None; }
            // 画面が危ないと言っている操作は、落とし穴ではない
            if *name == "W" && gear_risk(&r, (r.gear + 1).min(GEARS.len() - 1)) == 2 { return None; }
            if *name == "撃つ" && ask(&r, What::Fire, 256, 0).is_some_and(|q| q.solve().p() > 0.2) { return None; }
            if *name == "I" && r.gear > 3 { let q = coach::advice(&r, &Foresight::default()).unwrap(); assert!(!matches!(q.act, Some(Action::Set(Switch::Isolate(_), _))), "早足のまま遮断を勧めない"); return None; }
            for x in a { let _ = r.apply(*x); }
            for _ in 0..600 { r.tick(); }
            Some(r.falls > 0)
        }).into_iter().flatten().collect();
        let n = v.iter().filter(|q| **q).count();
        assert!(n * 6 <= v.len(), "{} {pose}で {name}: {n}/{} 転倒", m.id, v.len());
    } } }
}
/// 踏ん張りには意味がある。主砲を正面へ撃つと、踏ん張らなければ倒れることがあり、踏ん張れば倒れない。軽い75mm砲なら歩きながら撃てる
#[test]
fn bracing_is_worth_it_for_the_big_gun() {
    let falls = |gun: usize, hurt: bool, gear: usize, brace: bool| {
        let v = bot::share(200, |j| {
            let mut r = Run::ride(hurt, j as u64);
            r.mech.gun = gun;
            let _ = r.apply(Action::GearTo(gear));
            for _ in 0..500 + j { r.tick(); }
            if brace { let _ = r.apply(Action::Set(Switch::Brace, true)); while !r.mech.st.braced() { r.tick(); assert!(r.t < 20.0); } }
            assert_eq!(r.falls, 0);
            r.apply(Action::Fire).unwrap();
            // 主砲を踏ん張らずに撃った時だけ、何が起きたかを知らせる
            assert_eq!(r.drain().iter().any(|e| matches!(e, Event::Log("HYD", _, m) if m.key.contains("安全弁"))), !brace && gun == 0);
            for _ in 0..500 { r.tick(); }
            r.falls > 0
        });
        v.iter().filter(|q| **q).count() as f64 / v.len() as f64
    };
    for hurt in [false, true] { for (gear, low, high) in [(STOP, 0.70, 0.99), (2, 0.12, 0.60), (3, 0.12, 0.60), (4, 0.40, 0.90)] {
        let (bare, braced, light) = (falls(0, hurt, gear, false), falls(0, hurt, gear, true), falls(1, hurt, gear, false));
        println!("主砲を正面へ 傷{hurt} {:<4} 素撃ち {bare:.2}  踏ん張り {braced:.2}  75mm {light:.2}", GEARS[gear].0);
        assert!((low..=high).contains(&bare) && braced <= 0.04 && light <= 0.08, "{gear}");
    } }
}
/// フリーライドの世界は、どちらへ歩いても途切れない。海へは落ちず、来た道を戻れば同じ景色がある
#[test]
fn the_free_ride_world_never_runs_out() {
    use si_sim::lidar::World;
    // 前方の扇に光を飛ばし、地面でない物が返った割合
    let solid = |w: &World, c: [f64; 2], yaw: f32| (0..121).filter(|i| { let a = yaw + (*i as f32 - 60.0) * 0.012; w.cast([c[0] as f32, c[1] as f32, 7.0], [a.sin(), a.cos(), 0.01]).is_some_and(|h| !h.2) }).count() as f64 / 121.0;
    for (name, dir) in [("南", [0.0, -1.0]), ("北", [0.0, 1.0]), ("西", [-1.0, 0.0]), ("南西", [-0.707, -0.707]), ("北西", [-0.707, 0.707])] {
        let (mut low, mut most, mut kinds) = (1.0f64, 0, std::collections::BTreeSet::new());
        for k in 0..80 {
            let c = [dir[0] * 50.0 * k as f64, 200.0 + dir[1] * 50.0 * k as f64];
            let mut r = Run::ride(false, 1);
            r.mech.st.c = c;
            r.tick();
            let (v, n) = (solid(&r.map, c, (dir[0] as f32).atan2(dir[1] as f32)), r.map.blocks.len());
            assert!(v > 0.10, "{name}へ{}mで何も見えない {v:.2}", 50 * k);
            low = low.min(v);
            most = most.max(n);
            kinds.extend(r.map.tags.iter().map(|t| t.name));
        }
        println!("{name}へ4km  前方に物がある割合の最小 {low:.2}  箱の最多 {most}  目印の種類 {}", kinds.len());
        assert!(most < 800 && kinds.len() >= 5, "{name} {most} {kinds:?}");
    }
    // 岸に立って海を見ても、沖に何かが見える
    for k in 0..40 {
        let c = [50.0, 200.0 + 100.0 * (k - 20) as f64];
        let mut r = Run::ride(false, 1);
        r.mech.st.c = c;
        r.tick();
        assert!(solid(&r.map, c, std::f32::consts::FRAC_PI_2) > 0.03, "{c:?} の沖に何も見えない");
    }
    // 東は海。岸で止まり、水の上は歩けない
    let mut r = Run::ride(false, 1);
    let _ = r.apply(Action::Head(std::f64::consts::FRAC_PI_2));
    for k in 0..12_000 { if k % 500 == 0 { let _ = r.apply(Action::GearTo(3)); } r.tick(); }
    assert!(r.drain().iter().any(|e| matches!(e, Event::Log("NAV", _, m) if m.key.contains("海"))));
    assert!(r.mech.st.c[0] < r.map.shore_x as f64 && r.map.shore_x < 80.0, "{:?}", r.mech.st.c);
    // 行って戻れば同じ
    let sum = |r: &Run| r.map.blocks.iter().map(|b| (b.lo[0] * 3.0 + b.lo[1] * 7.0 + b.hi[2] * 11.0) as f64).sum::<f64>();
    let mut r = Run::ride(false, 1);
    r.mech.st.c = [-350.0, -650.0]; r.tick(); let a = sum(&r);
    r.mech.st.c = [-1350.0, 650.0]; r.tick(); assert_ne!(a, sum(&r));
    r.mech.st.c = [-350.0, -650.0]; r.tick(); assert_eq!(a, sum(&r));
    // 大通りは、どこまでも空いている
    for k in -30..30i32 { for c in [[0.0, k as f64 * 70.0], [-100.0 * (k.rem_euclid(9)) as f64, k as f64 * 70.0], [-40.0 * (k + 30) as f64, 700.0]] { let mut r = Run::ride(false, 1); r.mech.st.c = c; r.tick(); if c[1] > 520.0 || c[1] < -20.0 {
        assert!(!r.map.blocks.iter().any(|b| b.lo[2] < 6.0 && b.lo[0] < c[0] as f32 + 4.0 && b.hi[0] > c[0] as f32 - 4.0 && b.lo[1] < c[1] as f32 + 4.0 && b.hi[1] > c[1] as f32 - 4.0), "{c:?}"); } } }
}
/// 1本をコードにして読み戻すと、同じ結果をなぞれる。貼り付けた文章に混じっていてもよい
#[test]
fn a_replay_survives_the_trip() {
    let kit = Kit { bays: [1, 0, 1, 0, 2, 3], quick: true };
    for (m, kit, plan) in [(MISSIONS[1].clone(), None, 3), (random::make(777), None, 1), (FULL.clone(), Some(kit), 0)] {
        let mut a = Run::with(&m, kit, 1);
        let tape = bot::fly(&mut a, plan);
        let p = Replay::of(&a, kit, 1, &tape, (a.t / DT).round() as u64, a.fingerprint()).unwrap();
        let s = p.code();
        println!("{} 操作{} コード{}字", m.id, tape.len(), s.len());
        let q = Replay::parse(&format!("見て🟩\n{s}\n#STEELIGNITION")).unwrap();
        assert_eq!((&q.id, q.kit, &q.tape, q.points, q.home), (&p.id, kit, &tape, score::points(&a, false), a.won()));
        assert!((q.clock - a.clock).abs() < 0.006);
        let mut b = Run::with(&q.mission().unwrap(), q.kit, q.seed);
        bot::replay(&mut b, &q.tape);
        assert_eq!(b.fingerprint(), q.print);
        // 1字でも欠けたり変わったりすれば断る。落ちもしない
        for k in 0..s.len() { assert!(Replay::parse(&s[..k]).is_err()); }
        for k in (4..s.len()).step_by(7) { let mut b = s.clone().into_bytes(); b[k] = if b[k] == b'A' { b'B' } else { b'A' }; assert!(Replay::parse(std::str::from_utf8(&b).unwrap()).is_err()); }
    }
    assert_eq!(Replay::parse("SI1"), Err(NONE));
    assert_eq!(Replay::parse(""), Err(NONE));
}
/// 操作の種類を全部、コードに書いて読み戻せる
#[test]
fn every_action_fits_in_a_replay() {
    let mut r = Rng::new(5);
    let mut run = Run::new(&MISSIONS[0], 1);
    let mut tape = vec![];
    for i in 0..4000 { tape.push((i / 3, garbage(&mut r))); }
    run.apply(Action::Abandon).unwrap();
    let p = Replay::of(&run, None, 1, &tape, 4000, 0).unwrap();
    let q = Replay::parse(&p.code()).unwrap();
    // 数でない値は等しいと比べられないので、文字にして比べる
    assert_eq!(format!("{:?}", q.tape), format!("{:?}", p.tape));
    // 訓練と、損傷を持ち越す契約は対象にしない
    let mut t = Run::training(1);
    t.apply(Action::Abandon).unwrap();
    assert!(Replay::of(&t, None, 1, &vec![], 0, 0).is_none());
}
/// どの OS と CPU でも、同じ操作は最下位の桁まで同じ結果になる。リプレイの共有はこれに頼っている。
/// 釣り合いを変えたら、score::RULES を上げてから書き換える
#[test]
fn flights_are_the_same_on_every_machine() {
    let mut h = 0u64;
    for m in every_mission() { for plan in 0..4 { let mut r = Run::new(&m, 3); bot::fly(&mut r, plan); h = h.rotate_left(9) ^ r.fingerprint(); } }
    assert_eq!(h, FLIGHTS, "{h:#x}");
}
const FLIGHTS: u64 = 0xe74b_b230_5afd_c7f0;
/// 歩行の調整は契約に残る。標準なら何も書かず、範囲の外なら読まない
#[test]
fn the_tune_stays_with_the_contract() {
    let mut c = Contract::new(&CONTRACTS[0]);
    assert!(!c.text().contains(",t"));
    c.tune = 3;
    let p = Profile { ongoing: Some(c.clone()), ..Profile::default() };
    let t = p.text();
    let q = Profile::parse(&t).ongoing.unwrap();
    assert_eq!((q.tune, &q), (3, &c));
    assert_eq!(Run::new(&q.mission(0).unwrap(), 1).mech.tune, 3);
    for bad in [",t0", ",t9", ",t", ",t3,t3"] { assert!(Profile::parse(&t.replace(",t3", bad)).ongoing.is_none(), "{bad}"); }
}
/// 重さの限られた床では、重いまま行く場合の見通しが悪くなる
#[test]
fn the_plan_knows_about_the_weak_floor() {
    let m = mission("MSN07");
    let p = |m: &Mission| walk_with(&Wear::HURT, m, 0, What::Keep, 2000).solve().p();
    assert!(p(m) > p(&Mission { deck: None, ..m.clone() }) + 0.02);
}
