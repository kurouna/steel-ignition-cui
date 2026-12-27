//! 場面の移り変わりとキー。端末も実時計も知らないので、試験と録画からも同じように動かせる。
use crate::{bench::Bench, command::{self, Parsed}, i18n, keys::{self, Do, Ui}, session::{Kind, Session}, sound, store};
use crossterm::event::{KeyCode::{self, *}, KeyEvent, KeyModifiers};
use si_audio::{Bed, Cue};
use si_game::{action::*, bot::Pilot, contract::*, forecast::*, mech::*, profile::*, random, replay::*, tables::*, training::STEPS};

/// タイトルの項目。任務と契約は表から並ぶ
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item { Training, Ride, Contract(usize), Daily, Full, Solo(usize), Random, Replay, Fall, Home, Setup, Quit }
/// 最初の1本に勧める任務
pub const FIRST: &str = "MSN00";
pub fn menu() -> Vec<Item> {
    let first = |k: &usize| MISSIONS[*k].id == FIRST;
    let mut v = vec![Item::Training, Item::Ride];
    v.extend((0..MISSIONS.len()).filter(first).map(Item::Solo));
    v.extend((0..CONTRACTS.len()).map(Item::Contract));
    v.extend([Item::Daily, Item::Full]);
    v.extend((0..MISSIONS.len()).filter(|k| !first(k)).map(Item::Solo));
    v.extend([Item::Random, Item::Replay, Item::Fall, Item::Home, Item::Setup, Item::Quit]);
    v
}
#[derive(Clone, Default)]
pub struct Cockpit { pub cmdline: Option<String>, pub drops: bool, pub reply: String, reply_age: f64, hist: Vec<String> }
#[derive(Clone, Default)]
pub struct Hangar { pub row: usize, pub kit: Kit }
#[derive(Clone, Default)]
pub struct Shop { pub row: usize, pub picks: Vec<usize>, pub leg: usize, /// 契約を破棄してよいか尋ねている
    pub drop: bool }
