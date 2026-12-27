//! 文字セルのバッファ。全角2セル占有、差分出力、SVG/テキスト書き出しを受け持つ。
use std::fmt::Write;
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn mix(self, o: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
        Rgb(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2))
    }
}

pub mod pal {
    use super::Rgb;
    pub const BG: Rgb = Rgb(0x04, 0x0A, 0x07);
    pub const PANEL: Rgb = Rgb(0x06, 0x0E, 0x0A);
    pub const FRAME: Rgb = Rgb(0x1E, 0x5A, 0x3A);
    pub const TEXT: Rgb = Rgb(0xA8, 0xF0, 0xBE);
    pub const DIM: Rgb = Rgb(0x54, 0x96, 0x6C);
    pub const GREEN: Rgb = Rgb(0x3D, 0xD6, 0x78);
    pub const CMD: Rgb = Rgb(0x6F, 0xE4, 0xF2);
    pub const CAUTION: Rgb = Rgb(0xFF, 0xB6, 0x1E);
    pub const WARN: Rgb = Rgb(0xFF, 0x5F, 0x4A);
    pub const ENEMY: Rgb = Rgb(0xFF, 0x6A, 0xAE);
    pub const TRACK: Rgb = Rgb(0x10, 0x26, 0x1B);
}

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
    /// 全角文字の右半分
    pub cont: bool,
}

pub const BLANK: Cell = Cell { ch: ' ', fg: pal::TEXT, bg: pal::BG, cont: false };

