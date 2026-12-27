//! どの環境でも最下位の桁まで同じ値になる数学関数。
//!
//! 標準の `sin` などは OS と CPU ごとに末尾の桁が違い、歩行のように差が育つ計算では別の結果になる。
//! 規則に関わる計算はここだけを使う。四則演算と平方根は IEEE 754 が値を決めているので、そのままでよい。
//! 近似式の係数は fdlibm (Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.) による。
//! Permission to use, copy, modify, and distribute that software is freely granted, provided that this notice is preserved.
#![allow(clippy::excessive_precision)]

fn ksin(x: f64) -> f64 {
    let z = x * x;
    x + x * z * (-1.66666666666666324348e-01 + z * (8.33333333332248946124e-03 + z * (-1.98412698298579493134e-04 + z * (2.75573137070700676789e-06 + z * (-2.50507602534068634195e-08 + z * 1.58969099521155010221e-10)))))
}
fn kcos(x: f64) -> f64 {
    let z = x * x;
    1.0 - (0.5 * z - z * z * (4.16666666666666019037e-02 + z * (-1.38888888888741095749e-03 + z * (2.48015872894767294178e-05 + z * (-2.75573143513906633035e-07 + z * (2.08757232129817482790e-09 + z * -1.13596475577881948265e-11))))))
}
/// 正弦と余弦。角度が百万回転までは、誤差は 1e-15 ほど
pub fn sin_cos(x: f64) -> (f64, f64) {
    let n = (x * std::f64::consts::FRAC_2_PI).round();
    // π/2 を2つに分けて引き、桁落ちを防ぐ
    let r = (x - n * 1.57079632673412561417e+00) - n * 6.07710050650619224932e-11;
    let (s, c) = (ksin(r), kcos(r));
    match (n as i64) & 3 { 0 => (s, c), 1 => (c, -s), 2 => (-s, -c), _ => (-c, s) }
}
pub fn sin(x: f64) -> f64 { sin_cos(x).0 }
pub fn cos(x: f64) -> f64 { sin_cos(x).1 }

/// 0 以上の x の逆正接
fn atan(x: f64) -> f64 {
    let (r, hi, lo) = if x < 0.4375 { (x, 0.0, 0.0) }
        else if x < 0.6875 { ((2.0 * x - 1.0) / (2.0 + x), 4.63647609000806093515e-01, 2.26987774529616870924e-17) }
        else if x < 1.1875 { ((x - 1.0) / (x + 1.0), 7.85398163397448278999e-01, 3.06161699786838301793e-17) }
        else if x < 2.4375 { ((x - 1.5) / (1.0 + 1.5 * x), 9.82793723247329054082e-01, 1.39033110312309984516e-17) }
        else { (-1.0 / x, 1.57079632679489655800e+00, 6.12323399573676603587e-17) };
    const T: [f64; 11] = [3.33333333333329318027e-01, -1.99999999998764832476e-01, 1.42857142725034663711e-01, -1.11111104054623557880e-01, 9.09088713343650656196e-02, -7.69187620504482999495e-02,
        6.66107313738753120669e-02, -5.83357013379057348645e-02, 4.97687799461593236017e-02, -3.65315727442169155270e-02, 1.62858201153657823623e-02];
    let z = r * r;
    hi - ((r * z * T.iter().rev().fold(0.0, |a, t| a * z + t) - lo) - r)
}
/// 点 (x, y) の向き。引数の順は標準と同じく y が先
pub fn atan2(y: f64, x: f64) -> f64 {
    use std::f64::consts::PI;
    if x == 0.0 && y == 0.0 { return if x.is_sign_negative() { PI.copysign(y) } else { y }; }
    let a = if x == 0.0 { PI / 2.0 } else { atan((y / x).abs()) };
    (if x < 0.0 { PI - a } else { a }).copysign(y)
}
/// 指数。±700 の外は端の値
pub fn exp(x: f64) -> f64 {
    let x = x.clamp(-700.0, 700.0);
    let k = (x * std::f64::consts::LOG2_E).round();
    let (hi, lo) = (x - k * 6.93147180369123816490e-01, k * 1.90821492927058770002e-10);
    let r = hi - lo;
    let t = r * r;
    let c = r - t * (1.66666666666666019037e-01 + t * (-2.77777777770155933842e-03 + t * (6.61375632143793436117e-05 + t * (-1.65339022054652515390e-06 + t * 4.13813679705723846039e-08))));
    (1.0 - ((lo - r * c / (2.0 - c)) - hi)) * f64::from_bits(((1023 + k as i64) as u64) << 52)
}
/// 双曲線の (正弦, 余弦)
pub fn sinh_cosh(x: f64) -> (f64, f64) { let (a, b) = (exp(x), exp(-x)); ((a - b) / 2.0, (a + b) / 2.0) }
pub fn hypot(x: f64, y: f64) -> f64 { (x * x + y * y).sqrt() }

#[cfg(test)]
mod tests {
    use super::*;
    /// 標準の関数と、見える桁では変わらない
    #[test]
    fn close_to_the_standard_functions() {
        let near = |a: f64, b: f64, what: &str, x: f64| assert!((a - b).abs() <= 4e-15 * b.abs().max(1.0), "{what}({x}): {a} {b}");
        for i in -40_000..=40_000 {
            let x = i as f64 * 0.001234567;
            near(sin(x), x.sin(), "sin", x);
            near(cos(x), x.cos(), "cos", x);
            near(sin(x * 1e3), (x * 1e3).sin(), "sin", x * 1e3);
            let e = x * 0.3;
            near(exp(e) / e.exp(), 1.0, "exp", e);
            let q = x * 0.1;
            near(sinh_cosh(q).0 / q.cosh(), q.sinh() / q.cosh(), "sinh", q);
            near(sinh_cosh(q).1 / q.cosh(), 1.0, "cosh", q);
            let r = 1.0 + (i as f64 % 97.0).abs();
            near(atan2(r * x.sin(), r * x.cos()), (r * x.sin()).atan2(r * x.cos()), "atan2", x);
        }
        for y in [0.0, -0.0, 1.0, -1.0, 1e-300, 1e300] { for x in [0.0, -0.0, 2.0, -2.0] { near(atan2(y, x), f64::atan2(y, x), "atan2", y); } }
        assert!(exp(-1e9) >= 0.0 && exp(1e9).is_finite() && exp(0.0) == 1.0 && sin(0.0) == 0.0);
    }
}