#[derive(Clone)]
pub enum Scene { Title, Hangar(Hangar), Boot(usize), Play(Cockpit), Shop(Shop), /// peek: 転倒中に覗いているだけ。戻れば続きから
    Review { peek: bool } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Overlay { None, Help, Pause { sos: bool }, Ime, /// 出発前の説明
    Brief, Setup(usize), /// リプレイコードを貼る
    Paste }
/// 設定の行。言語・音・次の一手
pub const SETUP: usize = 3;
/// 画面の好み。場面が変わっても残る
#[derive(Clone, Copy)]
pub struct Opts { pub diag: bool, pub blocks: bool, pub slow: bool, pub page: usize }
#[derive(Clone, Copy, Default)]
pub struct Meter { pub fps: f64, pub draw_ms: f64, pub sim_ms: f64, pub bytes: usize }

pub struct App {
    pub scene: Scene,
    pub menu: usize,
    pub play: Option<Session>,
    pub profile: Profile,
    store: Box<dyn Store>,
    /// ランダム任務の番号
    pub seed: u32,
    /// 今日。1970年からの日数(協定世界時)
    pub day: u32,
    /// 貼り付け中の文字と、前に貼った物が読めなかった理由
    pub paste: String,
    pub trouble: Option<&'static str>,
    /// フリーライドを、傷んだ機体と荷物で始めるか
    pub hurt: bool,
    pub opts: Opts,
    pub overlay: Overlay,
    pub notice: Option<(f64, String)>,
    /// 場面に入ってからの秒
    pub t: f64,
    pub meter: Meter,
    pub bench: Bench,
    oracle: fn() -> Box<dyn Oracle>,
    pub quit: bool,
    cues: Vec<Cue>,
    bed: Bed,
    /// 途中の1本を最後に控えてからの秒
    kept: f64,
}
/// 操縦席に入ってから、記録を終えて検証画面へ移るまでの間 [秒]
const LINGER: [f64; 2] = [2.6, 2.8];
/// 窓をいきなり閉じられても続けられるよう、途中の1本を控える間 [秒]
const KEEP: f64 = 10.0;
/// 行き先を比べる時に使う、修理画面の場面の番号
pub const WAYS: [usize; 3] = [0, 1, 3];
/// 検証画面で、得点を1項目ずつ出す間 [秒]
pub const TALLY: f64 = 0.35;

impl App {
    pub fn new(mut store: Box<dyn Store>, oracle: fn() -> Box<dyn Oracle>) -> App {
        let profile = store.load();
        // 初めての人には訓練を、次に最初の1本を、帰れた人には契約を先に勧める
        let next = |i: &Item| match i { Item::Training => !profile.trained, Item::Solo(_) => profile.scores.is_empty(), Item::Contract(_) => true, _ => false };
        // 途中の任務があれば、それを選んでおく
        let (mut at, mut seed) = (menu().iter().position(next).unwrap_or(0), 1);
        if let Some(p) = profile.parked.last() {
            let i = menu().into_iter().position(|i| match i { Item::Contract(k) => CONTRACTS[k].id == p.key, Item::Full => FULL.id == p.key, Item::Solo(k) => MISSIONS[k].id == p.key, Item::Random => p.key.starts_with('#'), _ => false });
            if let Some(i) = i { at = i; seed = p.key.trim_start_matches('#').parse().unwrap_or(1); }
        }
        let notice = store.trouble().map(|s| (8.0, s.to_string()));
        App { scene: Scene::Title, menu: at, play: None, profile, store, seed, day: 0, paste: String::new(), trouble: None, hurt: false, opts: Opts { diag: false, blocks: false, slow: true, page: 0 }, overlay: Overlay::None, notice, t: 0.0, meter: Meter::default(), bench: Bench::new(oracle()), oracle, quit: false, cues: vec![], bed: Bed::default(), kept: 0.0 }
    }
    /// 起動した時に、ランダム任務の番号を新しくする。途中のランダム任務があれば、その番号のまま待つ
    pub fn deal(&mut self, seed: u32) { if !self.profile.parked.last().is_some_and(|p| p.key.starts_with('#')) { self.seed = seed; } }
    /// 言語: 利用者が選んだもの、無ければ OS の表示言語
    pub fn pick_language(&self) { let l = &self.profile.lang; i18n::set(i18n::find(&if l.is_empty() { i18n::system_locale() } else { l.clone() })); }
    /// 溜まった音を取り出す。音を切っていれば何も鳴らない
    pub fn sounds(&mut self) -> (Vec<Cue>, Bed) { let v = std::mem::take(&mut self.cues); if self.profile.mute { (vec![], Bed::default()) } else { (v, self.bed) } }
    fn set_mute(&mut self, on: bool) -> bool { self.profile.mute = on; self.tell(if on { "音 OFF" } else { "音 ON" }); self.save() }
    fn set_quiet(&mut self, on: bool) -> bool { self.profile.quiet = on; if let Some(s) = &mut self.play { s.assist = !on; } self.tell(if on { "次の一手 OFF" } else { "次の一手 ON" }); self.save() }
    fn next_language(&mut self, by: usize) -> bool { i18n::set(i18n::current() + by); self.profile.lang = i18n::langs()[i18n::current()].code.into(); self.save() }
    pub fn tell(&mut self, s: impl Into<String>) { self.notice = Some((3.0, s.into())); }
    /// 書けなければ知らせる。ほかの知らせに隠れないよう、いつも最後に呼ぶ
    fn save(&mut self) -> bool {
        let r = self.store.save(&self.profile);
        match r { Ok(()) => self.profile.settled(), Err(s) => self.notice = Some((8.0, s.into())) }
        r.is_ok()
    }
    fn go(&mut self, s: Scene) { self.scene = s; self.t = 0.0; self.overlay = Overlay::None; }
    pub fn title(&mut self) { self.play = None; self.go(Scene::Title); }
    pub fn item(&self) -> Item { menu()[self.menu] }
    /// 時間を遅くしているか
    pub fn slowed(&self) -> bool { matches!(&self.scene, Scene::Play(c) if c.drops || c.cmdline.is_some() && self.opts.slow) }
    /// 重ね表示を閉じる。まだ出発していなければ、説明へ戻る
    fn resume(&mut self) { self.overlay = if matches!(self.scene, Scene::Play(_)) && self.play.as_ref().is_some_and(|s| !s.launched) { Overlay::Brief } else { Overlay::None }; }
    /// 操縦席に着く。まず説明を出し、読み終わるまで時間を止めておく
    fn board(&mut self) { if let Some(s) = &mut self.play { s.launched = !matches!(s.kind, Kind::Solo | Kind::Contract); } self.go(Scene::Play(Cockpit::default())); self.resume(); }
    fn launch(&mut self) {
        let Some(s) = &mut self.play else { return };
        s.launched = true;
        self.overlay = Overlay::None;
        if s.contract() { self.profile.held = true; if let Some(c) = &mut self.profile.ongoing { c.depart(); } self.save(); }
    }
    /// いま遊んでいる1本の鍵。続きを残せない物は None
    fn key_of(&self) -> Option<String> {
        let s = self.play.as_ref()?;
        match s.kind { Kind::Solo => Some(s.run.m.id.to_string()), Kind::Contract => self.profile.ongoing.as_ref().map(|c| c.def.id.to_string()), _ => None }
    }
    /// 抜けても、同じ所から続けられるか
    pub fn can_park(&self) -> bool { self.play.as_ref().is_some_and(|s| s.launched && !s.run.over()) && self.key_of().is_some() }
    /// 途中の1本を控えて書く。始めたばかりの単発は、残すほどの続きが無い
    fn park(&mut self) -> bool {
        self.kept = 0.0;
        if !self.can_park() { return false; }
        let (Some(k), Some(s)) = (self.key_of(), &self.play) else { return false };
        if s.kind == Kind::Solo && s.run.t < 3.0 { return false; }
        let Some(p) = Parked::of(&k, s.day.clone(), &s.run, s.kit, s.seed, &s.tape, s.ticks) else { return false };
        self.profile.park(p);
        true
    }
    /// 止める。閉じられてもよいよう、ここまでを控える
    fn hold(&mut self) { self.overlay = Overlay::Pause { sos: false }; if self.park() { self.save(); } }
    /// 控えた所から続ける。動き出す前に、一度止めて見せる
    fn unpark(&mut self, key: &str) -> bool {
        let Some(p) = self.profile.parked(key).cloned() else { return false };
        let deal = self.profile.ongoing.as_ref().filter(|c| c.def.id == key);
        let (kind, m) = match deal { Some(c) => (Kind::Contract, c.options().iter().position(|o| *o == p.run.id).and_then(|i| c.mission(i))), None => (Kind::Solo, p.run.mission()) };
        if let Some(m) = m {
            let mut s = Session::new(kind, &m, p.run.kit, p.run.seed, &self.profile, (self.oracle)());
            if s.restore(&p) { self.play = Some(s); self.go(Scene::Play(Cockpit::default())); self.overlay = Overlay::Pause { sos: false }; self.kept = 0.0; return true; }
        }
        self.profile.unpark(key);
        self.notice = Some((6.0, "途中の記録を再現できなかった。最初から始める".into()));
        false
    }
    /// 記録の鍵。記録を残さない項目は None
    pub fn code(&self, i: Item) -> Option<String> { match i { Item::Full => Some(FULL.id.to_string()), Item::Solo(k) => Some(MISSIONS[k].id.to_string()), Item::Random => Some(format!("#{:05}", self.seed)), Item::Daily => Some(format!("#{:05}", daily(self.day))), _ => None } }

