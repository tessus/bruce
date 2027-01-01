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

fn color_enabled(cli: &Options, configured: Option<color::ColorMode>) -> bool {
    let environment = color::Environment {
        force_color: env::var("FORCE_COLOR").ok(),
        no_color: env::var("NO_COLOR").ok(),
        term: env::var("TERM").ok(),
        stdout_is_terminal: io::stdout().is_terminal(),
    };
    color::enabled(cli.color_mode, configured, &environment)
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

fn warn(warnings: &[String]) {
    for warning in warnings {
        eprintln!("bruce: warning: {warning}");
    }
}

fn load_config(cli: &Options) -> Result<config::Config, (u8, String)> {
    let config =
        config::load(cli.config.as_deref(), cli.no_config).map_err(|e| (USAGE_ERROR, e))?;
    warn(&config.warnings);
    Ok(config)
}

fn preset_list(config: &config::Config) -> Result<(), (u8, String)> {
    let (presets, warnings) = config::presets(config).map_err(|e| (USAGE_ERROR, e))?;
    warn(&warnings);
    if presets.is_empty() {
        return print("No presets defined.\n");
    }
    let width = presets.keys().map(|name| name.len()).max().unwrap_or(0);
    let list: String = presets
        .iter()
        .map(|(name, (path, _))| format!("{name:width$}  {}\n", path.display()))
        .collect();
    print(&list)
}

/// The preset asked for, or one that sets nothing.
fn selected_preset(cli: &Options, config: &config::Config) -> Result<Options, (u8, String)> {
    let Some(name) = &cli.preset else {
        return Ok(Options::default());
    };
    let (preset, warnings) = config::find_preset(config, name).map_err(|e| (USAGE_ERROR, e))?;
    warn(&warnings);
    Ok(preset)
}

fn run(cli: Options) -> Result<(), (u8, String)> {
    match cli.action() {
        Action::ShortHelp => print(&Options::command().render_help().to_string()),
        Action::LongHelp => {
            // Help must work even with a broken config file.
            let file = load_config(&cli).unwrap_or_default().options;
            let help = Options::command().render_long_help();
            let table = color_table(color_enabled(&cli, file.color_mode));
            let borders = table::borders();
            print(&format!("{help}\nBorder styles\n{borders}\n{table}"))
        }
        // No config is loaded, so that a broken file does not matter.
        Action::DefaultConfig => print(config::DEFAULT_CONFIG),
        Action::ColorTable => {
            let file = load_config(&cli)?.options;
            print(&color_table(color_enabled(&cli, file.color_mode)))
        }
        // Without color and config, so that a broken file does not matter.
        Action::BorderList => print(&table::borders()),
        Action::PresetList => preset_list(&load_config(&cli)?),
        Action::Banner => {
            let config = load_config(&cli)?;
            let preset = selected_preset(&cli, &config)?;
            banner(&cli, &preset, &config.options)
        }
    }
}

fn banner(cli: &Options, preset: &Options, file: &Options) -> Result<(), (u8, String)> {
    let message = sanitize::sanitize(&message(cli)?);
    let keep = preset
        .keep_trailing_newlines
        .or(file.keep_trailing_newlines)
        .unwrap_or(false);
    let message = layout::prepare(&message, keep)
        .ok_or_else(|| (USAGE_ERROR, "the message is empty".to_string()))?;
    let terminal = terminal_width();
    let min_width = preset
        .min_width
        .or(file.min_width)
        .map_or(DEFAULT_MIN_WIDTH, usize::from);
    let width = layout::box_width(cli.width, preset.width.or(file.width), terminal, min_width)
        .map_err(|e| (USAGE_ERROR, e))?;

    let paint = if color_enabled(cli, preset.color_mode.or(file.color_mode)) {
        let (border, text) = options::resolve_colors(cli, preset, file);
        color::paint(border, text)
    } else {
        layout::Paint::default()
    };
    let align = cli
        .align
        .or(preset.align)
        .or(file.align)
        .unwrap_or(layout::Align::Left);

    let border = cli
        .border
        .or(preset.border)
        .or(file.border)
        .unwrap_or_default();

    // A title is one line.
    let title = cli
        .title
        .as_deref()
        .or(preset.title.as_deref())
        .map(|title| sanitize::sanitize(title).replace(['\n', '\t'], " "))
        .filter(|title| !title.is_empty());

    let layout = layout::Layout {
        width,
        align,
        border,
        title: title.as_deref(),
    };
    let lines = |n: Option<u8>| "\n".repeat(usize::from(n.unwrap_or(0)));
    let before = lines(cli.before.or(preset.before).or(file.before));
    let after = lines(cli.after.or(preset.after).or(file.after));
    let position = cli
        .position
        .or(preset.position)
        .or(file.position)
        .unwrap_or(layout::Align::Left);
    let banner = layout::render(message, &layout, &paint);
    let banner = layout::place(&banner, width, terminal, position);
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
