//! 効果音。波形は全部その場で合成し、音声ファイルも外部の部品も使わない。
//!
//! [`Mixer`] は時計も端末も知らない純粋な計算で、同じ指示なら同じ波形になる。録画はこれを直接使う。
//! 実際に鳴らすのは [`Speaker`] で、鳴らせない環境では `open` が None を返す。

/// 1秒あたりの標本数。左右2系統
pub const RATE: u32 = 48_000;

mod mixer;
// 鳴らす口の無い OS では、中身を使わない
#[cfg_attr(not(any(windows, target_os = "linux", test)), allow(dead_code))]
mod speaker;
mod synth;
pub use mixer::Mixer;
pub use speaker::Speaker;

/// 1回だけ鳴る音
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Cue {
    /// 足が着いた。0 左, 1 右
    Step(u8),
    /// 主砲 120mm / 75mm、機関砲、スモーク弾
    Gun120, Gun75, Burst, Smoke,
    /// 敵の弾が当たった / 外れた
    Struck, NearMiss,
    /// 敵の部位を壊した / 敵を止めた
    Broke, Kill,
    /// 狙われている間、残り時間に合わせて繰り返す短い警告
    Lock,
    /// 転倒率が危険になった
    Danger,
    /// 倒れた / 起き上がった
    Fall, Stand,
    /// 途中の出来事(漏れ・突風など)の警告 / 注意の一声
    Alarm, Caution,
    /// 速度段を上げた / 下げた、踏ん張った
    GearUp, GearDown, Brace,
    /// 機器の入 / 切、強スキャン、投棄、荷物を抱えた
    On, Off, Ping, Drop, Grab,
    /// 好判断・照準を外した / 道のりの区間を通過
    Cheer, Split,
    /// 期限の最後の10秒、1秒ごと
    Tick,
    /// 回収船に着いた / 帰還 / 未帰還
    Arrive, Win, Lose,
    /// 画面: 動かす / 決める / 断られた / 起動の1手順
    Move, Select, Refuse, Boot,
    /// 検証画面: 得点が積まれる1段 / 評価が決まる / 新しい称号
    Tally, Rank, Medal,
}
impl Cue {
    pub const ALL: &'static [Cue] = &[Cue::Step(0), Cue::Step(1), Cue::Gun120, Cue::Gun75, Cue::Burst, Cue::Smoke, Cue::Struck, Cue::NearMiss, Cue::Broke, Cue::Kill, Cue::Lock, Cue::Danger, Cue::Fall, Cue::Stand, Cue::Alarm, Cue::Caution,
        Cue::GearUp, Cue::GearDown, Cue::Brace, Cue::On, Cue::Off, Cue::Ping, Cue::Drop, Cue::Grab, Cue::Cheer, Cue::Split, Cue::Tick, Cue::Arrive, Cue::Win, Cue::Lose, Cue::Move, Cue::Select, Cue::Refuse, Cue::Boot, Cue::Tally, Cue::Rank, Cue::Medal];
    /// 鳴り終わるまでの長さ [秒]
    pub fn secs(self) -> f32 { synth::spec(self).0 }
}

/// 鳴り続ける音の強さ。どれも 0..1
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bed {
    /// 主機の唸り(電力の負荷) / 脚の油圧(歩く速さ) / 風(突風の強さ)
    pub engine: f32, pub servo: f32, pub wind: f32,
}
