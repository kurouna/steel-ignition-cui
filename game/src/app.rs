//! 場面の移り変わりとキー。端末も実時計も知らないので、試験と録画からも同じように動かせる。
use crate::{bench::Bench, command::{self, Parsed}, i18n, keys::{self, Do, Ui}, session::{Kind, Session}, store};
use crossterm::event::{KeyCode::{self, *}, KeyEvent, KeyModifiers};
use si_game::{action::*, bot::Pilot, contract::*, forecast::*, mech::*, profile::*, random, tables::*, training::STEPS};

/// タイトルの項目。任務と契約は表から並ぶ
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item { Training, Contract(usize), Full, Solo(usize), Random, Fall, Home, Quit }
pub fn menu() -> Vec<Item> {
    let mut v = vec![Item::Training];
    v.extend((0..CONTRACTS.len()).map(Item::Contract));
    v.push(Item::Full);
    v.extend((0..MISSIONS.len()).map(Item::Solo));
    v.extend([Item::Random, Item::Fall, Item::Home, Item::Quit]);
    v
}
#[derive(Clone, Default)]
pub struct Cockpit { pub cmdline: Option<String>, pub drops: bool, pub reply: String, reply_age: f64, hist: Vec<String> }
#[derive(Clone, Default)]
pub struct Hangar { pub row: usize, pub kit: Kit }
#[derive(Clone, Default)]
pub struct Shop { pub row: usize, pub picks: Vec<usize>, pub leg: usize }
#[derive(Clone)]
pub enum Scene { Title, Hangar(Hangar), Boot(usize), Play(Cockpit), Shop(Shop), /// peek: 転倒中に覗いているだけ。戻れば続きから
    Review { peek: bool } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Overlay { None, Help, Pause { sos: bool }, Ime }
/// 画面の好み。場面が変わっても残る
#[derive(Clone, Copy)]
pub struct Opts { pub diag: bool, pub blocks: bool, pub slow: bool, pub page: usize }
#[derive(Clone, Copy, Default)]
pub struct Meter { pub fps: f64, pub draw_ms: f64, pub sim_ms: f64, pub bytes: usize }

pub struct App {
    pub scene: Scene,
    pub menu: usize,
    pub play: Option<Session>,
    pub contract: Option<Contract>,
    pub profile: Profile,
    store: Box<dyn Store>,
    /// ランダム任務の番号
    pub seed: u32,
    pub opts: Opts,
    pub overlay: Overlay,
    pub notice: Option<(f64, String)>,
    /// 場面に入ってからの秒
    pub t: f64,
    pub meter: Meter,
    pub bench: Bench,
    oracle: fn() -> Box<dyn Oracle>,
    pub quit: bool,
}
/// 操縦席に入ってから、記録を終えて検証画面へ移るまでの間 [秒]
const LINGER: [f64; 2] = [2.6, 0.8];

impl App {
    pub fn new(mut store: Box<dyn Store>, oracle: fn() -> Box<dyn Oracle>) -> App {
        let profile = store.load();
        // 初めての人には訓練を、経験者には任務を先に勧める
        let notice = store.trouble().map(|s| (8.0, s.to_string()));
        App { scene: Scene::Title, menu: profile.trained as usize, play: None, contract: None, profile, store, seed: 1, opts: Opts { diag: false, blocks: false, slow: true, page: 0 }, overlay: Overlay::None, notice, t: 0.0, meter: Meter::default(), bench: Bench::new(oracle()), oracle, quit: false }
    }
    /// 言語: 利用者が選んだもの、無ければ OS の表示言語
    pub fn pick_language(&self) { let l = &self.profile.lang; i18n::set(i18n::find(&if l.is_empty() { i18n::system_locale() } else { l.clone() })); }
    pub fn tell(&mut self, s: impl Into<String>) { self.notice = Some((3.0, s.into())); }
    fn save(&mut self) { if let Err(s) = self.store.save(&self.profile) { self.notice = Some((8.0, s.into())); } }
    fn go(&mut self, s: Scene) { self.scene = s; self.t = 0.0; self.overlay = Overlay::None; }
    pub fn title(&mut self) { self.play = None; self.go(Scene::Title); }
    pub fn item(&self) -> Item { menu()[self.menu] }
    /// 時間を遅くしているか
    pub fn slowed(&self) -> bool { matches!(&self.scene, Scene::Play(c) if c.drops || c.cmdline.is_some() && self.opts.slow) }

    // ───────── 任務の始まりと終わり ─────────

