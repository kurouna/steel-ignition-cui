//! 終わった後の検証。何が起き、どうすれば防げたかを、記録と再計算で示す。
use super::*;
use si_game::{recorder::*, score as points};
use si_render::{Cell, Dots};
use si_sim::balance::*;
pub fn draw(cv: &mut Canvas, a: &App, g: &Session, peek: bool) {
    let (r, m) = (&g.run, &g.run.mech);
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, a, "AFTER ACTION REVIEW");
    let gw = w * 62 / 100;
    let ph = h - 4;
    cv.panel(1, 2, gw, ph, "TIMELINE  直近30秒", GREEN);
    let won = r.won();
    let end = if won { r.t } else { r.fall_t.unwrap_or(r.t) };
    let from = (end - 30.0).max(0.0);
    let v: Vec<&Sample> = g.rec.hist.iter().filter(|s| s.t >= from && s.t <= end + 0.05).collect();
    let rows: [(&str, &str, fn(&Sample) -> f64, f64, f64, Rgb); 5] = [("バランスの余裕", "m", |s| s.margin, -0.5, 2.0, GREEN), ("先読みの転倒率", "%", |s| s.p_fall * 100.0, 0.0, 100.0, WARN), ("速度(水色=指令)", "m/s", |s| s.speed, 0.0, 6.5, TEXT), ("右膝温度", "°C", |s| s.knee, 60.0, 180.0, CAUTION), ("電力負荷", "kW", |s| s.load, 0.0, 1200.0, DIM)];
    let rh = (ph - 6) / 5;
    let (px, pw) = (22, (gw - 34) as usize);
    let tx = |t: f64| ((t - from) / (end - from).max(1.0) * pw as f64 * 2.0) as f32;
    for (i, (n, u, f, lo, hi, c)) in rows.iter().enumerate() {
        let y = 4 + i as i32 * rh;
        let gh = (rh - 1) as usize;
        cv.put(3, y, n, TEXT, None);
        cv.put(3, y + 1, u, DIM, None);
        let mut d = Dots::new(pw, gh);
        let py = |v: f64| ((1.0 - ((v - lo) / (hi - lo)).clamp(0.0, 1.0)) * (gh as f64 * 4.0 - 1.0)) as f32;
        for k in 0..pw as i32 * 2 { if k % 4 == 0 { d.dot(k, gh as i32 * 4 - 1, FRAME); } }
        if i == 0 { d.line((0.0, py(0.0)), (pw as f32 * 2.0, py(0.0)), BG.mix(WARN, 0.6)); }
        for k in 1..v.len() {
            // 計算できていなかった所は線を切る
            let (p, q) = (f(v[k - 1]), f(v[k]));
            if p.is_finite() && q.is_finite() { d.line((tx(v[k - 1].t), py(p)), (tx(v[k].t), py(q)), *c); }
            if i == 2 { d.line((tx(v[k - 1].t), py(v[k - 1].vcmd)), (tx(v[k].t), py(v[k].vcmd)), CMD); }
        }
        d.blit(cv, px, y);
        right(cv, px - 1, y, &format!("{hi:.0}"), DIM);
        right(cv, px - 1, y + gh as i32 - 1, &if lo.fract() != 0.0 { format!("{lo:.1}") } else { format!("{lo:.0}") }, DIM);
        if let Some(l) = v.last() { cv.put(px + pw as i32 + 1, y + gh as i32 / 2, &if f(l).is_finite() { format!("{:6.1}", f(l)) } else { "    --".into() }, *c, None); }
    }
    // 出来事の縦線
    let mut ev: Vec<&Line> = g.rec.log.iter().filter(|l| l.t >= from && l.t <= end + 0.1 && matches!(l.sys, "DMG" | "BAL" | "DRV" | "FCS" | "EVT" | "ARM")).collect();
    // 記号は A から Z まで。多すぎる時は、終わりに近い26件を残す
    if ev.len() > 26 { ev.drain(..ev.len() - 26); }
    for (i, l) in ev.iter().enumerate() {
        let x = px + (tx(l.t) / 2.0) as i32;
        for y in 4..4 + rh * 5 - 1 { if cv.cells[(y * w + x) as usize].ch == ' ' { cv.set(x, y, Cell { ch: '┊', fg: BG.mix(lvc(l.lv), 0.6), bg: PANEL, cont: false }); } }
        cv.put(x, 4 + rh * 5 - 1, &t!("{0}", ((b'A' + i as u8) as char)), BG, Some(lvc(l.lv)));
    }
    let y = 4 + rh * 5;
    cv.put(px, y, &t!("{0}秒", format!("{:.0}", from)), DIM, None);
    right(cv, px + pw as i32, y, &t!("{0}秒", format!("{:.1}", end)), DIM);
    // 右: 因果 / 別の選択 / 好判断 / 収支
    let cx = gw + 2;
    let cw = w - cx - 1;
    let small = compact(cv);
    let (h1, h2) = if small { (17, 14) } else { (22, 18) };
    let sx = if small { cw } else { (cw * 56 / 100).max(48) };
    if !small { score(cv, a, g, cx + sx, 2, cw - sx, h1); }
    let full = cw;
    let cw = sx;
    cv.panel(cx, 2, cw, h1, if won { "RETURN  帰還" } else { "CAUSE  何が起きたか" }, if won { GREEN } else { CAUTION });
    let mut y = 4;
    let gap = if small { 1 } else { 2 };
    let keep = if won { 4 } else { 5 };
    for (i, l) in ev.iter().enumerate().skip(ev.len().saturating_sub(keep)) {
        cv.put(cx + 2, y, &t!("{0}", ((b'A' + i as u8) as char)), BG, Some(lvc(l.lv)));
        cv.put(cx + 5, y, &clip(&t!("{0}秒  {1}", format!("{:5.1}", l.t), (i18n::say(&l.msg))), cw as usize - 7), TEXT, None);
        y += gap;
    }
    if won {
        y += 1;
        for (who, s, c) in [("OPS", if m.carry { "回収船に到着。よく連れて帰った。" } else { "回収船に到着。荷物が無いので報酬は出ない。" }, TEXT), ("整備長", "膝はひどい。だが、脚で帰ってきた。", TEXT), ("機体", "エンジン停止。余熱 3時間。", DIM)] { cv.put(cx + 3, y, who, DIM, None); let q = fold(tr(s), sx as usize - 14); for (i, s) in q.iter().enumerate() { cv.put(cx + 12, y + i as i32, s, c, None); } y += gap.max(q.len() as i32); }
    } else {
        if let Some(l) = r.outcome.filter(|_| !peek).and_then(|o| if let si_game::Outcome::Lost(l) = o { Some(l) } else { None }) { for s in fold(&t!("未帰還: {0}", l.why()), cw as usize - 6) { cv.put(cx + 3, y, &s, WARN, None); y += 1; } }
        if r.fall_t.is_some() {
            if let Some(s) = v.iter().find(|s| s.p_fall > 0.5 && s.t < end) { cv.put(cx + 3, y + 1, &t!("先読みは転倒の {0} 秒前に警告していた", format!("{:.1}", end - s.t)), CMD, None); }
            if let Some(m) = si_game::coach::next_time(r) { for (i, s) in fold(&i18n::say(&m), cw as usize - 6).iter().enumerate() { cv.put(cx + 3, y + 5 + i as i32, s, CMD, None); } }
            // 倒れた時に支えきれなかった脚を、弱い方として示す
            let e = g.rec.snaps.back().map_or(m.env, |s| s.env);
            let k = (e.leg(1) < e.leg(0)) as usize;
            cv.put(cx + 3, y + 2, &t!("{0}脚の力は {1}%。足の振り出しが追いつかず、", ["左", "右"][k], format!("{:.0}", e.leg(k) * 100.0)), TEXT, None);
            cv.put(cx + 3, y + 3, "足がバランス点に届かなくなって倒れた。", TEXT, None);
        } else {
            if r.falls == 0 { cv.put(cx + 3, y, "記録された転倒はありません。", DIM, None); y += 1; }
            if let Some(m) = si_game::coach::next_time(r) { for (i, s) in fold(&i18n::say(&m), cw as usize - 6).iter().enumerate() { cv.put(cx + 3, y + 1 + i as i32, s, CMD, None); } }
        }
    }
    let y2 = 2 + h1;
    let (cw, gw2) = (full, sx);
    if won { let h2 = if small { h2 } else { h - 2 - y2 }; cv.panel(cx, y2, gw2, h2, "STRIDE  一歩ごとの踏み出し", GREEN); strides(cv, g, cx + 1, y2 + 1, gw2 - 2, h2 - 2); } else {
        cv.panel(cx, y2, gw2, h2, "WHAT IF  3秒前からやり直した場合", CMD);
        if g.ahead.redo.is_empty() { cv.put(cx + 3, y2 + 2, "転倒すると、やり直した場合の転倒率が出ます。", DIM, None); }
        for (i, (n, p)) in g.ahead.redo.iter().enumerate() {
            let (s, c) = risk(*p);
            let yy = y2 + 2 + i as i32 * gap;
            cv.put(cx + 3, yy, n, if i == 0 { TEXT } else { CMD }, None);
            cv.bar(cx + 24, yy, gw2 - 36, p.unwrap_or(0.0) as f32, c, None);
            right(cv, cx + gw2 - 2, yy, &t!("転倒 {0}%", s), c);
        }
        if !g.ahead.redo.is_empty() { cv.put(cx + 3, y2 + h2 - 2, "同じ物理で各4000通りを計算", DIM, None); }
    }
    // 好判断と収支
    let (gx, gy, gw3, gh) = if small { (cx, y2 + h2, cw / 2, h - 2 - y2 - h2) } else { (cx + gw2, y2, cw - gw2, h2) };
    let (lx, ly, lw, lh) = if small { (cx + cw / 2, y2 + h2, cw - cw / 2, h - 2 - y2 - h2) } else { (cx + gw2, y2 + h2, cw - gw2, h - 2 - y2 - h2) };
    cv.panel(gx, gy, gw3, gh, "GOOD CALL  好判断", CMD);
    if g.rec.plays.is_empty() { cv.put(gx + 2, gy + 2, "この任務ではまだありません。", DIM, None); cv.put(gx + 2, gy + 3, "危険を下げた操作が残ります。", DIM, None); }
    let fit = ((gh - 3) / 3).max(1) as usize;
    for (i, q) in g.rec.plays.iter().rev().take(fit).enumerate() {
        let yy = gy + 2 + i as i32 * 3;
        cv.put(gx + 2, yy, &clip(&t!("{0}秒 {1}", format!("{:.0}", q.t), (i18n::say(&q.what))), gw3 as usize - 4), TEXT, None);
        cv.put(gx + 4, yy + 1, &clip(&t!("{0} {1}% → {2}%", q.kind, format!("{:.0}", q.a * 100.0), format!("{:.0}", q.b * 100.0)), gw3 as usize - 6), GREEN, None);
    }
    if small && a.opts.page != 1 { score(cv, a, g, lx, ly, lw, lh); return review_keys(cv, g, peek, h); }
    // 帰れなかった1本に報酬は無い。覗いているだけの時は、帰った場合の見込みを出す
    let rows: Vec<_> = points::ledger(r, g.contract()).into_iter().collect();
    let total: i32 = rows.iter().map(|q| q.1).sum();
    cv.panel(lx, ly, lw, lh, if r.over() { "LEDGER  収支" } else { "LEDGER  帰還した場合の見込み" }, if total < 0 { CAUTION } else { GREEN });
    for (i, (n, v)) in rows.iter().enumerate().take((lh as usize).saturating_sub(4)) {
        cv.put(lx + 2, ly + 1 + i as i32, &i18n::say(n), TEXT, None);
        right(cv, lx + lw - 2, ly + 1 + i as i32, &yen(*v), if *v < 0 { CAUTION } else { GREEN });
    }
    for i in 2..lw - 2 { cv.put(lx + i, ly + lh - 3, "─", FRAME, None); }
    cv.put(lx + 2, ly + lh - 2, "差引", TEXT, None);
    right(cv, lx + lw - 2, ly + lh - 2, &yen(total), if total < 0 { WARN } else { GREEN });
    if !small && !won { cv.panel(cx, y2 + h2, gw2, h - 2 - y2 - h2, "STRIDE  一歩ごとの踏み出し", GREEN); strides(cv, g, cx + 1, y2 + h2 + 1, gw2 - 2, h - 4 - y2 - h2); }
    review_keys(cv, g, peek, h);
}

