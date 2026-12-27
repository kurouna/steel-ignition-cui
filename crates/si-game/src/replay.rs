//! 1本を、種と操作の列だけで持ち運ぶコード。同じ版なら、受け取った側でも同じ結果になる。
//!
//! 結果の指紋も入れてあり、なぞった後に照らし合わせる。得点の数字だけを書き換えても、そこで分かる。
use crate::{action::*, bot::Tape, mech::Side, random, run::Run, score, tables::*};

/// コードの始まり。結果カードや文章に混じっていても、ここから拾う
pub const HEAD: &str = "SI1.";
/// 受け取る長さの上限。これより長い物は読まずに断る
pub const MAX: usize = 60_000;
/// 1本の長さの上限 [刻み]。自動操縦の打ち切り(900秒)より長く取る
const LONGEST: u64 = 360_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    /// 任務の鍵。固定の任務か、`#番号`
    pub id: String,
    pub kit: Option<Kit>,
    pub seed: u64,
    pub tape: Tape,
    /// 終わった時の刻みと指紋
    pub ticks: u64,
    pub print: u64,
    /// 名乗っている結果。再生するまでは確かめられない
    pub home: bool,
    pub points: i32,
    pub clock: f64,
}

/// 途中で止めた1本の栞。終わりまでの操作の代わりに、止めた所までを持つ。計時と区間は数え直せないので添える
#[derive(Clone, Debug, PartialEq)]
pub struct Parked {
    /// 単発は任務の鍵、契約の1本は契約の鍵
    pub key: String,
    /// 今日の任務なら、その日付
    pub day: Option<String>,
    pub splits: [Option<f64>; 3],
    pub run: Replay,
}
impl Parked {
    /// 遊んでいる途中の1本から作る。終わった物と、練習は None
    pub fn of(key: &str, day: Option<String>, r: &Run, kit: Option<Kit>, seed: u64, tape: &Tape, ticks: u64) -> Option<Parked> {
        (!r.over() && !r.calm && named(&r.m.id)).then(|| Parked { key: key.into(), day, splits: r.splits, run: Replay { id: r.m.id.to_string(), kit, seed, tape: tape.clone(), ticks, print: r.fingerprint(), home: false, points: 0, clock: r.clock } })
    }
    pub fn text(&self) -> String {
        let s = self.splits.map(|s| s.map_or("-".to_string(), |v| format!("{v:.2}")));
        format!("{},{},{},{},{},{}", self.key, self.day.as_deref().unwrap_or("-"), s[0], s[1], s[2], self.run.code())
    }
    pub fn parse(s: &str) -> Option<Parked> {
        let f: Vec<&str> = s.split(',').collect();
        let [key, day, a, b, c, code] = f[..] else { return None };
        let at = |s: &str| if s == "-" { Some(None) } else { s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).map(Some) };
        let run = Replay::parse(code).ok()?;
        (key == run.id || CONTRACTS.iter().any(|c| c.id == key)).then_some(Parked { key: key.into(), day: (day != "-").then(|| day.into()), splits: [at(a)?, at(b)?, at(c)?], run })
    }
}

/// 持ち運べる任務。契約の1本は損傷を持ち越すので、含めない
fn known(id: &str) -> Option<Mission> {
    if let Some(n) = id.strip_prefix('#') { return n.parse().ok().filter(|n| (1..=random::MAX).contains(n)).map(random::make); }
    MISSIONS.iter().chain([&FULL]).find(|m| m.id == id).cloned()
}
fn named(id: &str) -> bool { if id.starts_with('#') { id.len() == 6 && id[1..].parse().is_ok_and(|n: u32| (1..=random::MAX).contains(&n)) } else { MISSIONS.iter().chain([&FULL]).any(|m| m.id == id) } }

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
fn armor(b: &[u8]) -> String {
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() { o.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char); }
    }
    o
}
fn strip(s: &str) -> Option<Vec<u8>> {
    let mut o = vec![];
    for c in s.as_bytes().chunks(4) {
        if c.len() == 1 { return None; }
        let mut n = 0u32;
        for i in 0..4 { n = n << 6 | match c.get(i) { Some(x) => ABC.iter().position(|y| y == x)? as u32, None => 0 }; }
        o.extend(&n.to_be_bytes()[1..c.len()]);
    }
    Some(o)
}
/// 打ち間違いと切れ端を見つけるための合計
fn sum(b: &[u8]) -> u32 { b.iter().fold(0x811c_9dc5, |h, x| (h ^ *x as u32).wrapping_mul(0x0100_0193)) }

