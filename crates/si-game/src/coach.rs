//! 案内。出発前の説明、操縦中の「次の一手」、帰れなかった後の助言。どれも任務の条件と機体の状態から作る。
use crate::{action::*, foe::*, forecast::*, mech::*, recorder::*, run::*, tables::*, text::*};
use si_sim::balance::*;

/// 狙われる何秒前から、隠れる手を勧めるか
const EARLY: f64 = 8.0;
/// 出発前に見せる説明。risks は (危ないこと, 打つ手)
pub struct Brief { pub goal: Vec<Msg>, pub risks: Vec<(Msg, Msg)>, pub first: Msg }
/// 期限に間に合う、いちばん遅い速度段。実際の速さは指令より少し落ちる
fn pace(need: f64) -> usize { (2..GEARS.len()).find(|k| GEARS[*k].1 * 0.8 >= need).unwrap_or(GEARS.len() - 1) }
/// 残りの道のりと、間に合うのに要る速さ
fn need(r: &Run) -> (f64, f64) { let to = r.goal().1 + if r.fetched { 0.0 } else { r.m.dist }; (to, (to - PORT).max(0.0) / r.left.max(1.0)) }

/// 道を塞ぐ敵が見えていて、先に主砲で砲を止められる
fn duel(r: &Run) -> bool {
    let (m, p) = (&r.mech, &r.mech.plant);
    r.m.seen > 0.3 && m.wear.arms[0] && m.ammo[0] > 0 && p.bus[1] && r.foe().is_some_and(|e| matches!(e.place, Place::Block { .. }) && e.can_fire())
}

pub fn brief(r: &Run) -> Brief {
    let (m, w) = (&r.m, &r.mech.wear);
    let f0 = |v: f64| format!("{v:.0}");
    let mut goal: Vec<Msg> = vec![];
    if !r.fetched { goal.push(msg!("{0}m 先の荷物まで歩き、止まって [K] で抱える", f0(r.goal().1))); }
    goal.push(msg!("回収船まで {0}m 歩いて帰る。着いたら [X] で止まり、[K] で膝をつけば成功", f0(m.dist)));
    goal.push("敵は倒さなくてよい。倒れても、起き上がればまだ帰れる".into());
    let mut risks: Vec<(Msg, Msg)> = vec![];
    if let Some(d) = m.deck.filter(|d| r.mech.weight() > *d) { risks.push((msg!("床は {0}t まで。いまは {1}t", f0(d), format!("{:.1}", r.mech.weight())), "[J] で何かを捨てる".into())); }
    if let Some(e) = m.foes.iter().min_by(|a, b| a.first.total_cmp(&b.first)) {
        let s = f0(e.first - AIM);
        let block = matches!(e.place, Place::Block { .. });
        risks.push((msg!("約{0}秒後から敵に狙われる", s), if block && duel(r) { "[T] [B] [Space] で主砲基部を撃つ".into() } else if m.seen + 0.10 + 0.24 < LOCK { "[L] [R] で隠れるか、[3] [Space] でスモーク".into() } else { "[3] [Space] でスモークを張る".into() }));
    }
    if let Some((k, s)) = r.oil_left() { risks.push((msg!(["A系の油が 約{0}秒で空になる", "B系の油が 約{0}秒で空になる"][k], f0(s)), "[I] で油漏れを止める".into())); }
    let k = (w.knee[1] < w.knee[0]) as usize;
    if w.knee[k] < 0.9 { if let Some(g) = (3..GEARS.len()).find(|g| gear_risk(r, *g) > 0) { risks.push((msg!(["左膝の力は {0}%。「{1}」から上は倒れやすい", "右膝の力は {0}%。「{1}」から上は倒れやすい"][k], f0(w.knee[k] * 100.0), GEARS[g].0), "赤い警告が出たら [S]".into())); } }
    if r.mech.plant.thin() < 1.0 { risks.push(("油が冷えていて、脚の力が7割しか出ない".into(), "暖まるまでは「徐行」で歩く".into())); }
    if m.fog + w.noise > 0.4 { risks.push(("霧でスキャンが欠け、足元も狙いも粗い".into(), "ゆっくり歩く".into())); }
    // 脚がもつ段まで。冷えた油では徐行まで
    let want = pace(need(r).1);
    let g = if r.mech.plant.thin() < 1.0 { 2 } else { (2..=want).rev().find(|g| gear_risk(r, *g) == 0).unwrap_or(2) };
    let first = if g <= r.gear && want > r.gear { "このまま歩き出す。先読みに余裕があれば [W] で上げる".into() } else if g <= r.gear { "このまま歩けば間に合う。まず FORESIGHT の「このまま」を見る".into() } else { msg!("[W] を {0}回押して「{1}」にする", g - r.gear, GEARS[g].0) };
    Brief { goal, risks, first }
}

