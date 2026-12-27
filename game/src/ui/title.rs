//! タイトル。任務の一覧と、自分の記録。
use super::*;
use si_game::{feats, score::*, tables::*};

const LOGO: [&str; 5] = ["███████ ████████ ███████ ███████ ██          ██  ██████  ███    ██ ██ ████████ ██  ██████  ███    ██",
    "██         ██    ██      ██      ██          ██ ██       ████   ██ ██    ██    ██ ██    ██ ████   ██",
    "███████    ██    █████   █████   ██          ██ ██   ███ ██ ██  ██ ██    ██    ██ ██    ██ ██ ██  ██",
    "     ██    ██    ██      ██      ██          ██ ██    ██ ██  ██ ██ ██    ██    ██ ██    ██ ██  ██ ██",
    "███████    ██    ███████ ███████ ███████     ██  ██████  ██   ████ ██    ██    ██  ██████  ██   ████"];
pub fn logo(cv: &mut Canvas, y: i32) {
    let x = (cv.w as i32 - 102) / 2;
    for (i, l) in LOGO.iter().enumerate() { cv.put(x, y + i as i32, l, GREEN.mix(Rgb(0x10, 0x60, 0x40), i as f32 * 0.16), None); }
}
/// 記録が無い行に薄く出す目安。評価B の下限
const PAR: i32 = RANKS[2];
fn none(s: &str) -> bool { s.starts_with('-') }

/// 項目の (名前, 説明)
fn text(a: &App, i: Item) -> (String, String) {
    let t = |a: &str, b: &str| (tr(a).to_string(), tr(b).to_string());
    match i {
        Item::Training => t("操作訓練", "約3分で、歩く・撃つ・起きるを覚える"),
        Item::Ride => (tr("フリーライド").into(), t!("◀ {0} ▶  敵も期限も無い練習", (if a.hurt { "傷んだ機体と荷物" } else { "新品の機体" }))),
        Item::Setup => (tr("設定").into(), t!("音 {0}   次の一手 {1}", onoff(!a.profile.mute), onoff(!a.profile.quiet))),
        Item::Contract(k) => (t!("契約 {0}", CONTRACTS[k].name), match &a.profile.ongoing { Some(c) if c.over() => tr("契約の結果を見る").into(), Some(c) => t!("続きから。{0}本目 / 全{1}本", (c.legs.len() + 1).min(c.def.legs.len()), c.def.legs.len()), None => t!("帰り道{0}本。直す場所を選んで続ける", CONTRACTS[k].legs.len()) }),
        Item::Full => t("往復 灰浜第三埠頭", "整備から始めて、荷物を持ち帰る"),
        Item::Solo(k) => (t!("帰り道 {0}", MISSIONS[k].name), tr(MISSIONS[k].hint).into()),
        Item::Random => (tr("ランダム任務").into(), t!("◀ #{0} ▶  番号ごとに条件が変わる", format!("{:05}", a.seed))),
        Item::Daily => (tr("今日の任務").into(), t!("{0} #{1}  世界中で同じ1本", date(a.day), format!("{:05}", daily(a.day)))),
        Item::Replay => t("リプレイを見る", "もらったコードを貼ると、同じ1本が再生される"),
        Item::Fall => t("転倒の例を見る", "なぜ倒れ、どうすれば防げたか"),
        Item::Home => t("帰還の例を見る", "帰り着いた記録とスコア"),
        Item::Quit => (tr("終了").into(), String::new()),
    }
}
/// 途中で止めた続きがあれば、その計時
fn half(a: &App, i: Item) -> Option<f64> { let k = match i { Item::Contract(k) if a.profile.ongoing.as_ref().is_some_and(|c| c.out) => CONTRACTS[k].id.to_string(), i => a.code(i)? }; a.profile.parked(&k).map(|p| p.run.clock) }