/// 書く側。よく出る角度は、2回目から番号だけにする
#[derive(Default)]
struct Out { b: Vec<u8>, seen: Vec<u64> }
impl Out {
    fn n(&mut self, mut v: u64) { while v > 127 { self.b.push(v as u8 | 128); v >>= 7; } self.b.push(v as u8); }
    fn i(&mut self, v: i64) { self.n((v << 1 ^ v >> 63) as u64); }
    fn f(&mut self, v: f64) {
        let k = v.to_bits();
        match self.seen.iter().position(|x| *x == k) { Some(i) => self.n(i as u64), None => { self.n(self.seen.len() as u64); self.b.extend(k.to_le_bytes()); self.seen.push(k); } }
    }
}
struct In<'a> { b: &'a [u8], seen: Vec<u64> }
impl In<'_> {
    fn u8(&mut self) -> Option<u8> { let (a, r) = self.b.split_first()?; self.b = r; Some(*a) }
    fn n(&mut self) -> Option<u64> { let mut v = 0; for k in 0..10 { let x = self.u8()?; v |= ((x & 127) as u64).checked_shl(7 * k)?; if x < 128 { return Some(v); } } None }
    fn i(&mut self) -> Option<i64> { let v = self.n()?; Some((v >> 1) as i64 ^ -((v & 1) as i64)) }
    fn raw(&mut self) -> Option<u64> { let (a, r) = self.b.split_first_chunk::<8>()?; self.b = r; Some(u64::from_le_bytes(*a)) }
    fn f(&mut self) -> Option<f64> { let i = self.n()? as usize; if i == self.seen.len() { let v = self.raw()?; self.seen.push(v); } Some(f64::from_bits(*self.seen.get(i)?)) }
    fn ix(&mut self) -> Option<usize> { self.n()?.try_into().ok() }
}
fn write(o: &mut Out, a: Action) {
    let mut t = |k: u8| o.b.push(k);
    match a {
        Action::Gear(d) => { t(0); o.i(d as i64); }
        Action::GearTo(k) => { t(1); o.n(k as u64); }
        Action::Turn(v) => { t(2); o.f(v); }
        Action::Head(v) => { t(3); o.f(v); }
        Action::Torso(v) => { t(4); o.f(v); }
        Action::Center => t(5),
        Action::Pitch(v) => { t(6); o.f(v); }
        Action::Face => t(7),
        Action::NextFoe => t(8),
        Action::NextPart => t(9),
        Action::Part(k) => { t(10); o.n(k as u64); }
        Action::Weapon(k) => { t(11); o.n(k as u64); }
        Action::Fire => t(12),
        Action::Sensor(s) => { t(13); o.b.push(s as u8); }
        Action::Ping => t(14),
        Action::Drop(k) => { t(15); o.n(k as u64); }
        Action::Kneel => t(16),
        Action::Recover(k) => { t(17); o.b.push(k); }
        Action::Abandon => t(18),
        Action::Set(s, on) => {
            let (k, x) = match s { Switch::Lights => (20, None), Switch::Radiator => (22, None), Switch::Boost => (24, None), Switch::Brace => (26, None), Switch::Bus(b) => (28, Some(b)), Switch::Isolate(s) => (30, Some(s.ix())) };
            t(k + on as u8);
            if let Some(x) = x { o.n(x as u64); }
        }
    }
}
fn read(r: &mut In) -> Option<Action> {
    let k = r.u8()?;
    Some(match k {
        0 => Action::Gear(r.i()?.try_into().ok()?),
        1 => Action::GearTo(r.ix()?),
        2 => Action::Turn(r.f()?),
        3 => Action::Head(r.f()?),
        4 => Action::Torso(r.f()?),
        5 => Action::Center,
        6 => Action::Pitch(r.f()?),
        7 => Action::Face,
        8 => Action::NextFoe,
        9 => Action::NextPart,
        10 => Action::Part(r.ix()?),
        11 => Action::Weapon(r.ix()?),
        12 => Action::Fire,
        13 => Action::Sensor(*[Sensor::Fusion, Sensor::Lidar, Sensor::Thermal].get(r.u8()? as usize)?),
        14 => Action::Ping,
        15 => Action::Drop(r.ix()?),
        16 => Action::Kneel,
        17 => Action::Recover(r.u8()?),
        18 => Action::Abandon,
        20..=31 => Action::Set(match k & !1 { 20 => Switch::Lights, 22 => Switch::Radiator, 24 => Switch::Boost, 26 => Switch::Brace, 28 => Switch::Bus(r.ix()?), _ => Switch::Isolate(*[Side::L, Side::R].get(r.ix()?)?) }, k & 1 == 1),
        _ => return None,
    })
}

