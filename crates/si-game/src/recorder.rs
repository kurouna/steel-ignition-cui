//! 記録係。進行を外から眺めて、履歴・記録文・好判断・危険の推移を残す。進行には何も返さない。
use crate::{action::*, forecast::*, run::*, tables::*, text::*};
use si_sim::balance::*;
use std::collections::VecDeque;

#[derive(Clone, Debug)]
pub struct Line { pub t: f64, pub sys: &'static str, pub lv: Lv, pub msg: Msg }
/// 0.1秒ごとの値。転倒率は計算できていなければ NaN
#[derive(Clone, Copy, Debug)]
pub struct Sample { pub t: f64, pub margin: f64, pub p_fall: f64, pub speed: f64, pub vcmd: f64, pub knee: f64, pub load: f64 }
/// 好判断の記録。a から b へ転倒率(または敵の捕捉)が下がった
#[derive(Clone, Debug)]
pub struct Play { pub t: f64, pub what: Msg, pub kind: &'static str, pub a: f64, pub b: f64 }

#[derive(Default)]
pub struct Recorder {
    pub log: Vec<Line>,
    pub hist: Vec<Sample>,
    pub snaps: VecDeque<Snap>,
    pub trail: VecDeque<V2>,
    pub hit_hist: VecDeque<f32>,
    pub plays: Vec<Play>,
    pend: Option<(f64, Msg, f64)>,
    samp: u32,
    /// 画面の揺れと発砲の光
    pub shake: f64,
    pub flash: f64,
}
impl Recorder {
    fn praise(&mut self, t: f64, what: Msg, kind: &'static str, a: f64, b: f64) {
        self.log.push(Line { t, sys: "OPS", lv: Lv::Good, msg: Msg { key: "好判断 {0}  {1} {2}→{3}%", args: vec![what.key.into(), kind.into(), format!("{:.0}", a * 100.0), format!("{:.0}", b * 100.0)] } });
        self.plays.push(Play { t, what, kind, a, b });
    }
    /// 1刻みぶんの出来事と状態を写す。倒れたら、やり直し計算を頼む
    pub fn watch(&mut self, r: &mut Run, f: &mut Foresight) {
        for e in r.drain() {
            match e {
                Event::Log(sys, lv, msg) => self.log.push(Line { t: r.t, sys, lv, msg }),
                Event::Move(m) => { let old = self.pend.take().filter(|q| r.t - q.0 < 2.0).map_or(0.0, |q| q.2); self.pend = Some((r.t, m, f.p(What::Keep).unwrap_or(0.0).max(old))); }
                Event::Evaded(m, a, b) => self.praise(r.t, m, "敵の捕捉", a, b),
                Event::Shot { weapon, shake } => { self.shake = self.shake.max(shake); if weapon < 2 { self.flash = 1.0; } }
                Event::Shock(k) => self.shake = self.shake.max(k),
                Event::Struck => self.shake = 1.0,
                Event::Fell => { let at = r.t - 3.0; f.reset(); if let Some(s) = self.snaps.iter().find(|s| s.t >= at) { f.compare_past(s); } }
                Event::Stood => { self.snaps.clear(); f.reset(); }
                Event::Split(_) | Event::Over(_) => {}
            }
        }
        self.shake *= 1.0 - 3.0 * DT;
        self.flash = (self.flash - DT * 4.0).max(0.0);
        self.samp += 1;
        if self.samp < 10 { return; }
        self.samp = 0;
        let (m, s) = (&r.mech, &r.mech.st);
        self.hist.push(Sample { t: r.t, margin: s.margin(&m.env), p_fall: if r.down() { 1.0 } else { f.p(What::Keep).unwrap_or(f64::NAN) }, speed: s.speed(), vcmd: r.cmd().speed, knee: m.plant.knee[1], load: m.plant.demand });
        self.trail.push_back(s.c);
        if self.trail.len() > 300 { self.trail.pop_front(); }
        self.hit_hist.push_back(r.hit_rate(r.part).map_or(f32::NAN, |v| v as f32));
        if self.hit_hist.len() > 100 { self.hit_hist.pop_front(); }
        if !r.down() { self.snaps.push_back(Snap { t: r.t, st: *s, cmd: r.cmd(), env: m.env }); if self.snaps.len() > 80 { self.snaps.pop_front(); } }
    }
    /// 新しい転倒率が出た。直前の操作で大きく下がっていれば、好判断として残す
    pub fn judge(&mut self, r: &Run, f: &Foresight) {
        let (Some((t, what, a)), Some(b)) = (self.pend.clone(), f.p(What::Keep)) else { return };
        if r.t - t > 4.0 { self.pend = None; }
        else if r.t - t > 0.2 && a - b > 0.30 && b < 0.10 { self.pend = None; self.praise(t, what, "転倒率", a, b); }
    }
    /// 任務中の転倒率の山を n 区間で(0 安全, 1 注意, 2 危険)
    pub fn risk(&self, n: usize) -> Vec<u8> {
        let m = self.hist.len().max(1);
        (0..n).map(|i| { let p = self.hist.iter().skip(i * m / n).take((m / n).max(1)).map(|s| s.p_fall).filter(|p| p.is_finite()).fold(0.0, f64::max); if p > 0.5 { 2 } else if p > 0.05 { 1 } else { 0 } }).collect()
    }
}
/// いま最も重い警告と、その対処
pub fn caution(r: &Run, f: &Foresight) -> Option<(Lv, Msg)> {
    let (m, p) = (&r.mech, &r.mech.plant);
    let k = f.p(What::Keep).unwrap_or(0.0);
    let pct = |v: f64| format!("{:.0}", v * 100.0);
    if r.down() { return Some((Lv::Warn, "転倒 DOWN   起立手順を実行".into())); }
    if k > 0.20 { return Some((Lv::Warn, msg!("このままでは転倒 {0}%   減速 [S] / 踏ん張り [B]", pct(k)))); }
    if p.fuel <= 0.0 { return Some((Lv::Warn, msg!("燃料切れ  蓄電で残り{0}秒", format!("{:.0}", p.battery * 1000.0 / p.demand.max(1.0))))); }
    if r.left <= 0.0 && !r.home { return Some((Lv::Warn, msg!("期限切れ   離岸まで {0}秒", format!("{:.0}", (GRACE - r.late).max(0.0))))); }
    if let Some(d) = r.m.deck.filter(|d| m.weight() > *d) { return Some((Lv::Caution, msg!("床の限界 {0}t を超過 {1}t   [J] 投棄", format!("{d:.0}"), format!("{:.1}", m.weight())))); }
    if p.battery < 6.0 { return Some((Lv::Warn, "蓄電 残少   bus d off".into())); }
    if r.fetched && r.cargo_near().is_some() { return Some((Lv::Caution, "容器が落ちている   止まって [K] で抱える".into())); }
    if r.home { return Some((Lv::Good, if m.st.speed().abs() < 0.3 { "艀に着いた   [K] 膝をつき、主機を止める".into() } else { "艀に着いた   [X] 停止".into() })); }
    if !r.fetched && r.goal().1 < GRAB { return Some((Lv::Good, if m.st.speed().abs() < 0.3 { "容器がある   [K] 抱える".into() } else { "容器がある   [X] 停止".into() })); }
    if m.st.mode == Mode::Brace && m.st.off_axis(r.aim_yaw()) > 0.6 { return Some((Lv::Caution, "構えと射線がずれている   [B] を2回で踏み直し".into())); }
    if let Some((s, t)) = r.oil_left() { return Some((Lv::Caution, msg!(["油圧A系 漏れ 空まで{0}秒   [I] 隔離(左脚の力85%)", "油圧B系 漏れ 空まで{0}秒   [I] 隔離(右脚の力85%)"][s], format!("{t:.0}")))); }
    if p.knee[1].max(p.knee[0]) > 120.0 { return Some((Lv::Caution, "膝 過熱   減速 [S]".into())); }
    if k > 0.03 { return Some((Lv::Caution, msg!("姿勢余裕 低下  転倒 {0}%", pct(k)))); }
    None
}
/// 脚の力から見た、続けて歩ける速さの目安 [m/s](試験の表による)
pub fn safe_speed(r: &Run) -> f64 { let e = &r.mech.env; let k = e.knee[0].min(e.knee[1]) / e.load; if k > 0.85 { 9.0 } else if k > 0.68 { 4.1 } else if k > 0.50 { 3.3 } else { 1.7 } }
/// 速度段が、いまの脚で危ないか(0 平気, 1 注意, 2 危険)
pub fn gear_risk(r: &Run, k: usize) -> u8 { let (v, lim) = (GEARS[k].1, safe_speed(r)); if v > (lim + 0.9).min(if lim < 5.0 { 4.5 } else { 9.9 }) { 2 } else if v > lim { 1 } else { 0 } }
