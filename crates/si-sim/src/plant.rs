//! 電力・熱・油圧。集中定数の一次系。
#[derive(Clone, Debug)]
pub struct Plant {
    pub demand: f64, pub supply: f64, pub battery: f64, // kW, kW, MJ
    pub legs_kw: f64, pub sensor_kw: f64, pub cool_kw: f64, pub turret_kw: f64,
    pub oil: f64, pub knee: [f64; 2], pub engine: f64, pub barrel: f64, // ℃
    pub press: [f64; 2], pub reservoir: [f64; 2], pub leak: [f64; 2], pub isolated: [bool; 2], // MPa, %, L/s
    pub radiator: bool, pub bus: [bool; 4],
    /// ライト, 能動スキャン, 主砲の駆動。切れば電力が浮く
    pub lights: bool, pub active: bool, pub gun: bool,
    /// 浮いた電力を脚の油圧ポンプへ回すか
    pub boost: bool,
    /// 燃料 [t]。燃費はゲーム用に縮めてある(実機の約70倍で減る)
    pub fuel: f64,
    /// 脚のポンプの回し方。消費電力と発熱に掛かる
    pub pump: f64,
}
pub const SUPPLY_MAX: f64 = 1200.0;
pub const BATTERY_MAX: f64 = 60.0;
pub const OIL_MAX: f64 = 120.0;
pub const FUEL_MAX: f64 = 2.0;
pub const BURN: f64 = 0.006 / 1000.0; // t/s/kW
impl Default for Plant {
    fn default() -> Self {
        Plant { demand: 200.0, supply: 420.0, battery: 41.0, legs_kw: 0.0, sensor_kw: 35.0, cool_kw: 60.0, turret_kw: 20.0, oil: 78.0, knee: [74.0, 76.0],
            engine: 560.0, barrel: 48.0, press: [34.1, 33.8], reservoir: [96.0, 94.0], leak: [0.0; 2], isolated: [false; 2], radiator: true, bus: [true; 4],
            lights: true, active: true, gun: true, boost: false, fuel: FUEL_MAX, pump: 1.0 }
    }
}
/// 作動油がこれより冷たいと、粘って脚が鈍い [℃]
pub const OIL_WARM: f64 = 45.0;
impl Plant {
    /// 暖機していない状態にする
    pub fn chill(&mut self) { (self.oil, self.knee, self.engine) = (12.0, [12.0; 2], 300.0); }
    /// 冷えた油で落ちた後の力の割合。歩けば油は暖まる
    pub fn thin(&self) -> f64 { (1.0 - (OIL_WARM - self.oil) * 0.009).clamp(0.70, 1.0) }
    /// 冷えて粘った油で、弁の応答が何倍遅れるか
    pub fn thick(&self) -> f64 { (1.0 + (OIL_WARM - self.oil) * 0.015).clamp(1.0, 1.6) }
    /// 脚が出せる力の割合。油圧が下がるか、膝が過熱すると落ちる(左脚=A系, 右脚=B系)
    pub fn strength(&self, k: usize) -> f64 {
        // 遮断した側の脚は、もう一方の系から細い管で補給する
        let p = if self.isolated[k] { if self.press[1 - k] > 20.0 { 0.85 } else { 0.45 } } else { (0.45 + 0.55 * self.press[k] / 25.0).clamp(0.45, 1.0) };
        let h = (1.0 - (self.knee[k] - 120.0) * 0.008).clamp(0.70, 1.0);
        // 燃料もバッテリーも尽きるとポンプが回らない
        let b = if self.battery <= 0.0 { 0.55 } else if self.boost { 1.0 + self.freed() / 900.0 } else { 1.0 };
        p * h * b * self.thin()
    }
    /// いまの油量と漏れで、その系が出せる油圧の上限 [MPa]
    pub fn ceiling(&self, k: usize) -> f64 { (34.4 * (self.reservoir[k] / 45.0).min(1.0) - self.leak[k] * 3.4).max(0.0) }
    /// 切った機器から浮いた電力 [kW]
    pub fn freed(&self) -> f64 {
        let mut f = 0.0;
        if !self.lights { f += 60.0; }
        if !self.bus[2] { f += 31.0; } else if !self.active { f += 23.0; }
        if !self.bus[1] || !self.gun { f += 25.0; }
        if !self.radiator { f += 45.0; }
        f
    }
    /// speed: 実速度, work: 脚の追加の仕事(回復動作など), knee: 健全度
    pub fn step(&mut self, dt: f64, speed: f64, work: f64, knee: [f64; 2], load: f64) {
        // 移動コスト 0.4 × 重量 × 速度
        self.legs_kw = (55.0 + 0.4 * 24.0 * 9.81 * speed.abs() * load) * self.pump + work + if self.boost { self.freed() } else { 0.0 };
        self.sensor_kw = (if !self.bus[2] { 4.0 } else if self.active { 35.0 } else { 12.0 }) + if self.lights { 60.0 } else { 0.0 };
        self.cool_kw = if self.bus[3] { if self.radiator { 90.0 } else { 45.0 } } else { 0.0 };
        self.turret_kw = if self.bus[1] && self.gun { 25.0 } else { 0.0 };
        self.demand = self.legs_kw + self.sensor_kw + self.cool_kw + self.turret_kw;
        // タービンの立ち上がりは約4秒遅れ
        let want = (self.demand + (BATTERY_MAX * 0.9 - self.battery) * 6.0).clamp(150.0, SUPPLY_MAX);
        let want = if self.fuel > 0.0 { want } else { 0.0 };
        self.fuel = (self.fuel - self.supply * BURN * dt).max(0.0);
        self.supply += (want - self.supply) * dt / 4.0;
        self.battery = (self.battery + (self.supply - self.demand) * dt / 1000.0).clamp(0.0, BATTERY_MAX);
        let cool = if !self.bus[3] { 0.10 } else if self.radiator { 1.0 } else { 0.45 };
        self.oil += (self.legs_kw * 0.030 - (self.oil - 8.0) * 0.115 * cool) * dt / 7.0;
        for k in 0..2 {
            // 傷んだシリンダは同じ力を出すのに多く発熱する
            let q = self.legs_kw * 0.014 * (1.0 + 2.2 * (1.0 - knee[k]));
            self.knee[k] += (q - (self.knee[k] - self.oil) * 0.16) * dt / 7.0;
        }
        self.engine += (300.0 + self.supply * 0.56 - self.engine) * dt / 9.0;
        self.barrel += (self.oil * 0.3 + 14.0 - self.barrel) * dt / 60.0;
        for k in 0..2 {
            if self.isolated[k] { self.press[k] += (0.0 - self.press[k]) * dt / 0.8; continue; }
            self.reservoir[k] = (self.reservoir[k] - self.leak[k] * dt / 1.8).max(0.0);
            self.press[k] += (self.ceiling(k) - self.press[k]) * dt / 1.5;
        }
    }
}
