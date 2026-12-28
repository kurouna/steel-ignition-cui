# STEEL IGNITION

[日本語](README.md) | [English](README.en.md) | 简体中文 | [한국어](README.ko.md)

**没有窗户的驾驶舱，一台快要散架的24吨双足机。只靠仪表，把它走回家。** 这是一款在文字终端里运行的第一人称机甲驾驶模拟器。

**[下载 steel-ignition.exe](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe)**(Windows 11) · **[Linux 版](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz)**(x86_64) · [macOS 版](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-macos-arm64.tar.gz)(Apple 芯片) · [全部版本](https://github.com/kurouna/steel-ignition-cui/releases)

![走过高架桥，丢掉主炮，最后因速度过快而跌倒](docs/demo.webp)

外观像20世纪80年代的控制终端，内部是2026年的物理计算。画面用文字绘制，省下的CPU每秒推演数万种未来，提前告诉你5秒内跌倒的概率。开火、停下，还是丢掉货物，你可以看着概率做决定。

例如这些场面：

- 55秒后退潮，离驳船还有130米。慢慢走会被丢下，走快了受损的右膝又撑不住。
- 敌人的主炮正在瞄准你。还击可以让它停下，但边走边向侧面开炮，四次里有一次会被后坐力掀倒。
- 高架桥面限重23吨，而机体超过24吨。主炮、燃料，还是要带回去的货箱，丢掉哪一个才能过去？

跌倒没有剧本。游戏以0.01秒为步长计算线性倒立摆与捕获点、支撑多边形、摩擦和液压延迟，下一步来不及落脚时才会跌倒。公式、常数和省略的部分见[物理说明](docs/PHYSICS.md)(日语)。

## 开始游戏

下载 [steel-ignition.exe](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe)，在 Windows Terminal 中启动。文件没有签名，第一次运行时 Windows 可能会显示警告。SHA-256 见[发布页面](https://github.com/kurouna/steel-ignition-cui/releases/latest)。

在 Linux 上，解压 [steel-ignition-linux-x86_64.tar.gz](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz) 后启动即可，不需要额外的库。

```sh
tar xzf steel-ignition-linux-x86_64.tar.gz
./steel-ignition
```

从源代码运行需要 [Rust](https://rustup.rs/)。

```powershell
git clone https://github.com/kurouna/steel-ignition-cui.git
cd steel-ignition-cui
cargo run --release
```

请在 Windows Terminal 中按 `F11` 全屏，再用 `Ctrl` + `-` 缩小文字，使窗口达到约280×72个字符。最小为180×50。

第一次玩请从标题画面最上方的“操作训练”开始，约3分钟。显示语言跟随操作系统，可在标题画面按 `L` 切换。

| 模式 | 内容 |
|---|---|
| 第一次归途 | 只有一个敌人、时间充裕的短途。训练之后从这里开始 |
| 自由驾驶 | 没有敌人和时限的练习，可选全新机体或受损机体。港口街区无边无际 |
| 合约 | 连续完成三段归途。损伤会保留到下一段，预算有限，要选择修哪里。第二段在高架桥和编组站之间选择，可以先比较当前机体在两处的跌倒率 |
| 今日任务 | 由日期(协调世界时)决定，全世界同一任务 |
| 全程 | 选择装备，冷启动，取回货箱再走回来 |
| 归途 | 四个任务：期限紧、大雾、强风与限重桥面、封锁线。每个任务适合的打法都不同 |
| 随机任务 | 由五位编号生成地形、敌人、天气和事件。编号相同，条件就相同 |

击毁敌人不是目的。走到驳船，跪下并关闭主机，就算成功。每次出发前会用一个画面列出要做的事、危险和对策。最高分、称号和最短时间会显示在标题画面上。

在整备和合约修理时，还可以选择步态调校：让膝部更凉、让补步更快，或者用强侧腿分担弱侧。哪一种更划算，取决于机体的损伤情况。

## 操作

![驾驶画面](docs/screens/zh-cockpit.png)

| 按键 | 作用 | 按键 | 作用 |
|---|---|---|---|
| `W` `S` / `X` | 加速、减速 / 停止 | `F` | 强测距：更准，但更容易暴露 |
| `A` `D` / `Q` `E` | 机体 / 躯干转向 | `J` | 丢弃主炮、货箱、燃料等 |
| `T` / `Z` | 朝向敌人 / 切换敌人 | `L` | 灯光 |
| `B` | 撑稳 | `I` | 隔离泄漏的液压系统 |
| `Space` / `1`〜`3` | 开火 / 武器 | `O` | 把多余电力送往腿部 |
| `Tab` | 瞄准部位 | `R` | 散热器 |
| `V` / `G` | 传感器 / 点的画法 | `K` | 抱起货箱，在驳船处跪下 |
| `N` | 显示或隐藏“下一步”提示 | `M` | 声音开关 |
| `H` / `Esc` | 操作列表 / 暂停 | `:` | 输入命令。会列出所有可用命令 |

拿不准时，看准星下方的“下一步”，那里会显示现在该按的键。快要跌倒时和第一次被瞄准时，时间也会自动变慢。熟悉之后可以按 `N` 关闭。

视野上方的绿色横条始终显示到目的地的距离和该转的方向。视野中竖立的绿色光柱就是目的地。

任务可以中途停下。按 `Esc` 离开，或者直接关闭窗口，之后在标题画面选择同一个任务，就会从中断处继续。按 `R` 可以从头开始（合约除外）。

![事后检证](docs/screens/zh-review.png)

跌倒或返回之后，游戏会显示原因，并用同一套物理重新计算“如果换一种操作会怎样”。按 `Y` 可以复制纯文字的成绩卡。

按 `C` 可以复制一段代码，里面包含整次出击。对方把它粘贴到标题画面的「观看回放」，或者像下面这样启动，就能看到同样的操作在同样的物理中重现。看完后按 `T` 可以挑战同样的条件。代码只能在相同版本之间使用。

```powershell
./steel-ignition.exe --replay SI1.…
```

![标题画面](docs/screens/zh-title.png)

记录、中途的任务和合约，在 Windows 上保存在 `%APPDATA%\steel-ignition\profile.txt`，在 Linux 上保存在 `~/.config/steel-ignition/profile.txt`。游戏不使用网络。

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

用下面的命令可以录制演示。第二条和第三条需要 Microsoft Edge。视频中包含音效。第三条生成本页开头的动画 WebP。

```powershell
cargo run --release -- --demo frames.bin
python tools/record/record.py frames.bin demo.mp4
python tools/record/record.py frames.bin docs/demo.webp --webp 2335,2975,4,960,1.2
```

## 目前的限制

- 作者亲自操作确认过的是 Windows 11。有玩家反馈，Linux 版可以在虚拟终端(240×60)里完整通过第一个任务。macOS 版(Apple 芯片)只经过 GitHub Actions 的自动测试，还没有在真实终端里确认。由于没有签名，首次启动会被 macOS 拦截。
- 英语、中文和韩语译文还没有经过母语者检查，欢迎指正。
- Linux 上需要装有 `pacat`、`pw-cat`、`aplay` 之一才有声音，实际效果还没有人听过。macOS 版没有声音。

## 许可证

[MIT](LICENSE)