pub const NONE: &str = "リプレイコードが見つからない";
pub const TORN: &str = "コードが途中で切れているか、書き換わっている";
pub const OTHER: &str = "別のバージョンのコード。このバージョンでは再生できない";

impl Replay {
    /// 終わった1本から作る。持ち運べない任務なら None
    pub fn of(r: &Run, kit: Option<Kit>, seed: u64, tape: &Tape, ticks: u64, print: u64) -> Option<Replay> {
        (r.over() && !r.calm && named(&r.m.id)).then(|| Replay { id: r.m.id.to_string(), kit, seed, tape: tape.iter().filter(|q| q.0 <= ticks).copied().collect(), ticks, print, home: r.won(), points: score::points(r, false), clock: r.clock })
    }
    pub fn mission(&self) -> Option<Mission> { known(&self.id) }
    pub fn code(&self) -> String {
        let mut o = Out { b: vec![score::RULES as u8, random::DRAWS as u8, self.id.len() as u8], seen: vec![] };
        o.b.extend(self.id.bytes());
        match &self.kit { None => o.b.push(0), Some(k) => { o.b.push(1 + k.quick as u8); o.b.extend(k.bays.map(|b| b as u8)); } }
        o.n(self.seed);
        o.n(self.ticks);
        o.b.extend(self.print.to_le_bytes());
        o.b.push(self.home as u8);
        o.n(self.points.max(0) as u64);
        o.n((self.clock * 100.0).round().max(0.0) as u64);
        o.n(self.tape.len() as u64);
        let mut last = 0;
        for (t, a) in &self.tape { o.n(t - last); last = *t; write(&mut o, *a); }
        let s = sum(&o.b);
        o.b.extend(s.to_le_bytes());
        format!("{HEAD}{}", armor(&o.b))
    }
    /// 文章の中からコードを探して読む。おかしければ、理由を返す
    pub fn parse(text: &str) -> Result<Replay, &'static str> {
        let i = text.find(HEAD).ok_or(NONE)? + HEAD.len();
        let s = &text[i..];
        let s = &s[..s.bytes().position(|b| !ABC.contains(&b)).unwrap_or(s.len())];
        if s.len() > MAX { return Err(TORN); }
        let b = strip(s).ok_or(TORN)?;
        let (b, t) = b.split_last_chunk::<4>().ok_or(TORN)?;
        if u32::from_le_bytes(*t) != sum(b) { return Err(TORN); }
        if b.len() < 2 || b[0] != score::RULES as u8 || b[1] != random::DRAWS as u8 { return Err(OTHER); }
        Replay::body(&b[2..]).ok_or(TORN)
    }
    fn body(b: &[u8]) -> Option<Replay> {
        let mut r = In { b, seen: vec![] };
        let n = r.u8()? as usize;
        let id = String::from_utf8(r.b.get(..n)?.to_vec()).ok().filter(|s| named(s))?;
        r.b = &r.b[n..];
        let kit = match r.u8()? {
            0 => None,
            q @ (1 | 2) => { let mut k = Kit { quick: q == 2, ..Kit::default() }; for (b, d) in k.bays.iter_mut().zip(&BAYS) { *b = r.u8()? as usize; if *b >= d.options.len() { return None; } } Some(k) }
            _ => return None,
        };
        let (seed, ticks, print) = (r.n()?, r.n().filter(|t| *t <= LONGEST)?, r.raw()?);
        let (home, points, clock) = (r.u8()? == 1, r.n()?.try_into().ok()?, r.n()? as f64 / 100.0);
        let (n, mut t) = (r.n()?, 0u64);
        let mut tape = vec![];
        for _ in 0..n { t = t.checked_add(r.n()?).filter(|t| *t <= ticks)?; tape.push((t, read(&mut r)?)); }
        r.b.is_empty().then_some(Replay { id, kit, seed, tape, ticks, print, home, points, clock })
    }
}