/// いま最も効く一手。act は、その案内どおりにキーを押した時の操作
#[derive(Clone, Debug)]
pub struct Advice { pub msg: Msg, pub act: Option<Action> }
pub fn advice(r: &Run, f: &Foresight) -> Option<Advice> {
    if r.over() || r.calm || r.down() { return None; }
    let (s, p) = (&r.mech.st, &r.mech.plant);
    let say = |msg: Msg, act: Option<Action>| Some(Advice { msg, act });
    let still = s.speed().abs() < 0.3;
    let slower = || Action::Gear(-1);
    // 着いた・拾える
    if r.home || r.cargo_near().is_some() { return if still { say(if r.cargo_near().is_some() { "[K] 荷物を抱える" } else { "[K] 膝をついて帰還" }.into(), Some(Action::Kneel)) } else { say("[X] 止まる".into(), Some(Action::GearTo(STOP))) }; }
    let risk = f.p(What::Keep).unwrap_or(0.0);
    if risk > 0.20 {
        // 構えを解いたり、止まった所から後ろへ歩いたりする手は勧めない
        // 転倒率は、上の警告が出している
        return if r.brace { say("構えを保つ".into(), None) } else if r.gear > 2 { say("[S] 減速する".into(), Some(slower())) } else { say("[B] 踏ん張る".into(), Some(Action::Set(Switch::Brace, true))) };
    }
    // 道を塞ぐ敵は、期限に余裕があるうちに砲を止める
    if duel(r) && pace(need(r).1) <= 3 {
        if r.weapon != 0 { return say("[1] 主砲に持ち替える".into(), Some(Action::Weapon(0))); }
        if !r.brace {
            if wrap(r.bearing() - r.aim_yaw()).abs() > 0.03 && wrap(r.bearing() - s.yaw - r.torso_cmd).abs() > 0.02 { return say("[T] 敵へ向く".into(), Some(Action::Face)); }
            return say("[B] 踏ん張って、主砲で撃つ".into(), Some(Action::Set(Switch::Brace, true)));
        }
        if r.reload > 0.0 { return say("構えたまま、装填を待つ".into(), None); }
        return match r.hit_rate(r.part).filter(|h| s.braced() && *h > 0.5) { Some(h) => say(msg!("[Space] 撃つ。命中 {0}%", format!("{:.0}", h * 100.0)), Some(Action::Fire)), None => say("構えたまま、狙いが定まるのを待つ".into(), None) };
    }
    // 狙われた時の逃げ方。切れる物を切り、足りなければ煙。
    // 敵のロックは切ってもすぐには外れないので、隠れる方は狙われる前に勧める
    if let Some((sec, track)) = r.threat().filter(|q| q.0 <= AIM + EARLY && q.1 >= LOCK * 0.9) {
        if !r.in_smoke() && track > 0.0 {
            // 切った後の見つかりやすさが、敵のロックの下限を下回るか
            let e = r.exposure();
            let hide = |cut: f64| r.shown() - cut < LOCK;
            if p.lights && (hide(0.14) || hide(0.32)) { return say("[L] ライトを消して隠れる".into(), Some(Action::Set(Switch::Lights, false))); }
            if p.radiator && hide(e[0] - 0.08) { return say("[R] ラジエーターを閉じて隠れる".into(), Some(Action::Set(Switch::Radiator, false))); }
            if r.mech.ammo[2] > 0 && r.reload <= 0.0 && p.bus[1] && sec <= AIM {
                return if r.weapon == 2 { say("[Space] スモークを張る".into(), Some(Action::Fire)) } else { say("[3] → [Space] スモークを張る".into(), Some(Action::Weapon(2))) };
            }
        }
    }
    // 構えて、狙いも合っている
    if r.brace && r.weapon == 0 && r.reload <= 0.0 && r.mech.ammo[0] > 0 && p.bus[1] && s.braced() { if let Some(h) = r.hit_rate(r.part).filter(|h| *h > 0.3) { return say(msg!("[Space] 撃つ。命中 {0}%", format!("{:.0}", h * 100.0)), Some(Action::Fire)); } }
    // 重すぎる床。使わない主砲から捨てる
    if r.m.deck.is_some_and(|d| r.mech.weight() > d) { if let Some(i) = (0..CARGO).find(|i| (DROPS[*i].loose)(&r.mech) > 0.0) { return say(msg!("[J] → [{0}] {1}を捨てる", i + 1, DROPS[i].name), Some(Action::Drop(i))); } }
    // 漏れ。もう片方が生きている時だけ
    // 早足のまま脚の力を落とすと、足が追いつかずに倒れる
    if let Some((k, _)) = r.oil_left().filter(|q| !p.isolated[1 - q.0]) { if r.gear > 3 { return say("[S] 減速してから、[I] で漏れを止める".into(), Some(slower())); } return say(["[I] A系の漏れを止める(左脚の力85%)", "[I] B系の漏れを止める(右脚の力85%)"][k].into(), Some(Action::Set(Switch::Isolate([Side::L, Side::R][k]), true))); }
    // 向き
    let (g, dist) = r.goal();
    let d = sub(g, s.c);
    let want = si_sim::exact::atan2(d[0], d[1]);
    let off = wrap(want - r.hdg);
    let name = if r.fetched { "回収船" } else { "荷物" };
    if dist > PORT && off.abs() > 0.14 { return say(msg!(if off > 0.0 { "[D] {0}は右 {1}°" } else { "[A] {0}は左 {1}°" }, name, format!("{:.0}", off.abs().to_degrees())), Some(Action::Turn(off.signum() * 5f64.to_radians()))); }
    if r.brace || r.gear <= STOP { return say("[W] 歩き出す".into(), Some(Action::GearTo(2))); }
    if !r.fetched && dist < 16.0 && r.gear > 2 { return say("まもなく荷物。[S] 減速".into(), Some(slower())); }
    // 速さ。間に合わない時だけ上げる。脚がもたない段は勧めない
    let (_, v) = need(r);
    let g = pace(v);
    if g > r.gear { if gear_risk(r, r.gear + 1) == 0 && risk < 0.05 && p.knee[0].max(p.knee[1]) < 125.0 { return say(msg!("[W] 「{0}」へ。このままでは遅れる", GEARS[r.gear + 1].0), Some(Action::Gear(1))); } }
    say("このまま歩く".into(), None)
}

/// 帰れなかった・倒れた後に、次に試すことを1つ
pub fn next_time(r: &Run) -> Option<Msg> {
    match r.outcome {
        Some(Outcome::Lost(Loss::Left)) => {
            let out = match r.m.goal { Goal::Fetch { at } => len(at), Goal::Home => 0.0 };
            let v = (out + r.m.dist - PORT) / r.m.limit;
            Some(msg!("次は: 平均 {0}m/s 要る。早めに「{1}」まで上げる", format!("{v:.1}"), GEARS[pace(v)].0))
        }
        Some(Outcome::Lost(Loss::Power)) => Some("次は: ライト [L] とラジエーター [R] を切り、燃料を捨てない".into()),
        Some(Outcome::Lost(Loss::Stuck)) => Some("次は: 1回倒れたらジャイロが減る。先読みが赤くなる前に [S]".into()),
        _ if r.falls > 0 => Some("次は: 先読みが赤くなったら、すぐ [S] か [B]".into()),
        _ => None,
    }
}
