//! 任務ごとの条件。ここの数字だけを変えて、得な手が入れ替わるようにする。
#[derive(Clone, Copy, Debug)]
pub struct Mission {
    pub code: &'static str,
    pub name: &'static str,
    /// 何が厳しい任務か(1行)
    pub hint: &'static str,
    /// 期限 [秒] と、艀までの距離 [m]
    pub tide: f64,
    pub dist: f64,
    pub gust: f64,
    pub mu: f64,
    /// 測距が霧で戻らない割合
    pub fog: f64,
    /// これより重いと床がたわみ、足場が乱れる [t]。0 なら制限なし
    pub deck: f64,
    /// 敵の数と、行く手を塞いでいるか
    pub foes: u32,
    pub ahead: bool,
    /// 敵の再装填 [秒] と、隠れても残る見つかりやすさ
    pub reload: f64,
    pub seen: f64,
    pub fuel: f64,
    /// 残っている発煙弾
    pub smoke: u32,
    /// ランダム任務の番号と、その中の候補番号。固定の任務は 0
    pub seed: u32,
    pub draw: u32,
}
pub const MISSIONS: [Mission; 4] = [
    Mission { code: "MSN01", name: "灰浜第三埠頭", hint: "潮が早い。急ぎたいが、膝がもたない", tide: 55.0, dist: 130.0, gust: 0.30, mu: 0.45, fog: 0.0, deck: 0.0, foes: 1, ahead: false, reload: 24.0, seen: 0.0, fuel: 0.8, smoke: 2, seed: 0, draw: 0 },
    Mission { code: "MSN04", name: "霧の操車場", hint: "時間はある。見つかれば、必ず撃たれる", tide: 170.0, dist: 130.0, gust: 0.15, mu: 0.45, fog: 0.55, deck: 0.0, foes: 1, ahead: false, reload: 7.0, seen: 0.20, fuel: 0.8, smoke: 1, seed: 0, draw: 0 },
    Mission { code: "MSN07", name: "強風の高架", hint: "床は23tまで。敵はいない。重さと風が敵だ", tide: 45.0, dist: 130.0, gust: 0.36, mu: 0.50, fog: 0.0, deck: 23.0, foes: 0, ahead: false, reload: 99.0, seen: 0.0, fuel: 0.9, smoke: 3, seed: 0, draw: 0 },
    Mission { code: "MSN10", name: "封鎖線の突破", hint: "番犬が道を塞ぐ。隠れても近づけば見つかる", tide: 85.0, dist: 150.0, gust: 0.15, mu: 0.48, fog: 0.0, deck: 0.0, foes: 1, ahead: true, reload: 8.0, seen: 0.42, fuel: 1.2, smoke: 1, seed: 0, draw: 0 },
];

/// 帰路の途中で起きること。出発時の作戦が裏目に出る瞬間を作る
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Incident { LeakA, Gyro, Squall, Ambush, Shift }
/// 地面の区画。踏むと足場が変わる
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ground { Mud, Rubble, Weak }
#[derive(Clone, Copy, Debug)]
pub struct Zone { pub lo: [f64; 2], pub hi: [f64; 2], pub kind: Ground }
/// 弱い床が支えられる重さ [t]
pub const WEAK_T: f64 = 23.0;
impl Zone {
    pub fn has(&self, p: [f64; 2]) -> bool { p[0] > self.lo[0] && p[0] < self.hi[0] && p[1] > self.lo[1] && p[1] < self.hi[1] }
    pub fn name(&self) -> &'static str { match self.kind { Ground::Mud => "泥", Ground::Rubble => "瓦礫", Ground::Weak => "弱い床 23t" } }
}

