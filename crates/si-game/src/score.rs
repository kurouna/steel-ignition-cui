//! 収支と得点。帰ることが中心で、急いだ分と稼いだ分が上に積まれる。
use crate::{mech::*, run::*, tables::*, text::*};

/// 規則の版。釣り合いを変えたら上げる。版の違う得点と記録は比べない
pub const RULES: u32 = 2;
/// 回収報酬と、期限内の加算
pub const PAY: i32 = 2400;
pub const ONTIME: i32 = 600;
/// 評価 S, A, B, C の下限
pub const RANKS: [i32; 4] = [4700, 3900, 3200, 2200];
/// 得点の各項の満点(帰還, 残り時間, 収支)
pub const FULL_MARKS: [i32; 4] = [3000, 1600, 1300, 0];
pub const PARTS: [&str; 4] = ["帰還", "残り時間", "収支", "転倒"];

/// 金額の行。contract なら損傷と捨てた武器を載せない(修理予算で払うため)
pub fn ledger(r: &Run, contract: bool) -> Vec<(Msg, i32)> {
    let mut v: Vec<(Msg, i32)> = vec![];
    // 帰れなかった機体に報酬は無い。まだ途中なら、帰れた場合の見込みを載せる
    let paid = r.mech.carry && !matches!(r.outcome, Some(Outcome::Lost(_)));
    if paid { v.push(("回収報酬".into(), PAY)); }
    if paid && r.left > 0.0 { v.push(("期限内の加算".into(), ONTIME)); }
    for (i, n) in r.used.iter().enumerate().filter(|q| *q.1 > 0) { let d = weapon(&r.mech, i); v.push((msg!("{0} x{1}", d.round, n), -(*n as i32) * d.price)); }
    v.push(("燃料".into(), -(r.burnt * 400.0) as i32));
    for (i, _, fee) in r.dropped.iter().filter(|d| d.2 > 0) { if !contract || DROPS[*i].id == "fuel" { v.push((msg!("{0} 廃棄分", DROPS[*i].name), -fee)); } }
    if !contract {
        for q in REPAIRS.iter().filter(|q| q.billed && (q.needed)(&r.mech.wear) && !(q.needed)(&r.start)) { v.push((q.name.into(), -q.price)); }
        if r.hits > 0 { v.push((msg!("脚部 被弾 x{0}", r.hits), -240 * r.hits as i32)); }
    }
    if r.falls > 0 { v.push((msg!("転倒の外板 x{0}", r.falls), -350 * r.falls as i32)); }
    v
}
pub fn total(r: &Run, contract: bool) -> i32 { ledger(r, contract).iter().map(|x| x.1).sum() }

/// 得点の内訳(帰還, 残り時間, 収支, 転倒)。好判断は点にしない(危険を自作して稼げるため)
pub fn parts(r: &Run, contract: bool) -> [i32; 4] {
    if !r.won() { return [0, 0, 0, -500 * r.falls.min(3) as i32]; }
    let (q, t) = (r.left / r.m.limit, total(r, contract) as f64);
    // 満点の上にも伸びしろを残す: 期限の40%を超えて残した時間と、2,700を超えた収支
    [(3000.0 - 60.0 * r.late).max(500.0) as i32, ((q * 2500.0).min(1000.0) + ((q - 0.4) * 1000.0).max(0.0)) as i32, ((t - 1200.0).clamp(0.0, 1500.0) / 1.5 + (t - 2700.0).clamp(0.0, 300.0)) as i32, -500 * r.falls.min(3) as i32]
}
pub fn points(r: &Run, contract: bool) -> i32 { parts(r, contract).iter().sum::<i32>().max(0) }
pub fn rank(p: i32, table: &[i32; 4]) -> char { ['S', 'A', 'B', 'C'].into_iter().zip(table).find(|q| p >= *q.1).map_or('D', |q| q.0) }
/// 次の評価と、そこまでの点
pub fn to_next(p: i32, table: &[i32; 4]) -> Option<(char, i32)> { ['S', 'A', 'B', 'C'].into_iter().zip(table).rev().find(|q| p < *q.1).map(|q| (q.0, q.1 - p)) }
/// 記録の区分。真 = 完全帰還(荷物あり・転倒なし・捨てた物なし)
pub fn clean(r: &Run) -> bool { r.won() && r.mech.carry && r.falls == 0 && r.dropped.is_empty() }
/// 修理の合計額
pub fn cost(picks: &[usize]) -> i32 { picks.iter().map(|i| REPAIRS[*i].price).sum() }
/// 直した後の損傷
pub fn mended(w: &Wear, picks: &[usize]) -> Wear { let mut w = *w; for i in picks { for f in REPAIRS[*i].fx { f.on_wear(&mut w); } } w }