pub fn draw(cv: &mut Canvas, a: &App) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    let items = menu();
    let n = items.len() as i32;
    // 任務が増えて入らなくなったら、行間を詰める
    let step = if n * 2 + 27 <= h { 2 } else { 1 };
    let mh = n * step + 1;
    let top = ((h - mh - 21) / 2).max(1);
    logo(cv, top);
    center(cv, top + 6, "窓のない操縦席で、24トンの二足機を、自分の脚で帰らせる。", TEXT, None);
    // 筐体の最上段にあたる帯。選ばなくても、いつも見える
    let top_of = |r: bool| a.profile.top(r).map_or("----- -".to_string(), |s| format!("{} {} {}", s.id, num(s.points), rank(s.points, &RANKS)));
    let tour = a.profile.tours.first().map_or("----- -".to_string(), |t| format!("{} {}", num(t.points), rank(t.points, &def(&t.id).ranks)));
    let hi = [("HI-SCORE", String::new()), ("契約", tour), ("任務", top_of(false)), ("ランダム任務", top_of(true)), ("称号", format!("{}/{}", a.profile.feats.iter().filter(|f| feats::find(f).is_some()).count(), feats::FEATS.len()))];
    let tw: i32 = hi.iter().map(|(a, b)| (sw(tr(a)) + sw(b)) as i32 + 5).sum::<i32>() - 4;
    let mut x = (w - tw) / 2;
    for (i, (a, b)) in hi.iter().enumerate() { x = cv.put(x, top + 8, a, if i == 0 { CAUTION } else { DIM }, None) + 1; x = cv.put(x, top + 8, b, if none(b) { DIM } else { TEXT }, None) + 4 - (i == 0) as i32; }
    let bw = 104;
    let (x, y) = ((w - bw) / 2, top + 10);
    cv.panel(x, y, bw, mh, "MENU", GREEN);
    for (i, it) in items.iter().enumerate() {
        let yy = y + 1 + i as i32 * step;
        let on = i == a.menu;
        let (n, mut s) = text(a, *it);
        let half = half(a, *it);
        if let Some(t) = half { s = t!("続きから再開   TIME {0}", lap(t)); }
        cv.put(x + 3, yy, &t!("{0} {1} ", (if on { "▶" } else { " " }), n), if on { BG } else { TEXT }, if on { Some(GREEN) } else { None });
        // 右端に自己最高を並べる
        let best: Option<(String, Rgb)> = match (it, a.code(*it)) {
            (Item::Contract(k), _) => Some(match a.profile.tours.iter().find(|t| t.id == CONTRACTS[*k].id) {
                Some(t) => (format!("{} {}            ", rank(t.points, &CONTRACTS[*k].ranks), num(t.points)), if on { CMD } else { GREEN }),
                None => (t!("目安 {0}  -:--.--  ", num(CONTRACTS[*k].ranks[2])), FRAME),
            }),
            (_, Some(c)) => Some(match a.profile.score(&c) {
                Some(r) => (format!("{} {} {:>7} {}", rank(r.points, &RANKS), num(r.points), lap(r.time), if r.clean { "◆" } else { " " }), if on { CMD } else { GREEN }),
                None => (t!("目安 {0}  -:--.--  ", num(PAR)), FRAME),
            }),
            _ => None,
        };
        cv.put(x + 32, yy, &clip(&s, if best.is_some() { 48 } else { 68 }), if half.is_some() { CMD } else if on { TEXT } else { DIM }, None);
        if let Some((s, c)) = best { right(cv, x + bw - 2, yy, &s, c); }
    }
    // 選んでいる行の詳細
    let y = y + mh;
    cv.panel(x, y, bw, 7, "RECORD", CMD);
    let it = a.item();
    match (it, a.code(it)) {
        (_, Some(c)) => record(cv, a, it, &c, x, y),
        (Item::Contract(k), _) => {
            let d = &CONTRACTS[k];
            let rule = t!("修理予算 {0} で始める。期限内に帰るたびに +{1}、未帰還は回収費 -{2}", num(d.budget), num(d.ontime), num(d.salvage));
            // 続きがある時は、どこまで進んだかを先に出す
            match a.profile.ongoing.as_ref().filter(|c| !c.legs.is_empty() || c.breaks > 0) {
                Some(c) => {
                    let legs: String = c.legs.iter().map(|l| format!("{} {}   ", l.id, num(l.points))).collect();
                    cv.put(x + 3, y + 1, &t!("進行中   {0}契約の得点 {1}   修理予算 {2}   膝 左{3}% 右{4}%", legs, num(c.points()), num(c.budget), format!("{:.0}", c.wear.knee[0] * 100.0), format!("{:.0}", c.wear.knee[1] * 100.0)), TEXT, None);
                    cv.put(x + 3, y + 5, &rule, DIM, None);
                }
                None => { cv.put(x + 3, y + 1, &rule, TEXT, None); }
            }
            let v: Vec<_> = a.profile.tours.iter().filter(|t| t.id == d.id).collect();
            for i in 0..3 {
                match v.get(i) {
                    Some(t) => { cv.put(x + 3, y + 2 + i as i32, &t!("{0}. {1} {2}   帰還 {3}/{4}   残した予算 {5}   {6}", (i + 1), num(t.points), rank(t.points, &d.ranks), t.homes, d.legs.len(), num(t.money), t.route), if i == 0 { CMD } else { DIM }, None); }
                    None => { cv.put(x + 3, y + 2 + i as i32, &t!("{0}. ----- -", (i + 1)), DIM, None); }
                }
            }
        }
        _ => medals(cv, a, x, y, bw),
    }
    // 言語名はそれぞれの言語で書く
    let l = i18n::langs();
    let tw: i32 = l.iter().map(|l| sw(&l.name) as i32 + 4).sum::<i32>() + 16;
    let mut lx = cv.put((w - tw) / 2, y + 8, "[L] LANGUAGE  ", CMD, None);
    for (i, l) in l.iter().enumerate() { let on = i == i18n::current(); lx = cv.put(lx, y + 8, &format!(" {} ", l.name), if on { BG } else { DIM }, if on { Some(CMD) } else { None }) + 2; }
    center(cv, y + 10, "[↑][↓] 選ぶ   [Enter] 決定   [H] 操作一覧   [M] 音   [Esc] 停止", CMD, None);
}
/// 称号の一覧。まだの物は、どうすれば取れるかを1つ出す
fn medals(cv: &mut Canvas, a: &App, x: i32, y: i32, w: i32) {
    let has = |f: &feats::Feat| a.profile.feats.iter().any(|q| q == f.id);
    cv.put(x + 3, y + 1, if a.profile.trained { "称号。帰り方しだいで手に入る" } else { "まず訓練(約3分)。帰還すると、記録と称号が残る" }, DIM, None);
    let cw = (w - 6) / 5;
    for (i, f) in feats::FEATS.iter().enumerate() { let (xx, yy) = (x + 3 + i as i32 % 5 * cw, y + 2 + i as i32 / 5); let on = has(f); cv.put(xx, yy, if on { "◆" } else { "◇" }, if on { CAUTION } else { FRAME }, None); cv.put(xx + 2, yy, f.name, if on { TEXT } else { DIM }, None); }
    if let Some(f) = feats::FEATS.iter().find(|f| !has(f)) { cv.put(x + 3, y + 5, &t!("次は「{0}」: {1}", f.name, f.how), CMD, None); }
}
fn def(id: &str) -> &'static ContractDef { CONTRACTS.iter().find(|c| c.id == id).unwrap_or(&CONTRACTS[0]) }

