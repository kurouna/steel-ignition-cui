# 本編の構造についての意見書(Opus 5.6)
2026-12-27。**実測** = 写しに確認用の試験を足し、release で1回ビルドして動かした結果。**読解** = コードを読んで確かめたこと。**推測** = 私の見立て。行番号は現在のモックのもの。

## 0. 結論
1. 新しいクレートは2つだけ。規則の `si-game`(端末・時計・翻訳を知らない)と、画面側の `steel-ignition`(lib + bin)。モックは凍結して、移植の物差しにする。
2. 境界を越える型は4つ: `Action`(操作)、`Event`(出来事)、`Msg`(未翻訳の文)、`Ask/Fan`(先読みの依頼と答え)。
3. **中身を増やす所は enum + 静的な表、差し替える所(計算・保存・端末)だけ trait。**
4. 着手前に直すべき重大な不具合が5件ある(4章)。`:hdg nan` で落ち、端末が戻らない。

## 1. 分割と境界
```
si-sim     平衡・先読み・設備・測距         変更は最小限
si-render  セル・差分・視界                 そのまま
si-game    規則: Run / Contract / 表 / 得点 / 自動操縦 / 記録係   ← 新設
steel-ignition  app(場面) input(キー→Action) ui(計器) i18n store oracle term
mock       凍結。本編の公開後に消す
```
```
キー ─ input ─▶ Action ─▶ Run::apply ┐
命令行 ─ parse ▶ Action ─▶           ├─ Run::tick(10ms) ─▶ Event ─▶ 記録係・画面の演出・音(将来)
自動操縦 ──────▶ Action ─▶           ┘        │
                                    画面は &Run を読むだけ
Run の写し ─▶ Ask ─▶ Oracle(別の流れ) ─▶ Fan ─▶ 画面と記録係。Run には戻さない
```
```rust
pub enum Action {
    Gear(i8), GearTo(u8), Turn(f64), HeadTo(f64), Torso(f64), FaceTarget, NextTarget,
    Brace(bool), Fire, Weapon(u8), Part(u8), Flip(Switch), Isolate(Side),
    Drop(&'static str), Grab, Recover(u8), Kneel,
}
impl Run {
    pub fn new(m: &Mission, wear: &Wear, seed: u64) -> Run;
    pub fn apply(&mut self, a: Action, out: &mut Vec<Event>) -> Result<(), Deny>;
    pub fn tick(&mut self, out: &mut Vec<Event>);        // 必ず 0.01 秒
    pub fn mech(&self) -> &Mech;                         // 公開は読み取りだけ
    pub fn outcome(&self) -> Option<&Outcome>;           // Home / Lost(Loss)
}
pub enum Event { Log(Sys, Lv, Msg), Fell { side: Side }, Stood, Fired { weapon: u8, hit: bool },
    Struck(Msg), Incident(&'static str), Split(u8), Arrived, Over(Outcome) }
/// 原文を鍵のまま運ぶ。翻訳は描く時。途中で言語を変えると過去の記録も変わる
pub struct Msg { pub key: &'static str, pub args: Vec<Arg> }
pub enum Arg { S(&'static str), F(f64, u8), I(i64) }
```
守る規則:
- **Run に先読みの結果を入れない。** 好判断・転倒率の推移・やり直し計算は `Recorder`(si-game 内の別の型)が、`&Run` と `Option<Fan>` から作る。計算の速さが勝敗に影響しない構造になる。
- **荒さ(jerk)などの代償は `apply` の中で払う。** 今は main.rs:73-78, 176-178 と game.rs:894-895 に二重にあり、係数も別々に持っている。
- **自動操縦も `Action` だけで操縦する。** 今の bot.rs は `g.gear = 4` と直接書くので(21-44行)、荒さの代償を払っていない。人より有利な条件で任務の釣り合いを測っている。移植後に釣り合いの再調整が要る。
- **再生は `Vec<(刻み番号, Action)>` で足りる。** 動画の撮影、不具合の再現、e2e の3つに使える。
- 遅い時間と停止は app 側の時計が扱う。Run は刻みしか知らない。計時 `clock` だけは実時間なので、app が実時間の刻みを Run に知らせる(`Run::real(ticks)`)。

