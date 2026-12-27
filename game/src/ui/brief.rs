//! 出発前の説明と、任務の終わりの帯。
use super::*;
use si_game::{coach, run::GRACE};

/// 何をして、何が危なく、最初に何を押すか。読む間は時間が止まっている
pub fn brief(cv: &mut Canvas, g: &Session) {
    let b = coach::brief(&g.run);
    let w = 104.min(cv.w as i32 - 8);
    let half = w * 58 / 100;
    let goal: Vec<Vec<String>> = b.goal.iter().map(|m| fold(&i18n::say(m), w as usize - 10)).collect();
    let risks: Vec<(Vec<String>, Vec<String>)> = b.risks.iter().map(|(a, c)| (fold(&i18n::say(a), half as usize - 6), fold(&i18n::say(c), (w - half) as usize - 4))).collect();
    let rows = goal.iter().map(|l| l.len()).sum::<usize>() + risks.iter().map(|q| q.0.len().max(q.1.len())).sum::<usize>();
    let h = rows as i32 + 14 + b.risks.is_empty() as i32;
    let (x, y) = ((cv.w as i32 - w) / 2, ((cv.h as i32 - h) / 2).max(1));
    cv.dim_except(&[], 0.72);
    cv.panel(x, y, w, h, &t!("BRIEFING  {0} {1}", g.run.m.id, g.run.m.name), CMD);
    let mut yy = y + 2;
    cv.put(x + 3, yy, "やること", CMD, None);
    yy += 1;
    for (i, l) in goal.iter().enumerate() { cv.put(x + 4, yy, &format!("{}.", i + 1), DIM, None); for s in l { cv.put(x + 7, yy, s, TEXT, None); yy += 1; } }
    yy += 1;
    cv.put(x + 3, yy, "危ないこと", CAUTION, None);
    cv.put(x + half, yy, "打つ手", CMD, None);
    yy += 1;
    if risks.is_empty() { cv.put(x + 4, yy, "特に無い", DIM, None); }
    for (a, c) in &risks {
        for (i, s) in a.iter().enumerate() { cv.put(x + 4, yy + i as i32, s, TEXT, None); }
        for (i, s) in c.iter().enumerate() { cv.put(x + half, yy + i as i32, s, CMD, None); }
        yy += a.len().max(c.len()) as i32;
    }
    yy += 1 + risks.is_empty() as i32;
    let k = cv.put(x + 3, yy, "最初の一手", GREEN, None);
    cv.put(k + 2, yy, &t!(" {0} ", i18n::say(&b.first)), BG, Some(GREEN));
    yy += 2;
    cv.put(x + 3, yy, &t!("未帰還になるのは、期限を{0}秒過ぎた時、起き上がれなくなった時、電力が尽きた時だけ。", format!("{GRACE:.0}")), DIM, None);
    let k = cv.put(x + 3, y + h - 3, " [Enter] 出発 ", BG, Some(CMD));
    cv.put(k + 3, y + h - 3, "[H] 操作一覧   [M] 音   [Esc] 停止", DIM, None);
}
/// 終わった瞬間に、結果を大きく出す
pub fn finish(cv: &mut Canvas, g: &Session) {
    let r = &g.run;
    let [vx, vy, vw, vh] = cv.panels.iter().find(|p| p.0.starts_with("FWD SENSOR")).map_or([0, 0, cv.w as i32, cv.h as i32], |p| p.1);
    let (w, h) = (64.min(vw - 4), 9);
    let (x, y) = (vx + (vw - w) / 2, vy + (vh - h) / 2 - 1);
    let won = r.won();
    let c = if won { GREEN } else { WARN };
    cv.panel(x, y, w, h, if won { "RETURN  帰還" } else { "LOST  未帰還" }, c);
    let mut mid = |y: i32, s: &str, c: Rgb, bg: Option<Rgb>| { let s = clip(tr(s), w as usize - 4); cv.put(x + (w - sw(&s) as i32) / 2, y, &s, c, bg); };
    if won {
        mid(y + 2, "  自分の脚で、帰り着いた  ", BG, Some(GREEN));
        mid(y + 4, &t!("TIME {0}   残り {1}秒   転倒 {2}回", (lap(r.clock)), format!("{:.0}", r.left.max(0.0)), r.falls), TEXT, None);
        if g.fresh.score { mid(y + 6, "自己最高を更新", CMD, None); } else if score::clean(r) { mid(y + 6, "完全帰還", CMD, None); }
    } else {
        if let Some(si_game::Outcome::Lost(l)) = r.outcome { mid(y + 2, l.why(), TEXT, None); }
        if let Some(m) = coach::next_time(r) { mid(y + 5, &i18n::say(&m), CMD, None); }
    }
}
