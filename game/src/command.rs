//! コマンド欄。打った文字を Action にするだけで、できることはキーと同じ。
use crate::i18n;
use si_game::{action::*, mech::Side, run::*, tables::*};

/// 一覧の1行。(打ち方, 何が起きるか, 同じ働きのキー)
pub struct Row { pub usage: &'static str, pub what: &'static str, pub key: &'static str }
pub const TABLE: &[Row] = &[
    Row { usage: "gear 0-5", what: "速さの段を直に選ぶ(1 停止)", key: "[W][S]" },
    Row { usage: "hdg 0-359", what: "進む方位を角度で決める", key: "[A][D]" },
    Row { usage: "stance brace|free", what: "踏ん張る / やめる", key: "[B]" },
    Row { usage: "fire", what: "撃つ", key: "[Space]" },
    Row { usage: "ping", what: "強スキャン。よく当たるが見つかる", key: "[F]" },
    Row { usage: "grab", what: "荷物を抱える / 膝をつく", key: "[K]" },
    Row { usage: "light on|off", what: "ライト。消すと見つかりにくい", key: "[L]" },
    Row { usage: "rad open|close", what: "ラジエーター。閉じると見つかりにくい", key: "[R]" },
    Row { usage: "iso a|b", what: "油漏れを止める / 元に戻す", key: "[I]" },
    Row { usage: "boost on|off", what: "余った電力を脚へ回す", key: "[O]" },
    Row { usage: "bus a|b|c|d on|off", what: "電源を切る: a脚 b武器 c目 d冷却", key: "" },
    Row { usage: "sensor fusion|lidar|ir", what: "前方の見え方を替える", key: "[V]" },
    Row { usage: "dump gun|mg|fuel|cargo", what: "捨てて軽くする", key: "[J]" },
    Row { usage: "slow on|off", what: "コマンドを打つ間、時間を遅くする", key: "" },
    Row { usage: "help", what: "コマンドの名前を並べる", key: "" },
];
/// 打ちかけの文字に合う行。空なら全部
pub fn matching(s: &str) -> Vec<&'static Row> {
    let (w, more) = s.split_once(' ').map_or((s, false), |q| (q.0, true));
    TABLE.iter().filter(|r| { let n = r.usage.split(' ').next().unwrap_or(""); if more { n == w } else { n.starts_with(w) } }).collect()
}
/// 補完の候補。1語目がコマンドの名前
pub const WORDS: &[&str] = &["gear 2", "gear 3", "gear 1", "hdg 180", "stance brace", "stance free", "iso a", "iso b", "rad open", "rad close", "bus a on", "bus b off", "bus c off", "bus d off", "sensor fusion", "sensor lidar", "sensor ir", "light on", "light off", "boost on", "boost off", "dump gun", "dump mg", "dump fuel", "dump cargo", "ping", "grab", "fire", "slow on", "slow off", "help"];
pub fn complete(s: &str) -> Vec<&'static str> { if s.is_empty() { vec![] } else { WORDS.iter().filter(|w| w.starts_with(s)).copied().collect() } }

#[derive(Debug, PartialEq)]
pub enum Parsed { Act(Action), Slow(bool), Say(String) }
fn on(s: &str) -> Option<bool> { match s { "on" | "open" => Some(true), "off" | "close" => Some(false), _ => None } }

pub fn parse(line: &str, r: &Run) -> Parsed {
    let a: Vec<&str> = line.split_whitespace().collect();
    let say = |s: &str| Parsed::Say(s.into());
    // 入り切りするもの。値が無い・違う時は使い方を返す
    let set = |v: &str, s: Switch, usage: &str| on(v).map_or(say(usage), |b| Parsed::Act(Action::Set(s, b)));
    match a.as_slice() {
        [] => say(""),
        ["gear", n] => n.parse().map_or(say("gear 0-5"), |k| Parsed::Act(Action::GearTo(k))),
        ["hdg", n] => match n.parse::<f64>() { Ok(d) if d.is_finite() => Parsed::Act(Action::Head(d.to_radians())), _ => say("hdg 000-359") },
        ["stance", s @ ("brace" | "free")] => Parsed::Act(Action::Set(Switch::Brace, *s == "brace")),
        ["grab"] => Parsed::Act(Action::Kneel),
        ["slow", s] => on(s).map_or(say("slow on|off"), Parsed::Slow),
        ["rad", s] => set(s, Switch::Radiator, "rad open|close"),
        ["light", s] => set(s, Switch::Lights, "light on|off"),
        ["boost", s] => set(s, Switch::Boost, "boost on|off"),
        ["iso", s @ ("a" | "b")] => { let k = (*s == "b") as usize; Parsed::Act(Action::Set(Switch::Isolate([Side::L, Side::R][k]), !r.mech.plant.isolated[k])) }
        ["bus", b @ ("a" | "b" | "c" | "d"), s] => set(s, Switch::Bus((b.as_bytes()[0] - b'a') as usize), "bus a|b|c|d on|off"),
        ["ping"] => Parsed::Act(Action::Ping),
        ["fire"] => Parsed::Act(Action::Fire),
        ["dump", s] => DROPS.iter().position(|d| d.id == *s).map_or(say("dump gun|mg|fuel|cargo"), |i| Parsed::Act(Action::Drop(i))),
        ["sensor", s @ ("fusion" | "lidar" | "ir")] => Parsed::Act(Action::Sensor(match *s { "ir" => Sensor::Thermal, "lidar" => Sensor::Lidar, _ => Sensor::Fusion })),
        ["help"] => say("gear hdg stance rad iso bus sensor fire ping dump light boost grab slow"),
        [w, ..] => match WORDS.iter().find(|x| x.split(' ').next() == Some(w)) { Some(x) => Parsed::Say(t!("使い方の例: {0}", x)), None => Parsed::Say(t!("不明なコマンド: {0}   help で一覧", line)) },
    }
}
/// 規則からの返事を1行にする
pub fn reply(r: Result<si_game::Msg, si_game::Msg>) -> String { i18n::say(&r.unwrap_or_else(|e| e)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_suggestion_is_understood() {
        let r = Run::new(&MISSIONS[0], 1);
        for w in WORDS { match parse(w, &r) { Parsed::Say(s) => assert!(w == &"help" && !s.is_empty(), "{w}: {s}"), _ => {} } }
    }
    #[test]
    fn nonsense_only_talks() {
        let r = Run::new(&MISSIONS[0], 1);
        for w in ["", "  ", "hdg nan", "hdg inf", "hdg", "gear -1", "gear 99999999999999999999", "bus z on", "bus a", "iso", "dump", "dump moon", "push 40", "sensor", "日本", "slow"] { assert!(matches!(parse(w, &r), Parsed::Say(_)), "{w}"); }
        assert_eq!(complete(""), Vec::<&str>::new());
        assert_eq!((matching("").len(), matching("s").len(), matching("bus z").len(), matching("zz").len()), (TABLE.len(), 3, 1, 0));
        assert_eq!(complete("dump g"), ["dump gun"]);
    }
}
