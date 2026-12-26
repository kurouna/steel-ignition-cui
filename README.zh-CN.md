# STEEL IGNITION

[日本語](README.md) | [English](README.en.md) | 简体中文 | [한국어](README.ko.md)

**没有窗户的驾驶舱，一台快要散架的24吨双足机。只靠仪表，把它走回家。** 这是一款在文字终端里运行的第一人称机甲驾驶模拟器。

![驾驶画面](docs/screens/zh-cockpit.png)

外观像20世纪80年代的控制终端，内部是2026年的物理计算。画面用文字绘制，省下的CPU每秒推演数万种未来，提前告诉你5秒内跌倒的概率。开火、停下，还是丢掉货物，你可以看着概率做决定。

## 开始游戏

需要 [Rust](https://rustup.rs/)。

```powershell
git clone https://github.com/kurouna/steel-ignition-cui.git
cd steel-ignition-cui
cargo run --release
```

请在 Windows Terminal 中按 `F11` 全屏，再用 `Ctrl` + `-` 缩小文字，使窗口达到约280×72个字符。最小为180×50。

第一次玩请从标题画面最上方的“操作训练”开始，约3分钟。显示语言跟随操作系统，可在标题画面按 `L` 切换。

| 模式 | 内容 |
|---|---|
| 合约 | 连续完成三段归途。损伤会保留到下一段，预算有限，要选择修哪里 |
| 全程 | 选择装备，冷启动，取回容器再走回来 |
| 归途 | 四个任务：期限紧、大雾、强风与限重桥面、封锁线。每个任务适合的打法都不同 |
| 随机任务 | 由五位编号生成地形、敌人、天气和事件。编号相同，条件就相同 |

击毁敌人不是目的。走到驳船，跪下并关闭主机，就算成功。最高分和最短时间会显示在标题画面上。

## 操作

| 按键 | 作用 | 按键 | 作用 |
|---|---|---|---|
| `W` `S` / `X` | 加速、减速 / 停止 | `F` | 强测距：更准，但更容易暴露 |
| `A` `D` / `Q` `E` | 机体 / 躯干转向 | `J` | 丢弃主炮、容器、燃料等 |
| `T` / `Z` | 朝向敌人 / 切换敌人 | `L` | 灯光 |
| `B` | 站稳 | `I` | 隔离泄漏的液压系统 |
| `Space` / `1`〜`3` | 开火 / 武器 | `O` | 把多余电力送往腿部 |
| `Tab` | 瞄准部位 | `R` | 散热器 |
| `V` / `G` | 传感器 / 点的画法 | `K` | 抱起容器，在驳船处跪下 |
| `H` / `Esc` | 操作列表 / 暂停 | `:` | 输入命令，例如 `iso b` |

拿不准时，看主画面下方的 FORESIGHT(预测)。显示红色时，减速或站稳更安全。

![事后检证](docs/screens/zh-review.png)

跌倒或返回之后，游戏会显示原因，并用同一套物理重新计算“如果换一种操作会怎样”。按 `Y` 可以复制纯文字的成绩卡。

![标题画面](docs/screens/zh-title.png)

在 Windows 上，记录保存在 `%APPDATA%\steel-ignition\profile.txt`。游戏不使用网络。

## 增加内容

| 要增加的内容 | 位置 |
|---|---|
| 任务、地图、事件、敌人、装备、维修 | 在 `crates/si-game/src/tables/` 的表中加一行 |
| 语言 | 在 `game/lang/` 中放一个翻译文件，格式与 [en.txt](game/lang/en.txt) 相同 |

之后请运行 `cargo test --workspace`。如果某个任务用任何打法都回不来、所有任务的最佳打法都一样、有漏译，或某种语言的文字超出边框，测试就会失败。

设计内容和理由见[企划书](docs/PLAN.md)(日语)。

## 开发

```powershell
cargo test --workspace
cargo build --release
python tools/e2e.py target/release/steel-ignition.exe
```

`tools/e2e.py` 会打开真正的控制台，发送按键并读取画面(仅限 Windows)。不打开终端、只输出一个画面时使用 `--shot`，选项可用 `cargo run --release -- --help` 查看。

用下面两条命令可以录制演示。第二条需要 Microsoft Edge。

```powershell
cargo run --release -- --demo frames.bin
python tools/record/record.py frames.bin demo.mp4
```

## 目前的限制

- 只在 Windows 11 上确认过。Linux 和 macOS 尚未测试。
- 英语、中文和韩语译文还没有经过母语者检查，欢迎指正。
- 进行中的合约不会保存，退出游戏后就会消失。
- 没有声音。

## 许可证

[MIT](LICENSE)
