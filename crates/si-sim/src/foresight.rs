//! 先読み。現在の状態から、風と足場のばらつきだけを変えた多数の未来を計算する。
//! 描画を軽くして空けたCPUの主な使い道。
use crate::balance::*;
pub use crate::balance::RECOIL_LEVER;
use crate::Rng;

#[derive(Clone, Copy, Debug)]
pub struct Shot { pub delay: f64, pub impulse: V2, pub count: u32, pub interval: f64, /// 発射時刻を 0..spread 秒ずらし、足運びの位相を平均する
    pub spread: f64,
    /// 真なら、踏ん張りの構えが完成してから delay 秒後に撃つ
    pub braced: bool }

#[derive(Clone, Default)]
pub struct Fan {
    pub n: usize,
    pub falls: usize,
    /// 発射した弾の合計
    pub fired: usize,
    /// 描画用に抜き出した重心の軌跡(現在位置からの相対。機体座標)と転倒したか
    pub tracks: Vec<(Vec<V2>, bool)>,
    /// 0.2秒ごとの余裕の (5%, 50%) 点
    pub margin: Vec<(f64, f64)>,
}
impl Fan {
    pub fn p(&self) -> f64 { self.falls as f64 / self.n.max(1) as f64 }
    /// 転倒率の95%信頼区間(Wilson)。通り数が少ないほど広がり、0/64 でも 0% とは言い切らない
    pub fn ci(&self) -> (f64, f64) {
        let (n, p, z) = (self.n.max(1) as f64, self.p(), 1.96f64);
        let d = 1.0 + z * z / n;
        let c = p + z * z / (2.0 * n);
        let w = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
        (((c - w) / d).max(0.0), ((c + w) / d).min(1.0))
    }
}

pub const HORIZON: f64 = 5.0;
/// 構えてから撃つ場合は、止まるまでの時間を足して計算する
pub const HORIZON_BRACED: f64 = 9.0;
pub const DT: f64 = 0.01;

