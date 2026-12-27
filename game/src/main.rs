use si_game::replay::Replay;
use steel_ignition::{demo, headless, i18n, term};

const USAGE: &str = "STEEL IGNITION

  steel-ignition                     play
  steel-ignition --replay <code>     watch a shared run (a file name works too)
  steel-ignition --shot [options]    draw one screen without a terminal
      --keys <text>                  keys to press first (. waits 1s, ^v<> arrows, \\n Enter, \\e Esc)
      --size <WxH> --lang <code> --seed <n> --svg <file>
      --paths <n>                    futures per forecast on the way (64). The picture itself uses 1024
  steel-ignition --demo <file>       record a scripted play for tools/record
      --lang <code>
  steel-ignition --version

  STEEL_IGNITION_SAVE=<file>         where records are kept";

/// コードか、コードの入ったファイル
fn replay(a: Option<&String>) -> Result<(), String> {
    i18n::set(i18n::find(&i18n::system_locale()));
    let a = a.ok_or("--replay <code | file>")?;
    let s = if a.contains(si_game::replay::HEAD) { a.clone() } else { std::fs::read_to_string(a).map_err(|e| format!("{a}: {e}"))? };
    term::play(Some(Replay::parse(&s).map_err(i18n::tr)?)).map_err(term::failed)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let done = match a.first().map(|s| s.as_str()) {
        None => term::play(None).map_err(term::failed),
        Some("--replay") => replay(a.get(1)),
        Some("--shot") => headless::shot(&a),
        Some("--demo") => demo::write(&a),
        Some("--version" | "-V") => { println!("steel-ignition {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        Some("--help" | "-h") => { println!("{USAGE}"); Ok(()) }
        Some(x) => Err(format!("unknown option: {x}\n\n{USAGE}")),
    };
    if let Err(e) = done { eprintln!("{e}"); std::process::exit(1); }
}