/// 任務1つの条件と、自分の記録の内訳
fn record(cv: &mut Canvas, a: &App, it: Item, id: &str, x: i32, y: i32) {
    if it == Item::Random { cv.put(x + 3, y + 1, "[←][→] 番号を変える   [R] 引き直す   番号を伝えれば、相手も同じ任務になる", DIM, None); }
    else if it == Item::Daily { cv.put(x + 3, y + 1, "日付は世界標準時(UTC)で変わる。何度でも挑める。終わった後の [C] で、操作ごと共有できる", DIM, None); }
    else {
        let m = if let Item::Solo(k) = it { &MISSIONS[k] } else { &FULL };
        cv.put(x + 3, y + 1, &t!("期限 {0}   距離 {1}m   敵 {2}   突風 {3}m/s²   スモーク弾 {4}", (clock(m.limit)), format!("{:.0}", m.dist), m.foes.len(), format!("{:.2}", m.gust), m.smoke), TEXT, None);
    }
    if let Some(r) = a.profile.score(id) {
        // 内訳。最も取りこぼした所だけ明るくする
        let worst = (0..4).max_by_key(|i| FULL_MARKS[*i] - r.parts[*i]).unwrap();
        let mut xx = x + 3;
        for (i, n) in PARTS.iter().enumerate() {
            let c = if i == worst { CAUTION } else { DIM };
            xx = cv.put(xx, y + 2, n, c, None) + 1;
            xx = cv.put(xx, y + 2, &if FULL_MARKS[i] > 0 { format!("{}/{}", num(r.parts[i]), num(FULL_MARKS[i])) } else { r.parts[i].to_string() }, c, None) + 3;
        }
        match to_next(r.points, &RANKS) { Some((c, n)) => { cv.put(x + 3, y + 3, &t!("{0} まで あと {1}点", c, num(n)), CMD, None); } None => { cv.put(x + 3, y + 3, "評価S 達成。残るのは時間だけ", CMD, None); } }
    } else { cv.put(x + 3, y + 2, "未挑戦。帰還すると、ここに記録が残る", TEXT, None); }
    for (i, (c, s)) in [(true, "完全帰還"), (false, "制限なし")].iter().enumerate() {
        let r = a.profile.best(id, *c).map_or("-:--.--".to_string(), |r| lap(r.time));
        cv.put(x + 3 + i as i32 * 30, y + 4, s, DIM, None);
        cv.put(x + 18 + i as i32 * 30, y + 4, &r, CMD, None);
    }
    cv.put(x + 3, y + 5, "◆ 完全帰還 = 荷物あり・転倒なし・捨てた物なし", DIM, None);
}
