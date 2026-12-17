//! hyprhyde: collapse Hyprland windows into round bubbles in a screen corner.

mod daemon;
mod hyprland;
mod icon;
mod parking;

use std::process::ExitCode;

const USAGE: &str = "\
usage: hyprhyde <command>

commands:
  hide                     collapse the active window into a bubble
  daemon [--corner <c>]    show the bubbles; <c> is bottom-right (default),
                           bottom-left, top-right or top-left
  help                     show this text
  version                  print the version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["hide"] => match parking::hide_active() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => fail(&error.to_string()),
        },
        ["daemon"] => run_daemon("bottom-right"),
        ["daemon", "--corner", corner] => run_daemon(corner),
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        ["version" | "--version" | "-V"] => {
            println!("hyprhyde {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => fail(USAGE),
    }
}

/// Run the daemon with its bubbles in the corner named `corner`.
fn run_daemon(corner: &str) -> ExitCode {
    match corner.parse() {
        Ok(corner) => ExitCode::from(daemon::run(corner).get()),
        Err(error) => fail(&error),
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("hyprhyde: {message}");
    ExitCode::FAILURE
}