    // ───────── 任務の始まりと終わり ─────────

    pub fn begin(&mut self, kind: Kind, m: &Mission, kit: Option<Kit>, seed: u64) {
        self.play = Some(Session::new(kind, m, kit, seed, &self.profile, (self.oracle)()));
        self.board();
    }
    /// 固定の任務は、いつも同じ風と敵で始まる。覚えて詰められる
    pub fn solo(&mut self, m: &Mission) { self.begin(Kind::Solo, m, None, 1); }
    /// 同じ条件でもう一度。説明は飛ばす。契約の途中と例では使えない
    pub fn retry(&mut self) -> bool {
        let Some(s) = self.play.as_ref().filter(|s| matches!(s.kind, Kind::Solo | Kind::Training | Kind::Ride)) else { return false };
        let (k, m, kit, seed, day) = (s.kind, s.run.m.clone(), s.kit, s.seed, s.day.clone());
        self.begin(k, &m, kit, seed);
        if let Some(s) = &mut self.play { s.day = day; }
        self.launch();
        true
    }
    /// リプレイを再生する。記録には触れない
    pub fn watch(&mut self, p: Replay) -> bool {
        let Some(m) = p.mission() else { return false };
        self.begin(Kind::Replay, &m, p.kit, p.seed);
        if let Some(s) = &mut self.play { s.assist = false; s.script = Some(p); }
        true
    }
    /// 見終わった1本と同じ条件で、自分が飛ぶ
    fn challenge(&mut self) {
        let Some(p) = self.play.as_ref().and_then(|s| s.script.clone()) else { return };
        let Some(m) = p.mission() else { return };
        self.begin(Kind::Solo, &m, p.kit, p.seed);
        let s = (p.clock * 100.0).round() / 100.0;
        self.notice = Some((6.0, t!("目標 {0}点  TIME {1}", p.points, format!("{}:{:05.2}", (s / 60.0) as i32, s % 60.0))));
    }
    pub fn choose(&mut self, i: Item) {
        if let Some(k) = self.code(i) { if self.unpark(&k) { return; } }
        let trouble = self.notice.take();
        self.start(i);
        if self.notice.is_none() { self.notice = trouble; }
    }
    fn start(&mut self, i: Item) {
        match i {
            Item::Training => self.begin(Kind::Training, &TRAINING, None, 1),
            Item::Ride => { let m = Mission { wear: if self.hurt { Wear::HURT } else { Wear::NEW }, ..RIDE.clone() }; self.begin(Kind::Ride, &m, None, 1); }
            Item::Contract(k) => {
                // 別の窓で進んでいれば、その続きから始める
                if !self.profile.held { let p = self.store.load(); if self.store.trouble().is_none() { self.profile.ongoing = p.ongoing; self.profile.sync(p.parked); } }
                if self.profile.ongoing.as_ref().is_none_or(|c| c.def.id != CONTRACTS[k].id) { self.profile.ongoing = Some(Contract::new(&CONTRACTS[k])); }
                if self.profile.ongoing.as_ref().is_some_and(|c| c.out) && self.unpark(CONTRACTS[k].id) { return; }
                // 出撃中のまま閉じていて、続きも残っていない
                if let Some(c) = self.profile.ongoing.as_mut().filter(|c| c.out) { c.interrupt(); self.profile.held = true; self.tell(t!("前回の出撃は中断。出撃前から続ける(契約の得点 -{0})", BREAK)); self.save(); }
                let n = self.notice.take();
                self.shop();
                self.notice = n;
            }
            Item::Full => { self.go(Scene::Hangar(Hangar::default())); self.weigh(); }
            Item::Solo(k) => self.solo(&MISSIONS[k]),
            Item::Random => { let m = random::make(self.seed); self.solo(&m); }
            Item::Daily => { let m = random::make(daily(self.day)); self.solo(&m); if let Some(s) = &mut self.play { s.day = Some(date(self.day)); } }
            Item::Replay => { self.paste.clear(); self.trouble = None; self.overlay = Overlay::Paste; }
            Item::Fall => { let s = example_fall(); self.show(s); }
            Item::Home => { let s = example_home(); self.show(s); }
            Item::Setup => self.overlay = Overlay::Setup(0),
            Item::Quit => self.quit = true,
        }
    }
    fn show(&mut self, s: Session) { self.play = Some(s); self.go(Scene::Review { peek: false }); }
    /// 終わった1本を記録する。1本につき1回だけ
    fn settle(&mut self) {
        let Some(s) = self.play.as_mut().filter(|s| s.run.over() && !s.settled) else { return };
        s.settled = true;
        if let Some(k) = self.key_of() { self.profile.unpark(&k); }
        let Some(s) = self.play.as_mut() else { return };
        match s.kind {
            Kind::Solo => s.fresh = self.profile.record(&s.run),
            Kind::Contract => if let Some(mut c) = self.profile.ongoing.take() { self.profile.held = true; c.settle(&s.run); if c.over() { s.fresh.score = self.profile.record_tour(&c); } self.profile.ongoing = Some(c); },
            _ => return,
        }
        s.feats = self.profile.earn(&s.run, &s.rec, s.kind == Kind::Contract);
        self.save();
    }