fn review_keys(cv: &mut Canvas, g: &Session, peek: bool, h: i32) {
    use crate::session::Kind;
    cv.put(1, h - 1, if peek { "時間は止まっている。Esc か Enter で操縦へ戻る" } else { match g.kind {
        Kind::Solo if g.run.over() => "Enter タイトルへ   R もう一度   Y 結果カードをコピー   C リプレイコードをコピー   P 収支/スコア",
        Kind::Replay => "Enter タイトルへ   R もう一度再生   T 同じ条件で挑戦   C コードをコピー   P 収支/スコア",
        Kind::Solo | Kind::Training | Kind::Ride => "Enter タイトルへ   R もう一度   Y 結果カードをコピー   P 収支/スコア",
        Kind::Contract => "Enter 修理と次の任務へ   Y 結果カードをコピー   P 収支/スコア",
        Kind::Example => "Enter タイトルへ   Y 結果カードをコピー   P 収支/スコア",
    } }, DIM, None);
}

fn score(cv: &mut Canvas, a: &App, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    let r = &g.run;
    cv.panel(x, y, w, h, "SCORE  評価", if r.won() { GREEN } else { CAUTION });
    // 帰った時は1項目ずつ積み上げ、最後に評価を出す
    let step = if r.won() && matches!(a.scene, Scene::Review { peek: false }) { (a.t / TALLY) as usize } else { 99 };
    let p = points::points(r, g.contract());
    let rank = points::rank(p, &points::RANKS);
    let k = cv.put(x + 3, y + 2, "評価", DIM, None);
    // 任務の途中では、評価はまだ決まらない
    if !r.over() { cv.put(k + 1, y + 2, "--", DIM, None); } else if step >= 6 { cv.put(k + 1, y + 2, &t!(" {0} ", rank), BG, Some(match rank { 'S' | 'A' => GREEN, 'B' | 'C' => CAUTION, _ => WARN })); }
    let so_far = if step >= 5 { p } else { points::parts(r, g.contract()).iter().take(step).sum::<i32>().max(0) };
    right(cv, x + w - 2, y + 2, &if r.over() { t!("{0}点", num(so_far)) } else { tr("任務の途中").to_string() }, if r.over() { TEXT } else { DIM });
    for (i, (n, v)) in points::PARTS.iter().zip(points::parts(r, g.contract())).enumerate().take(step) {
        cv.put(x + 3, y + 4 + i as i32, n, TEXT, None);
        // 転倒の減点だけは、途中でも決まっている
        if !r.over() && i < 3 { right(cv, x + w - 2, y + 4 + i as i32, "--", DIM); continue; }
        right(cv, x + w - 2, y + 4 + i as i32, &yen(v), if v < 0 { CAUTION } else if v > 0 { GREEN } else { DIM });
    }
    // 時間。区間ごとの通過と、これまでの記録との差
    let gx = x + 3;
    if r.won() {
        cv.put(gx, y + 9, if points::clean(r) { "完全帰還" } else { "制限なし" }, DIM, None);
        right(cv, x + w - 2, y + 9, &lap(r.clock), CMD);
        if g.kind == crate::session::Kind::Solo {
            let old = g.rival.as_ref().map(|q| r.clock - q.time);
            let s = match old { None => tr("初めての記録").to_string(), Some(d) if g.fresh.time => t!("記録更新 {0}", format!("{d:+.2}")), Some(d) => t!("記録との差 {0}", format!("{d:+.2}")) };
            cv.put(gx, y + 10, &s, if g.fresh.time { GREEN } else { DIM }, None);
        }
    }
    // 任務を通した危険の山。結果カードにも同じ列が入る
    cv.put(x + 3, y + 11, "危険の推移", DIM, None);
    for (i, k) in g.rec.risk(12).iter().enumerate() { cv.put(x + 3 + i as i32 * 2, y + 12, "■", [GREEN, CAUTION, WARN][*k as usize], None); }
    // 自己最高は、記録に残る1本だけに出す
    if h > 15 && g.kind == crate::session::Kind::Solo {
        if g.fresh.score { cv.put(x + 3, y + 14, "自己最高を更新", CMD, None); }
        else if let Some(t) = a.profile.score(&r.m.id) { cv.put(x + 3, y + 14, &t!("自己最高 {0}点", num(t.points)), DIM, None); }
    }
    if let Some(ok) = g.verdict().filter(|_| h > 15) { cv.put(x + 3, y + 14, if ok { "コードの結果と一致" } else { "コードの結果と違う" }, if ok { GREEN } else { WARN }, None); }
    if h > 17 && r.won() { cv.put(x + 3, y + 16, " [Y] 結果カードをコピー ", BG, Some(CMD)); }
    // 次に押す物。帰れなかった時は、もう一度を先に勧める
    if !r.won() && matches!(g.kind, crate::session::Kind::Solo) && matches!(a.scene, Scene::Review { peek: false }) { cv.put(x + 3, y + h.min(17) - 2, " [R] もう一度 ", BG, Some(CMD)); }
    if step >= 9 && r.won() {
        // 入る行数だけ名前を出し、残りは数で示す。狭い画面でも1つは出す
        let (yy, room) = if h > 20 { (y + 17, 3) } else { (y + 13, 1) };
        for (i, f) in g.feats.iter().filter_map(|f| si_game::feats::find(f)).take(room).enumerate() {
            let rest = if i + 1 == room { g.feats.len().saturating_sub(room) } else { 0 };
            let s = t!("◆ 称号「{0}」", f.name) + &if rest > 0 { format!(" +{rest}") } else { String::new() };
            cv.put(x + 3, yy + i as i32, &clip(&s, w as usize - 5), CAUTION, None);
        }
    }
}