場面は struct ごとに持たせる。今は Game が全画面の状態を抱え、`go()` が15行の引き継ぎをしている(main.rs:81-95)。
```rust
pub enum Scene { Title(Title), Hangar(Hangar), Boot(Boot), Play(Box<Play>), Repair(Repair), Review(Review) }
pub enum Go { Stay, To(Scene), Quit }
// 各場面: fn key(&mut self, k: Key, sh: &mut Shared) -> Go;  fn draw(&self, cv: &mut Canvas, sh: &Shared);
pub struct Shared { pub save: Save, pub oracle: Box<dyn Oracle>, pub notice: Option<Notice>, pub meter: Meter }
```
## 2. データ1か所で足せる型
いま足すのに触る場所(読解):

| 足すもの | 触る場所 |
|---|---|
| 任務 | mission.rs:30, 80-84 / main.rs:41, 84, 88 / ui.rs:124-125, 140, 148-151 / bot.rs:94 |
| 投棄物 | game.rs:142, 388-391, 430-438, 443-450, 455, 465, 474, 906, 916 / main.rs:119 / ui.rs:285 |
| 出来事 | mission.rs:39, 90 / game.rs:725-736 |
### 効果の語彙を1つにする
出来事・被弾・修理は、どれも「機体か環境の値を書き換える」だけである。語彙を共通にすると、増えるのは表の行だけになる。
```rust
pub enum Fx {
    Knee { side: Side, by: f64 }, Leak { side: Side, rate: f64, cap: f64 }, Gyro(i8), Noise(f64), ArmL(bool),
    Gust { add: f64, sec: f64 }, CargoSlip(f64), Foe(Spawn),
}
impl Run { fn fx(&mut self, f: &Fx) { match f { /* ここだけが値を書き換える */ } } }
pub struct Incident { pub id: &'static str, pub say: &'static str, pub fx: &'static [Fx],
    pub weight: u32, pub ok: fn(&Run) -> bool }   // ok: 起きてよい条件
pub static INCIDENTS: &[Incident] = &[
    Incident { id: "shift",  say: "容器がずれた。左へ傾く", fx: &[Fx::CargoSlip(0.10)], weight: 1, ok: |r| r.mech().carry },
];
```
`ok` が要る理由: 今は容器を捨てた後でも「容器がずれた」と出る(game.rs:735)。
### 任務・地形・敵
```rust
pub struct Mission {
    pub id: Cow<'static, str>, pub name: &'static str, pub hint: &'static str,
    pub map: &'static str,                       // MAPS の id
    pub limit: f64, pub dist: f64, pub weather: Weather, pub deck: Option<f64>,
    pub fuel: f64, pub smoke: u32, pub pay: Pay,
    pub foes: Cow<'static, [Spawn]>, pub cues: Cow<'static, [Cue]>,   // 固定は表、ランダムは Vec
}
pub struct Cue { pub at: At, pub what: &'static str }       // INCIDENTS の id
pub enum At { Way(f64), LimitLeft(f64) }                    // 道のりの割合 / 残り秒
pub struct MapDef { pub id: &'static str, pub build: fn(&mut Rng) -> Map }   // Map = World + zones
pub struct GroundDef { pub id: &'static str, pub name: &'static str, pub rough: f64, pub slick: f64, pub bears: Option<f64> }
pub struct FoeDef { pub id: &'static str, pub name: &'static str, pub parts: &'static [PartDef],
    pub speed: f64, pub aim: f64, pub hit: f64, pub brain: Brain }
pub enum Brain { Chase { gap: f64 }, Block { x: f64, y: f64 } }
pub struct PartDef { pub name: &'static str, pub at: V2, pub r: f64, pub role: Role }  // Role: Core/Eye/Gun/Leg
```
部位は番号でなく役割で引く。今は `broken[2]` = 砲、`[3]` と `[4]` = 膝が、3ファイルの14行に散っている。
### 投棄物・修理
```rust
pub struct DropDef { pub id: &'static str, pub name: &'static str, pub lost: &'static str, pub fee: i32,
    pub mass: fn(&Mech) -> f64, pub shift: V2, pub off: fn(&mut Mech) }   // mass が 0 なら捨てられない
pub struct Repair { pub id: &'static str, pub name: &'static str,
    pub cost: fn(&Wear) -> Option<i32>, pub fix: &'static [Fx] }          // None なら直す所が無い
/// 任務をまたぐのはこれと残高だけ
#[derive(Clone, PartialEq)] pub struct Wear { pub knee: V2, pub leak: V2, pub gyro: u8, pub noise: f64, pub arm_l: bool }
pub struct Contract { pub legs: Vec<Mission>, pub at: usize, pub money: i32, pub wear: Wear, pub points: i32, pub seed: u64 }
```
- 捨てた後の予告は、`Mech` を写して `off` を当て、`env()` を作り直すだけになる。5項目の退避と復元(game.rs:454-460)は不要。
- 請求は `fn bill(before: &Wear, after: &Wear, used: &Used, o: &Outcome) -> Vec<Line>`。今の `had` の場合分け(393-398行)は、出発時の損傷を差し引けば消える。
- 任務の作り直しは `Run::new` だけにする。`set_mission`(528行)は新品の Game を前提に一部しか初期化しておらず、持ち越しを足すと残り物が混ざる。
### 計器
```rust
pub struct Gauge { pub id: &'static str, pub h: (i32, i32), pub draw: fn(&mut Canvas, &Ctx, Rect) }
```
縦に積む左右の列だけを表にする。中央(視界・先読み・平衡・戦術図)は手書きのままがよい。
### trait と enum の判断
| 使う | 対象 | 理由 |
|---|---|---|
| trait | `Oracle`(別の流れ / その場 / 固定値)、`Store`(ファイル / メモリ) | 試験で差し替える。実装が2つ以上ある |
| enum + 表 | 任務・出来事・投棄物・修理・敵・地面・計器 | 写しと比較ができ、保存は id で済み、書き漏れをコンパイラが見つける |
| 関数ポインタ | 地形の生成、費用、描画 | 状態を持たない。`dyn` は要らない |