    pub fn begin(&mut self, kind: Kind, m: &Mission, kit: Option<Kit>, seed: u64) {
        self.play = Some(Session::new(kind, m, kit, seed, &self.profile, (self.oracle)()));
        self.go(Scene::Play(Cockpit::default()));
    }
    /// 固定の任務は、いつも同じ風と敵で始まる。覚えて詰められる
    pub fn solo(&mut self, m: &Mission) { self.begin(Kind::Solo, m, None, 1); }
    /// 同じ条件でもう一度。契約の途中と例では使えない
    pub fn retry(&mut self) -> bool {
        let Some(s) = self.play.as_ref().filter(|s| matches!(s.kind, Kind::Solo | Kind::Training)) else { return false };
        let (k, m, kit, seed) = (s.kind, s.run.m.clone(), s.kit, s.seed);
        self.begin(k, &m, kit, seed);
        true
    }
    pub fn choose(&mut self, i: Item) {
        match i {
            Item::Training => self.begin(Kind::Training, &TRAINING, None, 1),
            Item::Contract(k) => { if self.contract.as_ref().is_none_or(|c| c.def.id != CONTRACTS[k].id) { self.contract = Some(Contract::new(&CONTRACTS[k])); } self.shop(); }
            Item::Full => { self.go(Scene::Hangar(Hangar::default())); self.weigh(); }
            Item::Solo(k) => self.solo(&MISSIONS[k]),
            Item::Random => { let m = random::make(self.seed); self.solo(&m); }
            Item::Fall => { let s = example_fall(); self.show(s); }
            Item::Home => { let s = example_home(); self.show(s); }
            Item::Quit => self.quit = true,
        }
    }
    fn show(&mut self, s: Session) { self.play = Some(s); self.go(Scene::Review { peek: false }); }
    /// 終わった1本を記録する。1本につき1回だけ
    fn settle(&mut self) {
        let Some(s) = self.play.as_mut().filter(|s| s.run.over() && !s.settled) else { return };
        s.settled = true;
        match s.kind {
            Kind::Solo => s.fresh = self.profile.record(&s.run),
            Kind::Contract => if let Some(c) = &mut self.contract { c.settle(&s.run); if c.over() { s.fresh.score = self.profile.record_tour(c); } },
            _ => return,
        }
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
        let (Scene::Shop(s), Some(c)) = (&self.scene, &self.contract) else { return };
        let Some(m) = c.mission(s.leg) else { return };
        let after = si_game::score::mended(&c.wear, &s.picks);
        self.bench.set((0..REPAIR_ROWS.len()).flat_map(|i| [walk_with(&c.wear, &m, i, What::Hangar(0), 512), walk_with(&after, &m, i, What::Hangar(0), 512)]).collect());
    }

    // ───────── 時間 ─────────

    pub fn update(&mut self, dt: f64) {
        if let Some(n) = &mut self.notice { n.0 -= dt; if n.0 <= 0.0 { self.notice = None; } }
        if self.overlay != Overlay::None { return; }
        self.t += dt;
        let slow = self.slowed();
        match &mut self.scene {
            Scene::Play(c) => {
                // 命令行の返答は数秒で消す。古い返答は嘘になる
                c.reply_age += dt;
                if c.reply_age > 4.0 { c.reply.clear(); }
                let Some(s) = &mut self.play else { return };
                s.update(dt, slow);
                if s.run.over() {
                    let done = s.after > LINGER[s.run.won() as usize];
                    self.settle();
                    if done { self.go(Scene::Review { peek: false }); }
                }
            }
            Scene::Hangar(_) | Scene::Shop(_) => self.bench.turn(),
            // 時間は進めずに、転倒の比較の残りだけを受け取る
            Scene::Review { .. } => if let Some(s) = &mut self.play { s.ahead.turn(&s.run, s.oracle.as_mut()); },
            _ => {}
        }
    }

    // ───────── キー ─────────

