use steel_ignition::{demo, headless, term};

const USAGE: &str = "STEEL IGNITION

  steel-ignition                     play
  steel-ignition --shot [options]    draw one screen without a terminal
      --keys <text>                  keys to press first (. waits 1s, ^v<> arrows, \\n Enter, \\e Esc)
      --size <WxH> --lang <code> --seed <n> --svg <file>
  steel-ignition --demo <file>       record a scripted play for tools/record
      --lang <code>
  steel-ignition --version

  STEEL_IGNITION_SAVE=<file>         where records are kept";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let done = match a.first().map(|s| s.as_str()) {
        None => term::play().map_err(term::failed),
        Some("--shot") => headless::shot(&a),
        Some("--demo") => demo::write(&a),
        Some("--version" | "-V") => { println!("steel-ignition {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        Some("--help" | "-h") => { println!("{USAGE}"); Ok(()) }
        Some(x) => Err(format!("unknown option: {x}\n\n{USAGE}")),
    };
    if let Err(e) = done { eprintln!("{e}"); std::process::exit(1); }
}