表には共通の試験を付ける: id の重複なし、参照先の id がすべて存在、名前の訳が全言語にある。

## 3. 移す順番と試験
### 先に外すこと(移植の罠)
- `cfg!(test)` で動作を変えている(game.rs:191, 293)。**クレートを分けると、下位クレートの `cfg!(test)` は偽になり、4600枚の画面試験が2048通りで回り始める。** `Oracle` の実装で本数を選ぶ形に変える。
- 訳の拾い出しは対象ファイルを5つ名指ししている(i18n.rs:88)。新しいファイルの原文は訳漏れになっても合格する。build.rs で全クレートの `src/**/*.rs` を列挙する。
- 任務の釣り合い試験は「全任務で最善が違う」(bot.rs:94)。作戦は4つなので、**5本目の任務を足した時点で必ず落ちる。** 「どの作戦も最低1任務で最善」「1つの作戦が最善なのは半分以下」に変える。
### 順番
1. **枠**: si-game と steel-ignition を作る。`Action` `Event` `Msg` と、下の P0 の試験を書く(まず落ちる)。
2. **機体**: `Mech`(平衡 + 設備 + 損傷 + 積荷)と `Run::tick`。射撃なしの3作戦で、モックの結果と照合する。
3. **敵・射撃・投棄・出来事**を表で入れる。ここで乱数を流れごとに分けるので、照合値は意図して変わる。釣り合い試験で受ける。
4. **負けの判定・得点・請求・契約**。画面なしで3本を通せる状態にする。
5. **保存 v2、Oracle、端末の番人**。続けて**画面**: 計器を1つずつ移す。描画関数はほぼ写せる。画面試験を最初の計器から回す。
6. e2e、README、撮影。