    pub fn press(&mut self, c: KeyCode) { self.key(KeyEvent::new(c, KeyModifiers::NONE)); }
    pub fn blur(&mut self) { if matches!(self.scene, Scene::Play(_)) && self.overlay == Overlay::None { self.overlay = Overlay::Pause { sos: false }; } }
    pub fn key(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) { if k.code == Char('c') { self.quit = true; } return; }
        // 全角文字が届いたら日本語入力がONとみなす
        if let Char(c) = k.code { if si_render::cw(c) == 2 { self.overlay = Overlay::Ime; return; } }
        let typing = matches!(&self.scene, Scene::Play(c) if c.cmdline.is_some());
        let k = match k.code { Char(c) if !typing || self.overlay != Overlay::None => Char(c.to_ascii_lowercase()), c => c };
        if k == F(9) { self.opts.diag ^= true; return; }
        match self.overlay {
            Overlay::Help | Overlay::Ime => { self.overlay = Overlay::None; return; }
            Overlay::Pause { sos } => return self.pause(k, sos),
            Overlay::None => {}
        }
        if k == Char('h') && !typing { self.overlay = Overlay::Help; return; }
        match &self.scene {
            Scene::Play(_) => self.key_play(k),
            Scene::Review { peek: true } => if matches!(k, Esc | Enter | F(5)) { self.scene = Scene::Play(Cockpit::default()); },
            _ if k == Esc => self.overlay = Overlay::Pause { sos: false },
            Scene::Title => self.key_title(k),
            Scene::Hangar(_) => self.key_hangar(k),
            Scene::Boot(_) => self.key_boot(k),
            Scene::Shop(_) => self.key_shop(k),
            Scene::Review { .. } => self.key_review(k),
        }
    }
    fn pause(&mut self, k: KeyCode, sos: bool) {
        let live = matches!(self.scene, Scene::Play(_));
        match k {
            Esc => self.overlay = Overlay::None,
            Char('q') => self.quit = true,
            Char('m') => { if self.breaks_contract() { self.contract = None; } self.title(); }
            Char('r') if live => { self.retry(); }
            // 別のキーで確定する。押しっぱなしでは出さない
            Char('u') if live && self.can_abandon() => self.overlay = Overlay::Pause { sos: true },
            Enter if sos => { self.overlay = Overlay::None; if let Some(s) = &mut self.play { let _ = s.act(Action::Abandon); } }
            _ => {}
        }
    }
    /// いま任務を抜けると契約が終わるか。精算の済んだ1本の後なら、続きから遊べる
    pub fn breaks_contract(&self) -> bool { self.play.as_ref().is_some_and(|s| s.contract() && !s.settled) }
    pub fn can_abandon(&self) -> bool { self.play.as_ref().is_some_and(|s| matches!(s.kind, Kind::Solo | Kind::Contract) && !s.run.over()) }
    fn key_title(&mut self, k: KeyCode) {
        let (n, random) = (menu().len(), self.item() == Item::Random);
        match k {
            Up => self.menu = (self.menu + n - 1) % n,
            Down => self.menu = (self.menu + 1) % n,
            Left if random => self.seed = (self.seed + random::MAX - 2) % random::MAX + 1,
            Right if random => self.seed = self.seed % random::MAX + 1,
            Char('r') if random => self.seed = 1 + (self.seed.wrapping_mul(48_271).wrapping_add((self.t * 1e4) as u32)) % random::MAX,
            Char('l') => { i18n::set(i18n::current() + 1); self.profile.lang = i18n::langs()[i18n::current()].code.into(); self.save(); }
            Enter | Char(' ') => self.choose(self.item()),
            _ => {}
        }
    }
    fn key_hangar(&mut self, k: KeyCode) {
        let Scene::Hangar(h) = &mut self.scene else { return };
        match k {
            Up => h.row = (h.row + BAYS.len() - 1) % BAYS.len(),
            Down => h.row = (h.row + 1) % BAYS.len(),
            Left => { h.kit.0[h.row] = (h.kit.0[h.row] + BAYS[h.row].options.len() - 1) % BAYS[h.row].options.len(); self.weigh(); }
            Right => { h.kit.0[h.row] = (h.kit.0[h.row] + 1) % BAYS[h.row].options.len(); self.weigh(); }
            Enter => { let kit = h.kit; self.play = Some(Session::new(Kind::Solo, &FULL, Some(kit), 1, &self.profile, (self.oracle)())); self.go(Scene::Boot(0)); }
            _ => {}
        }
    }
    fn key_boot(&mut self, k: KeyCode) {
        let Scene::Boot(n) = &mut self.scene else { return };
        match k {
            Enter | Char(' ') if *n < crate::ui::boot::STEPS.len() => *n += 1,
            Enter | Char(' ') => self.go(Scene::Play(Cockpit::default())),
            Char('a') => *n = crate::ui::boot::STEPS.len(),
            _ => {}
        }
    }
    fn key_shop(&mut self, k: KeyCode) {
        let (Scene::Shop(s), Some(c)) = (&mut self.scene, &mut self.contract) else { return };
        if c.over() { if matches!(k, Enter | Char(' ')) { self.contract = None; self.title(); } return; }
        let (needs, legs) = (c.needs(), c.options().len());
        let n = if c.mended < c.legs.len() { needs.len() } else { 0 };
        match k {
            Up if n > 0 => s.row = (s.row + n - 1) % n,
            Down if n > 0 => s.row = (s.row + 1) % n,
            Left | Right => { s.leg = (s.leg + 1) % legs; self.price(); }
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
                self.begin(Kind::Contract, &m, None, seed);
            }
            _ => {}
        }
    }
    fn key_review(&mut self, k: KeyCode) {
        match k {
            Char('y') => { if let Some(s) = &self.play { let ok = store::copy(&s.card()); self.tell(if ok && !store::SURE { "コピーを端末に頼んだ。貼れない時は、端末の設定で OSC 52 を許可する" } else if ok { "結果カードをコピーした。SNSやチャットに貼れます" } else { "コピーできなかった" }); } }
            Char('p') => self.opts.page = (self.opts.page + 1) % 3,
            Char('r') => { self.retry(); }
            Enter | Char(' ') => if self.play.as_ref().is_some_and(|s| s.contract()) && self.contract.is_some() { self.play = None; self.shop(); } else { self.title(); },
            _ => {}
        }
    }
    fn key_play(&mut self, k: KeyCode) {
        let (Scene::Play(c), Some(s)) = (&mut self.scene, &mut self.play) else { return };
        if s.run.over() { return; }
        if let Some(mut line) = c.cmdline.take() {
            match k {
                Esc => return,
                Enter => {
                    let r = match command::parse(&line, &s.run) { Parsed::Act(a) => command::reply(s.act(a)), Parsed::Say(m) => i18n::tr(&m).to_string(), Parsed::Slow(on) => { self.opts.slow = on; t!("命令中の減速 {0}", (if on { "あり" } else { "なし" })) } };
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
            if t.finished() && matches!(k, Enter | Char(' ')) { self.profile.trained = true; self.menu = 1; self.save(); return self.title(); }
        }
        match keys::find(if s.run.down() { keys::DOWN } else { keys::DRIVE }, k) {
            Some(Do::Act(f)) => { let a = f(&s.run); if let Err(m) = s.act(a) { (c.reply, c.reply_age) = (i18n::say(&m), 0.0); } }
            Some(Do::Ui(u)) => match u {
                Ui::Drops => { c.drops = true; let n = s.oracle.paths(); s.ahead.compare_drops(&s.run, n); }
                Ui::Command => c.cmdline = Some(String::new()),
                Ui::Page => self.opts.page = (self.opts.page + 1) % 3,
                Ui::Blocks => self.opts.blocks ^= true,
                Ui::Pause => self.overlay = Overlay::Pause { sos: false },
                Ui::Peek => self.scene = Scene::Review { peek: true },
                _ => {}
            },
            None => {}
        }
    }
    /// 訓練の何段目か。訓練でなければ None
    pub fn lesson(&self) -> Option<usize> { self.play.as_ref().filter(|_| matches!(self.scene, Scene::Play(_)))?.training.as_ref().map(|t| t.step.min(STEPS - 1)) }
}

/// 今日の番号。日付だけで決まるので、同じ日なら誰でも同じ任務になる
pub fn today() -> u32 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as u32;
    1 + d.wrapping_mul(48_271) % random::MAX
}
/// 早送りで1本通す。think は 0.1 秒ごとに呼ばれる
fn quick(m: &Mission, sec: f64, mut think: impl FnMut(&mut Session)) -> Session {
    let mut s = Session::new(Kind::Example, m, None, 1, &Profile::default(), Box::new(Inline::new(48)));
    s.scan = false;
    while s.run.t < sec && !s.run.over() && !(s.run.down() && !s.ahead.busy() && !s.ahead.redo.is_empty()) { think(&mut s); s.update(0.1, false); }
    s
}
/// 転倒の例: 傷んだ膝で「強行」まで上げる
pub fn example_fall() -> Session {
    let m = Mission { limit: 90.0, dist: 180.0, cues: vec![].into(), foes: vec![].into(), ..MISSIONS[0].clone() };
    quick(&m, 80.0, |s| { let g = if s.run.t < 12.0 { 3 } else { 5 }; if s.run.gear != g && !s.run.down() { let _ = s.act(Action::GearTo(g)); } })
}
/// 帰還の例
pub fn example_home() -> Session { let mut p = Pilot::new(0); quick(&MISSIONS[0], 120.0, |s| p.think(&mut s.run)) }
