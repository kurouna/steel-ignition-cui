//! 実際に鳴らす。専用の流れが [`Mixer`] を回し、装置の空きを埋め続ける。
//! 装置が外れたら黙り、しばらくおきに開き直す。呼ぶ側はどの時も待たない。
use crate::{Bed, Cue};
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

enum Say { Play(Cue), Bed(Bed), Hush }

/// 音を出す装置。別の流れで鳴らすので、呼ぶ側は待たない
/// cut は、固まった相手を外から断ち切る
pub struct Speaker { tx: Option<Sender<Say>>, hand: Option<JoinHandle<()>>, cut: Box<dyn Fn() + Send> }
impl Speaker {
    /// 装置が無い・使えない・対応していない環境なら None
    #[cfg(windows)]
    pub fn open() -> Option<Speaker> { Speaker::with(wave_out::Out::open, || {}) }
    #[cfg(target_os = "linux")]
    pub fn open() -> Option<Speaker> {
        let leash = pipe::Leash::default();
        let held = leash.clone();
        Speaker::with(move || pipe::Out::open(pipe::PLAYERS, &held), move || leash.cut())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    pub fn open() -> Option<Speaker> { None }
    pub fn play(&self, c: Cue) { self.say(Say::Play(c)); }
    pub fn bed(&self, b: Bed) { self.say(Say::Bed(b)); }
    pub fn hush(&self) { self.say(Say::Hush); }
    fn say(&self, s: Say) { if let Some(t) = &self.tx { let _ = t.send(s); } }

    fn with<L: Line>(mut open: impl FnMut() -> Option<L> + Send + 'static, cut: impl Fn() + Send + 'static) -> Option<Speaker> {
        let (tx, rx) = std::sync::mpsc::channel();
        let (ok, opened) = std::sync::mpsc::channel();
        // 装置は、使う流れの中で開いて閉じる
        let hand = std::thread::Builder::new().name("si-audio".into()).spawn(move || {
            let line = open();
            if ok.send(line.is_some()).is_err() { return; }
            // 波形は、初めて鳴らす前に別の流れで用意しておく。装置を埋める流れを待たせない
            if line.is_some() { let _ = std::thread::Builder::new().name("si-audio-warm".into()).spawn(|| while crate::synth::warm() {}); }
            if let Some(l) = line { run(l, open, rx); }
        }).ok()?;
        // 開く所で固まる装置に付き合わない
        match opened.recv_timeout(Duration::from_secs(3)) {
            Ok(ok) => ok.then(|| Speaker { tx: Some(tx), hand: Some(hand), cut: Box::new(cut) }),
            Err(_) => { cut(); None }
        }
    }
}
impl Drop for Speaker {
    fn drop(&mut self) {
        self.tx = None;
        let Some(h) = self.hand.take() else { return };
        // 装置側で固まっていたら置いていく。ゲームの終了を止めない
        let from = Instant::now();
        while !h.is_finished() { if from.elapsed() > Duration::from_secs(1) { return (self.cut)(); } std::thread::sleep(Duration::from_millis(2)); }
        let _ = h.join();
    }
}

/// 装置の口。試験では偽物に差し替える
trait Line {
    /// 空きが出るまで少し待って埋める。装置が外れていたら false
    fn feed(&mut self, fill: &mut dyn FnMut(&mut [i16])) -> bool;
    /// 渡した分を鳴らし終えるまで待つ(上限あり)
    fn drain(&mut self);
}
const RETRY: Duration = Duration::from_secs(2);

fn run<L: Line>(first: L, mut open: impl FnMut() -> Option<L>, rx: std::sync::mpsc::Receiver<Say>) {
    use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
    let (mut mix, mut line, mut bed, mut tried) = (crate::Mixer::new(), Some(first), Bed::default(), Instant::now());
    let mut buf = Vec::new();
    let mut pour = |mix: &mut crate::Mixer, out: &mut [i16]| {
        buf.resize(out.len(), 0.0);
        mix.render(&mut buf);
        for (o, x) in out.iter_mut().zip(&buf) { *o = (x * 32767.0).round() as i16; }
    };
    loop {
        let Some(l) = &mut line else {
            // 外れている間に頼まれた効果音は捨てる。戻った時にまとめて鳴らさない
            match rx.recv_timeout(RETRY.saturating_sub(tried.elapsed())) {
                Ok(Say::Bed(b)) => bed = b,
                Ok(Say::Hush) => bed = Bed::default(),
                Ok(Say::Play(_)) => {}
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if tried.elapsed() >= RETRY { line = open(); tried = Instant::now(); mix = crate::Mixer::new(); mix.bed(bed); }
            continue;
        };
        loop {
            match rx.try_recv() {
                Ok(Say::Play(c)) => mix.play(c),
                Ok(Say::Bed(b)) => { bed = b; mix.bed(b); }
                Ok(Say::Hush) => { bed = Bed::default(); mix.hush(); }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // 鳴っている途中で切ると大きなプチ音になるので、消してから閉じる
                    if !mix.silent() {
                        mix.hush();
                        for _ in 0..20 { if mix.silent() || !l.feed(&mut |o| pour(&mut mix, o)) { break; } }
                        l.drain();
                    }
                    return;
                }
            }
        }
        if !l.feed(&mut |o| pour(&mut mix, o)) { line = None; tried = Instant::now(); }
    }
}

/// 端末に入っている再生の命令へ、標準入力から音を流す。ライブラリに頼らないので、静的リンクのまま動く。
/// 命令が無い・音の装置が無い時は、開けなかったことにして黙る
#[cfg(any(target_os = "linux", test))]
mod pipe {
    use super::Line;
    use crate::RATE;
    use std::io::Write;
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// 試す順。どれも 48kHz・16ビット・左右の生の音を標準入力から読む。
    /// pw-cat の --raw は古い版に無く、その版は付けなくても生のまま読むので、最後にもう一度試す
    #[cfg(target_os = "linux")]
    pub const PLAYERS: &[&[&str]] = &[
        &["pacat", "--playback", "--raw", "--format=s16le", "--rate=48000", "--channels=2", "--latency-msec=40", "--client-name=steel-ignition"],
        &["pw-cat", "--playback", "--raw", "--format=s16", "--rate=48000", "--channels=2", "--latency=40ms", "-"],
        &["aplay", "-q", "-t", "raw", "-f", "S16_LE", "-c", "2", "-r", "48000", "-B", "60000"],
        &["pw-cat", "--playback", "--format=s16", "--rate=48000", "--channels=2", "--latency=40ms", "-"],
    ];
    /// 1回分の長さ [標本]。10ms
    const CHUNK: usize = 480;
    /// 先に渡しておく長さ。パイプは300ms以上も溜め込めるので、埋まるまで書かずに時計で合わせる
    const LEAD: Duration = Duration::from_millis(80);
    /// 音の装置が無ければ、命令はすぐに終わる。それを見届ける長さ
    const PROBE: Duration = Duration::from_millis(500);