照合値(実測、種100、Windows): MSN01 = 4662点43.49秒 / 3768点40.93秒 / 2423点78.16秒、MSN10 = 4428点51.89秒 / 4000点48.26秒 / 2716点93.33秒(巡航と発煙 / 軽くして急ぐ / 隠れて歩く)。bot の直接操作を `Action` に変える**前**に合わせる。
### 試験の一覧(優先順)
**P0: 実装の前に書く**

| 名前 | 固定する性質 |
|---|---|
| `same_actions_same_result` | 種と Action 列が同じなら、最後の状態が完全に一致 |
| `frame_rate_does_not_matter` | 10/30/144fps で、命中・被弾・着順まで一致(歩きながら撃つ場面を含む) |
| `forecast_never_touches_the_run` | 先読みの有無・本数・遅れを変えても結果が同じ |
| `forecast_uses_the_same_step` | 風もばらつきも0の先読みが、本編を1刻みずつ進めた軌跡と一致 |
| `every_action_survives_garbage` | 任意の順の Action と、NaN・無限大・極端な値で落ちず、状態が有限 |
| `every_run_ends` | どの作戦・どの操作列でも、帰還か負けに必ず着く(詰みがない) |
| `lost_only_when_nothing_can_be_done` | 起き上がれる・動ける間は負けにしない |
| `carry_over_is_only_wear_and_money` | 次の任務に渡るのは Wear と残高だけ |
| `repair_then_bill_is_consistent` | 直した分だけ残高が減り、同じ損傷を二重に請求しない |
| `save_survives_truncation` | 保存文を任意の位置で切っても、残った行は読め、元ファイルは消えない |
| `save_keeps_unknown_lines` | 未知の行と新しい版を、読んで書いても失わない |

**P1: 各段階で書く**

| 名前 | 固定する性質 |
|---|---|
| `tables_are_closed` | id の重複なし、参照切れなし、全名称に訳 |
| `every_incident_changes_something` | 各出来事で予告か機体の値が動く。条件外では起きない |
| `every_drop_changes_weight_and_cannot_return` | 投棄は戻らない |
| `random_draws_are_frozen` | 200番号の候補番号を表で固定し、中身が変わったら気付く。未確認の条件は出さない |
| `contract_is_winnable_with_any_first_repair` | どれを先に直しても、3本を通せる作戦がある |
| `no_plan_dominates` | 上で述べた新しい釣り合い |
| `unknown_or_late_forecast_prints_dashes` | 計算前・計算不可は `--%`。起立前や前の任務の答えは捨てる |
| `help_lists_every_key` | キー表に重複がなく、操作一覧と一致 |

**P2: 仕上げ**: 本物の端末での通し(契約1本、途中で寸法変更、強制終了後の端末)、全画面×全言語、撮影用の再生が最後まで通る。
### モックの試験に足りないもの(読解)
- `same_number_same_result` は 1/30 秒固定・表示なしの経路だけで、画面のある経路を通らない。
- 転倒からの復帰、命令行、投棄、出来事は、画面のはみ出しだけを見ていて規則の試験がない。失敗の側(壊れた保存、計算の停止、極端な入力)もない。

## 4. 不具合と危ない点
### 重大
1. **`:hdg nan` で落ちる**(実測)。game.rs:895 が NaN を受け取り、`State::step` の `clamp` で止まる。`push`(909行)も同じ読み方。→ 命令の解釈で有限の値だけ通し、方位は 0〜359 に限る。
2. **落ちると端末が戻らない**(読解)。main.rs:201-212 は通常の戻りでしか後始末をしない。raw mode、代替画面、隠れたカーソルが残り、原因の文も消える。初期化途中の失敗(203-206行の `?`)でも同じ。1番と重なると必ず起きる。→ 5章。
3. **保存が消える道が3つある**。
   - `--shot 0 --keys l` は、保存を読まずに初期値を書き込む(main.rs:129, 262-266)。最高点4820と記録が消えた(実測)。**撮影用のスクリプトを書く前に直すこと。**
   - ファイルに不正な1バイトがあると全体が既定値になり(save.rs:54)、次の保存で上書きされる(実測: best 4820 → 0)。
   - 直接上書きなので(save.rs:58)、途中で止まると壊れる。失敗も知らせない。
