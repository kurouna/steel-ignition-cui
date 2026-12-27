//! 足音が重く聞こえるかを数で守る。「ポコン」= 短く消える滑る純音 + 澄んで鳴り残る倍音、の再発を防ぐ
use si_audio::{Cue, Mixer, RATE};
const SR: f32 = RATE as f32;
/// 2次の濾波器を2段(Butterworth 4次)。hp が真なら f から下を、偽なら上を落とす
fn pass(w: &[f32], hp: bool, f: f32) -> Vec<f32> {
    let mut v: Vec<f64> = w.iter().map(|x| *x as f64).collect();
    for q in [0.541, 1.307] {
        let (s, c) = (std::f64::consts::TAU * f as f64 / SR as f64).sin_cos();
        let (al, k) = (s / (2.0 * q), if hp { 1.0 + c } else { 1.0 - c });
        let (b0, b1, a1, a2) = (k / 2.0 / (1.0 + al), if hp { -k } else { k } / (1.0 + al), -2.0 * c / (1.0 + al), (1.0 - al) / (1.0 + al));
        let (mut z1, mut z2) = (0.0, 0.0);
        for x in &mut v { let y = b0 * *x + z1; z1 = b1 * *x - a1 * y + z2; z2 = b0 * *x - a2 * y; *x = y; }
    }
    v.iter().map(|x| *x as f32).collect()
}
/// 力のスペクトル。長さ n (2の冪) に零を詰める
fn power(x: &[f32], n: usize) -> Vec<f64> {
    let (mut re, mut im) = (vec![0.0f64; n], vec![0.0f64; n]);
    for (i, v) in x.iter().enumerate().take(n) { re[i.reverse_bits() >> (usize::BITS - n.trailing_zeros())] = *v as f64; }
    let mut m = 2;
    while m <= n {
        for k in 0..m / 2 {
            let (s, c) = (-std::f64::consts::TAU * k as f64 / m as f64).sin_cos();
            for a in (k..n).step_by(m) { let b = a + m / 2; let (p, q) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c); (re[b], im[b]) = (re[a] - p, im[a] - q); re[a] += p; im[a] += q; }
        }
        m *= 2;
    }
    (0..n / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect()
}
/// 斑の指数: 細かいスペクトルを周り ±10% の平均で割り、力で重みづけて平均する(200-3000Hz)。雑音は約2、澄んで鳴り残る音は大きい
fn speckle(w: &[f32]) -> f64 {
    let (p, bin) = (power(w, 65536), SR / 65536.0);
    let mut acc = vec![0.0; p.len() + 1];
    for i in 0..p.len() { acc[i + 1] = acc[i] + p[i]; }
    let (mut num, mut den) = (0.0, 0.0);
    for k in (200.0 / bin) as usize..(3000.0 / bin) as usize { let (a, b) = ((k as f32 * 0.9) as usize, (k as f32 * 1.1) as usize + 1); num += p[k] * p[k] / ((acc[b] - acc[a]) / (b - a) as f64).max(1e-30); den += p[k]; }
    num / den.max(1e-30)
}
#[test]
fn a_step_lands_heavy_not_hollow() {
    let mut bad = vec![];
    for s in 0..2u8 {
        let mut m = Mixer::new();
        for n in 0..7 {
            m.play(Cue::Step(s));
            let mut st = vec![0.0; (0.7 * SR) as usize * 2];
            m.render(&mut st);
            let mono: Vec<f32> = st.chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5).collect();
            // 小さなスピーカーに残る分
            let small = pass(&mono, true, 200.0);
            // 1. 胴が残る: 8ms 実効値が山から 20dB 落ちるまで 120ms 以上
            let k = (SR * 0.008) as usize;
            let env: Vec<f32> = (0..small.len() - k).map(|i| small[i..i + k].iter().map(|x| x * x).sum::<f32>()).collect();
            let top = env.iter().cloned().fold(0.0, f32::max);
            let at = env.iter().position(|x| *x >= top).unwrap();
            let gone = (at..env.len()).find(|&i| env[i] < top * 0.01).unwrap() as f32 / SR;
            // 2. 余韻が澄んでいない: 60-260ms の斑の指数が雑音なみ
            let tail: Vec<f32> = (0..(0.2 * SR) as usize).map(|i| mono[(0.06 * SR) as usize + i] * (i.min((0.2 * SR) as usize - i) as f32 / 240.0).min(1.0)).collect();
            let sp = speckle(&tail);
            // 3. 200-5000Hz の力が狭い所に集まっていない: 1/6 オクターブの上位2つで 30% 未満
            let (p, bin) = (power(&mono, 65536), SR / 65536.0);
            let mut bands: Vec<f64> = (0..28).map(|i| { let (a, b) = (200.0 * 2f32.powf(i as f32 / 6.0), 200.0 * 2f32.powf((i + 1) as f32 / 6.0)); p[(a / bin) as usize..(b / bin) as usize].iter().sum() }).collect();
            let all: f64 = bands.iter().sum();
            bands.sort_by(|a, b| b.total_cmp(a));
            let two = (bands[0] + bands[1]) / all;
            println!("Step({s}) #{n} 胴 {:.0}ms 斑 {sp:.2} 上位2帯 {:.0}%", gone * 1e3, two * 100.0);
            if gone < 0.120 || sp > 2.3 || two > 0.30 { bad.push((s, n)); }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