pub fn cw(c: char) -> usize {
    c.width().unwrap_or(0)
}
pub fn sw(s: &str) -> usize {
    s.chars().map(cw).sum()
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<Cell>,
    /// 描いた枠の題名と位置。訓練で、見るべき計器だけを明るく残すのに使う
    pub panels: Vec<(String, [i32; 4])>,
    /// 書く直前に文を置き換える(翻訳)
    pub lookup: Option<fn(&str) -> Option<&str>>,
    /// 配置の検査。Some なら、枠からのはみ出しと文字の重なりをここへ記録する
    pub faults: Option<Vec<String>>,
    /// 検査用: 各セルに文字を書いた文の番号(texts の添字+1)
    ink: Vec<u32>,
    texts: Vec<String>,
    /// 検査用: 描いた棒と大きな数字の位置 (x, y, 幅)
    bars: Vec<(i32, i32, i32)>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, cells: vec![BLANK; w * h], panels: vec![], lookup: None, faults: None, ink: vec![], texts: vec![], bars: vec![] }
    }
    pub fn set(&mut self, x: i32, y: i32, cell: Cell) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let (x, i) = (x as usize, y as usize * self.w + x as usize);
        // 全角の片割れを上書きするときは相方も消す
        if self.cells[i].cont && x > 0 && !cell.cont {
            self.cells[i - 1].ch = ' ';
        }
        if x + 1 < self.w && self.cells[i + 1].cont {
            self.cells[i + 1].cont = false;
            self.cells[i + 1].ch = ' ';
        }
        self.cells[i] = cell;
    }
    /// bg = None なら下地の色を残す(視界への重ね描き用)
    pub fn put(&mut self, x: i32, y: i32, s: &str, fg: Rgb, bg: Option<Rgb>) -> i32 {
        let s = self.lookup.and_then(|f| f(s)).unwrap_or(s);
        // 枠の中の文は、枠を越える前に省略記号で止める。言語が変わっても枠は崩れない
        if s.len() > 1 && (self.faults.is_some() || s.len() > 3) {
            let inside = self.panels.iter().rev().find(|(_, r)| x > r[0] && x < r[0] + r[2] - 1 && y >= r[1] && y < r[1] + r[3]).map(|(n, r)| (n.clone(), r[0] + r[2] - 1));
            let end = inside.as_ref().map_or(self.w as i32, |q| q.1);
            if self.faults.is_some() { self.inspect(x, y, s, end, inside.map_or("画面".into(), |q| q.0)); }
            if x + sw(s) as i32 > end {
                let mut o = String::new();
                for c in s.chars() { if x + (sw(&o) + cw(c) + 1) as i32 > end { break; } o.push(c); }
                if (end - x) > 0 { o.push('…'); }
                return self.write(x, y, &o, fg, bg);
            }
        }
        self.write(x, y, s, fg, bg)
    }
    fn inspect(&mut self, x: i32, y: i32, s: &str, end: i32, name: String) {
        if self.ink.is_empty() { self.ink = vec![0; self.w * self.h]; }
        let mut bad = vec![];
        if x + sw(s) as i32 > end { bad.push(format!("[{name}] はみ出し{}桁: {s}", x + sw(s) as i32 - end)); }
        self.texts.push(s.into());
        let id = self.texts.len() as u32;
        // 前後の空白は重なりに数えない
        let from = x + (sw(s) - sw(s.trim_start())) as i32;
        let to = (x + sw(s.trim_end()) as i32).min(end);
        // 視界と地図の札は、物の位置に置くので重なりを許す
        let free = ["FWD SENSOR", "TACTICAL", "ROUTE"].iter().any(|k| name.starts_with(k));
        if y >= 0 && (y as usize) < self.h && s.chars().any(|c| c.is_alphanumeric()) {
            // 前の文と隙間なく続くと、別の語が1語に読める
            let id_at = |i: i32| if i < 0 { 0 } else { self.ink[y as usize * self.w + i as usize] };
            let k = id_at(from - 1);
            if k != 0 && !free && from < self.w as i32 && id_at(from) != k && s.trim_start().starts_with(char::is_alphanumeric) {
                let old = self.texts[k as usize - 1].trim_end();
                if old.ends_with(|c: char| c.is_alphanumeric() || matches!(c, ')' | ']' | '%')) { bad.push(format!("[{name}] 隙間なし: 「{old}」に「{s}」")); }
            }
            if !free { for b in &self.bars { if b.1 == y && (from == b.0 + b.2 || to == b.0) { bad.push(format!("[{name}] 棒に密着: 「{s}」")); } } }
            let mut seen = 0;
            for i in from.max(0)..to.min(self.w as i32) {
                let k = &mut self.ink[y as usize * self.w + i as usize];
                if *k != 0 && *k != seen && !free { seen = *k; bad.push(format!("[{name}] 重なり: 「{}」に「{s}」", self.texts[*k as usize - 1])); }
                *k = id;
            }
        }
        self.faults.as_mut().unwrap().extend(bad);
    }
    fn write(&mut self, x: i32, y: i32, s: &str, fg: Rgb, bg: Option<Rgb>) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let w = cw(ch) as i32;
            if w == 0 {
                continue;
            }
            if y >= 0 && (y as usize) < self.h && cx >= 0 && ((cx + w) as usize) <= self.w {
                let b = bg.unwrap_or_else(|| self.cells[y as usize * self.w + cx as usize].bg);
                self.set(cx, y, Cell { ch, fg, bg: b, cont: false });
                if w == 2 {
                    self.set(cx + 1, y, Cell { ch: ' ', fg, bg: b, cont: true });
                }
            }
            cx += w;
        }
        cx
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, bg: Rgb) {
        self.bars.retain(|b| b.1 < y || b.1 >= y + h || b.0 < x || b.0 >= x + w);
        if !self.ink.is_empty() { for j in y.max(0)..(y + h).min(self.h as i32) { for i in x.max(0)..(x + w).min(self.w as i32) { self.ink[j as usize * self.w + i as usize] = 0; } } }
        for j in y..y + h {
            for i in x..x + w {
                self.set(i, j, Cell { ch: ' ', fg: pal::TEXT, bg, cont: false });
            }
        }
    }
    pub fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, title: &str, col: Rgb) {
        self.panels.push((title.into(), [x, y, w, h]));
        self.fill(x, y, w, h, pal::PANEL);
        let p = Some(pal::PANEL);
        for i in x + 1..x + w - 1 {
            self.put(i, y, "═", pal::FRAME, p);
            self.put(i, y + h - 1, "═", pal::FRAME, p);
        }
        for j in y + 1..y + h - 1 {
            self.put(x, j, "║", pal::FRAME, p);
            self.put(x + w - 1, j, "║", pal::FRAME, p);
        }
        self.put(x, y, "╔", pal::FRAME, p);
        self.put(x + w - 1, y, "╗", pal::FRAME, p);
        self.put(x, y + h - 1, "╚", pal::FRAME, p);
        self.put(x + w - 1, y + h - 1, "╝", pal::FRAME, p);
        if !title.is_empty() {
            let t = self.lookup.and_then(|f| f(title)).unwrap_or(title).to_string();
            self.put(x + 2, y, &format!(" {t} "), pal::BG, Some(col));
        }
    }
    /// keep の外側を暗くする
    pub fn dim_except(&mut self, keep: &[[i32; 4]], k: f32) {
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                if keep.iter().any(|r| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]) { continue; }
                let c = &mut self.cells[y as usize * self.w + x as usize];
                c.fg = c.fg.mix(pal::BG, k);
                c.bg = c.bg.mix(pal::BG, k);
            }
        }
    }
    /// 棒や大きな数字が、先に書いた文を隠したり、隙間なく接したりしていないか
    pub fn cover(&mut self, x: i32, y: i32, w: i32) {
        if self.faults.is_none() { return; }
        self.bars.push((x, y, w));
        if self.ink.is_empty() || y < 0 || y as usize >= self.h { return; }
        if let Some(k) = (x.max(0)..(x + w).min(self.w as i32)).map(|i| self.ink[y as usize * self.w + i as usize]).find(|k| *k != 0) { let m = format!("棒や数字が文字に重なる: {}", self.texts[k as usize - 1]); if let Some(f) = &mut self.faults { f.push(m); } }
        for i in [x - 1, x + w] {
            if i < 0 || i >= self.w as i32 { continue; }
            let k = self.ink[y as usize * self.w + i as usize];
            if k != 0 { let m = format!("棒に密着: 「{}」", self.texts[k as usize - 1]); if let Some(f) = &mut self.faults { f.push(m); } }
        }
    }
    /// 横棒。値 0..1、mark は限界線の位置
    pub fn bar(&mut self, x: i32, y: i32, w: i32, v: f32, col: Rgb, mark: Option<f32>) {
        let track = pal::TRACK;
        self.cover(x, y, w);
        let full = v.clamp(0.0, 1.0) * w as f32;
        for i in 0..w {
            let f = full - i as f32;
            let eighth = (f.clamp(0.0, 1.0) * 8.0).round() as usize;
            let ch = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'][eighth];
            self.set(x + i, y, Cell { ch, fg: col, bg: track, cont: false });
        }
        if let Some(m) = mark {
            let mx = x + ((m * w as f32) as i32).min(w - 1);
            let bg = if (mx - x) as f32 + 0.5 < full { col } else { track };
            self.set(mx, y, Cell { ch: '│', fg: pal::TEXT, bg, cont: false });
        }
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        for y in 0..self.h {
            for c in &self.cells[y * self.w..(y + 1) * self.w] {
                if !c.cont {
                    s.push(c.ch);
                }
            }
            s.push('\n');
        }
        s
    }

    /// 前フレームとの差分だけを出力する。DEC 2026 の同期出力で囲む。
    /// swap は、その端末で2桁になってしまう記号を別の字に替える
    pub fn diff(&self, prev: Option<&Canvas>, swap: impl Fn(char) -> char) -> String {
        let mut o = String::from("\x1b[?2026h");
        let prev = prev.filter(|p| p.w == self.w && p.h == self.h);
        let (mut fg, mut bg) = (None, None);
        for y in 0..self.h {
            let mut pen = usize::MAX; // 端末カーソルの想定位置
            for x in 0..self.w {
                let i = y * self.w + x;
                let c = self.cells[i];
                if c.cont {
                    continue;
                }
                let wide = x + 1 < self.w && self.cells[i + 1].cont;
                if let Some(p) = prev {
                    if p.cells[i] == c && (!wide || p.cells[i + 1] == self.cells[i + 1]) {
                        continue;
                    }
                }
                if pen != x {
                    let _ = write!(o, "\x1b[{};{}H", y + 1, x + 1);
                }
                if fg != Some(c.fg) {
                    let _ = write!(o, "\x1b[38;2;{};{};{}m", c.fg.0, c.fg.1, c.fg.2);
                    fg = Some(c.fg);
                }
                if bg != Some(c.bg) {
                    let _ = write!(o, "\x1b[48;2;{};{};{}m", c.bg.0, c.bg.1, c.bg.2);
                    bg = Some(c.bg);
                }
                o.push(swap(c.ch));
                // 全角の後は必ず位置を打ち直し、幅の解釈違いを隣へ波及させない
                pen = if wide { usize::MAX } else { x + 1 };
            }
        }
        o.push_str("\x1b[?2026l");
        o
    }

    /// 端末を使わずに見た目を確認するための SVG。
    pub fn to_svg(&self) -> String {
        let (cw_, ch_) = (9.0f32, 18.0f32);
        let hex = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2);
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {0} {1}\" width=\"{0}\" height=\"{1}\" shape-rendering=\"crispEdges\" font-family=\"'Cascadia Mono','BIZ UDGothic','MS Gothic',monospace\" font-size=\"15\"><rect width=\"100%\" height=\"100%\" fill=\"{2}\"/>\n",
            self.w as f32 * cw_, self.h as f32 * ch_, hex(pal::BG));
        for y in 0..self.h {
            let row = &self.cells[y * self.w..(y + 1) * self.w];
            let ty = y as f32 * ch_;
            let mut x = 0;
            while x < self.w {
                let b = row[x].bg;
                let st = x;
                while x < self.w && row[x].bg == b {
                    x += 1;
                }
                if b != pal::BG {
                    let _ = write!(s, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", st as f32 * cw_, ty, (x - st) as f32 * cw_, ch_, hex(b));
                }
            }
            for (x, c) in row.iter().enumerate() {
                if c.cont || c.ch == ' ' {
                    continue;
                }
                let tx = x as f32 * cw_;
                let mut r = |rx: f32, ry: f32, rw: f32, rh: f32| {
                    let _ = write!(s, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", tx + rx * cw_, ty + ry * ch_, rw * cw_, rh * ch_, hex(c.fg));
                };
                let q = |c: char| -> Option<u8> {
                    // 左上1 右上2 左下4 右下8
                    Some(match c {
                        '▘' => 1, '▝' => 2, '▀' => 3, '▖' => 4, '▌' => 5, '▞' => 6, '▛' => 7,
                        '▗' => 8, '▚' => 9, '▐' => 10, '▜' => 11, '▄' => 12, '▙' => 13, '▟' => 14, '█' => 15,
                        _ => return None,
                    })
                };
                if let Some(m) = q(c.ch) {
                    for k in 0..4 {
                        if m >> k & 1 == 1 {
                            r((k % 2) as f32 * 0.5, (k / 2) as f32 * 0.5, 0.5, 0.5);
                        }
                    }
                } else if let Some(n) = "▉▊▋▌▍▎▏".chars().position(|z| z == c.ch) {
                    r(0.0, 0.0, (7 - n) as f32 / 8.0, 1.0);
                } else if let Some(n) = "▁▂▃▄▅▆▇".chars().position(|z| z == c.ch) {
                    let h = (n + 1) as f32 / 8.0;
                    r(0.0, 1.0 - h, 1.0, h);
                } else if ('\u{2801}'..='\u{28FF}').contains(&c.ch) {
                    let m = c.ch as u32 - 0x2800;
                    for (k, (i, j)) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)].iter().enumerate() {
                        if m >> k & 1 == 1 { r(0.22 + *i as f32 * 0.42, 0.03 + *j as f32 * 0.186, 0.28, 0.13); }
                    }
                } else if let Some(d) = double_dirs(c.ch) {
                    // 二重線(1980年代の画面枠)
                    let (tw, th) = (1.0 / cw_, 1.0 / ch_);
                    let (gx, gy) = (0.14, 0.09);
                    for s in [-1.0f32, 1.0] {
                        if d & 1 != 0 { r(0.5 + s * gx, 0.0, tw, 0.5 + if d & 4 == 0 { (if (d & 2 != 0) == (s > 0.0) { -gy } else { gy }) + th } else { 0.0 }) }
                        if d & 4 != 0 { let y = if d & 1 == 0 { 0.5 + if (d & 2 != 0) == (s > 0.0) { gy } else { -gy } } else { 0.5 }; r(0.5 + s * gx, y, tw, 1.0 - y) }
                        if d & 2 != 0 { let x = if d & 8 == 0 { 0.5 + if (d & 1 != 0) == (s < 0.0) { gx } else { -gx } } else { 0.5 }; r(x, 0.5 + s * gy, 1.0 - x, th) }
                        if d & 8 != 0 { r(0.0, 0.5 + s * gy, 0.5 + if d & 2 == 0 { (if (d & 1 != 0) == (s < 0.0) { -gx } else { gx }) + tw } else { 0.0 }, th) }
                    }
                } else if let Some(d) = box_dirs(c.ch) {
                    let (tw, th) = (1.0 / cw_, 1.0 / ch_);
                    if d & 1 != 0 { r(0.5, 0.0, tw, 0.5 + th) }
                    if d & 2 != 0 { r(0.5, 0.5, 0.5, th) }
                    if d & 4 != 0 { r(0.5, 0.5, tw, 0.5) }
                    if d & 8 != 0 { r(0.0, 0.5, 0.5 + tw, th) }
                } else {
                    let e = match c.ch { '<' => "&lt;".into(), '>' => "&gt;".into(), '&' => "&amp;".into(), z => z.to_string() };
                    let _ = write!(s, "<text x=\"{}\" y=\"{}\" fill=\"{}\">{}</text>", tx, ty + 13.5, hex(c.fg), e);
                }
            }
            s.push('\n');
        }
        s.push_str("</svg>\n");
        s
    }
}

