//! 決まった作戦で任務を通す自動操縦。任務の釣り合いと、ランダム任務が帰れる条件かを確かめるのに使う。
use crate::{game::*, mission::*};
use si_sim::balance::sub;

#[cfg(test)]
pub const PLANS: [&str; 4] = ["巡航と発煙", "軽くして急ぐ", "隠れて歩く", "先に撃つ"];
/// (帰還した割合, 平均点, 平均秒, 期限内に帰った割合)
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally { pub home: f64, pub points: f64, pub sec: f64, pub ontime: f64 }

/// 作戦 p で1回通す。返すのは (帰還したか, 得点, 秒, 期限内か)
pub fn play(m: Mission, p: usize, seed: u64) -> (bool, i32, f64, bool) {
    let mut g = Game::new(seed);
    g.headless = true;
    g.screen = Screen::Cockpit;
    g.set_mission(m);
    let t0 = g.t;
    // 撃つ作戦では、砲を回し終えるまでB系を生かしておく
    if p != 3 { g.exec("iso b"); }
    match p {
        1 => { for i in 0..3 { g.jettison(i); } g.set_lights(false); g.plant.boost = true; g.gear = 4; }
        2 => { g.set_lights(false); g.set_sensor(Sensor::Thermal); g.plant.radiator = false; g.gear = 2; }
        3 => g.gear = 1,
        _ => g.gear = 3,
    }
    // 射撃を終えてからの秒。撃った直後は揺れているので、少し待って歩き出す
    let mut after = 0.0;
    while g.t - t0 < 260.0 && !g.down() && !(g.home && g.st.speed().abs() < 0.3) {
        let mut fighting = p == 3 && after < 1.0;
        if g.home { g.gear = 1; }
        else if p == 3 && after >= 1.0 { if !g.plant.isolated[1] { g.exec("iso b"); } if wrap(g.hdg - g.st.yaw).abs() < 0.4 { g.gear = 3; } }
        else if p == 3 {
            if g.enemy.down || g.enemy.broken[2] { g.next_target(); }
            if g.enemy.down || g.enemy.broken[2] || g.ammo[0] == 0 || g.t - t0 > 45.0 {
                if g.reload < 3.0 { g.brace = false; g.torso_cmd = 0.0; after += 1.0 / 30.0; fighting = after < 0.5; }
            } else {
                g.part = 2;
                g.face();
                if wrap(g.bearing() - g.aim_yaw()).abs() < 0.03 { g.brace = true; } else if g.st.braced() && wrap(g.bearing() - g.st.yaw).abs() > 1.65 { g.brace = false; }
                if g.st.braced() && g.reload <= 0.0 && g.p_hit > 0.6 { g.fire(); }
            }
        }
        else if p == 1 && g.plant.knee[1] > 122.0 { g.gear = 3; }
        else if p == 0 && g.smoke <= 0.0 && g.ammo[2] > 0 { let (s, k) = g.threat(); if s < AIM && k > LOCK * 0.8 { g.weapon = 2; g.fire(); g.weapon = 0; } }
        // 進路は人と同じように、ずれたら直す
        if !fighting && !g.brace { let d = sub([0.0, 0.0], g.st.c); g.hdg = d[0].atan2(d[1]); }
        g.update(1.0 / 30.0);
    }
    let ok = g.home && !g.down();
    if ok { g.kneel = 1.0; }
    (ok, g.points(), g.t - t0, ok && g.late <= 0.0)
}
/// 4つの作戦を n 回ずつ、並列に通す
pub fn trial(m: Mission, n: u64) -> [Tally; 4] {
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).min(12) as u64;
    let jobs = 4 * n;
    let r: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = (0..cores).map(|w| s.spawn(move || (0..jobs).filter(|j| j % cores == w).map(|j| ((j % 4) as usize, play(m, (j % 4) as usize, 100 + j / 4))).collect::<Vec<_>>())).collect();
        h.into_iter().flat_map(|x| x.join().unwrap()).collect()
    });
    let mut t = [Tally::default(); 4];
    let f = 1.0 / n as f64;
    for (p, (a, b, c, d)) in r { let q = &mut t[p]; q.home += a as i32 as f64 * f; q.points += b as f64 * f; q.sec += c * f; q.ontime += d as i32 as f64 * f; }
    t
}
#[cfg(test)]
pub fn best(t: &[Tally; 4]) -> usize { (0..4).max_by(|a, b| t[*a].points.total_cmp(&t[*b].points)).unwrap() }

/// 番号からランダム任務を作る。期限内に帰れる作戦が見つからない条件は捨てて、次の候補へ進む
pub fn make(seed: u32) -> Mission {
    let mut m = Mission::random(seed, 0);
    for k in 0..12 {
        m = Mission::random(seed, k);
        if trial(m, 8).iter().any(|t| t.ontime > 0.6) { break; }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    fn show(name: &str, t: &[Tally; 4]) {
        print!("{name:8}");
        for (p, x) in PLANS.iter().zip(t) { print!("  {p}: 帰還{:3.0}% {:4.0}点 {:3.0}秒", x.home * 100.0, x.points, x.sec); }
        println!();
    }
    /// 同じ作戦が全任務で一番にならないこと
    #[test]
    fn best_plan_differs_by_mission() {
        let mut k: Vec<usize> = MISSIONS.iter().map(|m| { let t = trial(*m, 60); show(m.code, &t); best(&t) }).collect();
        println!("最善: {k:?}");
        k.sort_unstable();
        k.dedup();
        assert_eq!(k.len(), MISSIONS.len(), "最善の作戦が重なっている");
    }
    /// ランダム任務: 必ず帰れる手があり、いつも同じ手が勝つことはない
    fn varied(a: u32, b: u32) {
        let mut n = [0; 4];
        for seed in a..=b {
            let m = make(seed);
            let t = trial(m, 12);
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
    /// 同じ番号・同じ操作なら、結果は完全に同じ
    #[test]
    fn same_number_same_result() {
        assert_eq!(play(Mission::random(77, 0), 0, 5), play(Mission::random(77, 0), 0, 5));
        assert_ne!(Mission::random(77, 0).tide, Mission::random(78, 0).tide);
    }
}
