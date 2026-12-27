//! 足音が「ポコン」に戻らないようにする。小さなスピーカーを通した後の、音程・切れ目・滑りを測る
use si_audio::{Cue, Mixer, RATE};
const SR: usize = RATE as usize;

fn mono(c: Cue, m: &mut Mixer) -> Vec<f32> {
    m.play(c);
    let mut w = vec![0.0; (c.secs() * SR as f32) as usize * 2];
    m.render(&mut w);
    m.render(&mut vec![0.0; SR / 10]);
    w.chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5).collect()
}
/// 4次バターワース。high なら f より上、でなければ下を残す
fn cut(w: &[f32], f: f32, high: bool) -> Vec<f32> {
    let mut v = w.to_vec();
    for q in [0.5412f32, 1.3066] {
        let k = (std::f32::consts::PI * f / SR as f32).tan();
        let n = 1.0 / (1.0 + k / q + k * k);
        let (b0, a1, a2) = (if high { n } else { k * k * n }, 2.0 * (k * k - 1.0) * n, (1.0 - k / q + k * k) * n);
        let b1 = if high { -2.0 * b0 } else { 2.0 * b0 };
        let (mut z1, mut z2) = (0.0, 0.0);
        for x in &mut v { let y = b0 * *x + z1; z1 = b1 * *x - a1 * y + z2; z2 = b0 * *x - a2 * y; *x = y; }
    }
    v
}
fn db(p: f32) -> f32 { 10.0 * p.max(1e-12).log10() }
fn power(w: &[f32]) -> f32 { w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32 }
/// 40ms の中で波形が自分自身と重なる度合い。純音は1、雑音は0.3前後
fn pitch(w: &[f32]) -> f32 {
    let (mut best, mut fell) = (0.0f32, false);
    for lag in 1..SR / 90 {
        let (a, b) = (&w[..w.len() - lag], &w[lag..]);
        let r = 2.0 * a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / a.iter().zip(b).map(|(x, y)| x * x + y * y).sum::<f32>().max(1e-12);
        fell |= r < 0.0;
        if fell && lag >= SR / 1600 { best = best.max(r); }
    }
    best
}
/// 音程のある時間の割合。山から 25dB 以内だけを見る
fn sung(w: &[f32]) -> f32 {
    let f: Vec<_> = w.windows(SR / 25).step_by(SR / 100).map(|x| (db(power(x)), pitch(x))).collect();
    let top = f.iter().map(|x| x.0).fold(-99.0, f32::max);
    let on: Vec<_> = f.iter().filter(|x| x.0 > top - 25.0).collect();
    on.iter().filter(|x| x.1 > 0.5).count() as f32 / on.len() as f32
}
/// 最初の 0.2 秒で、いったん凹んでまた盛り上がる深さ [dB]。深いと2つの音に割れて聞こえる
fn split(w: &[f32]) -> f32 {
    let e: Vec<f32> = w[..SR / 5].windows(SR * 15 / 1000).step_by(48).map(|x| db(power(x))).collect();
    let mut left = -99.0f32;
    (0..e.len()).map(|i| { left = left.max(e[i]); left.min(e[i..].iter().cloned().fold(-99.0, f32::max)) - e[i] }).fold(0.0, f32::max)
}
/// 150Hz より下の高さが、鳴り始めから何倍ぶん滑り落ちるか
fn slide(w: &[f32]) -> f32 {
    let w = cut(w, 150.0, false);
    let top = w.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let z: Vec<usize> = (1..SR / 5).filter(|&i| w[i - 1] < 0.0 && w[i] >= 0.0 && w[i..i + 400].iter().any(|x| *x > top * 0.25)).collect();
    let f: Vec<f32> = z.windows(2).map(|x| 1.0 / (x[1] - x[0]) as f32).collect();
    if f.len() < 2 { return 1.0; }
    // 雑音で零点が1つ増えても振れないよう、前後とも3周期の中央値で比べる
    let mid = |w: &[f32]| { let mut v = w.to_vec(); v.sort_by(f32::total_cmp); v[v.len() / 2] };
    mid(&f[..f.len().min(3)]) / mid(&f[f.len().saturating_sub(3)..])
}
#[test]
fn a_footstep_is_a_mass_not_a_drum() {
    let mut bad = vec![];
    for s in 0..2 {
        let mut m = Mixer::new();
        for n in 0..7 {
            let w = mono(Cue::Step(s), &mut m);
            let h = cut(&w, 200.0, true);
            let v = (sung(&h), split(&h), slide(&w));
            println!("Step({s}) #{n} 音程 {:.0}% 切れ目 {:.1}dB 滑り {:.2}", v.0 * 100.0, v.1, v.2);
            if v.0 > 0.25 || v.1 > 9.0 || v.2 > 1.25 { bad.push((s, n, v)); }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
