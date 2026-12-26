//! 先読みを別の流れで解く。計算が遅れても、操作と画面は止まらない。
use si_game::forecast::*;
use std::sync::mpsc::*;

/// 1件に使える時間の目安 [ms]。超えたら通り数を減らす
const SLOW: f64 = 70.0;
const FAST: f64 = 25.0;
pub struct Thread { tx: Sender<Ask>, rx: Receiver<Answer>, busy: bool, n: usize, ms: f64 }
impl Default for Thread { fn default() -> Thread { Thread::new() } }
impl Thread {
    pub fn new() -> Thread {
        let (tx, jobs) = channel::<Ask>();
        let (done, rx) = channel();
        // Thread が捨てられると tx が閉じ、この流れも終わる
        std::thread::spawn(move || for ask in jobs {
            let t = std::time::Instant::now();
            let fan = ask.solve();
            if done.send(Answer { ask, fan, ms: t.elapsed().as_secs_f64() * 1000.0 }).is_err() { break; }
        });
        Thread { tx, rx, busy: false, n: 2048, ms: 0.0 }
    }
}
impl Oracle for Thread {
    fn ready(&self) -> bool { !self.busy }
    fn post(&mut self, a: Ask) { self.busy = self.tx.send(a).is_ok(); }
    fn poll(&mut self) -> Option<Answer> {
        match self.rx.try_recv() {
            Ok(a) => {
                self.busy = false;
                // 遅いPCでは通り数を減らし、更新の間隔を保つ。減らした数は画面に出る
                if a.ask.n >= self.n {
                    self.ms += (a.ms - self.ms) * if self.ms == 0.0 { 1.0 } else { 0.1 };
                    let n = if self.ms > SLOW && self.n > 512 { self.n / 2 } else if self.ms < FAST && self.n < 2048 { self.n * 2 } else { self.n };
                    if n != self.n { self.ms *= n as f64 / self.n as f64; self.n = n; }
                }
                Some(a)
            }
            // 計算の流れが倒れていたら、作り直して続ける
            Err(TryRecvError::Disconnected) => { *self = Thread { n: self.n, ..Thread::new() }; None }
            Err(TryRecvError::Empty) => None,
        }
    }
    fn paths(&self) -> usize { self.n }
}
#[cfg(test)]
mod tests {
    use super::*;
    use si_game::{tables::MISSIONS, Run};
    /// 別の流れで解いても、その場で解いても同じ答えになる
    #[test]
    fn thread_and_inline_agree() {
        let r = Run::new(&MISSIONS[0], 1);
        let a = ask(&r, What::Keep, 256, 0).unwrap();
        let mut t = Thread::new();
        t.post(a);
        assert!(!t.ready());
        let b = loop { if let Some(x) = t.poll() { break x; } std::thread::yield_now(); };
        assert!(t.ready());
        assert_eq!((a.solve().falls, a.solve().margin), (b.fan.falls, b.fan.margin));
    }
}