    /// 動いている命令の手綱。書き込みで固まっている流れの外からも止められる。真は、もう始めない印
    #[derive(Clone, Default)]
    pub struct Leash(Arc<Mutex<(Option<Child>, bool)>>);
    impl Leash {
        /// 命令を止め、これから先も始めさせない
        pub fn cut(&self) { self.0.lock().unwrap().1 = true; self.end(); }
        fn end(&self) { if let Some(mut c) = self.0.lock().unwrap().0.take() { let _ = c.kill(); let _ = c.wait(); } }
        /// 動いている命令が無いか
        pub fn idle(&self) -> bool { self.0.lock().unwrap().0.as_mut().is_none_or(|c| !matches!(c.try_wait(), Ok(None))) }
    }
    /// from は最初の標本が鳴り始めた時刻、sent はそこから渡した標本の数
    pub struct Out { leash: Leash, to: Option<ChildStdin>, from: Instant, sent: u64 }
    impl Out {
        pub fn open(players: &[&[&str]], leash: &Leash) -> Option<Out> { players.iter().find_map(|p| Out::start(p, leash)) }
        fn start(p: &[&str], leash: &Leash) -> Option<Out> {
            let mut c = Command::new(p[0]);
            c.args(&p[1..]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
            // 端末からの割り込みで、先に止まらないようにする
            #[cfg(unix)]
            std::os::unix::process::CommandExt::process_group(&mut c, 0);
            let to = {
                let mut held = leash.0.lock().unwrap();
                if held.1 { return None; }
                let mut child = c.spawn().ok()?;
                let to = child.stdin.take();
                held.0 = Some(child);
                to
            };
            let mut o = Out { leash: leash.clone(), to, from: Instant::now(), sent: 0 };
            // 無音を渡しながら待つ。受け取らずに終わる命令は使えない
            while o.from.elapsed() < PROBE { if !o.feed(&mut |b| b.fill(0)) { return None; } }
            Some(o)
        }
        fn head(&self) -> Duration { Duration::from_secs_f64(self.sent as f64 / RATE as f64) }
    }
    impl Line for Out {
        fn feed(&mut self, fill: &mut dyn FnMut(&mut [i16])) -> bool {
            if self.leash.idle() { return false; }
            let now = self.from.elapsed();
            // 計算に押されて遅れた分は取り戻さない。まとめて渡すと、その長さだけずっと遅れて鳴る
            if let Some(late) = now.checked_sub(self.head()) { self.from += late; }
            if let Some(early) = self.head().checked_sub(self.from.elapsed() + LEAD) { std::thread::sleep(early + Duration::from_millis(1)); }
            let mut b = [0i16; CHUNK * 2];
            fill(&mut b);
            let mut raw = [0u8; CHUNK * 4];
            for (o, x) in raw.chunks_exact_mut(2).zip(b) { o.copy_from_slice(&x.to_le_bytes()); }
            self.sent += CHUNK as u64;
            self.to.as_mut().is_some_and(|t| t.write_all(&raw).is_ok())
        }
        fn drain(&mut self) { if let Some(d) = self.head().checked_sub(self.from.elapsed()) { std::thread::sleep(d); } }
    }
    impl Drop for Out {
        fn drop(&mut self) {
            // 入力を閉じれば、鳴らし終えて自分から終わる。終わらなければ止める
            self.to = None;
            let t = Instant::now();
            while !self.leash.idle() && t.elapsed() < Duration::from_millis(300) { std::thread::sleep(Duration::from_millis(5)); }
            self.leash.end();
        }
    }
}

/// winmm の waveOut。依存を増やさないために直接呼ぶ
#[cfg(windows)]
mod wave_out {
    use super::Line;
    use crate::RATE;
    use std::ffi::c_void;
    use std::ptr::{addr_of, null, null_mut};
    use std::time::{Duration, Instant};

