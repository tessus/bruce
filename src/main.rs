mod cli;
mod color;
mod layout;
mod sanitize;

use std::env;
use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;

use clap::Parser;

/// Provisional: exit codes are still to be decided.
const USAGE_ERROR: u8 = 2;
const FAILURE: u8 = 1;

fn terminal_width() -> usize {
    env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|&n| n > 0)
        .or_else(|| terminal_size::terminal_size().map(|(w, _)| w.0))
        .map_or(80, usize::from)
}

fn message(cli: &cli::Cli) -> Result<String, (u8, String)> {
    if let Some(message) = &cli.message {
        return Ok(message.clone());
    }
    if !cli.words.is_empty() {
        return Ok(cli.words.join(" "));
    }
    let mut stdin = io::stdin();
    if stdin.is_terminal() {
        return Err((USAGE_ERROR, "no message given (see --help)".into()));
    }
    let mut buffer = String::new();
    stdin
        .read_to_string(&mut buffer)
        .map_err(|e| (FAILURE, format!("cannot read standard input: {e}")))?;
    Ok(buffer)
}

fn run(cli: cli::Cli) -> Result<(), (u8, String)> {
    let message = sanitize::sanitize(&message(&cli)?);
    // keep_trailing_newlines and min_width come from the config file in step two.
    let message = layout::prepare(&message, false)
        .ok_or_else(|| (USAGE_ERROR, "the message is empty".to_string()))?;
    let width = layout::box_width(cli.width, terminal_width(), 50).map_err(|e| (USAGE_ERROR, e))?;

    let environment = color::Environment {
        force_color: env::var("FORCE_COLOR").ok(),
        no_color: env::var("NO_COLOR").ok(),
        term: env::var("TERM").ok(),
        stdout_is_terminal: io::stdout().is_terminal(),
    };
    let paint = if color::enabled(cli.color_mode, &environment) {
        let base = cli.color.unwrap_or(color::DEFAULT_COLOR);
        color::paint(
            cli.border_color.unwrap_or(base),
            cli.text_color.unwrap_or(base),
        )
    } else {
        layout::Paint::default()
    };

    let banner = layout::render(message, width, cli.align, &paint);
    match io::stdout().write_all(banner.as_bytes()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            Err((FAILURE, format!("cannot write output: {e}")))
        }
        _ => Ok(()),
    }
}

fn main() -> ExitCode {
    match run(cli::Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, text)) => {
            eprintln!("bruce: {text}");
            ExitCode::from(code)
        }
    }
}
