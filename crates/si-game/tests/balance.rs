//! 釣り合い。自動操縦で何百回も通し、いつも同じ手が勝つ・帰れない任務がないかを調べる。
use si_game::{bot::*, mech::Wear, random, score, tables::*};

const PLANS: [&str; 4] = ["巡航とスモーク", "軽くして急ぐ", "隠れて歩く", "先に撃つ"];
fn show(name: &str, t: &[Tally; 4]) {
    print!("{name:8}");
    for (p, x) in PLANS.iter().zip(t) { print!("  {p}: 帰還{:3.0}% {:4.0}点 {:3.0}秒", x.home * 100.0, x.points, x.sec); }
    println!();
}
/// 釣り合いを比べる任務。最初の1本(MSN00)は、必ず帰れることだけを別に試す
fn rated() -> Vec<&'static Mission> { MISSIONS.iter().filter(|m| m.best.is_some()).collect() }
/// 固定の4任務は、それぞれ別の作戦が最善になる
#[test]
fn best_plan_differs_by_mission() {
    let mut seen: Vec<_> = rated().iter().map(|m| m.best.unwrap()).collect();
    seen.sort(); seen.dedup();
    assert_eq!(seen.len(), PLANS.len(), "最善の作戦が重なっている");
    for m in rated() { let t = trial(m, 60); show(&m.id, &t); assert_eq!(Some(best(&t)), m.best, "{} の最善が想定と違う", m.id); }
}
/// ランダム任務: 必ず帰れる手があり、いつも同じ手が勝つことはない
fn varied(a: u32, b: u32) {
    let mut n = [0; 4];
    for seed in a..=b {
        let t = trial(&random::make(seed), 12);
        if seed % 10 == 0 { show(&format!("#{seed}"), &t); }
        assert!(t.iter().any(|x| x.ontime > 0.3), "#{seed} は帰れない");
        n[best(&t)] += 1;
    }
    println!("最善の作戦の内訳: {n:?}");
    assert!(n.iter().filter(|k| **k > 0).count() >= 3 && n.iter().all(|k| *k * 3 < (b - a + 1) * 2 + 3), "偏っている: {n:?}");
}
#[test]
fn random_missions_are_winnable_and_varied_1() { varied(1, 80); }
#[test]
fn random_missions_are_winnable_and_varied_2() { varied(5001, 5080); }

/// 契約: 行き先と作戦を選べば通せる。直し方は、状況しだいで得なものが変わる
#[test]
fn no_repair_is_always_best() { repairs_matter(0); }
/// 歩行の調整はただなので、修理の代わりになってしまわないか
#[test]
fn tuning_does_not_replace_repairs() { for t in 1..TUNES.len() { repairs_matter(t); } }
fn repairs_matter(tune: usize) {
    println!("調整 {}", TUNES[tune].name);
    let c = &CONTRACTS[0];
    const N: usize = 24;
    // 想定どおりの作戦で飛ぶ上手な人と、いつも同じ飛び方をする人
    let ways: Vec<([usize; 3], usize)> = vec![([0, 2, 3], 0), ([0, 1, 3], 1), ([0, 0, 0], 0), ([1, 1, 3], 1), ([0, 3, 3], 0), ([2, 2, 2], 0)];
    let r = share(ways.len() * Fix::ALL.len() * N, |j| { let (w, f, s) = (&ways[j / N / Fix::ALL.len()], Fix::ALL[j / N % Fix::ALL.len()], j % N); let t = tour(c, w.0, w.1, f, tune, 300 + s as u64); (t.points(), t.homes(), t.budget) });
    let mut wins = [0; 5];
    for (i, w) in ways.iter().enumerate() {
        let avg: Vec<(f64, f64)> = (0..Fix::ALL.len()).map(|f| { let q = &r[(i * Fix::ALL.len() + f) * N..][..N]; (q.iter().map(|x| x.0 as f64).sum::<f64>() / N as f64, q.iter().map(|x| x.1 as f64).sum::<f64>() / N as f64) }).collect();
        let b = (0..5).max_by(|a, b| avg[*a].0.total_cmp(&avg[*b].0)).unwrap();
        wins[b] += 1;
        println!("{w:?}  {}  最善 {:?}", Fix::ALL.iter().zip(&avg).map(|(f, a)| format!("{f:?}:{:.0}({:.1})", a.0, a.1)).collect::<Vec<_>>().join("  "), Fix::ALL[b]);
    }
    println!("最善の直し方の内訳: {wins:?}  評価の下限 {:?}", c.ranks);
    assert!(wins.iter().all(|w| w * 2 <= ways.len()), "いつも同じ直し方が得: {wins:?}");
    assert!(r.iter().take(Fix::ALL.len() * N).any(|x| x.1 == 3), "通せない契約");
}
/// 評価の刻みが実際の得点に合っているか
#[test]
fn ranks_are_reachable() {
    let p: Vec<i32> = rated().iter().flat_map(|m| share(24, |s| play(m, m.best.unwrap(), 700 + s as u64).1)).collect();
    let k: Vec<char> = p.iter().map(|x| score::rank(*x, &score::RANKS)).collect();
    println!("最善の作戦での評価: {}", ['S', 'A', 'B', 'C', 'D'].map(|c| format!("{c}{}", k.iter().filter(|x| **x == c).count())).join(" "));
    assert!(k.contains(&'S') && k.contains(&'A'));
}
/// 歩行の調整: どれか1つがいつも得になることはなく、どれにも出番がある
#[test]
fn no_tune_is_always_best() {
    const N: usize = 60;
    // 損傷の型 × 任務 × 作戦
    let wears = [Wear::HURT, Wear::NEW, Wear { knee: [0.78, 0.74], ..Wear::NEW }, Wear { knee: [1.0, 0.60], gyro: 2, ..Wear::NEW }];
    let ms = ["MSN04", "MSN07", "MSN10"].map(mission);
    let jobs = wears.len() * ms.len() * 4;
    let r = share(jobs * TUNES.len() * N, |j| { let (s, j) = (j % N, j / N); let (t, j) = (j % TUNES.len(), j / TUNES.len()); let m = Mission { wear: wears[j / 4 / ms.len()], tune: t, ..ms[j / 4 % ms.len()].clone() }; play(&m, j % 4, 500 + s as u64).1 as f64 });
    let mut wins = vec![0; TUNES.len()];
    for (j, q) in r.chunks(N * TUNES.len()).enumerate() {
        let v: Vec<f64> = q.chunks(N).map(|c| c.iter().sum::<f64>() / N as f64).collect();
        let b = (0..v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap();
        // 差が僅かなら、どれでもよい場面とみなす
        let min = v.iter().copied().fold(f64::MAX, f64::min);
        println!("損傷{} {} {}: {}  → {}", j / 4 / ms.len(), ms[j / 4 % ms.len()].id, PLANS[j % 4], v.iter().map(|x| format!("{x:4.0}")).collect::<Vec<_>>().join(" "), TUNES[b].name);
        if v[b] - min > 60.0 { wins[b] += 1; }
    }
    println!("最善の調整の内訳: {wins:?}");
    let all: i32 = wins.iter().sum();
    assert!(wins.iter().all(|w| w * 5 <= all * 3), "偏っている: {wins:?}");
    assert!(wins[1..].iter().all(|w| *w > 0), "出番の無い調整がある: {wins:?}");
}