/// 上1 右2 下4 左8
fn box_dirs(c: char) -> Option<u8> {
    Some(match c {
        '─' => 10, '│' => 5, '┌' => 6, '┐' => 12, '└' => 3, '┘' => 9,
        '├' => 7, '┤' => 13, '┬' => 14, '┴' => 11, '┼' => 15,
        _ => return None,
    })
}

fn double_dirs(c: char) -> Option<u8> {
    Some(match c { '═' => 10, '║' => 5, '╔' => 6, '╗' => 12, '╚' => 3, '╝' => 9, _ => return None })
}

/// 記号が2桁幅で表示される端末向けの置き換え
pub fn to_ascii(c: char) -> char {
    match c {
        '─' | '═' => '-', '│' | '║' => '|', '╔' | '╗' | '╚' | '╝' => '+',
        '┌' | '┐' | '└' | '┘' | '├' | '┤' | '┬' | '┴' | '┼' => '+',
        '█' | '▉' | '▊' | '▋' | '▌' => '#',
        '▁'..='▇' => '_',
        '▀'..='▟' => ':',
        '▲' => '^', '▼' => 'v', '◀' => '<', '▶' | '▸' => '>',
        '●' | '◆' | '■' => '*', '○' | '◇' | '□' => 'o', '·' => '.',
        '↑' => '^', '↓' => 'v', '←' => '<', '→' => '>', '↗' | '↙' => '/', '↘' | '↖' => '\\',
        '▣' => '*', '┏' | '┓' | '┗' | '┛' => '+', '━' => '-', '┊' | '┃' => '|',
        'σ' => 's', 'ξ' => 'x', 'ω' => 'w', 'μ' | 'µ' => 'u', '°' => '\'', '℃' => 'C', '²' => '2', '…' => '.', '×' => 'x', '±' => '+', '√' => 'v', '¨' => '"',
        '\u{2800}' => ' ', '\u{2801}'..='\u{28FF}' => ':',
        c => c,
    }
}

