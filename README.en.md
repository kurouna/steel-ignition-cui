# STEEL IGNITION

[日本語](README.md) | English | [简体中文](README.zh-CN.md) | [한국어](README.ko.md)

**A cockpit with no windows. A 24-ton biped that is coming apart. Walk it home on instruments alone.** STEEL IGNITION is a first-person mech simulator that runs in a text terminal.

![Cockpit](docs/screens/en-cockpit.png)

It looks like a control terminal from the 1980s and runs on physics from 2026. Drawing with text leaves the CPU free to simulate tens of thousands of possible futures per second, so the game can tell you how likely you are to fall within the next five seconds. Shoot, stop, or drop the cargo: you decide with the odds in front of you.

## Play

You need [Rust](https://rustup.rs/).

```powershell
git clone https://github.com/kurouna/steel-ignition-cui.git
cd steel-ignition-cui
cargo run --release
```

Press `F11` in Windows Terminal for full screen, then `Ctrl` + `-` until the window is about 280×72 characters. The minimum is 180×50.

New pilots should start with Training, the first item on the title screen. It takes about three minutes. The game follows your OS language, and `L` on the title screen changes it.

| Mode | What it is |
|---|---|
| Contract | Three walks home in a row. Damage carries over, and a small budget makes you choose what to repair |
| Full run | Pick your gear, start the machine cold, fetch the container and bring it back |
| Return missions | Four of them: a tight deadline, fog, wind over a weak deck, a blockade. Each rewards a different plan |
| Random mission | A five-digit number sets the terrain, enemies, weather and events. The same number always gives the same conditions |

Kills are not the goal. You succeed when you reach the barge, kneel and shut the engine down. Your best scores and times stay on the title screen.

## Controls

| Key | Action | Key | Action |
|---|---|---|---|
| `W` `S` / `X` | Faster, slower / stop | `F` | Hard scan: better aim, easier to spot |
| `A` `D` / `Q` `E` | Turn body / torso | `J` | Jettison the gun, cargo, fuel and more |
| `T` / `Z` | Face the enemy / next enemy | `L` | Lights |
| `B` | Brace | `I` | Isolate a leaking hydraulic system |
| `Space` / `1`–`3` | Fire / weapon | `O` | Send spare power to the legs |
| `Tab` | Target part | `R` | Radiator |
| `V` / `G` | Sensor / dot style | `K` | Pick up the container, kneel at the barge |
| `H` / `Esc` | Help / pause | `:` | Type a command, such as `iso b` |

If you are not sure what to do, look at FORESIGHT, below the main view. When it is red, slow down or brace.

![After action review](docs/screens/en-review.png)

After a fall or a return, the review shows what went wrong and reruns the same physics to show what other choices would have done. Press `Y` to copy a plain-text result card.

![Title screen](docs/screens/en-title.png)

On Windows, records are saved in `%APPDATA%\steel-ignition\profile.txt`. The game never uses the network.

## Add content

| To add | Where |
|---|---|
| Missions, maps, events, enemies, gear, repairs | One more row in the tables under `crates/si-game/src/tables/` |
| A language | One translation file in `game/lang/`, in the same format as [en.txt](game/lang/en.txt) |

Then run `cargo test --workspace`. It fails if no plan can finish a mission, if one plan is best everywhere, if a translation is missing, or if text runs out of its panel in any language.

The design and the reasons behind it are in the [design document](docs/PLAN.md) (Japanese).

## Development

```powershell
cargo test --workspace
cargo build --release
python tools/e2e.py target/release/steel-ignition.exe
```

`tools/e2e.py` opens a real console, sends keys and reads the screen (Windows only). To write out one screen without a terminal, use `--shot`; `cargo run --release -- --help` lists the options.

These two commands record a demo. The second one needs Microsoft Edge.

```powershell
cargo run --release -- --demo frames.bin
python tools/record/record.py frames.bin demo.mp4
```

## Limits

- Tested on Windows 11 only. Linux and macOS are untested.
- No native speaker has checked the English, Chinese or Korean text yet. Corrections are welcome.
- A contract in progress is not saved. It is gone when you quit the game.
- There is no sound.

## License

[MIT](LICENSE)