    // ───────── 整備と修理 ─────────

    /// 装備を変えた時の見通し: 右膝をやられた後に、横を撃つ
    fn weigh(&mut self) {
        let Scene::Hangar(h) = &self.scene else { return };
        let mut m = Mech::new(Wear { knee: [1.0, 0.60], ..Wear::NEW }, [0.0; 2], 0.0);
        h.kit.fit(&mut m);
        let kick = if m.wear.arms[0] { GUNS[m.gun].kick } else { 0.0 };
        self.bench.set([(3.2, false), (4.0, false), (0.0, true)].map(|(v, b)| trial(What::Hangar(0), &m, 0.40, 0.40, v, b, -kick, 1024)).to_vec());
    }
    fn shop(&mut self) { self.go(Scene::Shop(Shop::default())); self.price(); }
    /// 直す前と後の、次の任務での見通し
    fn price(&mut self) {
        let (Scene::Shop(s), Some(c)) = (&self.scene, &self.profile.ongoing) else { return };
        let Some(m) = c.mission(s.leg) else { return };
        let after = si_game::score::mended(&c.wear, &s.picks);
        // 何もしない場合と、選んだ修理と調整をした場合
        let bare = Mission { tune: 0, ..m.clone() };
        let mut v: Vec<Ask> = (0..REPAIR_ROWS.len()).flat_map(|i| [walk_with(&c.wear, &bare, i, What::Hangar(0), 512), walk_with(&after, &m, i, What::Hangar(0), 512)]).collect();
        // 続けて、行ける先の全部を同じ条件で
        for o in 0..c.options().len() { if let Some(m) = c.mission(o) { v.extend(WAYS.map(|i| walk_with(&after, &m, i, What::Hangar(0), 512))); } }
        self.bench.set(v);
    }

    // ───────── 時間 ─────────

