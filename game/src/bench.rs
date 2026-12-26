//! 整備と修理の画面で使う、転倒率の下見。条件を変えたら、届いた順に数字が埋まる。
use si_game::forecast::*;
use si_sim::foresight::Fan;

pub struct Bench { asks: Vec<Ask>, pub got: Vec<Option<Fan>>, next: usize, gen: u32, o: Box<dyn Oracle> }
impl Bench {
    pub fn new(o: Box<dyn Oracle>) -> Bench { Bench { asks: vec![], got: vec![], next: 0, gen: 0, o } }
    /// 調べる条件を入れ替える。前の条件の答えは残さない
    pub fn set(&mut self, asks: Vec<Ask>) { self.gen += 1; self.next = 0; self.got = asks.iter().map(|_| None).collect(); self.asks = asks; }
    pub fn turn(&mut self) {
        while let Some(a) = self.o.poll() { if a.ask.gen == self.gen { if let What::Hangar(i) = a.ask.what { if let Some(q) = self.got.get_mut(i) { *q = Some(a.fan); } } } }
        if self.o.ready() { if let Some(a) = self.asks.get(self.next) { self.o.post(Ask { what: What::Hangar(self.next), gen: self.gen, ..*a }); self.next += 1; } }
    }
    pub fn p(&self, i: usize) -> Option<f64> { self.got.get(i)?.as_ref().map(|f| f.p()) }
    pub fn fan(&self, i: usize) -> Option<&Fan> { self.got.get(i)?.as_ref() }
    pub fn done(&self) -> bool { self.got.iter().all(|g| g.is_some()) }
}
