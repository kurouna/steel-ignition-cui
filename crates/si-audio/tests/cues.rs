//! 耳の代わりに数で確かめる。どの音も聞こえ、終わり、割れず、プチ音を立てない
use si_audio::{Bed, Cue, Mixer, RATE};

const SR: usize = RATE as usize;
fn top(w: &[f32]) -> f32 { w.iter().fold(0.0, |m, x| m.max(x.abs())) }
fn rms(w: &[f32]) -> f32 { (w.iter().map(|x| (x * x) as f64).sum::<f64>() / w.len().max(1) as f64).sqrt() as f32 }
/// 60ms ごとの実効値の最大
fn loud(w: &[f32]) -> f32 { w.chunks(SR / 1000 * 60 * 2).map(rms).fold(0.0, f32::max) }
fn take(m: &mut Mixer, secs: f32) -> Vec<f32> { let mut w = vec![9.0; (secs * SR as f32) as usize * 2]; m.render(&mut w); w }
fn solo(c: Cue) -> Vec<f32> { let mut m = Mixer::new(); m.play(c); take(&mut m, c.secs() + 0.1) }
fn sane(w: &[f32]) { assert!(w.iter().all(|x| x.is_finite() && x.abs() < 1.0)); }

#[test]
fn every_cue_sounds_ends_and_never_clicks() {
    for &c in Cue::ALL {
        // 作り分けのある音は全部を見る
        let mut m = Mixer::new();
        for n in 0..8 {
            m.play(c);
            let w = take(&mut m, c.secs() + 0.6);
            sane(&w);
            let end = (c.secs() * SR as f32) as usize * 2;
            let p = top(&w);
            assert!(p > 0.02, "{c:?} #{n} too quiet {p}");
            assert!(w[end..].iter().all(|x| *x == 0.0), "{c:?} #{n} does not end");
            // 長さの表が実際より長すぎない: 最後の3割にもまだ音がある
            assert!(top(&w[end * 7 / 10..end]) > p * 0.0005, "{c:?} #{n} is padded with silence");
            assert!(w[0].abs() < 0.001 && w[1].abs() < 0.001, "{c:?} #{n} starts with a step");
            assert!(top(&w[end - 96..end]) < 0.004, "{c:?} #{n} ends with a step {}", top(&w[end - 96..end]));
            // 直流が乗っていない
            let dc = w.iter().sum::<f32>() / w.len() as f32;
            assert!(dc.abs() < 0.002, "{c:?} dc {dc}");
            assert_eq!(m.voices(), 0);
            assert!(m.silent());
        }
    }
}
#[test]
fn loudness_follows_the_drama() {
    let l = |c| loud(&solo(c));
    // 衝撃は空気を押す力で、手元の音は耳に届く大きさ(低音を割り引く)で比べる
    let ear = |w: &[f32]| { let mut low = [0.0f32; 2]; loud(&w.iter().enumerate().map(|(i, x)| { let p = &mut low[i % 2]; *p += (x - *p) * 0.063; x - *p }).collect::<Vec<_>>()) };
    let e = |c| ear(&solo(c));
    for w in [Cue::Gun120, Cue::Fall, Cue::Struck, Cue::Kill, Cue::Gun75, Cue::Broke, Cue::Step(0)].windows(2) { assert!(l(w[0]) > l(w[1]), "{:?} {} <= {:?} {}", w[0], l(w[0]), w[1], l(w[1])); }
    let least = |v: &[Cue]| v.iter().map(|&c| e(c)).fold(9.0, f32::min);
    let most = |v: &[Cue]| v.iter().map(|&c| e(c)).fold(0.0, f32::max);
    let warn = [Cue::Lock, Cue::Danger, Cue::Alarm];
    assert!(least(&[Cue::Gun120, Cue::Fall, Cue::Struck, Cue::Kill, Cue::Gun75]) > most(&warn));
    assert!(e(Cue::Gun120) > e(Cue::Kill));
    assert!(least(&warn) > most(&[Cue::Step(0), Cue::Step(1)]) * 1.4);
    assert!(least(&[Cue::Step(0), Cue::Step(1)]) > most(&[Cue::Select, Cue::Move, Cue::Tally, Cue::Boot]) * 0.95);
    // 続く音は、いちばん忙しくても足音より小さい
    let mut m = Mixer::new();
    m.bed(Bed { engine: 1.0, servo: 1.0, wind: 1.0 });
    take(&mut m, 1.0);
    let b = loud(&take(&mut m, 3.0));
    assert!(b > 0.01 && b < l(Cue::Step(0)) * 0.6, "bed {b} step {}", l(Cue::Step(0)));
    // 画面の音と警告は短い。繰り返されるものほど短い
    assert!(Cue::Lock.secs() <= 0.1 && Cue::Tick.secs() <= 0.1 && Cue::Move.secs() <= 0.05);
    assert!((2.0..=3.0).contains(&Cue::Win.secs()));
}
#[test]
fn splitting_the_request_changes_nothing() {
    let script = |m: &mut Mixer, i: usize| match i {
        0 => { m.bed(Bed { engine: 0.7, servo: 0.5, wind: 0.9 }); m.play(Cue::Step(0)); }
        1 => m.play(Cue::Gun120),
        2 => { m.play(Cue::Struck); m.play(Cue::Alarm); m.bed(Bed { engine: 0.2, servo: 1.0, wind: 0.0 }); }
        3 => m.hush(),
        _ => m.play(Cue::Step(1)),
    };
    let part = 9_600;
    let mut a = Mixer::new();
    let mut whole = vec![];
    for i in 0..5 { script(&mut a, i); let mut w = vec![0.0; part * 2]; a.render(&mut w); whole.extend(w); }
    // 半端な長さと奇数でも同じになる
    let mut b = Mixer::new();
    let mut cut = vec![];
    for i in 0..5 {
        script(&mut b, i);
        let (mut left, mut n) = (part * 2, 1);
        while left > 0 { let k = n.min(left); let mut w = vec![0.0; k]; b.render(&mut w); cut.extend(w); left -= k; n = n * 7 % 1013 + 1; }
    }
    assert!(whole == cut);
    let (mut c, mut d) = (Mixer::new(), Mixer::new());
    c.render(&mut []); c.play(Cue::Win); d.play(Cue::Win);
    assert!(take(&mut c, 1.0) == take(&mut d, 1.0));
}
#[test]
fn everything_at_once_does_not_crack() {
    let mut m = Mixer::new();
    m.bed(Bed { engine: 1.0, servo: 1.0, wind: 1.0 });
    for &c in Cue::ALL { m.play(c); }
    let w = take(&mut m, 3.0);
    sane(&w);
    // 天井に張り付いた標本がほとんど無い(張り付くと割れて聞こえる)
    let flat = w.iter().filter(|x| x.abs() > 0.97).count() as f32 / (SR * 2) as f32;
    assert!(flat < 0.004, "{flat}");
    assert!(top(&w) > 0.5);
    // 砲声1発は、最終段でほとんど潰れない
    let g = solo(Cue::Gun120);
    assert!(g.iter().filter(|x| x.abs() > 0.95).count() < 20);
}
#[test]
fn hush_is_quick_and_smooth() {
    let mut m = Mixer::new();
    m.bed(Bed { engine: 1.0, servo: 1.0, wind: 1.0 });
    m.play(Cue::Win); m.play(Cue::Fall); m.play(Cue::Gun120);
    let before = take(&mut m, 0.3);
    m.hush();
    let w = take(&mut m, 0.2);
    assert_eq!(top(&w[SR / 10 * 2..]), 0.0, "still sounding after 100ms");
    assert!(m.silent());
    let step = |w: &[f32]| w.windows(3).map(|x| (x[2] - x[0]).abs()).fold(0.0, f32::max);
    assert!(step(&w) <= step(&before[before.len() / 2..]) * 1.2);
    assert!((w[0] - before[before.len() - 2]).abs() < 0.12);
    // 消した後も、次の音は普通に鳴る
    m.play(Cue::Select);
    assert!(top(&take(&mut m, 0.1)) > 0.02);
}
#[test]
fn the_bed_moves_without_steps_and_rests_in_silence() {
    let mut m = Mixer::new();
    assert_eq!(top(&take(&mut m, 0.1)), 0.0);
    let full = Bed { engine: 1.0, servo: 1.0, wind: 1.0 };
    let step = |w: &[f32]| w.windows(3).map(|x| (x[2] - x[0]).abs()).fold(0.0, f32::max);
    m.bed(full);
    let up = take(&mut m, 0.3);
    let steady = step(&take(&mut m, 2.0));
    let mut last = 0.0;
    for i in 0..60 {
        m.bed(if i % 2 == 0 { Bed::default() } else { full });
        let w = take(&mut m, 0.031);
        assert!(step(&w) <= steady * 1.3, "{} {steady}", step(&w));
        if i > 0 { assert!((w[0] - last).abs() <= steady * 1.3); }
        last = w[w.len() - 2];
    }
    assert!(step(&up) <= steady * 1.3);
    m.bed(Bed::default());
    take(&mut m, 1.2);
    assert_eq!(top(&take(&mut m, 0.1)), 0.0);
    // おかしな値を渡されても鳴り続けない
    m.bed(Bed { engine: f32::NAN, servo: -3.0, wind: f32::INFINITY });
    sane(&take(&mut m, 0.5));
}
#[test]
fn mashing_a_key_does_not_pile_up() {
    let mut m = Mixer::new();
    let (mut most, mut p) = (0, 0.0f32);
    for i in 0..4000 {
        m.play(if i % 2 == 0 { Cue::Gun120 } else { Cue::Fall });
        let mut w = [0.0; 128];
        m.render(&mut w);
        sane(&w);
        most = most.max(m.voices());
        p = p.max(top(&w));
    }
    assert!(most <= 10, "{most}");
    for _ in 0..1000 { for &c in Cue::ALL { m.play(c); } }
    assert!(m.voices() <= 20 + Cue::ALL.len());
    take(&mut m, 0.05);
    assert!(m.voices() <= 20);
}
#[test]
fn steps_vary_but_stay_repeatable() {
    let walk = || { let mut m = Mixer::new(); (0..6).map(|i| { m.play(Cue::Step(i % 2)); take(&mut m, 0.7) }).collect::<Vec<_>>() };
    let (a, b) = (walk(), walk());
    assert!(a == b);
    assert!(a[0] != a[2] && a[2] != a[4] && a[1] != a[3]);
    // 左足は左から、右足は右から
    let side = |w: &[f32]| { let e = |k: usize| w.iter().skip(k).step_by(2).map(|x| x * x).sum::<f32>(); e(0) / e(1) };
    assert!(side(&a[0]) > 1.1 && side(&a[1]) < 0.9, "{} {}", side(&a[0]), side(&a[1]));
    // 大きさは歩ごとに揃っている
    let l: Vec<f32> = a.iter().map(|w| loud(w)).collect();
    assert!(l.iter().cloned().fold(0.0, f32::max) < l.iter().cloned().fold(9.0, f32::min) * 1.6, "{l:?}");
}