    pub fn update(&mut self, dt: f64) {
        if let Some(n) = &mut self.notice { n.0 -= dt; if n.0 <= 0.0 { self.notice = None; } }
        self.bed = Bed::default();
        // 説明を読む間に、先読みだけは始めておく
        if self.overlay == Overlay::Brief { if let Some(s) = &mut self.play { s.ahead.turn(&s.run, s.oracle.as_mut()); } }
        if self.overlay != Overlay::None { return; }
        let before = self.t;
        self.t += dt;
        let slow = self.slowed();
        match &mut self.scene {
            Scene::Play(c) => {
                // コマンド欄の返答は数秒で消す。古い返答は嘘になる
                c.reply_age += dt;
                if c.reply_age > 4.0 { c.reply.clear(); }
                let Some(s) = &mut self.play else { return };
                s.update(dt, slow);
                self.bed = sound::hear(s, dt, &mut self.cues);
                self.kept += dt;
                // 裏で控えるだけなので、書けなくても騒がない
                if self.kept > KEEP && self.park() && self.store.save(&self.profile).is_ok() { self.profile.settled(); }
                let Some(s) = &mut self.play else { return };
                if s.run.over() {
                    let done = s.after > LINGER[s.run.won() as usize];
                    self.settle();
                    if done { self.go(Scene::Review { peek: false }); }
                }
            }
            Scene::Hangar(_) | Scene::Shop(_) => self.bench.turn(),
            // 時間は進めずに、転倒の比較の残りだけを受け取る
            Scene::Review { peek } => if let Some(s) = &mut self.play {
                s.ahead.turn(&s.run, s.oracle.as_mut());
                if !*peek && s.run.won() {
                    let at = |k: f64| before < k * TALLY && self.t >= k * TALLY;
                    for k in 1..=4 { if at(k as f64) { self.cues.push(Cue::Tally); } }
                    if at(6.0) { self.cues.push(Cue::Rank); }
                    if at(9.0) && !s.feats.is_empty() { self.cues.push(Cue::Medal); }
                }
            },
            _ => {}
        }
    }

    // ───────── キー ─────────

