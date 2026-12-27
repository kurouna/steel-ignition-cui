//! 利用者の設定と記録。1行1項目の文字で残し、読めない行も捨てない。
use crate::{contract::Contract, random, recorder::Recorder, replay::Parked, run::Run, score};

pub const HEAD: &str = "steel-ignition";
/// ファイルの形式の版
pub const FORMAT: u32 = 2;
/// ランダム任務の記録と、契約の記録を残す数
const RANDOMS: usize = 40;
const CONTRACTS: usize = 5;
/// 途中で止めた任務を覚えておく数
const PARKS: usize = 8;

/// 任務ごとの最高得点。parts は 帰還, 残り時間, 収支, 転倒
#[derive(Clone, Debug, PartialEq)]
pub struct Score { pub id: String, pub points: i32, pub parts: [i32; 4], pub time: f64, pub clean: bool }
/// 任務と区分ごとの最短時間。splits は道のりの 1/4, 2/4, 3/4 の通過時刻
#[derive(Clone, Debug, PartialEq)]
pub struct Best { pub id: String, pub clean: bool, pub time: f64, pub splits: [f64; 3] }
#[derive(Clone, Debug, PartialEq)]
pub struct Tour { pub id: String, pub points: i32, pub homes: usize, pub money: i32, pub route: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    /// 利用者が選んだ言語。空なら OS に合わせる
    pub lang: String,
    pub trained: bool,
    /// 「次の一手」を出さない / 音を出さない
    pub quiet: bool,
    pub mute: bool,
    /// 手に入れた称号
    pub feats: Vec<String>,
    /// 進行中の契約と、この起動中にそれを触ったか
    pub ongoing: Option<Contract>,
    pub held: bool,
    /// 途中で止めた任務。新しい物ほど後ろ。touched は、この起動中に触った鍵
    pub parked: Vec<Parked>,
    pub touched: Vec<String>,
    pub scores: Vec<Score>,
    pub runs: Vec<Best>,
    pub tours: Vec<Tour>,
    /// 意味の分からない行。規則の版が違う記録もここに残り、書き戻す
    pub rest: Vec<String>,
}
/// 今回の結果が、どの記録を塗り替えたか
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fresh { pub score: bool, pub time: bool }

fn nums(f: &[&str]) -> Option<Vec<f64>> { f.iter().map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite())).collect() }
/// 記録に付ける規則の版。ランダム任務は、抽選の版が違っても別の記録になる
fn ver(id: &str) -> String { if id.starts_with('#') { format!("r{}.{}", score::RULES, random::DRAWS) } else { format!("r{}", score::RULES) } }

