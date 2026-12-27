//! 記録係。進行を外から眺めて、履歴・記録文・好判断・危険の推移を残す。進行には何も返さない。
use crate::{action::*, forecast::*, run::*, tables::*, text::*};
use si_sim::balance::*;
use std::collections::VecDeque;

#[derive(Clone, Debug)]
pub struct Line { pub t: f64, pub sys: &'static str, pub lv: Lv, pub msg: Msg }
/// 0.1秒ごとの値。転倒率は計算できていなければ NaN
#[derive(Clone, Copy, Debug)]
pub struct Sample { pub t: f64, pub margin: f64, pub p_fall: f64, pub speed: f64, pub vcmd: f64, pub knee: f64, pub load: f64 }
/// 好判断の記録。a から b へ転倒率(または敵のロック)が下がった
#[derive(Clone, Debug)]
pub struct Play { pub t: f64, pub what: Msg, pub kind: &'static str, pub a: f64, pub b: f64 }

/// 中央に大きく出す一言。ttl 秒で消える
#[derive(Clone, Debug)]
pub struct Cheer { pub t: f64, pub lv: Lv, pub msg: Msg }
/// 一言を出しておく秒数
pub const CHEER: f64 = 1.8;

#[derive(Default)]
pub struct Recorder {
    pub cheer: Option<Cheer>,
    pub log: Vec<Line>,
    pub hist: Vec<Sample>,
    pub snaps: VecDeque<Snap>,
    pub trail: VecDeque<V2>,
    pub hit_hist: VecDeque<f32>,
    pub plays: Vec<Play>,
    /// 起きたことの写し。音を付ける側が取り出す
    pub heard: Vec<Event>,
    pend: Option<(f64, Msg, f64)>,
    samp: u32,
    /// 画面の揺れと発砲の光
    pub shake: f64,
    pub flash: f64,
}
impl Recorder {
    fn praise(&mut self, t: f64, what: Msg, kind: &'static str, a: f64, b: f64) {
        self.log.push(Line { t, sys: "OPS", lv: Lv::Good, msg: Msg { key: "好判断 {0}  {1} {2}→{3}%", args: vec![what.key.into(), kind.into(), format!("{:.0}", a * 100.0), format!("{:.0}", b * 100.0)] } });
        self.cheer = Some(Cheer { t, lv: Lv::Good, msg: Msg { key: "好判断   {0} {1}→{2}%", args: vec![kind.into(), format!("{:.0}", a * 100.0), format!("{:.0}", b * 100.0)] } });
        self.plays.push(Play { t, what, kind, a, b });
    }
    /// 1刻みぶんの出来事と状態を写す。倒れたら、やり直し計算を頼む
    pub fn watch(&mut self, r: &mut Run, f: &mut Foresight) {
        for e in r.drain() {
            let now = r.t;
            self.heard.push(e.clone());
            let mut cheer = |lv, msg: Msg| self.cheer = Some(Cheer { t: now, lv, msg });
            match e {
                // 壁や岸で止められたことは、記録の欄だけでは気づけない
                Event::Log(sys @ "NAV", lv @ Lv::Caution, msg) => { cheer(lv, msg.clone()); self.log.push(Line { t: r.t, sys, lv, msg }); }
                Event::Log(sys, lv, msg) => self.log.push(Line { t: r.t, sys, lv, msg }),
                Event::Move(m) => { let old = self.pend.take().filter(|q| r.t - q.0 < 2.0).map_or(0.0, |q| q.2); self.pend = Some((r.t, m, f.p(What::Keep).unwrap_or(0.0).max(old))); }
                Event::Evaded(m, a, b) => self.praise(r.t, m, "敵のロック", a, b),
                Event::Shot { weapon, shake } => { self.shake = self.shake.max(shake); if weapon < 2 { self.flash = 1.0; } }
                Event::Shock(k) => self.shake = self.shake.max(k),
                Event::Struck => self.shake = 1.0,
                Event::Missed => cheer(Lv::Good, "至近弾   外れた".into()),
                Event::Broke { part, id, down } => { cheer(Lv::Good, if down { msg!("T{0} 撃破", id) } else { msg!("{0} 破壊", part) }); self.flash = 1.0; }
                Event::Fell => { let at = r.t - 3.0; f.reset(); if let Some(s) = self.snaps.iter().find(|s| s.t >= at) { f.compare_past(s); } }
                Event::Stood => { self.snaps.clear(); f.reset(); }
                Event::Split(i) => if !r.calm { cheer(Lv::Info, ["道のりの 1/4", "半分まで来た", "残り 1/4"][i.min(2)].into()) },
                Event::Over(_) => {}
            }
        }
        if self.cheer.as_ref().is_some_and(|q| r.t - q.t > CHEER || r.down()) { self.cheer = None; }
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
/// いま最も重い警告。what は起きていること、how はその対処
pub struct Caution { pub lv: Lv, pub what: Msg, pub how: Option<Msg> }
impl Caution {
    /// 「次の一手」と並べて出す時の対処。同じキーを勧めているなら、2度は言わない
    pub fn how_beside(&self, next: Option<&Msg>) -> Option<&Msg> {
        let keys = |m: &Msg| m.key.split('[').skip(1).filter_map(|s| s.split(']').next()).collect::<Vec<_>>();
        self.how.as_ref().filter(|h| next.is_none_or(|n| h.key != n.key && !keys(h).iter().any(|k| keys(n).contains(k))))
    }
}
pub fn caution(r: &Run, f: &Foresight) -> Option<Caution> {
    let (m, p) = (&r.mech, &r.mech.plant);
    let k = f.p(What::Keep).unwrap_or(0.0);
    let (f0, f1) = (|v: f64| format!("{v:.0}"), |v: f64| format!("{v:.1}"));
    let say = |lv, what: Msg, how: &'static str| Some(Caution { lv, what, how: (!how.is_empty()).then(|| how.into()) });
    let still = m.st.speed().abs() < 0.3;
    if r.down() { return say(Lv::Warn, "転倒 DOWN".into(), "[F] [J] [K] [Space] の順に押す"); }
    // やることがはっきりしている時は、ほかの注意より先に出す
    if r.fetched && r.cargo_near().is_some() { return say(Lv::Caution, "荷物が落ちている".into(), "止まって [K] で抱える"); }
    if r.home { return say(Lv::Good, "回収船に着いた".into(), if still { "[K] 膝をつき、エンジンを止める" } else { "[X] 停止" }); }
    if !r.fetched && r.goal().1 < GRAB { return say(Lv::Good, "荷物がある".into(), if still { "[K] 抱える" } else { "[X] 停止" }); }
    if k > 0.20 { return say(Lv::Warn, msg!("このままでは転倒 {0}%", f0(k * 100.0)), if r.brace { "構えを保つ" } else if r.gear <= STOP { "踏ん張り [B]" } else { "減速 [S] / 踏ん張り [B]" }); }
    if p.fuel <= 0.0 { return say(Lv::Warn, msg!("燃料切れ  バッテリー残り{0}秒", f0(p.battery * 1000.0 / p.demand.max(1.0))), ""); }
    if r.left <= 0.0 && !r.home { return say(Lv::Warn, msg!("期限切れ   出航まで {0}秒", f0((GRACE - r.late).max(0.0))), ""); }
    if let Some(d) = r.m.deck.filter(|d| m.weight() > *d) { return say(Lv::Caution, msg!("床の限界 {0}t を超過 {1}t", f0(d), f1(m.weight())), "[J] 捨てる"); }
    if p.battery < 6.0 { return say(Lv::Warn, "バッテリー 残りわずか".into(), "bus d off"); }
    if m.st.mode == Mode::Brace && m.st.off_axis(r.aim_yaw()) > 0.6 { return say(Lv::Caution, "踏ん張りの向きが狙いとずれている".into(), "[B] を2回で踏み直し"); }
    if let Some((s, t)) = r.oil_left() {
        // 両方を遮断すると、互いに補えず両脚の力が落ちる
        let how = if p.isolated[1 - s] { ["B系を遮断中。止めずに急ぐ", "A系を遮断中。止めずに急ぐ"] } else { ["[I] 漏れを止める(左脚の力85%)", "[I] 漏れを止める(右脚の力85%)"] }[s];
        return say(Lv::Caution, msg!(["油圧A系 漏れ 空まで{0}秒", "油圧B系 漏れ 空まで{0}秒"][s], f0(t)), how);
    }
    if p.knee[1].max(p.knee[0]) > 120.0 { return say(Lv::Caution, "膝 過熱".into(), "減速 [S]"); }
    if k > 0.03 { return say(Lv::Caution, msg!("バランス低下  転倒 {0}%", f0(k * 100.0)), ""); }
    None
}
/// 脚の力から見た、続けて歩ける速さの目安 [m/s](試験の表による)
pub fn safe_speed(r: &Run) -> f64 { let e = &r.mech.env; let k = e.knee[0].min(e.knee[1]) / e.load; if k > 0.85 { 9.0 } else if k > 0.68 { 4.1 } else if k > 0.50 { 3.3 } else { 1.7 } }
/// 速度段が、いまの脚で危ないか(0 平気, 1 注意, 2 危険)
pub fn gear_risk(r: &Run, k: usize) -> u8 { let (v, lim) = (GEARS[k].1, safe_speed(r)); if v > (lim + 0.9).min(if lim < 5.0 { 4.5 } else { 9.9 }) { 2 } else if v > lim { 1 } else { 0 } }
