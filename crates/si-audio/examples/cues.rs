//! 全部の効果音を並べた cues.wav と、続く音を動かした bed.wav を書き出し、数で一覧にする。
//! cargo run --release -p si-audio --example cues -- 出力先のフォルダ
use si_audio::{Bed, Cue, Mixer, RATE};
use std::{io::Write, path::Path, time::Instant};

const SR: usize = RATE as usize;
fn db(x: f32) -> f32 { 20.0 * x.max(1e-6).log10() }

fn wav(p: &Path, w: &[f32]) -> std::io::Result<()> {
    let n = (w.len() * 2) as u32;
    let mut o = Vec::with_capacity(44 + n as usize);
    o.extend(b"RIFF"); o.extend((36 + n).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes()); o.extend(2u16.to_le_bytes()); o.extend(RATE.to_le_bytes()); o.extend((RATE * 4).to_le_bytes()); o.extend(4u16.to_le_bytes()); o.extend(16u16.to_le_bytes());
    o.extend(b"data"); o.extend(n.to_le_bytes());
    for x in w { o.extend(((x * 32767.0).round() as i16).to_le_bytes()); }
    std::fs::File::create(p)?.write_all(&o)
}
/// 周波数ごとの強さ。長さを2の冪に揃えて素朴に変換する
fn spectrum(w: &[f32]) -> (f32, Vec<f32>) {
    let n = (w.len() / 2).next_power_of_two().max(8192);
    let (mut re, mut im) = (vec![0.0f64; n], vec![0.0f64; n]);
    for (i, f) in w.chunks_exact(2).enumerate() { let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros()); re[j] = (f[0] + f[1]) as f64 * 0.5; }
    let mut m = 2;
    while m <= n {
        for k in 0..m / 2 {
            let (s, c) = (-std::f64::consts::TAU * k as f64 / m as f64).sin_cos();
            for a in (k..n).step_by(m) {
                let b = a + m / 2;
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x; im[a] += y;
            }
        }
        m *= 2;
    }
    (RATE as f32 / n as f32, (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]) as f32).collect())
}
/// 耳の感度(A特性)の、力としての倍率
fn a_weight(f: f32) -> f32 {
    let f2 = (f * f) as f64;
    let r = 12194f64.powi(2) * f2 * f2 / ((f2 + 20.6f64.powi(2)) * ((f2 + 107.7f64.powi(2)) * (f2 + 737.9f64.powi(2))).sqrt() * (f2 + 12194f64.powi(2)));
    (r * 1.2589).powi(2) as f32
}
fn row(name: &str, secs: f32, w: &[f32]) {
    let peak = w.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let p = |w: &[f32]| w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32;
    let burst = w.chunks(SR / 1000 * 60 * 2).max_by(|a, b| p(a).total_cmp(&p(b))).unwrap();
    let loud = p(burst).sqrt();
    let (bin, s) = spectrum(w);
    let all: f32 = s.iter().sum::<f32>().max(1e-12);
    let band = |a: f32, b: f32| s.iter().enumerate().filter(|(i, _)| (a..b).contains(&(*i as f32 * bin))).map(|(_, x)| x).sum::<f32>() / all * 100.0;
    // 聴感は、いちばん大きい 60ms だけで比べる
    let (b1, s1) = spectrum(burst);
    let ear = s1.iter().enumerate().map(|(i, x)| x * a_weight(i as f32 * b1)).sum::<f32>() / s1.iter().sum::<f32>().max(1e-12);
    let main = s.iter().enumerate().skip(1).max_by(|a, b| a.1.total_cmp(b.1)).map_or(0.0, |(i, _)| i as f32 * bin);
    println!("{name:<10} {secs:>5.2}s  {peak:>6.3} {:>6.3} {loud:>7.3} {:>6.1}dBA {main:>6.0}Hz | {:>4.0} {:>4.0} {:>4.0} {:>4.0} {:>4.0}", p(w).sqrt(), db(loud * ear.sqrt()),
        band(0.0, 120.0), band(120.0, 500.0), band(500.0, 3000.0), band(3000.0, 5000.0), band(5000.0, 24000.0));
}
fn main() -> std::io::Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| { eprintln!("使い方: cues 出力先のフォルダ"); std::process::exit(2) });
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir)?;
    println!("{:<10} {:>5}   {:>6} {:>6} {:>7} {:>9} {:>8} | 帯域の割合%  <120 <500 <3k <5k 5k<", "音", "長さ", "最大", "実効", "60ms最大", "聴感", "主成分");
    let (mut first, mut worst) = (0.0f32, (0.0f32, Cue::Move));
    let mut all = vec![];
    for &c in Cue::ALL {
        let mut m = Mixer::new();
        let t = Instant::now();
        m.play(c);
        let ms = t.elapsed().as_secs_f32() * 1e3;
        first += ms;
        if ms > worst.0 { worst = (ms, c); }
        let mut w = vec![0.0; (c.secs() * RATE as f32) as usize * 2];
        m.render(&mut w);
        row(&format!("{c:?}"), c.secs(), &w);
        all.extend(w);
        all.extend(vec![0.0; SR / 5 * 4]);
    }
    wav(&dir.join("cues.wav"), &all)?;

    // 歩き出し、突風、負荷、停止。足音を重ねて釣り合いも聞けるようにする
    let (mut m, mut w) = (Mixer::new(), vec![0.0; SR / 10 * 2]);
    let mut out = vec![];
    for (name, b) in [("engine", Bed { engine: 1.0, ..Bed::default() }), ("servo", Bed { servo: 1.0, ..Bed::default() }), ("wind", Bed { wind: 1.0, ..Bed::default() }), ("bed 0.5", Bed { engine: 0.5, servo: 0.5, wind: 0.3 })] {
        let mut m = Mixer::new();
        m.bed(b);
        let mut w = vec![0.0; SR * 4];
        m.render(&mut w); m.render(&mut w);
        row(name, 2.0, &w);
    }
    for i in 0..240 {
        let t = i as f32 / 10.0;
        let ramp = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
        let walk = ramp(2.0, 5.0) - ramp(19.0, 21.0);
        m.bed(Bed { engine: (0.35 + 0.5 * walk) * (1.0 - ramp(22.0, 23.0)), servo: walk, wind: ramp(8.0, 10.0) - ramp(13.0, 16.0) });
        if walk > 0.3 && i % 7 == 0 { m.play(Cue::Step((i / 7 % 2) as u8)); }
        m.render(&mut w);
        out.extend_from_slice(&w);
    }
    wav(&dir.join("bed.wav"), &out)?;

    // 軽さ: 作り置きが済んだ後、いちばん忙しい1秒。ほかの仕事に割り込まれた回を除くため、最短を採る
    let mut ms = f32::MAX;
    for _ in 0..9 {
        let mut m = Mixer::new();
        m.bed(Bed { engine: 1.0, servo: 1.0, wind: 1.0 });
        for &c in Cue::ALL { m.play(c); }
        let mut w = vec![0.0; SR * 2];
        let t = Instant::now();
        m.render(&mut w);
        ms = ms.min(t.elapsed().as_secs_f32() * 1e3);
    }
    println!("初めて作る時間: 合計 {first:.0}ms、最長 {:.1}ms ({:?}) / 全部重ねた1秒の合成 {:.1}ms", worst.0, worst.1, ms);
    Ok(())
}