impl Profile {
    /// 文字から読む。壊れた行は rest に残し、他の行は生かす
    pub fn parse(s: &str) -> Profile {
        let mut v = Profile::default();
        for l in s.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim().is_empty()) {
            if l.starts_with(HEAD) { continue; }
            if v.line(l).is_none() { v.rest.push(l.to_string()); }
        }
        v
    }
    fn line(&mut self, l: &str) -> Option<()> {
        let (k, x) = l.split_once('=')?;
        let f: Vec<&str> = x.trim().split(',').collect();
        let same = f.len() > 1 && f[0] == ver(f[1]);
        match k {
            "lang" => self.lang = x.trim().into(),
            "trained" => self.trained = x.trim() == "1",
            "quiet" => self.quiet = x.trim() == "1",
            "mute" => self.mute = x.trim() == "1",
            "feat" => { let s = x.trim().to_string(); if !s.is_empty() && !self.feats.contains(&s) { self.feats.push(s); } }
            "ongoing" if same => self.ongoing = Some(Contract::parse(f[1], &f[2..])?),
            "parked" => { let p = Parked::parse(x.trim())?; self.parked.retain(|q| q.key != p.key); self.parked.push(p); }
            "score" if same && f.len() == 9 => {
                let n = nums(&f[2..])?;
                self.keep_score(Score { id: f[1].into(), points: n[0] as i32, parts: [n[1] as i32, n[2] as i32, n[3] as i32, n[4] as i32], time: n[5], clean: n[6] == 1.0 });
            }
            "run" if same && f.len() == 7 => {
                let n = nums(&f[2..])?;
                if n.iter().any(|v| *v < 0.0) { return None; }
                self.keep_time(Best { id: f[1].into(), clean: n[0] == 1.0, time: n[1], splits: [n[2], n[3], n[4]] });
            }
            "contract" if same && f.len() == 6 => {
                let n = nums(&f[2..5])?;
                self.keep_tour(Tour { id: f[1].into(), points: n[0] as i32, homes: n[1].clamp(0.0, 9.0) as usize, money: n[2] as i32, route: f[5].into() });
            }
            _ => return None,
        }
        Some(())
    }
    pub fn text(&self) -> String {
        let mut s = format!("{HEAD} {FORMAT}\nlang={}\ntrained={}\nquiet={}\nmute={}\n", self.lang, self.trained as u8, self.quiet as u8, self.mute as u8);
        for q in &self.feats { s += &format!("feat={q}\n"); }
        if let Some(c) = &self.ongoing { s += &format!("ongoing={},{},{}\n", ver(c.def.id), c.def.id, c.text()); }
        for p in &self.parked { s += &format!("parked={}\n", p.text()); }
        for r in &self.scores { let p = r.parts; s += &format!("score={},{},{},{},{},{},{},{:.2},{}\n", ver(&r.id), r.id, r.points, p[0], p[1], p[2], p[3], r.time, r.clean as u8); }
        for r in &self.runs { s += &format!("run={},{},{},{:.2},{:.2},{:.2},{:.2}\n", ver(&r.id), r.id, r.clean as u8, r.time, r.splits[0], r.splits[1], r.splits[2]); }
        for r in &self.tours { s += &format!("contract={},{},{},{},{},{}\n", ver(&r.id), r.id, r.points, r.homes, r.money, r.route); }
        for l in &self.rest { s += l; s.push('\n'); }
        s
    }
    pub fn score(&self, id: &str) -> Option<&Score> { self.scores.iter().find(|r| r.id == id) }
    pub fn best(&self, id: &str, clean: bool) -> Option<&Best> { self.runs.iter().find(|r| r.id == id && r.clean == clean) }
    /// 固定任務かランダム任務の最高
    pub fn top(&self, random: bool) -> Option<&Score> { self.scores.iter().filter(|r| r.id.starts_with('#') == random).max_by_key(|r| r.points) }
    fn keep_score(&mut self, n: Score) -> bool {
        if self.score(&n.id).is_some_and(|r| r.points >= n.points) { return false; }
        self.scores.retain(|r| r.id != n.id);
        self.scores.push(n);
        trim(&mut self.scores, |r| r.id.starts_with('#'));
        true
    }
    fn keep_time(&mut self, n: Best) -> bool {
        if self.best(&n.id, n.clean).is_some_and(|r| r.time <= n.time) { return false; }
        self.runs.retain(|r| !(r.id == n.id && r.clean == n.clean));
        self.runs.push(n);
        trim(&mut self.runs, |r| r.id.starts_with('#'));
        true
    }
    fn keep_tour(&mut self, n: Tour) -> bool {
        let id = n.id.clone();
        let top = self.tours.iter().filter(|t| t.id == id).all(|t| n.points > t.points);
        self.tours.push(n);
        self.tours.sort_by_key(|t| -t.points);
        // 契約ごとに上位だけを残す
        let mut k = 0;
        self.tours.retain(|t| { k += (t.id == id) as usize; t.id != id || k <= CONTRACTS });
        top
    }
    fn touch(&mut self, key: &str) { if !self.touched.iter().any(|k| k == key) { self.touched.push(key.into()); } }
    /// 途中の1本を覚える。同じ任務の古い物と入れ替える
    pub fn park(&mut self, p: Parked) { self.unpark(&p.key.clone()); self.parked.push(p); if self.parked.len() > PARKS { let k = self.parked.remove(0).key; self.touch(&k); } }
    pub fn unpark(&mut self, key: &str) { self.touch(key); self.parked.retain(|q| q.key != key); }
    pub fn parked(&self, key: &str) -> Option<&Parked> { self.parked.iter().find(|q| q.key == key) }
    /// 書かれている途中の任務に合わせる。この起動で触った物だけは、手元を優先する
    pub fn sync(&mut self, o: Vec<Parked>) {
        let mine = |t: &[String], k: &str| t.iter().any(|q| q == k);
        let ours: Vec<Parked> = std::mem::take(&mut self.parked).into_iter().filter(|p| mine(&self.touched, &p.key)).collect();
        self.parked = o.into_iter().filter(|p| !mine(&self.touched, &p.key)).chain(ours).collect();
    }
    /// 書き終えた。ここから先は、書かれている方を尊重する
    pub fn settled(&mut self) { self.held = false; self.touched.clear(); }
    /// 別の所で書かれた記録を合わせる。同時に2つ遊んでも、良い方が残る
    pub fn merge(&mut self, o: Profile) {
        self.trained |= o.trained;
        for q in o.feats { if !self.feats.contains(&q) { self.feats.push(q); } }
        // この起動で契約を触っていなければ、書かれている続きを尊重する
        if !self.held { self.ongoing = o.ongoing; }
        self.sync(o.parked);
        for r in o.scores { self.keep_score(r); }
        for r in o.runs { self.keep_time(r); }
        for r in o.tours { if !self.tours.contains(&r) { self.keep_tour(r); } }
        for l in o.rest { if !self.rest.contains(&l) { self.rest.push(l); } }
    }
    /// 任務の結果を残す。契約の途中の1本は、条件が違うので残さない
    pub fn record(&mut self, r: &Run) -> Fresh {
        if r.calm || !r.won() { return Fresh::default(); }
        let id = r.m.id.to_string();
        let s = [0, 1, 2].map(|i| r.splits[i].unwrap_or(r.clock));
        Fresh { score: self.keep_score(Score { id: id.clone(), points: score::points(r, false), parts: score::parts(r, false), time: r.clock, clean: score::clean(r) }), time: self.keep_time(Best { id, clean: score::clean(r), time: r.clock, splits: s }) }
    }
    /// 称号を残し、新しく手に入れた物だけを返す
    pub fn earn(&mut self, r: &Run, c: &Recorder, contract: bool) -> Vec<&'static str> { let v: Vec<_> = crate::feats::earned(r, c, contract).into_iter().filter(|q| !self.feats.iter().any(|f| f == q)).collect(); self.feats.extend(v.iter().map(|q| q.to_string())); v }
    pub fn record_tour(&mut self, c: &Contract) -> bool { self.keep_tour(Tour { id: c.def.id.into(), points: c.points(), homes: c.homes(), money: c.budget, route: c.route() }) }
}
/// 条件に合う行を、新しい RANDOMS 件だけ残す
fn trim<T>(v: &mut Vec<T>, f: impl Fn(&T) -> bool) { while v.iter().filter(|x| f(x)).count() > RANDOMS { let i = v.iter().position(&f).unwrap(); v.remove(i); } }

/// 記録の置き場所
pub trait Store {
    fn load(&mut self) -> Profile;
    /// 書けなければ、利用者に見せる理由を返す
    fn save(&mut self, p: &Profile) -> Result<(), &'static str>;
    /// 読んだ時に起きていた、利用者に知らせるべきこと
    fn trouble(&self) -> Option<&'static str> { None }
}
/// 残さない。試験・撮影・実演で使う
#[derive(Default)]
pub struct Memory(pub Profile);
impl Store for Memory { fn load(&mut self) -> Profile { self.0.clone() } fn save(&mut self, p: &Profile) -> Result<(), &'static str> { self.0 = p.clone(); Ok(()) } }