/// 一歩ごとの、必要だった踏み出しと脚が届く限界
fn strides(cv: &mut Canvas, g: &Session, x: i32, y: i32, w: i32, h: i32) {
    if h < 5 { return; }
    let mut v: Vec<(u32, usize, f64, f64)> = vec![];
    for s in g.rec.snaps.iter().filter(|s| s.st.mode == Mode::Walk) {
        let (want, _, c) = s.st.next_foot(&s.env);
        let need = len(add(s.st.body(sub(want, c)), s.env.shift));
        let swing = 1 - s.st.stance;
        let lim = REACH * (0.5 + 0.5 * s.env.leg(swing));
        match v.last_mut() { Some(q) if q.0 == s.st.steps => { q.2 = q.2.max(need); q.3 = q.3.min(lim); } _ => v.push((s.st.steps, swing, need, lim)) }
    }
    if v.is_empty() { return; }
    let n = v.len().min(h as usize - 3);
    let v = &v[v.len() - n..];
    cv.put(x + 1, y + 1, "脚", DIM, None);
    right(cv, x + w - 1, y + 1, "必要 / 限界 m", DIM);
    for (i, (_, k, need, lim)) in v.iter().enumerate() {
        let yy = y + 2 + i as i32;
        let c = if need > lim { WARN } else if lim - need < 0.25 { CAUTION } else { GREEN };
        cv.put(x + 1, yy, ["左|列", "右|列"][*k], TEXT, None);
        cv.bar(x + 5, yy, w - 20, (need / 3.2) as f32, c, Some((lim / 3.2) as f32));
        right(cv, x + w - 1, yy, &format!("{need:.2} / {lim:.2}"), c);
    }
}
