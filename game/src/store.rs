//! 記録のファイルと、クリップボード。
use si_game::profile::*;
use std::{fs, io::{ErrorKind, Write}, path::{Path, PathBuf}};

/// 記録の置き場所。環境変数 STEEL_IGNITION_SAVE で変えられる
pub fn path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STEEL_IGNITION_SAVE") { return Some(p.into()); }
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("XDG_CONFIG_HOME")).map(PathBuf::from).or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".config"))).ok()?;
    Some(base.join("steel-ignition").join("profile.txt"))
}
const NEWER: &str = "記録は新しいバージョンのもの。このバージョンでは上書きしない";
const BLOCKED: &str = "記録のファイルを読めない。他のソフトが使っている間は保存しない";
const FAILED: &str = "記録を保存できなかった。次の機会にもう一度試す";
/// 記録のファイルの状態。「無い」と「いま読めない」を取り違えると、読めなかっただけの記録を消してしまう
enum Found { Missing, Blocked, Broken, Newer(Profile), Good(Profile) }
/// 一時ファイルに書いてから入れ替えるので、途中で電源が落ちても記録は残る。前の版は .bak に残す
pub struct FileStore { path: Option<PathBuf>, trouble: Option<&'static str> }
impl FileStore {
    pub fn new(path: Option<PathBuf>) -> FileStore { FileStore { path, trouble: None } }
    fn side(p: &Path, x: &str) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(x); s.into() }
    fn look(p: &Path) -> Found {
        let b = match fs::read(p) { Ok(b) => b, Err(e) if e.kind() == ErrorKind::NotFound => return Found::Missing, Err(_) => return Found::Blocked };
        let s = String::from_utf8_lossy(&b);
        let head = s.trim_start_matches('\u{feff}').lines().next().and_then(|l| l.strip_prefix(HEAD)).and_then(|v| v.trim().parse::<u32>().ok());
        match head { None => Found::Broken, Some(v) if v > FORMAT => Found::Newer(Profile::parse(&s)), Some(_) => Found::Good(Profile::parse(&s)) }
    }
    fn backup(p: &Path) -> Profile { match Self::look(&Self::side(p, ".bak")) { Found::Good(v) | Found::Newer(v) => v, _ => Profile::default() } }
}
impl Store for FileStore {
    fn load(&mut self) -> Profile {
        self.trouble = None;
        let Some(p) = self.path.clone() else { return Profile::default() };
        match Self::look(&p) {
            Found::Good(v) => v,
            Found::Newer(v) => { self.trouble = Some(NEWER); v }
            Found::Blocked => { self.trouble = Some(BLOCKED); Self::backup(&p) }
            // 壊れた本体は退けておき、1つ前の版を使う
            Found::Broken => { let _ = fs::rename(&p, Self::side(&p, ".bad")); Self::backup(&p) }
            Found::Missing => Self::backup(&p),
        }
    }
    fn save(&mut self, v: &Profile) -> Result<(), &'static str> {
        let Some(p) = &self.path else { return Err(FAILED) };
        let mut v = v.clone();
        // 書く直前に読み直す。読めなかった記録や、同時に遊んでいる方の記録を消さない
        let old = match Self::look(p) {
            Found::Newer(_) => return Err(NEWER),
            Found::Blocked => return Err(BLOCKED),
            Found::Good(o) => { v.merge(o); true }
            Found::Broken => { let _ = fs::rename(p, Self::side(p, ".bad")); false }
            Found::Missing => false,
        };
        if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); }
        let tmp = Self::side(p, ".tmp");
        fs::File::create(&tmp).and_then(|mut f| { f.write_all(v.text().as_bytes())?; f.sync_all() }).map_err(|_| FAILED)?;
        if old { let _ = fs::copy(p, Self::side(p, ".bak")); }
        fs::rename(&tmp, p).map_err(|_| FAILED)
    }
    fn trouble(&self) -> Option<&'static str> { self.trouble }
}