    /// 画面の側のキーの音。何が変わったかで選ぶ
    pub fn key(&mut self, k: KeyEvent) {
        let at = |a: &App| (std::mem::discriminant(&a.scene), a.overlay, a.notice.is_some());
        let (old, live) = (at(self), matches!(self.scene, Scene::Play(_)) && self.overlay == Overlay::None);
        self.handle(k);
        let new = at(self);
        if live && new.0 == old.0 { return; }
        if new != old { self.cues.push(if new.2 && !old.2 && new.0 == old.0 && new.1 == old.1 && matches!(self.scene, Scene::Shop(_)) { Cue::Refuse } else { Cue::Select }); }
        else if matches!(k.code, Up | Down | Left | Right | Char(' ')) { self.cues.push(Cue::Move); }
        else if matches!(self.scene, Scene::Boot(_)) && k.code == Enter { self.cues.push(Cue::Boot); }
    }
    pub fn press(&mut self, c: KeyCode) { self.key(KeyEvent::new(c, KeyModifiers::NONE)); }
    pub fn blur(&mut self) { if matches!(self.scene, Scene::Play(_)) && self.overlay == Overlay::None { self.hold(); } }
    fn handle(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) { if k.code == Char('c') { if self.park() { self.save(); } self.quit = true; } return; }
        // 貼り付けには、大文字も全角も混じる
        if self.overlay == Overlay::Paste { return self.key_paste(k.code); }
        // 全角文字が届いたら日本語入力がONとみなす
        if let Char(c) = k.code { if si_render::cw(c) == 2 { self.overlay = Overlay::Ime; return; } }
        let typing = matches!(&self.scene, Scene::Play(c) if c.cmdline.is_some());
        let k = match k.code { Char(c) if !typing || self.overlay != Overlay::None => Char(c.to_ascii_lowercase()), c => c };
        if k == F(9) { self.opts.diag ^= true; return; }
        match self.overlay {
            Overlay::Help | Overlay::Ime => return self.resume(),
            Overlay::Pause { sos } => return self.pause(k, sos),
            Overlay::Setup(row) => return self.setup(k, row),
            Overlay::Paste => return,
            Overlay::Brief => match k { Enter | Char(' ') => return self.launch(), Esc => { self.overlay = Overlay::Pause { sos: false }; return; } Char('h' | 'm') => {} _ => return },
            Overlay::None => {}
        }
        if k == Char('h') && !typing { self.overlay = Overlay::Help; return; }
        if k == Char('m') && !typing { self.set_mute(!self.profile.mute); return; }
        match &self.scene {
            Scene::Play(_) => self.key_play(k),
            Scene::Review { peek: true } => if matches!(k, Esc | Enter | F(5)) { self.scene = Scene::Play(Cockpit::default()); },
            Scene::Shop(s) if s.drop => self.key_shop(k),
            _ if k == Esc => self.overlay = Overlay::Pause { sos: false },
            Scene::Title => self.key_title(k),
            Scene::Hangar(_) => self.key_hangar(k),
            Scene::Boot(_) => self.key_boot(k),
            Scene::Shop(_) => self.key_shop(k),
            Scene::Review { .. } => self.key_review(k),
        }
    }
    fn key_paste(&mut self, k: KeyCode) {
        match k {
            Esc => { self.paste.clear(); self.overlay = Overlay::None; }
            Backspace => { self.paste.pop(); }
            Char(c) if self.paste.len() < si_game::replay::MAX => { self.trouble = None; self.paste.push(c); }
            Enter => { let s = std::mem::take(&mut self.paste); match Replay::parse(&s) { Ok(p) => if !self.watch(p) { self.trouble = Some(si_game::replay::OTHER); }, Err(e) => self.trouble = Some(e) } }
            _ => {}
        }
    }
    fn pause(&mut self, k: KeyCode, sos: bool) {
        let live = matches!(self.scene, Scene::Play(_));
        match k {
            Esc => self.resume(),
            Char('q') => { if self.park() { self.save(); } self.quit = true; }
            Char('m') => { if self.park() { self.save(); } self.title(); }
            Char('o') => self.overlay = Overlay::Setup(0),
            Char('r') if live => { self.retry(); }
            // 別のキーで確定する。押しっぱなしでは出さない
            Char('u') if live && self.can_abandon() => self.overlay = Overlay::Pause { sos: true },
            Enter if sos => { self.overlay = Overlay::None; if let Some(s) = &mut self.play { let _ = s.act(Action::Abandon); } }
            _ => {}
        }
    }
    fn setup(&mut self, k: KeyCode, row: usize) {
        match k {
            Esc => self.resume(),
            Up => self.overlay = Overlay::Setup((row + SETUP - 1) % SETUP),
            Down => self.overlay = Overlay::Setup((row + 1) % SETUP),
            Left | Right | Enter | Char(' ') => {
                let ok = match row { 0 => self.next_language(if k == Left { i18n::langs().len() - 1 } else { 1 }), 1 => self.set_mute(!self.profile.mute), _ => self.set_quiet(!self.profile.quiet) };
                // 設定の画面に、いまの値がそのまま見えている
                if row > 0 && ok { self.notice = None; }
            }
            _ => {}
        }
    }
    pub fn can_abandon(&self) -> bool { self.play.as_ref().is_some_and(|s| matches!(s.kind, Kind::Solo | Kind::Contract) && !s.run.over()) }
    fn key_title(&mut self, k: KeyCode) {
        let (n, random) = (menu().len(), self.item() == Item::Random);
        match k {
            Up => self.menu = (self.menu + n - 1) % n,
            Down => self.menu = (self.menu + 1) % n,
            Left if random => self.seed = (self.seed + random::MAX - 2) % random::MAX + 1,
            Right if random => self.seed = self.seed % random::MAX + 1,
            Char('r') if random => self.seed = 1 + (self.seed.wrapping_mul(48_271).wrapping_add((self.t * 1e4) as u32)) % random::MAX,
            Left | Right if self.item() == Item::Ride => self.hurt ^= true,
            Char('l') => { self.next_language(1); }
            Char('n') => { self.set_quiet(!self.profile.quiet); }
            Enter | Char(' ') => self.choose(self.item()),
            _ => {}
        }
    }
    fn key_hangar(&mut self, k: KeyCode) {
        let Scene::Hangar(h) = &mut self.scene else { return };
        match k {
            Up => h.row = (h.row + BAYS.len() - 1) % BAYS.len(),
            Down => h.row = (h.row + 1) % BAYS.len(),
            Left => { h.kit.bays[h.row] = (h.kit.bays[h.row] + BAYS[h.row].options.len() - 1) % BAYS[h.row].options.len(); self.weigh(); }
            Right => { h.kit.bays[h.row] = (h.kit.bays[h.row] + 1) % BAYS[h.row].options.len(); self.weigh(); }
            Enter => { let kit = h.kit; self.play = Some(Session::new(Kind::Solo, &FULL, Some(kit), 1, &self.profile, (self.oracle)())); self.go(Scene::Boot(0)); }
            _ => {}
        }
    }
    fn key_boot(&mut self, k: KeyCode) {
        let Scene::Boot(n) = &mut self.scene else { return };
        match k {
            Enter | Char(' ') if *n < crate::ui::boot::STEPS.len() => *n += 1,
            Enter | Char(' ') => self.board(),
            // 暖機を省く。装備はそのままで、機体を作り直す
            Char('q') => {
                let Some(kit) = self.play.as_ref().and_then(|s| s.kit) else { return };
                self.begin(Kind::Solo, &FULL, Some(Kit { quick: true, ..kit }), 1);
            }
            Char('a') => *n = crate::ui::boot::STEPS.len(),
            _ => {}
        }
    }
    fn key_shop(&mut self, k: KeyCode) {
        let (Scene::Shop(s), Some(c)) = (&mut self.scene, &mut self.profile.ongoing) else { return };
        if c.over() { if matches!(k, Enter | Char(' ')) { self.profile.ongoing = None; self.profile.held = true; self.save(); self.title(); } return; }
        if std::mem::take(&mut s.drop) {
            if k == Enter { self.profile.ongoing = Some(Contract::new(c.def)); self.profile.held = true; self.save(); self.shop(); }
            return;
        }
        let (needs, legs) = (c.needs(), c.options().len());
        let n = if c.mended < c.legs.len() { needs.len() } else { 0 };
        match k {
            Up if n > 0 => s.row = (s.row + n - 1) % n,
            Down if n > 0 => s.row = (s.row + 1) % n,
            Left | Right => { s.leg = (s.leg + 1) % legs; self.price(); }
            Char('t') => { c.tune = (c.tune + 1) % TUNES.len(); self.price(); }
            Char('n') if !c.legs.is_empty() => s.drop = true,
            Char(' ') if n > 0 => {
                let i = needs[s.row];
                let mut p: Vec<usize> = s.picks.iter().copied().filter(|j| *j != i).collect();
                // 同じ場所の修理は、後から選んだ方に替える
                if p.len() == s.picks.len() { p.retain(|j| REPAIRS[*j].group != REPAIRS[i].group); p.push(i); }
                if si_game::score::cost(&p) > c.budget { return self.tell("修理予算が足りない"); }
                s.picks = p;
                self.price();
            }
            Enter => {
                if n > 0 && !s.picks.is_empty() { let _ = c.repair(&s.picks); }
                let Some(m) = c.mission(s.leg) else { return };
                let seed = 1 + c.legs.len() as u64;
                self.profile.held = true;
                self.save();
                self.begin(Kind::Contract, &m, None, seed);
            }
            _ => {}
        }
    }
    fn key_review(&mut self, k: KeyCode) {
        match k {
            Char('y') => { if let Some(s) = &self.play { let ok = store::copy(&s.card()); self.tell(if ok && !store::SURE { ASKED } else if ok { "結果カードをコピーした。SNSやチャットに貼れます" } else { "コピーできなかった" }); } }
            Char('p') => self.opts.page = (self.opts.page + 1) % 3,
            Char('r') => { match self.play.as_ref().and_then(|s| s.script.clone()) { Some(p) => { self.watch(p); } None => { self.retry(); } } }
            Char('t') => self.challenge(),
            Char('c') => if let Some(p) = self.play.as_ref().and_then(|s| s.replay()) { let ok = store::copy(&p.code()); self.tell(if ok && !store::SURE { ASKED } else if ok { "リプレイコードをコピーした。タイトルの「リプレイを見る」に貼ると再生される" } else { "コピーできなかった" }); },
            Enter | Char(' ') => if self.play.as_ref().is_some_and(|s| s.contract()) && self.profile.ongoing.is_some() { self.play = None; self.shop(); } else { self.title(); },
            _ => {}
        }
    }
    fn key_play(&mut self, k: KeyCode) {
        let (Scene::Play(c), Some(s)) = (&mut self.scene, &mut self.play) else { return };
        if s.run.over() { return; }
        // 再生中は見るだけ。速さと計器だけを変えられる
        if s.kind == Kind::Replay {
            match k {
                Right => s.speed = (s.speed * 2.0).min(8.0),
                Left => s.speed = (s.speed / 2.0).max(0.5),
                Char('p') => self.opts.page = (self.opts.page + 1) % 3,
                Char('g') => self.opts.blocks ^= true,
                Esc => self.overlay = Overlay::Pause { sos: false },
                _ => {}
            }
            return;
        }
        if let Some(mut line) = c.cmdline.take() {
            match k {
                Esc => return,
                Enter => {
                    let r = match command::parse(&line, &s.run) { Parsed::Act(a) => command::reply(s.act(a)), Parsed::Say(m) => i18n::tr(&m).to_string(), Parsed::Slow(on) => { self.opts.slow = on; t!("コマンド入力中の減速 {0}", (if on { "あり" } else { "なし" })) } };
                    (c.reply, c.reply_age) = (r, 0.0);
                    if !line.trim().is_empty() { c.hist.push(line); }
                    return;
                }
                Backspace => { line.pop(); }
                Tab => if let Some(w) = command::complete(&line).first() { line = w.to_string(); },
                Up => if let Some(w) = c.hist.last() { line = w.clone(); },
                Char(ch) if ch.is_ascii() && line.len() < 40 => line.push(ch),
                _ => {}
            }
            c.cmdline = Some(line);
            return;
        }
        if std::mem::take(&mut c.drops) {
            if let Char(d @ '1'..='9') = k { (c.reply, c.reply_age) = (command::reply(s.act(Action::Drop(d as usize - '1' as usize))), 0.0); }
            return;
        }
        if let Some(t) = &mut s.training {
            if k == Char('n') && !t.finished() { let n = t.step + 1; t.enter(&mut s.run, n); s.ahead.reset(); return; }
            if t.finished() && matches!(k, Enter | Char(' ')) {
                // 覚えた手順のまま、最初の1本へ進む
                self.profile.trained = true;
                self.save();
                let k = MISSIONS.iter().position(|m| m.id == FIRST).unwrap();
                self.menu = menu().iter().position(|i| *i == Item::Solo(k)).unwrap();
                return self.solo(&MISSIONS[k]);
            }
        }
        match keys::find(if s.run.down() { keys::DOWN } else { keys::DRIVE }, k) {
            Some(Do::Act(f)) => { let a = f(&s.run); if let Err(m) = s.press(a) { (c.reply, c.reply_age) = (i18n::say(&m), 0.0); self.cues.push(Cue::Refuse); } }
            Some(Do::Ui(u)) => match u {
                Ui::Drops => { c.drops = true; let n = s.oracle.paths(); s.ahead.compare_drops(&s.run, n); }
                Ui::Command => c.cmdline = Some(String::new()),
                Ui::Page => self.opts.page = (self.opts.page + 1) % 3,
                Ui::Coach => { self.set_quiet(!self.profile.quiet); }
                Ui::Blocks => self.opts.blocks ^= true,
                Ui::Pause => self.hold(),
                Ui::Peek => self.scene = Scene::Review { peek: true },
                _ => {}
            },
            None => {}
        }
    }
    /// 訓練の何段目か。訓練でなければ None
    pub fn lesson(&self) -> Option<usize> { self.play.as_ref().filter(|_| matches!(self.scene, Scene::Play(_)))?.training.as_ref().map(|t| t.step.min(STEPS - 1)) }
}