    /// 1回分の長さ [標本] と、先に積んでおく数。10ms × 4。計算が全部の芯を埋めても、測った限り3つを切らない
    const CHUNK: usize = 480;
    const COUNT: usize = 4;
    /// これだけ装置が1つも消化しなければ、外れたとみなす。無線の装置は鳴り始めに1秒以上かかるので、短くすると開き直しを繰り返す
    const STALL: Duration = Duration::from_secs(3);

    #[repr(C, packed)]
    struct Format { tag: u16, channels: u16, rate: u32, bytes: u32, align: u16, bits: u16, extra: u16 }
    #[repr(C)]
    struct Header { data: *mut i16, len: u32, recorded: u32, user: usize, flags: u32, loops: u32, next: *mut Header, reserved: usize }
    const IN_QUEUE: u32 = 0x10;

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutGetNumDevs() -> u32;
        fn waveOutOpen(h: *mut *mut c_void, dev: u32, f: *const Format, callback: usize, user: usize, flags: u32) -> u32;
        fn waveOutPrepareHeader(h: *mut c_void, b: *mut Header, size: u32) -> u32;
        fn waveOutUnprepareHeader(h: *mut c_void, b: *mut Header, size: u32) -> u32;
        fn waveOutWrite(h: *mut c_void, b: *mut Header, size: u32) -> u32;
        fn waveOutReset(h: *mut c_void) -> u32;
        fn waveOutClose(h: *mut c_void) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(sec: *const c_void, manual: i32, initial: i32, name: *const u16) -> *mut c_void;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(h: *mut c_void, p: i32) -> i32;
    }
    const SIZE: u32 = std::mem::size_of::<Header>() as u32;

