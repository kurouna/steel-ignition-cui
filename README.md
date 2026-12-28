# STEEL IGNITION

日本語 | [English](README.en.md) | [简体中文](README.zh-CN.md) | [한국어](README.ko.md)

**窓のない操縦席で、計器だけを頼りに、壊れかけた24トンの二足機を歩いて帰らせる。** 文字端末で動く、一人称のロボット操縦シミュレータです。

**[steel-ignition.exe をダウンロード](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe)**(Windows 11) ・ **[Linux 版](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz)**(x86_64) ・ [macOS 版](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-macos-arm64.tar.gz)(Apple シリコン) ・ [全リリース](https://github.com/kurouna/steel-ignition-cui/releases)

![高架を渡り、主砲を捨て、急ぎすぎて倒れるまで](docs/demo.webp)

見た目は1980年代の管制端末、中身は2026年の物理計算です。描画を文字に任せて空いたCPUで、「5秒後に倒れているか」を毎秒数万通り計算し、転倒する確率を先に見せます。撃つか、止まるか、荷を捨てるか。結果が見えた状態で決めるゲームです。

たとえばこんな場面です。

- 潮が引くまで55秒、回収船まで130m。のんびり歩けば置いて行かれ、急げば傷んだ右膝が保たない。
- 敵の主砲がこちらを狙っている。撃ち返せば止められる。ただし、歩きながら横へ撃てば、反動で4回に1回は転ぶ。
- 高架の床は23tまで、機体は24t以上。主砲、燃料、持ち帰るはずの荷物。どれを捨てて渡るか。

転倒に台本はありません。線形倒立振子と捕捉点、支持多角形、摩擦、油圧の遅れを0.01秒刻みで計算し、足が間に合わなくなった時に倒れます。式と定数、省いたものは[物理の解説](docs/PHYSICS.md)にあります。

## 遊び方

[steel-ignition.exe](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe) を保存し、Windows Terminal から起動してください。署名していないので、初回にWindowsの警告が出ることがあります。ファイルの SHA-256 は[リリースのページ](https://github.com/kurouna/steel-ignition-cui/releases/latest)に載せています。

Linux では [steel-ignition-linux-x86_64.tar.gz](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz) を展開して起動します。追加のライブラリは要りません。

```sh
tar xzf steel-ignition-linux-x86_64.tar.gz
./steel-ignition
```

ソースから動かす場合は [Rust](https://rustup.rs/) が要ります。

```powershell
git clone https://github.com/kurouna/steel-ignition-cui.git
cd steel-ignition-cui
cargo run --release
```

Windows Terminal を `F11` で全画面にし、`Ctrl` + `-` で文字を縮めて、280×72桁前後にしてください。最小は180×50桁です。

初めての方は、タイトルの一番上にある「操作訓練」(約3分)からどうぞ。表示言語はOSに合わせて選ばれ、タイトルの `L` で変えられます。

| 種類 | 内容 |
|---|---|
| はじめての帰り道 | 敵は1機、期限に余裕のある短い帰り道。訓練の次はここから |
| フリーライド | 敵も期限も無い練習。新品の機体か、傷んだ機体かを選べる。港の街はどこまでも続く |
| 契約 灰浜の三本 | 帰り道3本を続けて歩く。壊れた所は持ち越し、少ない予算でどこを直すかを選ぶ。2本目は高架か操車場で、いまの機体での転倒率を比べてから決める |
| 今日の任務 | 日付(世界標準時)で決まる、世界中で同じ1本 |
| 往復 灰浜第三埠頭 | 装備を選び、エンジンをかけ、荷物を取りに行って帰る |
| 帰り道の任務 | 4つ。期限、霧、風と床の重量制限、封鎖線と、得な作戦がそれぞれ違う |
| ランダム任務 | 5桁の番号から地形・敵・天候・出来事を作る。同じ番号なら同じ条件 |

撃破は目的ではありません。回収船まで歩いて帰り、膝をついてエンジンを止めれば成功です。出発前に、やること・危ないこと・打つ手が1画面で出ます。最高点、称号、最短時間はタイトル画面に残ります。

整備と契約の修理では、歩き方の設定(歩行調整)も選べます。膝を冷やすか、踏み直しを速くするか、左右の傷の差をならすか。どれが得かは、機体の傷み方で変わります。

## 操作

![操縦画面](docs/screens/ja-cockpit.png)

| キー | 働き | キー | 働き |
|---|---|---|---|
| `W` `S` / `X` | 速度を上げる・下げる / 停止 | `F` | 強スキャン。よく当たるが見つかる |
| `A` `D` / `Q` `E` | 機体 / 胴体の向き | `J` | 主砲・荷物・燃料などを捨てる |
| `T` / `Z` | 敵へ向く / 別の敵 | `L` | ライト |
| `B` | 踏ん張る | `I` | 油漏れを止める |
| `Space` / `1`〜`3` | 発射 / 武器 | `O` | 浮いた電力を脚へ |
| `Tab` | 狙う部位 | `R` | ラジエーターの開け閉め |
| `V` / `G` | センサー / 点の描き方 | `K` | 荷物を抱える、回収船で膝をつく |
| `N` | 次の一手の案内を出す・消す | `M` | 音を出す・消す |
| `H` / `Esc` | 操作一覧 / 停止 | `:` | コマンドを打つ。打てる物の一覧が出る |

迷ったら、照準の下に出る「次の一手」を見てください。いま押すとよいキーが出ます。転倒が近い時と初めて狙われた時は、時間の進みも自動で遅くなります。慣れたら `N` で消せます。

目的地までの距離と曲がる向きは、視界の上の緑の帯にいつも出ます。視界に立つ緑の柱がその場所です。

任務は途中でやめられます。`Esc` から抜けても、窓をそのまま閉じても、タイトルで同じ任務を選べば続きから始まります。`R` を押せば最初からやり直せます(契約を除く)。

![事後検証の画面](docs/screens/ja-review.png)

倒れたり帰還したりすると、原因と「別の操作をしていたらどうなったか」を同じ物理で計算し直して見せます。`Y` で結果を文字のカードにしてコピーできます。

`C` を押すと、その1本を丸ごと再生できるコードをコピーします。受け取った人は、タイトルの「リプレイを見る」に貼るか、次のように起動すると、同じ操作を同じ物理で見られます。見終わったら `T` で同じ条件に挑めます。コードは同じバージョンどうしで使えます。

```powershell
./steel-ignition.exe --replay SI1.…
```

![タイトル画面](docs/screens/ja-title.png)

記録と、途中の任務・契約は、Windowsでは `%APPDATA%\steel-ignition\profile.txt`、Linuxでは `~/.config/steel-ignition/profile.txt` に保存します。通信はしません。

## 中身を増やす

| 増やすもの | 場所 |
|---|---|
| 任務・地図・途中の出来事・敵・装備・修理 | `crates/si-game/src/tables/` の表に1行足す |
| 言語 | `game/lang/` に翻訳ファイルを1つ置く。書き方は [en.txt](game/lang/en.txt) と同じ |

増やした後は `cargo test --workspace` を実行してください。どの作戦でも帰れない任務、全任務で同じ作戦が最善になる偏り、訳し忘れ、どれかの言語での文字のはみ出しがあると失敗します。

設計と、そう決めた理由は[企画書](docs/PLAN.md)にあります。

## 開発

```powershell
cargo test --workspace
cargo build --release
python tools/e2e.py target/release/steel-ignition.exe
```

`tools/e2e.py` は本物のコンソールを開き、キーを送って画面を読み取る通し試験です(Windows専用)。端末を開かずに1画面だけ書き出すには `--shot` を使います。使い方は `cargo run --release -- --help` で出ます。

録画は次のコマンドで作れます。2つ目と3つ目には Microsoft Edge が要ります。動画には効果音も入ります。3つ目は、このページの先頭にあるアニメーション WebP です。

```powershell
cargo run --release -- --demo frames.bin
python tools/record/record.py frames.bin demo.mp4
python tools/record/record.py frames.bin docs/demo.webp --webp 2335,2975,4,960,1.2
```

## いまの制限

- 作者が動かして確かめたのは Windows 11 です。Linux 版は、仮想端末(240×60桁)で最初の任務を最後まで遊べたと報告を受けています。macOS 版(Apple シリコン)は GitHub Actions の自動試験だけで、実際の端末では確かめていません。署名が無いので、初回は macOS に止められます。
- 英語・中国語・韓国語の訳は、母語話者の確認を受けていません。直した方がよい所があれば教えてください。
- Linux の音は、`pacat`・`pw-cat`・`aplay` のどれかが入っていれば鳴ります。実際の音はまだ確かめていません。macOS 版は無音です。

## ライセンス

[MIT](LICENSE)