/// 点字の点描(1セル = 横2×縦4点)。推移グラフとスコープだけに使う。
pub struct Dots {
    pub w: usize,
    pub h: usize,
    d: Vec<(u8, Rgb)>,
}
impl Dots {
    pub fn new(w: usize, h: usize) -> Self {
        Dots { w, h, d: vec![(0, pal::DIM); w * h] }
    }
    pub fn dot(&mut self, x: i32, y: i32, c: Rgb) {
        if x < 0 || y < 0 || x >= 2 * self.w as i32 || y >= 4 * self.h as i32 {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        let bit = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]][y % 4][x % 2];
        let e = &mut self.d[y / 4 * self.w + x / 2];
        e.0 |= bit;
        e.1 = c;
    }
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb) {
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil().clamp(1.0, 2000.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.dot((a.0 + (b.0 - a.0) * t).round() as i32, (a.1 + (b.1 - a.1) * t).round() as i32, c);
        }
    }
    pub fn blit(&self, cv: &mut Canvas, x: i32, y: i32) {
        for j in 0..self.h {
            for i in 0..self.w {
                let (m, c) = self.d[j * self.w + i];
                if m != 0 {
                    let ch = char::from_u32(0x2800 + m as u32).unwrap();
                    cv.put(x + i as i32, y + j as i32, &ch.to_string(), c, None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 検査そのものの検査: はみ出し・重なり・語のくっつきを1件ずつ見つける
    #[test]
    fn inspector_finds_each_kind_of_fault() {
        let mut c = Canvas::new(20, 5);
        c.faults = Some(vec![]);
        c.panel(0, 0, 12, 5, "", pal::GREEN);
        c.put(2, 1, "fits", pal::TEXT, None);
        assert!(c.faults.as_ref().unwrap().is_empty(), "{:?}", c.faults);
        c.put(2, 2, "too long here", pal::TEXT, None);
        c.put(3, 1, "over", pal::TEXT, None);
        c.put(2, 3, "ab", pal::TEXT, None);
        c.put(4, 3, "cd", pal::TEXT, None);
        let f = c.faults.take().unwrap();
        assert_eq!(f.len(), 3, "{f:?}");
        assert!(f[0].contains("はみ出し") && f[1].contains("重なり") && f[2].contains("隙間なし"), "{f:?}");
        assert!(c.to_text().lines().nth(2).unwrap().contains("too long…"));
    }
    #[test]
    fn overwriting_half_of_a_wide_char_clears_the_other_half() {
        let mut c = Canvas::new(6, 1);
        c.put(0, 0, "日本", pal::TEXT, None);
        c.put(1, 0, "x", pal::TEXT, None);
        assert_eq!(c.to_text(), " x本  \n");
        c.put(2, 0, "y", pal::TEXT, None);
        assert_eq!(c.to_text(), " xy   \n");
    }
    #[test]
    fn unchanged_frame_sends_nothing() {
        let mut c = Canvas::new(40, 4);
        c.put(0, 0, "姿勢 OK", pal::TEXT, None);
        assert_eq!(c.diff(Some(&c), |c| c), "\x1b[?2026h\x1b[?2026l");
    }
    /// 語と数字、括弧と語も、隙間が無ければ見つける
    #[test]
    fn words_and_numbers_need_a_gap() {
        for (a, b, n) in [("Done", "2. Plant", 1), ("(3.2)", "Fall", 1), ("Done", "Fall", 1), ("Done:", "Fall", 0)] {
            let mut c = Canvas::new(40, 3);
            c.faults = Some(vec![]);
            let x = c.put(4, 1, a, pal::TEXT, None);
            c.put(x, 1, b, pal::TEXT, None);
            assert_eq!(c.faults.unwrap().len(), n, "{a}{b}");
        }
    }
    /// 棒のすぐ隣まで来た文を、どちらを先に描いても見つける。1桁空いていれば何も言わない
    #[test]
    fn text_touching_a_bar_is_a_fault() {
        let look = |f: &dyn Fn(&mut Canvas)| { let mut c = Canvas::new(40, 3); c.faults = Some(vec![]); f(&mut c); c.faults.unwrap().len() };
        let t = |c: &mut Canvas, x: i32| { c.put(x, 1, "Cruise", pal::TEXT, None); };
        let b = |c: &mut Canvas| c.bar(10, 1, 8, 0.5, pal::GREEN, None);
        for (x, n) in [(4, 1), (3, 0), (18, 1), (19, 0)] {
            assert_eq!(look(&|c| { t(c, x); b(c); }), n, "文が先 {x}");
            assert_eq!(look(&|c| { b(c); t(c, x); }), n, "棒が先 {x}");
        }
        // 上に開いた窓の文は、隠れた棒とは比べない
        assert_eq!(look(&|c| { b(c); c.fill(0, 0, 40, 3, pal::BG); t(c, 4); }), 0);
    }
}
