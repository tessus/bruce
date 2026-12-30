mod border;
mod color;
mod config;
mod layout;
mod options;
mod sanitize;
mod table;

use std::env;
use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;

use clap::{CommandFactory, Parser};

use crate::options::{Action, Options};

/// Provisional: exit codes are still to be decided.
const USAGE_ERROR: u8 = 2;
const FAILURE: u8 = 1;

const DEFAULT_MIN_WIDTH: usize = 50;

fn terminal_width() -> usize {
    env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|&n| n > 0)
        .or_else(|| terminal_size::terminal_size().map(|(w, _)| w.0))
        .map_or(80, usize::from)
}

fn message(cli: &Options) -> Result<String, (u8, String)> {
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

fn color_enabled(cli: &Options, file: &Options) -> bool {
    let environment = color::Environment {
        force_color: env::var("FORCE_COLOR").ok(),
        no_color: env::var("NO_COLOR").ok(),
        term: env::var("TERM").ok(),
        stdout_is_terminal: io::stdout().is_terminal(),
    };
    color::enabled(cli.color_mode, file.color_mode, &environment)
}

fn print(text: &str) -> Result<(), (u8, String)> {
    match io::stdout().write_all(text.as_bytes()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            Err((FAILURE, format!("cannot write output: {e}")))
        }
        _ => Ok(()),
    }
}

fn color_table(enabled: bool) -> String {
    if enabled {
        table::render()
    } else {
        "Color table not shown because color is off (--color-mode always forces it).\n".into()
    }
}

fn load_config(cli: &Options) -> Result<Options, (u8, String)> {
    let (file, warnings) =
        config::load(cli.config.as_deref(), cli.no_config).map_err(|e| (USAGE_ERROR, e))?;
    for warning in warnings {
        eprintln!("bruce: warning: {warning}");
    }
    Ok(file)
}

fn run(cli: Options) -> Result<(), (u8, String)> {
    match cli.action() {
        Action::ShortHelp => print(&Options::command().render_help().to_string()),
        Action::LongHelp => {
            // Help must work even with a broken config file.
            let file = load_config(&cli).unwrap_or_default();
            let help = Options::command().render_long_help();
            let table = color_table(color_enabled(&cli, &file));
            let borders = table::borders();
            print(&format!("{help}\nBorder styles\n{borders}\n{table}"))
        }
        // No config is loaded, so that a broken file does not matter.
        Action::DefaultConfig => print(config::DEFAULT_CONFIG),
        Action::ColorTable => {
            let file = load_config(&cli)?;
            print(&color_table(color_enabled(&cli, &file)))
        }
        // Without color and config, so that a broken file does not matter.
        Action::BorderList => print(&table::borders()),
        Action::Banner => banner(&cli, &load_config(&cli)?),
    }
}

fn banner(cli: &Options, file: &Options) -> Result<(), (u8, String)> {
    let message = sanitize::sanitize(&message(cli)?);
    let keep = file.keep_trailing_newlines.unwrap_or(false);
    let message = layout::prepare(&message, keep)
        .ok_or_else(|| (USAGE_ERROR, "the message is empty".to_string()))?;
    let min_width = file.min_width.map_or(DEFAULT_MIN_WIDTH, usize::from);
    let width = layout::box_width(cli.width, file.width, terminal_width(), min_width)
        .map_err(|e| (USAGE_ERROR, e))?;

    let paint = if color_enabled(cli, file) {
        let (border, text) = options::resolve_colors(cli, file);
        color::paint(border, text)
    } else {
        layout::Paint::default()
    };
    let align = cli.align.or(file.align).unwrap_or(layout::Align::Left);

    let border = cli.border.or(file.border).unwrap_or_default();

    // A title is one line.
    let title = cli
        .title
        .as_deref()
        .map(|title| sanitize::sanitize(title).replace(['\n', '\t'], " "))
        .filter(|title| !title.is_empty());

    let layout = layout::Layout {
        width,
        align,
        border,
        title: title.as_deref(),
    };
    let lines = |n: Option<u8>| "\n".repeat(usize::from(n.unwrap_or(0)));
    let before = lines(cli.before.or(file.before));
    let after = lines(cli.after.or(file.after));
    let banner = layout::render(message, &layout, &paint);
    print(&format!("{before}{banner}{after}"))
}

fn main() -> ExitCode {
    match run(Options::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, text)) => {
            eprintln!("bruce: {text}");
            ExitCode::from(code)
        }
    }
}