4. **操縦中に F4 や F5 を押すと任務が消える**(実測: 転倒0回で F5 → MSN04 が転倒の実演に置き換わる)。main.rs:82, 103。転倒中の画面は F5 を勧めており、押すと検証画面から操縦に戻れない。→ 本編の F キーは確認を挟み、実演はタイトルからだけ開く。F5 は `Scene` に戻り先を持たせる。
5. **詰みがある**(実測)。A系を隔離すると油圧Aは0になり(plant.rs:71)、起立の条件「21MPa」(main.rs:164)を永久に満たせない。`Space` を押しても無反応で、理由の文も出ない。A系が漏れる出来事(game.rs:726)の後に `I` を押すと、普通の操作でここへ来る。→ 生きている系で起きられるようにし、両系とも無ければ負けにする。
### 規則の誤り
6. **射撃の結果が画面の更新回数に左右されうる**(読解)。命中率 `p_hit` は毎フレーム表示用の乱数で512回引いた推定値(632-634行)で、それを使って命中を決めている(819行)。137行の注釈と逆。私の確認では静止射撃で命中率が振り切れ、差は出なかった(未実証)。→ 撃つ瞬間の揺れと進行用の乱数で1発を直接引く。
7. **全任務が同じ乱数で始まる**(main.rs:23 の `Game::new(3)`)。風と被弾の並びが、任務や番号を変えても同じ。→ 種を任務番号と契約の回から作り、風・被弾・敵・散布で流れを分ける。
8. **「今撃つと転倒 n%」が常に主砲の値**(game.rs:236, 309、ui.rs:468)。機関砲・発煙弾を選んでも、主砲を捨てても変わらない。看板の計器なので優先して直す。
9. **転倒すると姿勢計が直る**(実測: 1基 → 2基)。656行が値を代入している。→ 減らすだけにする。
10. **敵の脚を壊しても装填が遅くならない**(776行。帰路では常に `m.reload`)。文は「旋回と装填が遅くなる」(823行)と言う。
11. **捨てた容器を `grab` で拾い直せる**(実測。報酬2400も戻る)。画面は「元には戻せない」(ui.rs:298)。転倒中に `:grab` しても抱え直せる(897行に条件が無い)。
12. **壁を後進で通り抜ける**(実測)。742-743行は速度段0を除外している。逆に「旋回で離れる」はできない。向きを見ずに必ず止めるため。→ 壁へ向かう成分だけを消す。
13. **`H` の操作一覧を開いても時間が進む**(実測: 1秒で1.00秒)。275行に `help` が無い。
14. **計算前の先読みが 0% と出る**(foresight.rs:24。`n = 0` でも `p() = 0`)。起立直後は、逆に転倒前の古い値が残る。→ `p() -> Option<f64>`。`--%` の掟を型で守れる。
15. **ランダム任務は、12候補とも不合格なら最後の1つを黙って出す**(bot.rs:70-77)。400番号では0件(実測)。企画書は「確かめてから出す」と約束している。
### 計算と配布
16. **転倒した瞬間に画面が止まる**(実測: 4000通り×5で135ms。先読みが遅い状態のPCなら0.3〜1.3秒と計算)。663行。投棄画面も32ms(453行)、整備の装備変更も主な流れで計算する。→ `Oracle` へ回し、届くまで `--%`。
17. **同じ番号が別のPCで別の任務になりうる**(推測)。`sin` `exp` などは OS の数学関数を使い、最後の桁が違うことがある。候補の合否は模擬の結果で決まり、400番号のうち12件は2番目の候補だった(実測)。境目の番号だけが危ない。→ `random_draws_are_frozen` を Windows と Linux の両方で通し、割れたら `libm` を入れる。
18. **`predict` は n = 0 で落ちる**(実測、foresight.rs:81)。計算の流れが落ちると、画面は**最後の値を出し続ける**(game.rs:304 の `Err(_) if w.busy => return`)。「それらしい嘘を出さない」掟に反する。
19. 小さなもの: 検証画面の記号が27件目で Z を越える(ui.rs:1096)。実演の帰還画面に「自己最高を更新」と出る(main.rs:69, 93)。
### 保存の形
```
steel-ignition 2          ← 1行目に版
score=r1,contract,12850,A,3      ← 規則の版, 種類, 得点, 評価, 帰還数
run=r1,MSN01,1,43.49,11.2,22.0,33.1
```
- 読めない行・知らない行は `rest: Vec<String>` に残し、そのまま書き戻す。今は捨てている(save.rs:34)。区分2も1に丸めて「完全帰還」にしてしまう(実測、32行)。
- 書く時は `save.tmp` → 書き切って同期 → 今のものを `save.bak` → 置き換え。読めない時は `.bak` を試し、壊れた本体は `save.bad` に残す。自分より新しい版なら書かない。失敗は通知欄に出す。
- **規則の版 `r1` を得点と記録の鍵に入れる。** 釣り合いを変えるたびに、古い得点が破れない壁になるのを防ぐ。
- モックと同じファイル名は使わず、引き継ぐのは言語と訓練済みだけにする(点の意味が違う)。タイトルのハイスコアは `Board::insert(entry) -> Option<順位>` を純粋な関数にし、各任務と契約で上位5件。

