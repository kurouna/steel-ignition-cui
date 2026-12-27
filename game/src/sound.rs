//! 何が起きたら、どの音を鳴らすか。鳴らす装置は知らないので、試験と録画でも同じ音の並びになる。
use crate::session::Session;
use si_audio::{Bed, Cue};
use si_game::{action::*, forecast::What, run::*, text::Lv};
use si_sim::balance::*;

/// 機体の、音に関わる所の写し。変わった時に鳴らす
#[derive(Clone, PartialEq)]
struct Look { steps: u32, gear: usize, brace: bool, on: [bool; 9], ping: bool, drops: usize, carry: bool, home: bool, plays: usize }
fn look(s: &Session) -> Look {
    let (r, p) = (&s.run, &s.run.mech.plant);
    Look { steps: r.mech.st.steps, gear: r.gear, brace: r.brace, on: [p.lights, p.radiator, p.boost, p.bus[0], p.bus[1], p.bus[2], p.bus[3], p.isolated[0], p.isolated[1]], ping: r.ping > 0.0, drops: r.dropped.len(), carry: r.mech.carry, home: r.home, plays: s.rec.plays.len() }
}
#[derive(Default)]
pub struct Ear { old: Option<Look>, hot: bool, lock: f64, tick: i32 }
/// 危険の音を鳴らす転倒率と、鳴り止んだとみなす転倒率
const HOT: (f64, f64) = (0.20, 0.10);

/// 1画面ぶんの進みを聞く。dt は実時間
pub fn hear(s: &mut Session, dt: f64, out: &mut Vec<Cue>) -> Bed {
    let new = look(s);
    let mut e = std::mem::take(&mut s.ear);
    for v in std::mem::take(&mut s.rec.heard) {
        out.push(match v {
            Event::Shot { weapon: 0, .. } => if s.run.mech.gun == 0 { Cue::Gun120 } else { Cue::Gun75 },
            Event::Shot { weapon: 1, .. } => Cue::Burst,
            Event::Shot { .. } => Cue::Smoke,
            Event::Struck => Cue::Struck,
            Event::Missed => Cue::NearMiss,
            Event::Broke { down, .. } => if down { Cue::Kill } else { Cue::Broke },
            Event::Fell => Cue::Fall,
            Event::Stood => Cue::Stand,
            Event::Split(_) if !s.run.calm => Cue::Split,
            Event::Over(Outcome::Home) => Cue::Win,
            Event::Over(_) => Cue::Lose,
            Event::Log("EVT" | "DMG", Lv::Warn, _) => Cue::Alarm,
            Event::Log("EVT", Lv::Caution, _) => Cue::Caution,
            _ => continue,
        });
    }
    let r = &s.run;
    if let Some(o) = e.old.take() {
        if new.steps != o.steps { out.push(Cue::Step(r.mech.st.stance as u8)); }
        if new.gear != o.gear && !r.down() { out.push(if new.gear > o.gear { Cue::GearUp } else { Cue::GearDown }); }
        if new.brace && !o.brace { out.push(Cue::Brace); }
        if new.on != o.on { out.push(if new.on.iter().zip(&o.on).any(|(a, b)| *a && !*b) { Cue::On } else { Cue::Off }); }
        if new.ping && !o.ping { out.push(Cue::Ping); }
        if new.drops > o.drops { out.push(Cue::Drop); }
        if new.carry && !o.carry { out.push(Cue::Grab); }
        if new.home && !o.home { out.push(Cue::Arrive); }
        if new.plays > o.plays { out.push(Cue::Cheer); }
    }
    e.old = Some(new);
    if r.over() { s.ear = e; return Bed::default(); }
    // 狙われている間は、撃たれる時が近いほど速く鳴らす
    match r.aimed_at() {
        Some(left) => { e.lock -= dt; if e.lock <= 0.0 { out.push(Cue::Lock); e.lock = (left * 0.14).clamp(0.12, 0.6); } }
        None => e.lock = 0.0,
    }
    let p = s.ahead.p(What::Keep).unwrap_or(0.0);
    if !e.hot && p > HOT.0 && !r.down() { e.hot = true; out.push(Cue::Danger); } else if p < HOT.1 { e.hot = false; }
    let n = r.left.ceil() as i32;
    if !r.calm && !r.home && n != e.tick && (1..=10).contains(&n) { out.push(Cue::Tick); }
    e.tick = n;
    s.ear = e;
    let m = &s.run.mech;
    let walk = if m.st.mode == Mode::Walk { (m.st.speed().abs() / 6.0).min(1.0) } else { 0.0 };
    Bed { engine: (0.35 + m.plant.demand / 1800.0).min(1.0) as f32, servo: walk as f32, wind: (m.env.gust * 1.4).min(1.0) as f32 }
}
