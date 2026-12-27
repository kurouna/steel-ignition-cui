# STEEL IGNITION

日本語 | [English](README.en.md) | [简体中文](README.zh-CN.md) | [한국어](README.ko.md)

**窓のない操縦席で、計器だけを頼りに、壊れかけた24トンの二足機を歩いて帰らせる。** 文字端末で動く、一人称のロボット操縦シミュレータです。

**[steel-ignition.exe をダウンロード](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe)**(Windows 11) ・ **[Linux 版](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz)**(x86_64) ・ [全リリース](https://github.com/kurouna/steel-ignition-cui/releases)

![高架を渡り、主砲を捨て、急ぎすぎて倒れるまで](docs/demo.gif)

見た目は1980年代の管制端末、中身は2026年の物理計算です。描画を文字に任せて空いたCPUで、「5秒後に倒れているか」を毎秒数万通り計算し、転倒する確率を先に見せます。撃つか、止まるか、荷を捨てるか。結果が見えた状態で決めるゲームです。

たとえばこんな場面です。

- 潮が引くまで55秒、艀まで130m。のんびり歩けば置いて行かれ、急げば傷んだ右膝が保たない。
- 敵の主砲がこちらを狙っている。撃ち返せば止められる。ただし、歩きながら横へ撃てば、反動で4回に1回は転ぶ。
- 高架の床は23tまで、機体は24t以上。主砲、燃料、持ち帰るはずの容器。どれを捨てて渡るか。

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
| はじめての帰路 | 敵は1機、期限に余裕のある短い帰り道。訓練の次はここから |
| フリーライド | 敵も期限も無い練習。新品の機体か、傷んだ機体かを選べる。港の街はどこまでも続く |
| 契約 灰浜の三本 | 帰路3本を続けて歩く。壊れた所は持ち越し、少ない予算でどこを直すかを選ぶ。2本目は高架か操車場で、いまの機体での転倒率を比べてから決める |
| 今日の任務 | 日付(協定世界時)で決まる、世界中で同じ1本 |
| 全行程 | 装備を選び、主機を起こし、容器を取りに行って帰る |
| 帰路 | 4つの任務。期限、霧、風と床の重量制限、封鎖線と、得な作戦がそれぞれ違う |
| ランダム任務 | 5桁の番号から地形・敵・天候・出来事を作る。同じ番号なら同じ条件 |

撃破は目的ではありません。艀まで歩いて帰り、膝をついて主機を止めれば成功です。出発前に、やること・危ないこと・打つ手が1画面で出ます。最高点、称号、最短時間はタイトル画面に残ります。

整備と契約の修理では、歩き方の設定(歩行調整)も選べます。膝を冷やすか、踏み直しを速くするか、左右の傷の差をならすか。どれが得かは、機体の傷み方で変わります。

## 操作

![操縦画面](docs/screens/ja-cockpit.png)

| キー | 働き | キー | 働き |
|---|---|---|---|
| `W` `S` / `X` | 速度を上げる・下げる / 停止 | `F` | 強測距。よく当たるが見つかる |
| `A` `D` / `Q` `E` | 機体 / 胴体の向き | `J` | 主砲・容器・燃料などを捨てる |
| `T` / `Z` | 敵へ向く / 別の敵 | `L` | 灯火 |
| `B` | 踏ん張る | `I` | 漏れた油圧を隔離 |
| `Space` / `1`〜`3` | 発射 / 武器 | `O` | 浮いた電力を脚へ |
| `Tab` | 狙う部位 | `R` | 放熱器の開閉 |
| `V` / `G` | センサ / 点の描き方 | `K` | 容器を抱える、艀で膝をつく |
| `N` | 次の一手の案内を出す・消す | `M` | 音を出す・消す |
| `H` / `Esc` | 操作一覧 / 停止 | `:` | 命令を打つ(`iso b` など) |

迷ったら、照準の下に出る「次の一手」を見てください。いま押すとよいキーが出ます。転倒が近い時と初めて狙われた時は、時間の進みも自動で遅くなります。慣れたら `N` で消せます。

![事後検証の画面](docs/screens/ja-review.png)

倒れたり帰還したりすると、原因と「別の操作をしていたらどうなったか」を同じ物理で計算し直して見せます。`Y` で結果を文字のカードにしてコピーできます。

`C` を押すと、その1本を丸ごと再生できる符号をコピーします。受け取った人は、タイトルの「リプレイを見る」に貼るか、次のように起動すると、同じ操作を同じ物理で見られます。見終わったら `T` で同じ条件に挑めます。符号は同じ版どうしで使えます。

```powershell
./steel-ignition.exe --replay SI1.…
```

![タイトル画面](docs/screens/ja-title.png)

記録と進行中の契約は、Windowsでは `%APPDATA%\steel-ignition\profile.txt`、Linuxでは `~/.config/steel-ignition/profile.txt` に保存します。通信はしません。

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

録画は次のコマンドで作れます。2つ目と3つ目には Microsoft Edge が要ります。動画には効果音も入ります。3つ目は、このページの先頭にある GIF です。

```powershell
cargo run --release -- --demo frames.bin
python tools/record/record.py frames.bin demo.mp4
python tools/record/record.py frames.bin docs/demo.gif --gif 2330,2975,4,1200,1.2
```

## いまの制限

- 人が動かして確かめたのは Windows 11 だけです。Linux 版は GitHub Actions の自動試験だけで、実際の端末での見え方は確かめていません。macOS は未確認です。
- 英語・中国語・韓国語の訳は、母語話者の確認を受けていません。直した方がよい所があれば教えてください。
- 音が出るのは Windows だけです。Linux 版は無音です。

## ライセンス

[MIT](LICENSE)