pub fn predict(s0: &State, cmd: &Cmd, env: &Env, shot: Option<Shot>, n: usize, seed: u64) -> Fan {
    let nt = std::thread::available_parallelism().map(|v| v.get().saturating_sub(2).max(1)).unwrap_or(2);
    let bins = (HORIZON / 0.2) as usize;
    let ids: Vec<usize> = (0..n).collect();
    let run = |ix: &[usize]| {
        let (mut falls, mut fired) = (0, 0);
        let horizon = if shot.is_some_and(|q| q.braced) { HORIZON_BRACED } else { HORIZON };
        let mut tr = vec![];
        let mut ms: Vec<Vec<f32>> = vec![Vec::with_capacity(ix.len()); bins];
        for &i in ix {
            let mut r = Rng::new(seed.wrapping_add(i as u64 * 7919 + 1));
            let mut s = *s0;
            let late = shot.map_or(0.0, |q| if q.spread > 0.0 { q.spread * r.u() } else { 0.0 });
            let keep = i < 40;
            let mut path = vec![];
            let mut ready = None;
            let mut hit = 0;
            for k in 0..(horizon / DT) as usize {
                let now = k as f64 * DT;
                if let Some(sh) = &shot {
                    if ready.is_none() && (!sh.braced || s.braced()) { ready = Some(k); }
                    for q in 0..sh.count {
                        // 発射時刻は刻みの番号で比べる。小数で比べると、丸めで二度撃ちや不発になる
                        let at = ((sh.delay + late + q as f64 * sh.interval) / DT).round() as usize;
                        if ready.is_some_and(|r| k == r + at) { s.impulse(sh.impulse, env.lever(), env); hit += 1; }
                    }
                }
                s.step(DT, cmd, env, &mut r);
                if keep && now < HORIZON && k % 5 == 0 { path.push(s0.body(sub(s.c, s0.c))); }
                if now < HORIZON && k % 20 == 0 { ms[k / 20].push(s.margin(env) as f32); }
            }
            let down = s.mode == Mode::Down;
            falls += down as usize;
            fired += hit;
            if keep { tr.push((path, down)); }
        }
        (falls, fired, tr, ms)
    };
    let mut fan = Fan { n, ..Default::default() };
    let mut ms: Vec<Vec<f32>> = vec![vec![]; bins];
    std::thread::scope(|sc| {
        let hs: Vec<_> = ids.chunks(n.div_ceil(nt)).map(|c| sc.spawn(move || run(c))).collect();
        for h in hs {
            let (f, q, t, m) = h.join().unwrap();
            fan.falls += f;
            fan.fired += q;
            fan.tracks.extend(t);
            for (a, b) in ms.iter_mut().zip(m) { a.extend(b); }
        }
    });
    fan.margin = ms.iter_mut().map(|v| { v.sort_unstable_by(f32::total_cmp); (v[v.len() / 20] as f64, v[v.len() / 2] as f64) }).collect();
    fan
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settle(speed: f64, env: &Env, brace: bool) -> State {
        let mut s = State::new([0.0; 2], 0.0);
        let mut r = Rng::new(5);
        for _ in 0..1200 { s.step(DT, &Cmd { speed, yaw_rate: 0.0, brace, aim: 0.0 }, env, &mut r); }
        s
    }
    const CALM: Env = Env { gust: 0.05, rough: 0.03, knee: [1.0, 1.0], mu: 0.75, load: 1.0, shift: [0.0; 2], high: COM_H, lag: LAG };
    const ROUGH: Env = Env { gust: 0.30, rough: 0.10, knee: [1.0, 1.0], mu: 0.75, load: 1.0, shift: [0.0; 2], high: COM_H, lag: LAG };

    /// 圧力中心を止めた倒立振子: x(t) = x0 cosh ωt + v0/ω sinh ωt。本番の積分をそのまま、本番の刻みで解く
    #[test]
    fn free_pendulum_matches_analytic_solution() {
        for high in [COM_H, 3.9, 4.8] {
            let env = Env { gust: 0.0, mu: 9.0, high, ..CALM };
            let (w, mut s) = (env.omega(), State::new([0.0; 2], 0.0));
            assert!((w - (9.81 / high).sqrt()).abs() < 0.002, "{w}");
            (s.c, s.v, s.cop) = ([0.1, -0.2], [0.3, 0.0], [0.0; 2]);
            for _ in 0..72 { s.swing(DT, &env); }
            let t = w * 0.72;
            for (x, exact) in [(s.c[0], 0.1 * t.cosh() + 0.3 / w * t.sinh()), (s.c[1], -0.2 * t.cosh())] { assert!((x - exact).abs() / exact.abs() < 0.01, "高さ{high}: {x} vs {exact}"); }
        }
    }
    /// 刻みを1/4にしても、同じ所を歩く
    #[test]
    fn step_size_does_not_change_the_walk() {
        let run = |dt: f64| {
            let (mut s, mut r) = (State::new([0.0; 2], 0.0), Rng::new(1));
            let e = Env { gust: 0.0, rough: 0.0, ..CALM };
            for _ in 0..(8.0 / dt).round() as usize { s.step(dt, &Cmd { speed: 3.2, ..Cmd::default() }, &e, &mut r); }
            s
        };
        let (a, b) = (run(DT), run(DT / 4.0));
        println!("刻み 0.01秒 {:.2}m {}歩 / 0.0025秒 {:.2}m {}歩", a.c[1], a.steps, b.c[1], b.steps);
        assert!((a.steps as i32 - b.steps as i32).abs() <= 1 && (a.c[1] - b.c[1]).abs() / b.c[1] < 0.03, "{} vs {}", a.c[1], b.c[1]);
    }
    /// 重心が高いほどゆっくり倒れ、砲口との差が縮むので反動の回転分は減る
    #[test]
    fn center_of_mass_height_changes_the_pendulum() {
        let (lo, hi) = (Env { high: 4.2, ..CALM }, Env { high: 4.7, ..CALM });
        assert!(lo.omega() > hi.omega() && lo.lever() > hi.lever());
        assert_eq!((CALM.omega(), CALM.lever()), (OMEGA, RECOIL_LEVER));
    }
    /// 摩擦を超えた反動は、踏ん張った両足ごと機体を後ろへ滑らせる
    #[test]
    fn braced_feet_slide_when_recoil_beats_friction() {
        let slide = |mu: f64| {
            let e = Env { gust: 0.0, rough: 0.0, mu, ..CALM };
            let c = Cmd { brace: true, ..Cmd::default() };
            let (mut s, mut r) = (settle(0.0, &e, true), Rng::new(1));
            let was = s.mid();
            s.impulse([0.0, -30e3], e.lever(), &e);
            for _ in 0..300 { s.step(DT, &c, &e, &mut r); }
            assert_eq!(s.mode, Mode::Brace, "μ{mu}");
            was[1] - s.mid()[1]
        };
        let (dry, wet, mud) = (slide(0.75), slide(0.45), slide(0.25));
        println!("踏ん張って撃った後のずれ: μ0.75 {dry:.2}m  μ0.45 {wet:.2}m  μ0.25 {mud:.2}m");
        assert!(dry < 0.01 && wet >= dry && mud > 0.05, "{dry} {wet} {mud}");
    }
    /// 油が冷えて圧力中心の追従が遅れるほど、横からの一撃に弱い
    #[test]
    fn slow_hydraulics_fall_more() {
        let s = settle(3.2, &CALM, false);
        let p = |lag: f64| predict(&s, &Cmd { speed: 3.2, ..Cmd::default() }, &Env { lag, knee: [1.0, 0.6], ..Env::default() }, Some(Shot { delay: 0.1, impulse: [30e3, 0.0], count: 1, interval: 1.0, spread: 1.2, braced: false }), 2048, 3).p();
        let (warm, cold) = (p(LAG), p(LAG * 2.0));
        println!("圧力中心の遅れ {LAG}秒 転倒{:.0}% / {}秒 {:.0}%", warm * 100.0, LAG * 2.0, cold * 100.0);
        assert!(cold > warm, "{warm} {cold}");
    }
    #[test]
    fn walks_without_falling_and_tracks_speed() {
        for g in [1.6, 3.2, 4.6] {
            let s = settle(g, &CALM, false);
            assert_eq!(s.mode, Mode::Walk, "speed {g}");
            let d = len(s.c) / 12.0;
            assert!(d > g * 0.6 && d < g * 1.1, "speed {g}: average {d}");
        }
    }
    #[test]
    fn deterministic() {
        let a = settle(3.2, &ROUGH, false);
        let b = settle(3.2, &ROUGH, false);
        assert_eq!(a.c, b.c);
        assert_eq!(a.steps, b.steps);
    }
    #[test]
    fn stopping_settles_into_standing() {
        let mut s = settle(3.2, &CALM, false);
        let mut r = Rng::new(9);
        for _ in 0..800 { s.step(DT, &Cmd { speed: 0.0, yaw_rate: 0.0, brace: false, aim: 0.0 }, &CALM, &mut r); }
        assert_eq!(s.mode, Mode::Stand);
        assert!(len(s.v) < 0.2);
    }
    #[test]
    fn every_future_fires_exactly_once() {
        let s = settle(1.6, &CALM, false);
        let c = Cmd { speed: 1.6, yaw_rate: 0.0, brace: false, aim: 0.0 };
        for i in 0..100 {
            let f = predict(&s, &c, &CALM, Some(Shot { delay: 0.013 * i as f64 + 0.05, impulse: [0.0; 2], count: 1, interval: 1.0, spread: 1.0, braced: false }), 16, i);
            assert_eq!(f.fired, f.n, "delay index {i}");
        }
    }
    /// 踏ん張りは撃つ向きに足を開くので、どちらを向いて撃っても倒れにくい
    #[test]
    fn braced_shot_is_safe_in_every_direction() {
        for (name, knee, load, shift, most) in [("健全", 1.0, 1.0, [0.0; 2], 0.02), ("右膝60", 0.6, 1.0, [0.0; 2], 0.05), ("右膝60+荷1.8t", 0.6, 1.075, [-0.11, 0.06], 0.08)] {
            let env = Env { knee: [1.0, knee], load, shift, ..Env::default() };
            let s = settle(3.2, &Env { knee: [1.0, knee], ..CALM }, false);
            for a in [0.0f64, 30.0, 60.0, 90.0, -45.0, -90.0] {
                let aim = a.to_radians();
                let c = Cmd { speed: 0.0, yaw_rate: 0.0, brace: true, aim };
                let f = predict(&s, &c, &env, Some(Shot { delay: 0.5, impulse: mul([aim.sin(), aim.cos()], -30e3), count: 1, interval: 1.0, spread: 0.0, braced: true }), 1024, 3);
                println!("構え表 {name} 胴体{a:+.0}度: 発射 {}/{} 転倒 {:.1}%", f.fired, f.n, f.p() * 100.0);
                assert!(f.fired <= f.n && f.fired * 100 >= f.n * 99, "9秒以内に構えて1発だけ撃つはず: {}", f.fired);
                assert!(f.p() <= most, "{name} {a}: {}", f.p());
            }
            // 構えた後に射線を90度変えると、支えが細くなる
            let mut s = settle(0.0, &env, true);
            s.split = [HIP + 0.55, 0.0];
            let mut r = Rng::new(4);
            let c = Cmd { brace: true, ..Cmd::default() };
            for _ in 0..600 { s.step(DT, &c, &env, &mut r); }
            let f = predict(&s, &c, &env, Some(Shot { delay: 0.5, impulse: [0.0, -30e3], count: 1, interval: 1.0, spread: 0.0, braced: true }), 1024, 3);
            println!("構え表 {name} 横向きに構えたまま正面を撃つ: 転倒 {:.1}%  ずれ {:.0}度", f.p() * 100.0, s.off_axis(0.0).to_degrees());
        }
    }
    /// 先読みが「30%」と言った場面では、本当に約30%倒れるか
    #[test]
    fn foresight_matches_what_actually_happens() {
        let mut bins = [(0.0, 0, 0); 5];
        let mut r = Rng::new(21);
        for i in 0..900u64 {
            let env = Env { knee: [1.0, 0.45 + 0.35 * r.u()], ..Env::default() };
            let mut s = State::new([0.0; 2], 0.0);
            let c = Cmd { speed: 2.4 + 2.4 * r.u(), ..Cmd::default() };
            for _ in 0..(300.0 + 200.0 * r.u()) as usize { s.step(DT, &c, &env, &mut r); }
            if s.mode == Mode::Down { continue; }
            let a = std::f64::consts::TAU * r.u();
            let sh = Shot { delay: 0.05, impulse: mul([a.sin(), a.cos()], 30e3), count: 1, interval: 1.0, spread: 0.0, braced: false };
            let p = predict(&s, &c, &env, Some(sh), 200, i).p();
            // 実際に1回だけ起きる未来。乱数は先読みと別
            let real = predict(&s, &c, &env, Some(sh), 1, 1_000_000 + i * 31).falls;
            let b = &mut bins[((p * 5.0) as usize).min(4)];
            *b = (b.0 + p, b.1 + real, b.2 + 1);
        }
        for (i, (p, real, n)) in bins.iter().enumerate() {
            let (p, q) = (p / *n as f64, *real as f64 / *n as f64);
            println!("的中表 {}-{}%: 予告の平均 {:.0}%  実際 {:.0}%  ({n}場面)", i * 20, i * 20 + 20, p * 100.0, q * 100.0);
            let tol = 3.0 * (p * (1.0 - p) / *n as f64).sqrt() + 0.03;
            assert!((p - q).abs() < tol, "bin {i}: {p} vs {q}");
        }
    }
    #[test]
    fn few_samples_never_claim_certainty() {
        let f = Fan { n: 64, falls: 0, ..Default::default() };
        assert!(f.ci().1 > 0.05);
        let g = Fan { n: 2048, falls: 0, ..Default::default() };
        assert!(g.ci().1 < 0.002);
    }
    /// 帰り道の表: 傷んだ脚に荷 1.8t(左腕)が加わると、使える速度段が下がる
    #[test]
    fn table_of_carrying_home() {
        for (name, load, shift) in [("空荷", 1.0, [0.0; 2]), ("荷1.8t", 1.075, [-0.11, 0.06])] {
            for k in [1.0, 0.6, 0.45, 0.33, 0.27] {
                let env = Env { knee: [1.0, k], load, shift, ..Env::default() };
                let mut o = String::new();
                let mut walk = vec![];
                for g in [1.6, 3.2, 4.0, 4.8] {
                    let mut s = State::new([0.0; 2], 0.0);
                    let c = Cmd { speed: g, ..Cmd::default() };
                    let mut r = Rng::new(5);
                    let ok = Env { knee: [1.0; 2], ..env };
                    for _ in 0..800 { s.step(DT, &c, &ok, &mut r); }
                    let p = |sh| predict(&s, &c, &env, sh, 1024, 3).p() * 100.0;
                    let sh = |x: f64| Some(Shot { delay: 0.1, impulse: [x, 0.0], count: 1, interval: 1.0, spread: 1.2, braced: false });
                    walk.push(p(None));
                    o += &format!("  {g}m/s: 歩く{:3.0}% 右を撃つ{:3.0}% 左を撃つ{:3.0}%", p(None), p(sh(-30e3)), p(sh(30e3)));
                }
                println!("帰り道表 {name:6} 右膝{:3.0}%{o}", k * 100.0);
                // 遅ければ歩ける。速いほど、膝が弱いほど倒れる
                assert!(walk[0] < 1.0 && walk.windows(2).all(|w| w[0] <= w[1] + 1.0), "{walk:?}");
                assert_eq!((walk[1] < 1.0, walk[3] < 5.0), (k > 0.5, k > 0.9), "右膝{k} {walk:?}");
            }
        }
    }
    /// 企画の根拠になる表。`cargo test -p si-sim table -- --nocapture`
    #[test]
    fn table_of_fall_probability() {
        let hurt = Env { knee: [1.0, 0.45], ..ROUGH };
        // 撃つ瞬間の足運び位相で結果が変わるので、遅延を振って平均する
        println!("転倒確率[%]  方向: 後=正面を撃つ 右=左を撃つ");
        println!("脚       速度 構え |  なし | 12後 12右 | 18後 18右 | 24後 24右 | 30後 30右");
        for (name, env) in [("健全 乾", ROUGH), ("健全 濡", Env { mu: 0.45, ..ROUGH }), ("右膝60濡", Env { knee: [1.0, 0.6], mu: 0.45, ..ROUGH }), ("右膝45濡", Env { mu: 0.45, ..hurt }), ("健全 泥", Env { mu: 0.30, ..ROUGH })] {
            for (g, br) in [(0.0, true), (0.0, false), (1.6, false), (2.4, false), (3.2, false), (4.0, false), (4.6, false), (5.4, false)] {
                let s = settle(g, &Env { knee: [1.0; 2], ..CALM }, br);
                let c = Cmd { speed: g, yaw_rate: 0.0, brace: br, aim: 0.0 };
                let keys = [("右膝60濡", 3.2), ("右膝45濡", 3.2)];
                let f = |j: V2| (0..8).map(|k| predict(&s, &c, &env, Some(Shot { delay: 0.1 + 0.15 * k as f64, impulse: j, count: 1, interval: 1.0, spread: 0.0, braced: false }), 100, k).p()).sum::<f64>() / 8.0 * 100.0;
                print!("{name:7} {g:3.1} {} | {:5.1}", if br { "踏張" } else { "通常" }, f([0.0; 2]));
                for j in [12e3, 18e3, 24e3, 30e3] { print!(" |{:5.0}{:5.0}", f([0.0, -j]), f([j, 0.0])); }
                println!();
                // 企画の約束: 歩きながら正面へ撃つのは賭け、横へ撃つのも危ない。膝が弱いほど危ない
                if keys.contains(&(name, g)) { let (front, side) = (f([0.0, -30e3]), f([30e3, 0.0])); assert!((10.0..70.0).contains(&front) && side > if name.contains("60") { 15.0 } else { 45.0 }, "{name} {front} {side}"); }
            }
        }
        let s = settle(3.2, &CALM, false);
        let t = std::time::Instant::now();
        predict(&s, &Cmd { speed: 3.2, yaw_rate: 0.0, brace: false, aim: 0.0 }, &ROUGH, None, 1024, 3);
        println!("1024通り×5秒先の計算: {:?}", t.elapsed());
    }
}