/// 貼り付けられる状態になったかを確かめられるか。端末任せの環境では分からない
pub const SURE: bool = cfg!(windows);
/// 文字をクリップボードへ送る。成否を返す
pub fn copy(s: &str) -> bool {
    #[cfg(windows)]
    {
        use std::process::*;
        let Ok(mut c) = Command::new("clip.exe").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
        let mut b = vec![0xFF, 0xFE];
        for u in s.replace('\n', "\r\n").encode_utf16() { b.extend(u.to_le_bytes()); }
        if let Some(mut i) = c.stdin.take() { let _ = i.write_all(&b); }
        c.wait().map(|x| x.success()).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        // 端末に頼む(OSC 52)。対応の有無は端末から返らない
        print!("\x1b]52;c;{}\x07", base64(s.as_bytes()));
        std::io::stdout().flush().is_ok()
    }
}
#[cfg(any(test, not(windows)))]
fn base64(s: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in s.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { o.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("si-test-{}-{n}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d.join("profile.txt") }
    #[test]
    fn writes_replace_and_keep_a_backup() {
        let p = dir("a");
        let mut s = FileStore::new(Some(p.clone()));
        assert_eq!(s.load(), Profile::default());
        s.save(&Profile { lang: "ko".into(), ..Profile::default() }).unwrap();
        s.save(&Profile { lang: "zh".into(), ..Profile::default() }).unwrap();
        assert_eq!(FileStore::new(Some(p.clone())).load().lang, "zh");
        // 本体が壊れたら .bak から戻し、壊れた物も残す
        fs::write(&p, [0xFF, 0x00, 0xC3]).unwrap();
        assert_eq!(FileStore::new(Some(p.clone())).load().lang, "ko");
        assert!(FileStore::side(&p, ".bad").exists());
    }
    /// 1バイト壊れても、他の行は読める
    #[test]
    fn one_bad_byte_does_not_lose_the_rest() {
        let p = dir("b");
        fs::write(&p, b"steel-ignition 2\nlang=en\ntrained=1\nscore=\xFF\xFE\n").unwrap();
        let v = FileStore::new(Some(p)).load();
        assert!(v.lang == "en" && v.trained);
    }
    #[test]
    fn newer_files_are_never_overwritten() {
        let p = dir("c");
        fs::write(&p, "steel-ignition 99\nlang=ko\n").unwrap();
        let mut s = FileStore::new(Some(p.clone()));
        assert_eq!(s.load().lang, "ko");
        assert!(s.trouble().is_some() && s.save(&Profile::default()).is_err());
        assert!(fs::read_to_string(&p).unwrap().starts_with("steel-ignition 99"));
    }
    /// 起動時に読めなかった記録を、空の記録で上書きしない。読めるようになれば合わせて残す
    #[test]
    fn unreadable_records_survive_two_saves() {
        // どの環境でも「有るのに読めない」を作れるので、同じ名前のフォルダーで代える
        let p = dir("d");
        fs::create_dir(&p).unwrap();
        let mut s = FileStore::new(Some(p.clone()));
        assert_eq!(s.load(), Profile::default());
        assert!(s.trouble().is_some());
        for _ in 0..2 { assert!(s.save(&Profile { lang: "en".into(), ..Profile::default() }).is_err()); }
        assert!(p.is_dir() && !FileStore::side(&p, ".bad").exists());
        fs::remove_dir(&p).unwrap();
        fs::write(&p, "steel-ignition 2\nlang=ko\ntrained=1\n").unwrap();
        s.save(&Profile { lang: "en".into(), ..Profile::default() }).unwrap();
        let v = FileStore::new(Some(p)).load();
        assert!(v.trained && v.lang == "en");
    }
    /// 2つ同時に遊んで順に保存しても、両方の記録が残る
    #[test]
    fn two_games_do_not_erase_each_other() {
        let p = dir("e");
        let (mut a, mut b) = (FileStore::new(Some(p.clone())), FileStore::new(Some(p.clone())));
        let mk = |id: &str, points| Profile { scores: vec![Score { id: id.into(), points, parts: [0; 4], time: 1.0, clean: true }], ..Profile::default() };
        a.save(&mk("MSN01", 4000)).unwrap();
        b.save(&mk("MSN04", 3000)).unwrap();
        a.save(&mk("MSN01", 4100)).unwrap();
        let v = FileStore::new(Some(p)).load();
        assert_eq!((v.score("MSN01").unwrap().points, v.score("MSN04").unwrap().points), (4100, 3000));
    }
    #[test]
    fn base64_matches_the_standard() { for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("帰還", "5biw6YKE")] { assert_eq!(base64(a.as_bytes()), b); } }
}
