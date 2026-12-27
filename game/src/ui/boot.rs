//! 冷間起動。手順を1つずつ実行し、系統を順に立ち上げる。
use super::*;
use si_game::run::QUICK;
pub const STEPS: [(&str, &str, &str); 8] = [
    ("補助エンジン始動", "APU", "電源の種。ここが無いと何も点かない"), ("メインエンジン点火", "TURBINE", "1200kWの発電。立ち上がりは約4秒遅れる"), ("メイン電源オン", "BUS A-D", "脚・火器・センサー・冷却へ電気を配る"),
    ("油圧を上げる", "HYD A/B", "35MPa。冷えた油は粘く、暖まるまで鈍い"), ("ジャイロ調整", "GYRO x3", "傾きの基準。3基で多数決を取る"), ("距離センサー", "LIDAR", "この機体に窓は無い。外界は点群で見る"),
    ("先読み計算機", "FORESIGHT", "毎秒数万通りの未来を計算し、転倒を予告する"), ("バランス制御", "BALANCE", "ここで初めて自分の脚で立つ")];

pub fn draw(cv: &mut Canvas, a: &App, n: usize) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    header(cv, a, "COLD START");
    title::logo(cv, 3);
    let s = "KRG-7 KAGARI  MACHINE MONITOR  VER 7.02      灰浜重機械工業    (C) 1986-2084";
    cv.put((w - sw(s) as i32) / 2, 9, s, DIM, None);
    let cw = (w - 6) / 3;
    let ph = h - 16;
    // 左: 機体の自己診断。端末側の計測値は [F9] で別に出す
    cv.panel(1, 11, cw, ph, "SELF TEST", GREEN);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let post: Vec<(String, String, Rgb)> = vec![
        ("MACHINE MONITOR ROM".into(), "OK".into(), GREEN), ("ジャイロ 3基の一致".into(), "OK".into(), GREEN), ("歩行制御 模型照合".into(), "OK".into(), GREEN), (t!("先読み {0}通り x 5秒", a.play.as_ref().map_or(2048, |s| s.oracle.paths())), "OK".into(), GREEN), ("油圧 A系 保圧".into(), "OK".into(), GREEN),
        ("油圧 B系 保圧".into(), "つなぎ目 にじみ".into(), CAUTION),
        ("右膝シリンダ 交換後 運転時間".into(), "0.4 h".into(), CAUTION), ("前回任務の損傷記録".into(), "2件".into(), CAUTION)];
    let shown = (a.t * 7.0) as usize;
    for (i, (s, b, c)) in post.iter().enumerate().take(shown) {
        let y = 13 + i as i32 * 2;
        let x = cv.put(3, y, s, TEXT, None);
        for k in x + 1..cw - 14 { cv.put(k, y, ".", FRAME, None); }
        right(cv, cw - 1, y, b, *c);
    }
    if shown > post.len() { cv.put(3, 13 + post.len() as i32 * 2 + 1, "READY", GREEN, None); if (a.t * 2.0) as i32 % 2 == 0 { cv.put(9, 13 + post.len() as i32 * 2 + 1, "█", GREEN, None); } }
    let mut ly = 13 + post.len() as i32 * 2 + 3;
    if a.opts.diag {
        cv.put(3, ly, &t!("端末 {0}x{1}桁  演算 {2}並列  描画 {3}ms", w, h, cores, format!("{:.1}", a.meter.draw_ms)), CMD, None);
        ly += 2;
    }
    if ly + 12 < 11 + ph && cw > 66 {
        cv.put(3, ly, "運転記録", DIM, None);
        for (i, (d, t, r, c)) in [("2084-10-02", "灰浜 第一埠頭  回収", "帰還  左足首 摩耗", TEXT), ("2084-10-11", "灰浜 変電所    調査", "帰還  損傷なし", TEXT), ("2084-10-19", "灰浜 貯油区    回収", "転倒1回  頭部センサー 交換", CAUTION),
            ("2084-10-27", "灰浜 第二埠頭  救難", "中止  右膝 シリンダ破断", WARN), ("2084-11-06", "整備場        試運転", "右膝 交換  合格", TEXT)].iter().enumerate() {
            cv.put(3, ly + 2 + i as i32 * 2, d, DIM, None);
            cv.put(16, ly + 2 + i as i32 * 2, t, TEXT, None);
            cv.put(40, ly + 2 + i as i32 * 2, r, *c, None);
        }
    }
    // 中: 手順
    let mx = 2 + cw;
    cv.panel(mx, 11, cw, ph, "起動手順", CAUTION);
    for (i, (name, e, why)) in STEPS.iter().enumerate() {
        let y = 13 + i as i32 * ((ph - 9) / 8).max(3);
        if y + 1 > 11 + ph - 7 { break; }
        let (m, c) = if i < n { (" OK ", GREEN) } else if i == n { ("NEXT", CAUTION) } else { (" -- ", FRAME) };
        cv.put(mx + 3, y, m, BG, Some(c));
        cv.put(mx + 9, y, &t!("{0}. {1}", (i + 1), name), if i <= n { TEXT } else { DIM }, None);
        right(cv, mx + cw - 3, y, e, if i <= n { TEXT } else { FRAME });
        cv.put(mx + 9, y + 1, why, if i == n { CMD } else { DIM }, None);
    }
    // 暖機を省く選択。得と損を並べて見せる
    let y = 11 + ph - 6;
    cv.put(mx + 3, y, "[Q] 短縮起動", CAUTION, None);
    cv.put(mx + 7, y + 1, &clip(&t!("期限 +{0}秒。油が冷たく、しばらく脚の力が7割", format!("{QUICK:.0}")), cw as usize - 10), DIM, None);
    let y = 11 + ph - 3;
    if n < STEPS.len() { cv.put(mx + 3, y, &t!(" Enter  {0} を実行 ", (STEPS[n].0)), BG, Some(CMD)); } else { cv.put(mx + 3, y, " Enter  出撃 ", BG, Some(GREEN)); }
    right(cv, mx + cw - 2, y, "[A] 自動で全手順", DIM);
    // 右: 系統の状態。進めるほど立ち上がる
    let rx = mx + cw + 1;
    let rw = w - rx - 1;
    cv.panel(rx, 11, rw, ph, "系統の状態", GREEN);
    let ax = rx + 3;
    let gap = if ph > 44 { 3 } else { 2 };
    let sys = [("補助エンジン", 0, "28 V", 1.0), ("メインエンジン", 1, "420 kW", 0.64), ("メイン電源", 2, "600 V", 1.0), ("油圧ポンプ A/B", 3, "34.1 / 33.8 MPa", 0.90), ("冷却・放熱", 2, "ラジエーター 開", 1.0),
        ("ジャイロ x3", 4, "一致  傾き 0.2°", 1.0), ("LIDAR 96ch", 5, "86,400 点/秒", 0.90), ("先読み計算機", 6, "稼働", 1.0), ("バランス制御", 7, "直立  余裕 66cm", 0.66)];
    for (i, (name, k, s, v)) in sys.iter().enumerate() {
        let y = 13 + i as i32 * gap;
        let on = n > *k;
        cv.put(ax, y, name, if on { TEXT } else { DIM }, None);
        cv.bar(ax + 19, y, rw - 43, if on { *v } else { 0.0 }, GREEN, None);
        right(cv, rx + rw - 3, y, if on { s } else { "---" }, if on { GREEN } else { FRAME });
    }
    let y = 13 + sys.len() as i32 * gap + 1;
    if y + 8 < 11 + ph {
        cv.put(ax, y, "整備長より", DIM, None);
        for (i, s) in ["右膝は換えたばかりだ。慣らしが済むまで無茶をするな。", "おまえさんが走らせたい時と、膝が走れる時は違う。", "計器の「先読み」を見ろ。倒れる未来は、倒れる前に見える。"].iter().flat_map(|s| fold(tr(s), rw as usize - 6)).enumerate() { if y + 2 + (i as i32) < 11 + ph - 1 { cv.put(ax, y + 2 + i as i32, &s, TEXT, None); } }
    }
    cv.put(1, h - 2, "この機体に窓は無い。あなたの端末が、機体の表示装置そのものです。", DIM, None);
    cv.put(1, h - 1, "Enter 次の手順   A 自動   Q 短縮起動   H 操作一覧   Esc 停止", DIM, None);
}