impl Mission {
    pub fn label(&self) -> String { if self.seed > 0 { format!("#{:05}", self.seed) } else { self.code.into() } }
    fn rng(&self, k: u64) -> si_sim::Rng { let mut r = si_sim::Rng::new(self.seed as u64 * 7919 + self.draw as u64 * 104_729 + k); for _ in 0..4 { r.u(); } r }
    /// 番号 seed の draw 番目の候補
    pub fn random(seed: u32, draw: u32) -> Mission {
        let mut m = Mission { code: "RND", name: "未知の区画", hint: "", tide: 0.0, dist: 0.0, gust: 0.0, mu: 0.0, fog: 0.0, deck: 0.0, foes: 0, ahead: false, reload: 0.0, seen: 0.0, fuel: 0.0, smoke: 0, seed, draw };
        let mut r = m.rng(1);
        let mut u = |a: f64, b: f64| a + (b - a) * r.u();
        // まず「何が厳しいか」を1つ選び、残りは控えめにする。全部が中くらいだと、どの番号も同じ味になる
        let theme = u(0.0, 4.0) as usize;
        m.dist = u(100.0, 160.0).round();
        m.gust = u(0.10, 0.28);
        m.mu = u(0.40, 0.50);
        m.foes = [1, 1, 2][u(0.0, 3.0) as usize];
        m.reload = u(14.0, 24.0);
        m.fuel = u(0.7, 1.2);
        m.smoke = u(1.0, 4.0) as u32;
        m.tide = m.dist / u(1.9, 2.6);
        m.hint = match theme {
            0 => { m.tide = m.dist / u(2.4, 2.7); m.smoke = 3; "期限が短い" }
            1 => { m.fog = 0.55; m.seen = u(0.14, 0.20); m.reload = u(6.0, 9.0); m.smoke = 1; m.foes = u(1.0, 4.0) as u32; m.tide = m.dist / u(0.9, 1.3); "霧の中に敵がいる" }
            2 => { m.gust = u(0.33, 0.40); m.deck = u(22.0, 23.5); m.foes = u(0.0, 2.0) as u32; m.tide = m.dist / u(2.5, 2.9); "風が強く、床が弱い" }
            _ => { m.ahead = true; m.foes = 1; m.seen = u(0.38, 0.46); m.reload = u(7.0, 9.0); m.smoke = 1; m.tide = m.dist / u(1.5, 1.9); m.gust = u(0.10, 0.18); "敵が道を塞いでいる" }
        };
        m
    }
    /// 道のりのどこで何が起きるか。固定の任務では毎回同じで、覚えて詰められる
    pub fn events(&self) -> Vec<(f64, Incident)> {
        match (self.seed, self.code) {
            (0, "MSN01") => vec![(0.50, Incident::Shift)],
            (0, "MSN04") => vec![(0.55, Incident::Gyro)],
            (0, "MSN07") => vec![(0.40, Incident::Squall)],
            (0, _) => vec![(0.60, Incident::LeakA)],
            _ => {
                let mut r = self.rng(3);
                let n = 1 + (r.u() < 0.5) as usize;
                let mut v: Vec<(f64, Incident)> = vec![];
                for i in 0..n {
                    let e = [Incident::LeakA, Incident::Gyro, Incident::Squall, Incident::Ambush, Incident::Shift][(r.u() * 5.0) as usize];
                    let at = 0.28 + 0.36 * i as f64 + 0.14 * r.u();
                    if !v.iter().any(|x| x.1 == e) { v.push((at, e)); }
                }
                v
            }
        }
    }
    /// 道の途中の地面。固定の任務には無い
    pub fn zones(&self) -> Vec<Zone> {
        if self.seed == 0 { return vec![]; }
        let mut r = self.rng(2);
        let mut u = |a: f64, b: f64| a + (b - a) * r.u();
        let mut v = vec![];
        let mut y = u(18.0, 34.0);
        while y < self.dist - 24.0 {
            // 道の中央から左右どちらかに寄せて置き、よけられる側を必ず残す
            let (w, l, x) = (u(6.0, 11.0), u(8.0, 18.0), u(-6.0, 6.0));
            let kind = [Ground::Mud, Ground::Rubble, Ground::Weak][u(0.0, 3.0) as usize];
            v.push(Zone { lo: [x - w / 2.0, y], hi: [x + w / 2.0, y + l], kind });
            y += l + u(16.0, 34.0);
        }
        v
    }
}