    /// 先頭の番地を Header として装置に渡すので、並べ替えを許さない
    #[repr(C)]
    struct Block { head: Header, data: [i16; CHUNK * 2] }
    /// blocks は装置が読み書きするので、参照を持ち続けず生のまま扱う
    pub struct Out { h: *mut c_void, event: *mut c_void, blocks: [*mut Block; COUNT], next: usize, moved: Instant }
    impl Out {
        pub fn open() -> Option<Out> {
            let f = Format { tag: 1, channels: 2, rate: RATE, bytes: RATE * 4, align: 4, bits: 16, extra: 0 };
            // SAFETY: 渡す場所はどれも呼び出しの間生きている。event は装置を閉じるまで Out が持つ
            let (h, event) = unsafe {
                if waveOutGetNumDevs() == 0 { return None; }
                let event = CreateEventW(null(), 0, 0, null());
                if event.is_null() { return None; }
                let mut h = null_mut();
                // 0xFFFF_FFFF は既定の装置、0x5_0000 は空きを event で知らせる指定
                if waveOutOpen(&mut h, u32::MAX, &f, event as usize, 0, 0x5_0000) != 0 { CloseHandle(event); return None; }
                // 物理の計算が全部の芯を使っていても、音だけは間に合わせる(15 は最優先)
                SetThreadPriority(GetCurrentThread(), 15);
                (h, event)
            };
            let mut out = Out { h, event, blocks: [null_mut(); COUNT], next: 0, moved: Instant::now() };
            for p in &mut out.blocks {
                let b = Box::into_raw(Box::new(Block { head: Header { data: null_mut(), len: (CHUNK * 4) as u32, recorded: 0, user: 0, flags: 0, loops: 0, next: null_mut(), reserved: 0 }, data: [0; CHUNK * 2] }));
                *p = b;
                // SAFETY: b はいま確保したもので、閉じ終わるまで動かさず解放もしない
                if unsafe { (*b).head.data = addr_of!((*b).data) as *mut i16; waveOutPrepareHeader(h, b.cast(), SIZE) } != 0 { return None; }
            }
            Some(out)
        }
        fn queued(&self, i: usize) -> bool {
            // SAFETY: blocks は open が全部埋めている。flags は装置が別の流れから書くので volatile で読む
            unsafe { addr_of!((*self.blocks[i]).head.flags).read_volatile() & IN_QUEUE != 0 }
        }
        // SAFETY: event は Drop まで有効
        fn wait(&self, ms: u32) { unsafe { WaitForSingleObject(self.event, ms); } }
    }
    impl Line for Out {
        fn feed(&mut self, fill: &mut dyn FnMut(&mut [i16])) -> bool {
            if self.queued(self.next) { self.wait(50); }
            for _ in 0..COUNT {
                if self.queued(self.next) { break; }
                let b = self.blocks[self.next];
                // SAFETY: 列に入っていない塊は装置が触らないので、ここだけが書ける
                let failed = unsafe { fill(&mut (*b).data); waveOutWrite(self.h, b.cast(), SIZE) } != 0;
                if failed { return false; }
                self.next = (self.next + 1) % COUNT;
                self.moved = Instant::now();
            }
            self.moved.elapsed() < STALL
        }
        fn drain(&mut self) {
            let from = Instant::now();
            while (0..COUNT).any(|i| self.queued(i)) && from.elapsed() < Duration::from_millis(200) { self.wait(20); }
        }
    }
    impl Drop for Out {
        fn drop(&mut self) {
            // SAFETY: 装置が確かに手放した時だけ塊を解放する。断られたら、読まれ続けるかもしれないので残す
            unsafe {
                waveOutReset(self.h);
                let mut free = true;
                for b in self.blocks { if !b.is_null() { free &= waveOutUnprepareHeader(self.h, b.cast(), SIZE) == 0; } }
                if waveOutClose(self.h) != 0 || !free { return; }
                for b in self.blocks { if !b.is_null() { drop(Box::from_raw(b)); } }
                CloseHandle(self.event);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::Arc;

    /// 決めた回数だけ動いて外れる装置。実際には鳴らさない
    struct Fake { left: usize, fed: Arc<AtomicUsize>, loud: Arc<AtomicUsize>, closed: Arc<AtomicUsize> }
    impl Line for Fake {
        fn feed(&mut self, fill: &mut dyn FnMut(&mut [i16])) -> bool {
            if self.left == 0 { return false; }
            self.left -= 1;
            std::thread::sleep(Duration::from_millis(1));
            let mut b = [0; 960];
            fill(&mut b);
            self.fed.fetch_add(1, SeqCst);
            if b.iter().any(|x| x.abs() > 500) { self.loud.fetch_add(1, SeqCst); }
            true
        }
        fn drain(&mut self) {}
    }
    impl Drop for Fake { fn drop(&mut self) { self.closed.fetch_add(1, SeqCst); } }
    fn fake(lives: Vec<usize>) -> (Option<Speaker>, [Arc<AtomicUsize>; 3]) {
        let n: [Arc<AtomicUsize>; 3] = Default::default();
        let [fed, loud, closed] = n.clone();
        let mut lives = lives.into_iter();
        (Speaker::with(move || lives.next().map(|left| Fake { left, fed: fed.clone(), loud: loud.clone(), closed: closed.clone() }), || {}), n)
    }
    fn until(what: &str, f: impl Fn() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed() < Duration::from_secs(6), "{what}"); std::thread::sleep(Duration::from_millis(2)); } }

