//! 任務を自動操縦で1回通し、記録を読む: `cargo run -p si-game --example fly -- MSN01 0 7`
use si_game::{action::*, bot::*, run::*, score, tables::*};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d: u64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let id = a.first().map_or("MSN01", |s| s.as_str());
    let m = id.parse().map(si_game::random::make).unwrap_or_else(|_| mission(id).clone());
    let kit = matches!(m.goal, Goal::Fetch { .. }).then(Kit::default);
    let (mut r, mut p, mut k) = (Run::with(&m, kit, n(2, 7)), Pilot::new(n(1, 0) as usize % 4), 0u32);
    while !r.over() && r.t < 900.0 {
        if k % 10 == 0 { let i = p.tape.len(); p.think(&mut r); for (_, a) in &p.tape[i..] { println!("{:7.2}  > {a:?}", r.t); } }
        r.tick();
        r.real(DT);
        for e in r.drain() { match e { Event::Log(s, _, m) => println!("{:7.2}  {s} {} {:?}", r.t, m.key, m.args), Event::Fell => println!("{:7.2}  FELL v={:.1} knee={:?} load={:.2}", r.t, r.mech.st.vcmd, r.mech.env.knee, r.mech.env.load), _ => {} } }
        if k % 1000 == 0 { let s = &r.mech; println!("{:7.2}  位置 {:.0?} 速 {:.1} 膝熱 {:.0?} 力 {:.2?} 重 {:.1}t 油圧 {:.0?} 露見 {:.2}", r.t, s.st.c, s.st.speed(), s.plant.knee, s.env.knee, s.weight(), s.plant.press, r.shown()); }
        k += 1;
    }
    println!("{:?} {}点 {:?}", r.outcome, score::points(&r, false), score::parts(&r, false));
}
