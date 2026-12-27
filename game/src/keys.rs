//! 操縦席のキー。操作一覧(H)はこの表から作るので、表に足せば説明にも載る。
use crossterm::event::KeyCode::{self, *};
use si_game::{action::*, mech::Side, run::Run, tables::STOP};

/// 機体を動かさない、画面の側の操作
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ui { Drops, Command, Coach, Sound, Page, Blocks, Help, Diag, Pause, Copy, Peek, Restart }
#[derive(Clone, Copy)]
pub enum Do { Act(fn(&Run) -> Action), Ui(Ui) }
/// (一覧に出すキー, 説明, キーと操作)
pub struct Row { pub keys: &'static str, pub help: &'static str, pub binds: &'static [(KeyCode, Do)] }

const STEP: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// 漏れていて、まだ遮断していない系を優先する
fn leaky(r: &Run) -> Action {
    let p = &r.mech.plant;
    let k = match (0..2).filter(|k| p.leak[*k] > 0.0 && !p.isolated[*k]).max_by(|a, b| p.leak[*a].total_cmp(&p.leak[*b])) { Some(k) => k, None if p.isolated[0] => 0, None => 1 };
    Action::Set(Switch::Isolate([Side::L, Side::R][k]), !p.isolated[k])
}
fn next_sensor(r: &Run) -> Action { Action::Sensor(match r.sensor { Sensor::Fusion => Sensor::Lidar, Sensor::Lidar => Sensor::Thermal, Sensor::Thermal => Sensor::Fusion }) }

pub static DRIVE: &[Row] = &[
    Row { keys: "W / S", help: "速さを1段上げる / 下げる", binds: &[(Char('w'), Do::Act(|_| Action::Gear(1))), (Char('s'), Do::Act(|_| Action::Gear(-1)))] },
    Row { keys: "X", help: "停止", binds: &[(Char('x'), Do::Act(|_| Action::GearTo(STOP)))] },
    Row { keys: "A / D", help: "機体の向きを左 / 右へ変える", binds: &[(Char('a'), Do::Act(|_| Action::Turn(-STEP))), (Char('d'), Do::Act(|_| Action::Turn(STEP)))] },
    Row { keys: "Q / E  C", help: "胴体の向き  正面へ戻す", binds: &[(Char('q'), Do::Act(|_| Action::Torso(-STEP))), (Left, Do::Act(|_| Action::Torso(-STEP))), (Char('e'), Do::Act(|_| Action::Torso(STEP))), (Right, Do::Act(|_| Action::Torso(STEP))), (Char('c'), Do::Act(|_| Action::Center))] },
    Row { keys: "↑ / ↓", help: "視線を上げる / 下げる", binds: &[(Up, Do::Act(|_| Action::Pitch(0.02))), (Down, Do::Act(|_| Action::Pitch(-0.02)))] },
    Row { keys: "T / Z", help: "敵へ向く / 別の敵を狙う", binds: &[(Char('t'), Do::Act(|_| Action::Face)), (Char('z'), Do::Act(|_| Action::NextFoe))] },
    Row { keys: "B", help: "踏ん張る。撃つ向きに足を開く", binds: &[(Char('b'), Do::Act(|r| Action::Set(Switch::Brace, !r.brace)))] },
    Row { keys: "Space", help: "発射", binds: &[(Char(' '), Do::Act(|_| Action::Fire))] },
    Row { keys: "1 2 3", help: "主砲 / 機関砲 / スモーク弾", binds: &[(Char('1'), Do::Act(|_| Action::Weapon(0))), (Char('2'), Do::Act(|_| Action::Weapon(1))), (Char('3'), Do::Act(|_| Action::Weapon(2)))] },
    Row { keys: "Tab", help: "狙う部位を変える", binds: &[(Tab, Do::Act(|_| Action::NextPart))] },
    Row { keys: "F", help: "強スキャン。6秒よく当たるが、見つかる", binds: &[(Char('f'), Do::Act(|_| Action::Ping))] },
    Row { keys: "J", help: "物を捨てる。軽くなる代わりに何かを失う", binds: &[(Char('j'), Do::Ui(Ui::Drops))] },
    Row { keys: "L", help: "ライトを点ける / 消す", binds: &[(Char('l'), Do::Act(|r| Action::Set(Switch::Lights, !r.mech.plant.lights)))] },
    Row { keys: "I", help: "油漏れを止める", binds: &[(Char('i'), Do::Act(leaky))] },
    Row { keys: "O", help: "切って浮いた電力を脚へ回す", binds: &[(Char('o'), Do::Act(|r| Action::Set(Switch::Boost, !r.mech.plant.boost)))] },
    Row { keys: "R", help: "ラジエーターの開閉。閉じると見つかりにくい", binds: &[(Char('r'), Do::Act(|r| Action::Set(Switch::Radiator, !r.mech.plant.radiator)))] },
    Row { keys: "V / G", help: "センサー切替 / 点の描き方", binds: &[(Char('v'), Do::Act(next_sensor)), (Char('g'), Do::Ui(Ui::Blocks))] },
    Row { keys: "K", help: "荷物を抱える。回収船に着いたら膝をつく", binds: &[(Char('k'), Do::Act(|_| Action::Kneel))] },
    Row { keys: "P", help: "計器の切替(小さい画面)", binds: &[(Char('p'), Do::Ui(Ui::Page))] },
    Row { keys: "N / M", help: "次の一手 / 音 を出す・消す", binds: &[(Char('n'), Do::Ui(Ui::Coach)), (Char('m'), Do::Ui(Ui::Sound))] },
    Row { keys: ":", help: "コマンドを打つ。打つ間は時間が遅くなる", binds: &[(Char(':'), Do::Ui(Ui::Command)), (Char(';'), Do::Ui(Ui::Command))] },
    Row { keys: "F9", help: "端末の計測値", binds: &[(F(9), Do::Ui(Ui::Diag))] },
    Row { keys: "Esc", help: "停止。やり直し・設定・タイトル・終了", binds: &[(Esc, Do::Ui(Ui::Pause))] },
];
/// 倒れている間のキー
pub static DOWN: &[Row] = &[
    Row { keys: "F J K Space", help: "武器をたたむ → 腕 → 脚 → 起き上がる", binds: &[(Char('f'), Do::Act(|_| Action::Recover(0))), (Char('j'), Do::Act(|_| Action::Recover(1))), (Char('k'), Do::Act(|_| Action::Recover(2))), (Char(' '), Do::Act(|_| Action::Recover(3)))] },
    Row { keys: "I", help: "油漏れを止める", binds: &[(Char('i'), Do::Act(leaky))] },
    Row { keys: "F5", help: "転倒の原因を見る", binds: &[(F(5), Do::Ui(Ui::Peek))] },
    Row { keys: ":", help: "コマンドを打つ。打つ間は時間が遅くなる", binds: &[(Char(':'), Do::Ui(Ui::Command)), (Char(';'), Do::Ui(Ui::Command))] },
    Row { keys: "F9", help: "端末の計測値", binds: &[(F(9), Do::Ui(Ui::Diag))] },
    Row { keys: "Esc", help: "停止。やり直し・設定・タイトル・終了", binds: &[(Esc, Do::Ui(Ui::Pause))] },
];
pub fn find(rows: &'static [Row], k: KeyCode) -> Option<Do> { rows.iter().flat_map(|r| r.binds).find(|b| b.0 == k).map(|b| b.1) }

#[cfg(test)]
mod tests {
    use super::*;
    /// 1つのキーに2つの操作が割り当たっていない
    #[test]
    fn no_key_is_bound_twice() {
        for rows in [DRIVE, DOWN] {
            let v: Vec<KeyCode> = rows.iter().flat_map(|r| r.binds).map(|b| b.0).collect();
            for (i, k) in v.iter().enumerate() { assert!(!v[..i].contains(k), "{k:?}"); }
            assert!(rows.iter().all(|r| !r.binds.is_empty() && !r.help.is_empty()));
        }
    }
}
