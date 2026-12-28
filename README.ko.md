# STEEL IGNITION

[日本語](README.md) | [English](README.en.md) | [简体中文](README.zh-CN.md) | 한국어

**창문 없는 조종석, 부서져 가는 24톤 이족 보행 기체. 계기만 보고 걸어서 돌아오세요.** 문자 터미널에서 실행되는 1인칭 로봇 조종 시뮬레이터입니다.

**[steel-ignition.exe 내려받기](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe)**(Windows 11) · **[Linux 버전](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz)**(x86_64) · [macOS 버전](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-macos-arm64.tar.gz)(Apple 실리콘) · [모든 릴리스](https://github.com/kurouna/steel-ignition-cui/releases)

![고가를 건너며 주포를 버리고, 너무 서두르다 넘어지기까지](docs/demo.webp)

겉모습은 1980년대 관제 단말기, 속은 2026년의 물리 계산입니다. 화면을 문자로 그려 아낀 CPU로 매초 수만 가지 미래를 계산하고, 5초 안에 넘어질 확률을 미리 보여 줍니다. 쏠지, 멈출지, 짐을 버릴지를 확률을 보면서 정하는 게임입니다.

예를 들면 이런 장면입니다.

- 55초 뒤면 물이 빠지고, 바지선까지는 130m. 느긋하게 걸으면 남겨지고, 서두르면 다친 오른쪽 무릎이 버티지 못합니다.
- 적의 주포가 이쪽을 노립니다. 맞받아 쏘면 막을 수 있지만, 걸으면서 옆으로 쏘면 반동 때문에 네 번에 한 번은 넘어집니다.
- 고가 바닥은 23t까지인데 기체는 24t이 넘습니다. 주포, 연료, 가져가야 할 컨테이너. 무엇을 버리고 건널까요?

넘어지는 데 각본은 없습니다. 선형 역진자와 포획점, 지지 다각형, 마찰, 유압 지연을 0.01초 간격으로 계산하고, 다음 발이 제때 닿지 못하면 넘어집니다. 식과 상수, 생략한 것은 [물리 해설](docs/PHYSICS.md)(일본어)에 있습니다.

## 시작하기

[steel-ignition.exe](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe)를 내려받아 Windows Terminal에서 실행하세요. 서명이 없는 파일이라 처음 실행할 때 Windows 경고가 나올 수 있습니다. SHA-256은 [릴리스 페이지](https://github.com/kurouna/steel-ignition-cui/releases/latest)에 있습니다.

Linux에서는 [steel-ignition-linux-x86_64.tar.gz](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz)를 풀어서 실행합니다. 추가 라이브러리는 필요 없습니다.

```sh
tar xzf steel-ignition-linux-x86_64.tar.gz
./steel-ignition
```

소스에서 실행하려면 [Rust](https://rustup.rs/)가 필요합니다.

```powershell
git clone https://github.com/kurouna/steel-ignition-cui.git
cd steel-ignition-cui
cargo run --release
```

Windows Terminal에서 `F11`로 전체 화면으로 만들고, `Ctrl` + `-`로 글자를 줄여 280×72자 안팎으로 맞춰 주세요. 최소 크기는 180×50자입니다.

처음이라면 타이틀 맨 위의 "조작 훈련"(약 3분)부터 시작하세요. 표시 언어는 OS를 따르며, 타이틀에서 `L`로 바꿀 수 있습니다.

| 모드 | 내용 |
|---|---|
| 첫 귀로 | 적은 하나, 시간은 넉넉한 짧은 귀로. 훈련 다음은 여기부터 |
| 프리 라이드 | 적도 기한도 없는 연습. 새 기체와 손상된 기체 중에 고릅니다. 항구 거리는 끝없이 이어집니다 |
| 계약 | 귀로 3개를 이어서 걷습니다. 손상이 다음으로 이어지고, 적은 예산으로 어디를 고칠지 고릅니다. 두 번째는 고가와 조차장 중 하나이며, 지금 기체로 넘어질 확률을 비교한 뒤 정합니다 |
| 오늘의 임무 | 날짜(협정 세계시)로 정해지는, 전 세계가 같은 임무 |
| 전체 행정 | 장비를 고르고, 기체를 시동하고, 컨테이너를 가지러 갔다가 돌아옵니다 |
| 귀로 | 촉박한 기한, 안개, 강풍과 약한 바닥, 봉쇄선의 네 임무. 임무마다 유리한 작전이 다릅니다 |
| 무작위 임무 | 다섯 자리 번호로 지형, 적, 날씨, 사건을 만듭니다. 번호가 같으면 조건도 같습니다 |

격파는 목적이 아닙니다. 바지선까지 걸어가 무릎을 꿇고 주기관을 끄면 성공입니다. 출발 전에 할 일, 위험, 대처를 한 화면으로 보여 줍니다. 최고 점수, 칭호, 최단 시간은 타이틀 화면에 남습니다.

정비와 계약 수리에서는 보행 조정도 고를 수 있습니다. 무릎을 식힐지, 발을 더 빨리 고쳐 디딜지, 강한 다리로 약한 다리를 도울지. 무엇이 이득인지는 기체의 손상에 따라 달라집니다.

## 조작

![조종 화면](docs/screens/ko-cockpit.png)

| 키 | 기능 | 키 | 기능 |
|---|---|---|---|
| `W` `S` / `X` | 가속, 감속 / 정지 | `F` | 강스캔. 잘 맞지만 들키기 쉬움 |
| `A` `D` / `Q` `E` | 기체 / 몸통 방향 | `J` | 주포, 컨테이너, 연료 등을 버리기 |
| `T` / `Z` | 적을 향하기 / 다른 적 | `L` | 라이트 |
| `B` | 버티기 | `I` | 새는 유압 계통 차단 |
| `Space` / `1`~`3` | 발사 / 무기 | `O` | 남는 전력을 다리로 |
| `Tab` | 노릴 부위 | `R` | 방열기 |
| `V` / `G` | 센서 / 점 표시 방식 | `K` | 컨테이너 들기, 바지선에서 무릎 꿇기 |
| `N` | 다음 한 수 안내 켜기·끄기 | `M` | 소리 켜기·끄기 |
| `H` / `Esc` | 조작 목록 / 일시 정지 | `:` | 명령 입력. 쓸 수 있는 명령 목록이 나옴 |

망설여질 때는 조준 아래의 “다음”을 보세요. 지금 누르면 좋은 키가 나옵니다. 넘어지기 직전과 처음 조준당했을 때는 시간도 저절로 느려집니다. 익숙해지면 `N`으로 끌 수 있습니다.

시야 위쪽의 초록 띠에는 목적지까지의 거리와 돌아야 할 방향이 항상 나옵니다. 시야에 서 있는 초록 기둥이 그 장소입니다.

임무는 도중에 멈출 수 있습니다. `Esc`로 나가거나 창을 그냥 닫아도, 타이틀에서 같은 임무를 고르면 이어서 시작합니다. `R`을 누르면 처음부터 다시 할 수 있습니다(계약 제외).

![사후 검증](docs/screens/ko-review.png)

넘어지거나 돌아온 뒤에는 원인을 보여 주고, 다르게 조작했다면 어떻게 되었을지를 같은 물리로 다시 계산합니다. `Y`를 누르면 결과를 문자 카드로 복사할 수 있습니다.

`C`를 누르면 그 출격 전체가 담긴 코드를 복사합니다. 받은 사람은 타이틀의 「리플레이 보기」에 붙여 넣거나 아래처럼 실행하면, 같은 조작을 같은 물리로 볼 수 있습니다. 다 본 뒤 `T`를 누르면 같은 조건에 도전합니다. 코드는 같은 버전끼리만 쓸 수 있습니다.

```powershell
./steel-ignition.exe --replay SI1.…
```

![타이틀 화면](docs/screens/ko-title.png)

기록과 도중의 임무·계약은 Windows에서는 `%APPDATA%\steel-ignition\profile.txt`, Linux에서는 `~/.config/steel-ignition/profile.txt`에 저장합니다. 네트워크는 사용하지 않습니다.

## 내용 추가

| 추가할 것 | 위치 |
|---|---|
| 임무, 지도, 사건, 적, 장비, 수리 | `crates/si-game/src/tables/`의 표에 한 줄 추가 |
| 언어 | `game/lang/`에 번역 파일 하나 추가. 형식은 [en.txt](game/lang/en.txt)와 같습니다 |

추가한 뒤에는 `cargo test --workspace`를 실행하세요. 어떤 작전으로도 돌아올 수 없는 임무, 모든 임무에서 같은 작전만 유리한 경우, 번역 누락, 어느 언어에서든 글자가 틀을 벗어난 경우에 실패합니다.

설계와 그 이유는 [기획서](docs/PLAN.md)(일본어)에 있습니다.

## 개발

```powershell
cargo test --workspace
cargo build --release
python tools/e2e.py target/release/steel-ignition.exe
```

`tools/e2e.py`는 실제 콘솔을 열어 키를 보내고 화면을 읽는 통합 시험입니다(Windows 전용). 터미널 없이 화면 하나만 출력하려면 `--shot`을 사용하세요. 옵션은 `cargo run --release -- --help`로 볼 수 있습니다.

시연 영상은 아래 명령으로 만듭니다. 두 번째와 세 번째 명령에는 Microsoft Edge가 필요합니다. 영상에는 효과음도 들어갑니다. 세 번째는 이 페이지 맨 위의 애니메이션 WebP를 만듭니다.

```powershell
cargo run --release -- --demo frames.bin
python tools/record/record.py frames.bin demo.mp4
python tools/record/record.py frames.bin docs/demo.webp --webp 2335,2975,4,960,1.2
```

## 현재 제한

- 만든 사람이 직접 확인한 것은 Windows 11입니다. Linux 버전은 가상 터미널(240×60)에서 첫 임무를 끝까지 플레이했다는 보고를 받았습니다. macOS 버전(Apple 실리콘)은 GitHub Actions의 자동 시험만 거쳤고, 실제 터미널에서는 확인하지 않았습니다. 서명이 없어 처음 실행할 때 macOS가 막습니다.
- 영어, 중국어, 한국어 번역은 아직 원어민의 확인을 받지 않았습니다. 고칠 곳이 있으면 알려 주세요.
- Linux에서는 `pacat`, `pw-cat`, `aplay` 중 하나가 있어야 소리가 납니다. 실제 소리는 아직 확인하지 않았습니다. macOS 버전은 소리가 없습니다.

## 라이선스

[MIT](LICENSE)