const ASKED: &str = "コピーを端末に頼んだ。貼れない時は、端末の設定で OSC 52 を許可する";
/// 1970年からの日数。世界中で同じ時に日付が変わるよう、協定世界時で数える
pub fn today() -> u32 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as u32 }
/// その日の番号。日付だけで決まるので、同じ日なら誰でも同じ任務になる
pub fn daily(day: u32) -> u32 { 1 + day.wrapping_mul(48_271) % random::MAX }
/// 日数を年月日にする
pub fn date(day: u32) -> String {
    // 3月始まりの年で数えると、うるう日が年の終わりに来る
    let z = day as i64 + 719_468;
    let (era, d) = (z / 146_097, z % 146_097);
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let n = d - (365 * y + y / 4 - y / 100);
    let m = (5 * n + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    format!("{:04}-{:02}-{:02}", y + era * 400 + (month <= 2) as i64, month, n - (153 * m + 2) / 5 + 1)
}
/// 早送りで1本通す。think は 0.1 秒ごとに呼ばれる
fn quick(m: &Mission, sec: f64, mut think: impl FnMut(&mut Session)) -> Session {
    let mut s = Session::new(Kind::Example, m, None, 1, &Profile::default(), Box::new(Inline::new(48)));
    (s.scan, s.assist) = (false, false);
    while s.run.t < sec && !s.run.over() && !(s.run.down() && !s.ahead.busy() && !s.ahead.redo.is_empty()) { think(&mut s); s.update(0.1, false); }
    s
}
/// 転倒の例: 傷んだ膝で「全速」まで上げる
pub fn example_fall() -> Session {
    let m = Mission { limit: 90.0, dist: 180.0, cues: vec![].into(), foes: vec![].into(), ..MISSIONS[0].clone() };
    quick(&m, 80.0, |s| { let g = if s.run.t < 12.0 { 3 } else { 5 }; if s.run.gear != g && !s.run.down() { let _ = s.act(Action::GearTo(g)); } })
}
/// 帰還の例
pub fn example_home() -> Session { let mut p = Pilot::new(0); quick(&MISSIONS[0], 120.0, |s| p.think(&mut s.run)) }
