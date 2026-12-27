//! シミュレーション核。同じ種と同じ入力なら同じ結果になる。
pub mod balance;
pub mod exact;
pub mod foresight;
pub mod lidar;
pub mod plant;

/// 決定論の擬似乱数 (xorshift64*)
#[derive(Clone, Debug)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1) }
    pub fn u(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// 標準正規分布(12個の一様乱数の和で近似)
    pub fn n(&mut self) -> f64 { (0..12).map(|_| self.u()).sum::<f64>() - 6.0 }
}