## 5. 計算の流れ・端末・OS の違い
**計算の流れ**
- 依頼に通し番号と世代を付け、起立・任務の切替・投棄で世代を進める。古い世代の答えは捨てる。
- 待ち行列ではなく優先つきの1枠にする。「投棄の比較・やり直し計算」は、常時の4種より先。
- `predict` を `catch_unwind` で包み、落ちたら計器を `--%` にして流れを作り直す。3回続いたら諦めて通知する。

**端末の番人**
```rust
struct Term;     // Drop で必ず restore()。panic hook も包み、主な流れの panic なら restore() してから元の hook を呼ぶ
fn restore() { /* 色, 同期出力を閉じる ?2026l, Show, LeaveAlternateScreen, DisableFocusChange, raw 解除。失敗は無視 */ }
```
- raw mode の**前**に番人を作る。計算の流れの panic では画面を触らず、文は記録に回す。
- `panic = "abort"` にしない(Drop も `catch_unwind` も効かなくなる)。端末でない出力なら、始めずに案内を出して終わる。

**違い**

| 項目 | Windows | Linux | 備え |
|---|---|---|---|
| フォーカス喪失で停止 | 常に届く | 有効化が要る。今は届かない(main.rs:204) | `EnableFocusChange` を送る |
| 終了の合図 | 窓を閉じると即終了 | SIGTERM / SIGHUP で raw が残る | 記録は区切りごとに保存。Linux の合図は `signal-hook`(crossterm が既に使用) |
| 字の幅 | フォント次第 | locale 次第 | `═` だけでなく `◆` `█` 点字も起動時に測る(206行) |
| コピー | `clip.exe` | OSC 52。成否は不明 | 「送った」と表示を分け、ファイルにも書き出せるように |

## 6. 仕分け
**今回入れる**
- si-game の分離、`Action / Event / Msg`、`Run::new`、場面ごとの struct、`Recorder`、任務・出来事・投棄物・修理・敵・地面の表と、共通の `Fx`
- `Oracle` と `Store` の trait、保存 v2、端末の番人、4章の17以外
- P0 と P1 の試験、Action 列の再生(撮影と e2e に使う)

**後でよい**
- 計器の配置を全部データにする(まず左右の列だけ)、`libm`、SIGTERM の処理、スレッドの使い回し
- 契約の途中保存(3本で5分なら、無くても困らない)、音の受け口(Event があれば後で足せる)

**やり過ぎ**
- 任務や敵を外部ファイル(TOML など)で読む、スクリプト言語、プラグイン。再ビルドで足りる
- ECS、Event の購読の仕組み、`dyn Incident` のような種類ごとの trait、画面専用の写し(ViewModel)、順位表を見越した抽象化
- si-game をさらに分割する(契約・敵・得点を別クレートに)。モジュールで十分
