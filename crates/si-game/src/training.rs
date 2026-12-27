//! 操縦訓練。手順の達成を見て次へ進める。文は画面側の表にある。
use crate::{action::*, fx::Fx, mech::*, run::*, tables::STOP, text::*};
use si_sim::balance::Mode;

pub const STEPS: usize = 7;
#[derive(Clone, Default, Debug)]
pub struct Training { pub step: usize, seen: bool, shots: u32, falls: u32 }
impl Training {
    pub fn finished(&self) -> bool { self.step + 1 >= STEPS }
    /// 手順 n を始める。必要な状況をこちらで作る
    pub fn enter(&mut self, r: &mut Run, n: usize) {
        *self = Training { step: n.min(STEPS - 1), seen: false, shots: r.used[0] + r.used[1], falls: r.falls };
        let mut to = |k: usize| { if r.down() { r.stand(); } r.brace = false; r.gear = k; };
        match n {
            2 => { to(3); r.fx(&Fx::Knee { side: Side::R, add: -1.0, lim: 0.72 }); r.say("OPS", Lv::Radio, "訓練用に右膝を弱くした。速歩から上は危ない"); }
            3 => to(STOP),
            4 => { to(3); let _ = r.apply(Action::Set(Switch::Lights, true)); }
            5 => { to(STOP); r.push(150e3); r.say("OPS", Lv::Radio, "横から押して倒した。起こしてみろ"); }
            _ => {}
        }
    }
    /// 達成を見る。risk はいまの転倒率。進んだら真
    pub fn watch(&mut self, r: &mut Run, risk: Option<f64>) -> bool {
        let v = r.mech.st.speed().abs();
        // 訓練中の転倒は数えない。ただし最後の手順では自分で起こす
        if r.down() && self.step < 5 { r.stand(); r.mech.wear.gyro = GYROS; r.falls = 0; self.falls = 0; self.seen = false; r.gear = if self.step == 3 { STOP } else { 3 }; }
        let done = match self.step {
            0 => r.gear >= 3 && v > 2.2,
            1 => v < 0.35 && r.mech.st.mode != Mode::Walk && r.mech.st.steps > 0,
            2 => { self.seen |= risk.is_some_and(|p| p > 0.5); self.seen && risk.is_some_and(|p| p < 0.05) && r.gear <= 3 }
            // 踏ん張って撃つまで繰り返す
            3 => { let n = r.used[0] + r.used[1]; let ok = n > self.shots && r.mech.st.mode == Mode::Brace && r.mech.st.stall == 0.0; self.shots = n; ok }
            4 => !r.mech.plant.lights,
            5 => r.falls > self.falls && !r.down(),
            _ => false,
        };
        if done { self.enter(r, self.step + 1); }
        done
    }
}
