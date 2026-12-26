//! 番号からランダム任務を作る。同じ番号なら、どの環境でも同じ任務になる。
use crate::{bot, mech::Wear, tables::*};
use si_sim::Rng;
use std::borrow::Cow;

pub const MAX: u32 = 99_999;
/// 抽選の版。表(出来事・地面・敵・地図)を増やして番号の中身が変わったら上げる。古いランダム任務の記録だけが競争から外れる
pub const DRAWS: u32 = 1;
/// 候補をいくつまで試すか
const TRIES: u32 = 12;

fn rng(seed: u32, draw: u32, k: u64) -> Rng { let mut r = Rng::new(seed as u64 * 7919 + draw as u64 * 104_729 + k); for _ in 0..4 { r.u(); } r }

/// 表から1つ選ぶ。流れ k は他の抽選と別なので、ここの候補を増やしても他の条件は変わらない
fn pick(seed: u32, draw: u32, k: u64, from: impl Iterator<Item = &'static str>) -> &'static str { let v: Vec<_> = from.collect(); v[(rng(seed, draw, k).u() * v.len() as f64) as usize] }
/// 番号 seed の draw 番目の候補
pub fn candidate(seed: u32, draw: u32) -> Mission {
    let mut r = rng(seed, draw, 1);
    let mut u = |a: f64, b: f64| a + (b - a) * r.u();
    let mut m = Mission { id: Cow::Owned(format!("#{seed:05}")), name: "未知の区画", map: pick(seed, draw, 4, MAPS.iter().filter(|m| m.random).map(|m| m.id)), wear: Wear::HURT, number: seed, draw, ..Mission::default() };
    // まず「何が厳しいか」を1つ選び、残りは控えめにする。全部が中くらいだと、どの番号も同じ味になる
    let theme = u(0.0, 4.0) as usize;
    m.dist = u(100.0, 160.0).round();
    m.gust = u(0.10, 0.28);
    m.mu = u(0.40, 0.50);
    let mut foes = [1, 1, 2][u(0.0, 3.0) as usize];
    let mut block = false;
    m.reload = u(14.0, 24.0);
    m.fuel = u(0.7, 1.2);
    m.smoke = u(1.0, 4.0) as u32;
    m.limit = m.dist / u(1.9, 2.6);
    m.hint = match theme {
        0 => { m.limit = m.dist / u(2.4, 2.7); m.smoke = 3; "期限が短い" }
        1 => { m.fog = 0.55; m.seen = u(0.14, 0.20); m.reload = u(6.0, 9.0); m.smoke = 1; foes = u(1.0, 4.0) as u32; m.limit = m.dist / u(0.9, 1.3); "霧の中に敵がいる" }
        2 => { m.gust = u(0.33, 0.40); m.deck = Some(u(22.0, 23.5)); foes = u(0.0, 2.0) as u32; m.limit = m.dist / u(2.5, 2.9); "風が強く、床が弱い" }
        _ => { block = true; foes = 1; m.seen = u(0.38, 0.46); m.reload = u(7.0, 9.0); m.smoke = 1; m.limit = m.dist / u(1.5, 1.9); m.gust = u(0.10, 0.18); "敵が道を塞いでいる" }
    };
    m.foes = (0..foes).map(|i| Spawn { foe: pick(seed, draw, 5 + i as u64, FOES.iter().filter(|f| f.random).map(|f| f.id)), first: 16.0 + 5.0 * i as f64, place: if block { Place::Block { at: [5.0, m.dist * 0.30] } } else { Place::Behind { gap: 118.0 - 9.0 * i as f64, x: [0.0, 16.0, -15.0][i as usize % 3] } } }).collect::<Vec<_>>().into();
    m.cues = cues(seed, draw).into();
    m.zones = zones(seed, draw, m.dist).into();
    m
}
/// 道のりのどこで何が起きるか
fn cues(seed: u32, draw: u32) -> Vec<Cue> {
    let mut r = rng(seed, draw, 3);
    let pool: Vec<&'static str> = INCIDENTS.iter().filter(|d| d.random).map(|d| d.id).collect();
    let mut v: Vec<Cue> = vec![];
    for i in 0..1 + (r.u() < 0.5) as usize {
        let what = pool[(r.u() * pool.len() as f64) as usize];
        let at = 0.28 + 0.36 * i as f64 + 0.14 * r.u();
        if !v.iter().any(|x| x.what == what) { v.push(Cue { at, what }); }
    }
    v
}
fn zones(seed: u32, draw: u32, dist: f64) -> Vec<Zone> {
    let mut r = rng(seed, draw, 2);
    let mut u = |a: f64, b: f64| a + (b - a) * r.u();
    let mut v = vec![];
    let mut y = u(18.0, 34.0);
    while y < dist - 24.0 {
        // 道の中央から左右どちらかに寄せて置き、よけられる側を必ず残す
        let (w, l, x) = (u(6.0, 11.0), u(8.0, 18.0), u(-6.0, 6.0));
        v.push(Zone { lo: [x - w / 2.0, y], hi: [x + w / 2.0, y + l], ground: GROUNDS[u(0.0, GROUNDS.len() as f64) as usize].id });
        y += l + u(16.0, 34.0);
    }
    v
}
/// 期限内に帰れる作戦がある候補を選ぶ。12個とも駄目なら、最もましなものの期限を延ばす
pub fn make(seed: u32) -> Mission {
    let seed = seed.clamp(1, MAX);
    let mut fallback: Option<(f64, Mission)> = None;
    for k in 0..TRIES {
        let m = candidate(seed, k);
        let top = bot::trial(&m, 8).iter().map(|t| t.ontime).fold(0.0, f64::max);
        if top > 0.6 { return m; }
        if fallback.as_ref().is_none_or(|f| top > f.0) { fallback = Some((top, m)); }
    }
    let mut m = fallback.expect("at least one candidate").1;
    m.limit *= 1.5;
    m
}
