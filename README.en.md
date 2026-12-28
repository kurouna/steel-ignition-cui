# STEEL IGNITION

[日本語](README.md) | English | [简体中文](README.zh-CN.md) | [한국어](README.ko.md)

**A cockpit with no windows. A 24-ton biped that is coming apart. Walk it home on instruments alone.** STEEL IGNITION is a first-person mech simulator that runs in a text terminal.

**[Download steel-ignition.exe](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe)** (Windows 11) · **[Linux build](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz)** (x86_64) · [macOS build](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-macos-arm64.tar.gz) (Apple silicon) · [All releases](https://github.com/kurouna/steel-ignition-cui/releases)

![Crossing a weak viaduct, dropping the main gun, then falling from too much speed](docs/demo.webp)

It looks like a control terminal from the 1980s and runs on physics from 2026. Drawing with text leaves the CPU free to simulate tens of thousands of possible futures per second, so the game can tell you how likely you are to fall within the next five seconds. Shoot, stop, or drop the cargo: you decide with the odds in front of you.

A few situations you will face:

- The tide goes out in 55 seconds and the barge is 130 m away. Stroll and you are left behind. Hurry and the damaged right knee gives out.
- An enemy gun is lining up on you. Shoot back and you can stop it, but fire sideways while walking and the recoil puts you on the ground one time in four.
- The viaduct deck holds 23 t and you weigh more than 24. Main gun, fuel, or the container you came for: what do you drop to get across?

No fall is scripted. The game solves a linear inverted pendulum with capture points, a support polygon, friction and hydraulic lag every 0.01 s, and you fall when the next foot cannot get there in time. Equations, constants and simplifications are in the [physics notes](docs/PHYSICS.md) (Japanese).

## Play

Save [steel-ignition.exe](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition.exe) and start it from Windows Terminal. The file is not signed, so Windows may show a warning the first time. Its SHA-256 is on the [release page](https://github.com/kurouna/steel-ignition-cui/releases/latest).

On Linux, unpack [steel-ignition-linux-x86_64.tar.gz](https://github.com/kurouna/steel-ignition-cui/releases/latest/download/steel-ignition-linux-x86_64.tar.gz) and run it. It needs no extra libraries.

```sh
tar xzf steel-ignition-linux-x86_64.tar.gz
./steel-ignition
```

To run from source you need [Rust](https://rustup.rs/).

```powershell
git clone https://github.com/kurouna/steel-ignition-cui.git
cd steel-ignition-cui
cargo run --release
```

Press `F11` in Windows Terminal for full screen, then `Ctrl` + `-` until the window is about 280×72 characters. The minimum is 180×50.

New pilots should start with Training, the first item on the title screen. It takes about three minutes. The game follows your OS language, and `L` on the title screen changes it.

| Mode | What it is |
|---|---|
| First Walk Home | A short return with one enemy and time to spare. Play this after Training |
| Free Ride | Practice with no enemies and no clock, in a new machine or a damaged one. The harbor town goes on forever |
| Contract | Three walks home in a row. Damage carries over, and a small budget makes you choose what to repair. For the second leg you compare fall risk on the viaduct and in the rail yard before you pick |
| Daily mission | One mission per day (UTC), the same for everyone in the world |
| Full run | Pick your gear, start the machine cold, fetch the container and bring it back |
| Return missions | Four of them: a tight deadline, fog, wind over a weak deck, a blockade. Each rewards a different plan |
| Random mission | A five-digit number sets the terrain, enemies, weather and events. The same number always gives the same conditions |

Kills are not the goal. You succeed when you reach the barge, kneel and shut the engine down. A one-screen briefing before each mission lists your job, the dangers and the answers to them. Your best scores, titles and times stay on the title screen.

In the hangar and between contract legs you can also tune the gait: cooler knees, faster recovery steps, or a strong leg that covers for a weak one. Which one pays off depends on how your machine is damaged.

## Controls

![Cockpit](docs/screens/en-cockpit.png)

| Key | Action | Key | Action |
|---|---|---|---|
| `W` `S` / `X` | Faster, slower / stop | `F` | Hard scan: better aim, easier to spot |
| `A` `D` / `Q` `E` | Turn body / torso | `J` | Jettison the gun, cargo, fuel and more |
| `T` / `Z` | Face the enemy / next enemy | `L` | Lights |
| `B` | Brace | `I` | Isolate a leaking hydraulic system |
| `Space` / `1`–`3` | Fire / weapon | `O` | Send spare power to the legs |
| `Tab` | Target part | `R` | Radiator |
| `V` / `G` | Sensor / dot style | `K` | Pick up the container, kneel at the barge |
| `N` | Show or hide the next-move hint | `M` | Sound on or off |
| `H` / `Esc` | Help / pause | `:` | Type a command. A list shows what you can type |

If you are not sure what to do, read NEXT, just under the crosshair. It names the key worth pressing now. Time also slows down when a fall is close and the first time you are aimed at. Press `N` to turn both off.

A green strip at the top of the view always shows how far your destination is and which way to turn. The green column in the world marks the spot.

You can stop in the middle of a mission. Leave with `Esc` or just close the window: choose the same mission on the title screen and you are back where you left off. `R` starts it over (not in a contract).

![After action review](docs/screens/en-review.png)

After a fall or a return, the review shows what went wrong and reruns the same physics to show what other choices would have done. Press `Y` to copy a plain-text result card.

Press `C` to copy a code that holds the whole run. Anyone can paste it into "Watch a replay" on the title screen, or start the game as below, to see the same inputs play out in the same physics. Afterwards `T` lets them fly the same conditions. A code works between copies of the same version.

```powershell
./steel-ignition.exe --replay SI1.…
```

![Title screen](docs/screens/en-title.png)

Records, unfinished missions and contracts are saved in `%APPDATA%\steel-ignition\profile.txt` on Windows and `~/.config/steel-ignition/profile.txt` on Linux. The game never uses the network.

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

These commands record a demo. The second and third need Microsoft Edge. The video includes sound effects. The third makes the animated WebP at the top of this page.

```powershell
cargo run --release -- --demo frames.bin
python tools/record/record.py frames.bin demo.mp4
python tools/record/record.py frames.bin docs/demo.webp --webp 2335,2975,4,960,1.2
```

## Limits

- The author tests by hand on Windows 11. A player has reported finishing the first mission with the Linux build in a virtual terminal (240×60). The macOS build (Apple silicon) has only passed the automated tests on GitHub Actions. It is not signed, so macOS blocks it the first time.
- No native speaker has checked the English, Chinese or Korean text yet. Corrections are welcome.
- On Linux, sound needs one of `pacat`, `pw-cat` or `aplay`. Nobody has listened to it yet. The macOS build is silent.

## License

[MIT](LICENSE)