    #[test]
    fn plays_and_closes_the_device() {
        let (s, [fed, loud, closed]) = fake(vec![usize::MAX]);
        let s = s.unwrap();
        s.play(Cue::Fall);
        until("sound", || loud.load(SeqCst) > 3);
        let t = Instant::now();
        drop(s);
        assert!(t.elapsed() < Duration::from_millis(900));
        assert_eq!(closed.load(SeqCst), 1);
        let n = fed.load(SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(fed.load(SeqCst), n);
    }
    #[test]
    fn a_lost_device_goes_quiet_and_comes_back() {
        let (s, [fed, loud, closed]) = fake(vec![3, usize::MAX]);
        let s = s.unwrap();
        until("lost", || closed.load(SeqCst) == 1);
        s.bed(Bed { engine: 1.0, servo: 1.0, wind: 1.0 });
        for _ in 0..1000 { s.play(Cue::Gun120); }
        until("reopened", || fed.load(SeqCst) > 60);
        // 続く音は戻り、溜まっていた砲声は鳴らない
        s.bed(Bed::default());
        s.hush();
        until("hushed", || { let a = (fed.load(SeqCst), loud.load(SeqCst)); std::thread::sleep(Duration::from_millis(60)); fed.load(SeqCst) > a.0 && loud.load(SeqCst) == a.1 });
        drop(s);
        assert_eq!(closed.load(SeqCst), 2);
    }
    #[test]
    fn no_device_means_none_and_leaving_while_lost_is_quick() {
        assert!(fake(vec![]).0.is_none());
        let (s, [_, _, closed]) = fake(vec![1]);
        until("lost", || closed.load(SeqCst) == 1);
        let t = Instant::now();
        drop(s);
        assert!(t.elapsed() < Duration::from_millis(500));
    }
    /// 入力を最後まで読むだけの命令。音は出ない
    const SINK: &[&str] = if cfg!(windows) { &["findstr", "/C:no such line"] } else { &["cat"] };
    #[test]
    fn a_player_is_fed_in_step_with_the_clock() {
        // 無い命令と、すぐ終わる命令は飛ばす
        let quits: &[&str] = if cfg!(windows) { &["where", "/Q", "cmd"] } else { &["true"] };
        // 他の試験で混んでいると、終わるまでが見届ける長さを超えることがある
        assert!((0..10).any(|_| pipe::Out::open(&[&["si-no-such-player"], quits], &Default::default()).is_none()));
        let mut o = pipe::Out::open(&[&["si-no-such-player"], SINK], &Default::default()).unwrap();
        let (t, mut n) = (Instant::now(), 0);
        while t.elapsed() < Duration::from_millis(500) { assert!(o.feed(&mut |b| { b.fill(1000); n += 1; })); }
        // 10ms ずつなので約50回。書けるだけ書くと、鳴るのがどんどん遅れる
        assert!((5..=70).contains(&n), "{n}");
        // 止まっていた分を、まとめて渡さない
        std::thread::sleep(Duration::from_millis(400));
        let (t, mut n) = (Instant::now(), 0);
        while t.elapsed() < Duration::from_millis(100) { assert!(o.feed(&mut |_| n += 1)); }
        assert!(n <= 25, "{n}");
        o.drain();
        let t = Instant::now();
        drop(o);
        assert!(t.elapsed() < Duration::from_secs(2));
    }
    /// 受け取らないまま固まった命令に付き合わず、裏にも残さない
    #[test]
    fn a_stuck_player_is_not_left_behind() {
        const STUCK: &[&str] = if cfg!(windows) { &["ping", "-n", "60", "127.0.0.1"] } else { &["sleep", "60"] };
        let leash = pipe::Leash::default();
        let (a, b) = (leash.clone(), leash.clone());
        let t = Instant::now();
        assert!(Speaker::with(move || pipe::Out::open(&[STUCK], &a), move || b.cut()).is_none());
        assert!(t.elapsed() < Duration::from_secs(5) && leash.idle());
        // 見放した後は、次の命令も始めない
        assert!(pipe::Out::open(&[SINK], &leash).is_none());
    }
    /// 本物の装置に無音を渡し、実際に消化されることまで見る。開けただけでは、書き込みが断られていても気づけない
    #[cfg(windows)]
    #[test]
    fn the_real_device_consumes_what_it_is_given() {
        let Some(mut o) = wave_out::Out::open() else { return };
        let mut feed = |n: &mut usize| assert!(o.feed(&mut |b| { b.fill(0); *n += 1; }), "the device refused a block after {n}");
        // 動き出すまでの時間は装置しだいなので、最初の数個が消化されるのを待ってから速さを測る
        let (from, mut n) = (Instant::now(), 0);
        while n < 8 { feed(&mut n); assert!(from.elapsed() < Duration::from_secs(5), "only {n} blocks consumed"); }
        // 10ms を40個で約400ms。速すぎれば鳴らさずに捨てている。遅い方は、他の試験が全部の芯を使っている時もあるので緩く見る
        let (from, mut n) = (Instant::now(), 0);
        while n < 40 { feed(&mut n); assert!(from.elapsed() < Duration::from_secs(5), "only {n} blocks consumed"); }
        assert!(from.elapsed() > Duration::from_millis(200), "{n} blocks in {:?}", from.elapsed());
    }
    /// 本物の装置を開けて閉じるだけで、音は出さない
    #[test]
    fn the_real_device_opens_and_closes() {
        for _ in 0..2 {
            let t = Instant::now();
            let Some(s) = Speaker::open() else { return };
            s.bed(Bed::default());
            s.hush();
            std::thread::sleep(Duration::from_millis(120));
            assert!(!s.hand.as_ref().unwrap().is_finished());
            drop(s);
            assert!(t.elapsed() < Duration::from_secs(5));
        }
    }
    #[test]
    fn every_wave_gets_prepared() { let mut n = 0; while crate::synth::warm() { n += 1; assert!(n < 400); } assert!(!crate::synth::warm()); }
}
