//! All options, for the command line and the config files.

use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::Parser;
use serde::de::Error;
use serde::{Deserialize, Deserializer};

use crate::border::Border;
use crate::color::{ColorMode, DEFAULT_COLOR};
use crate::layout::{Align, MIN_BOX_WIDTH, Width, number};

// A new option is both a long option and a config key, unless it is marked
// with `serde(skip)` (command line only) or `arg(skip)` (config file only).
#[derive(Parser, Deserialize, Clone, Default, Debug)]
#[command(name = "bruce", version, about, disable_help_flag = true)]
#[serde(default)]
pub struct Options {
    // ---- command line and config file ----
    /// Color of border and text (0-255) [default: 51]
    #[arg(short, long, value_name = "0-255", value_parser = parse_color)]
    pub color: Option<u8>,

    /// Color of the border (0-255)
    #[arg(long, value_name = "0-255", value_parser = parse_color)]
    pub border_color: Option<u8>,

    /// Color of the text (0-255)
    #[arg(long, value_name = "0-255", value_parser = parse_color)]
    pub text_color: Option<u8>,

    /// Total box width in columns or percent of the terminal
    #[arg(short, long, value_name = "N|N%", value_parser = Width::parse)]
    #[serde(deserialize_with = "width_from_toml")]
    pub width: Option<Width>,

    /// Text alignment (also l, c, r) [default: left]
    #[arg(short, long, value_enum)]
    pub align: Option<Align>,

    /// Border style; short forms: o h n r t d a [default: rounded]
    #[arg(short, long, value_enum, value_name = "STYLE")]
    pub border: Option<Border>,

    /// Position of the box in the terminal (also l, c, r) [default: left]
    #[arg(short = 'P', long, value_enum)]
    pub position: Option<Align>,

    /// When to use color
    #[arg(long, value_enum, value_name = "WHEN")]
    pub color_mode: Option<ColorMode>,

    /// Empty lines before the box [default: 0]
    #[arg(short = 'B', long, value_name = "N", value_parser = parse_lines)]
    pub before: Option<u8>,

    /// Empty lines after the box [default: 0]
    #[arg(short = 'A', long, value_name = "N", value_parser = parse_lines)]
    pub after: Option<u8>,

    // ---- command line and presets ----
    /// Title in the top border; not shown with a hidden or no border
    #[arg(short, long, value_name = "TEXT", allow_hyphen_values = true)]
    pub title: Option<String>,

    // ---- config file only ----
    /// The `[preset.<name>]` tables
    #[arg(skip)]
    #[serde(rename = "preset")]
    pub presets: BTreeMap<String, Options>,

    #[arg(skip)]
    pub min_width: Option<u16>,

    #[arg(skip)]
    pub keep_trailing_newlines: Option<bool>,

    /// Keys in a config file that match no field.
    #[arg(skip)]
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,

    // ---- command line only ----
    /// Use a preset from the config file
    #[arg(short, long, value_name = "NAME")]
    #[serde(skip)]
    pub preset: Option<String>,

    /// Show the available presets
    #[arg(long = "presets", conflicts_with_all = ["words", "message", "colors", "borders", "default_config"])]
    #[serde(skip)]
    pub list_presets: bool,

    /// Message; several words are joined with spaces. Read from stdin if omitted
    #[arg(value_name = "MESSAGE")]
    #[serde(skip)]
    pub words: Vec<String>,

    /// Message, instead of positional arguments
    #[arg(
        short,
        long,
        value_name = "TEXT",
        conflicts_with = "words",
        allow_hyphen_values = true
    )]
    #[serde(skip)]
    pub message: Option<String>,

    /// Use this config file instead of the default ones
    #[arg(long, value_name = "FILE", conflicts_with = "no_config")]
    #[serde(skip)]
    pub config: Option<PathBuf>,

    /// Read no config file
    #[arg(long)]
    #[serde(skip)]
    pub no_config: bool,

    /// Show the table of the 256 colors
    #[arg(long, conflicts_with_all = ["words", "message"])]
    #[serde(skip)]
    pub colors: bool,

    /// Show all border styles
    #[arg(long, conflicts_with_all = ["words", "message", "colors", "default_config"])]
    #[serde(skip)]
    pub borders: bool,

    /// Print a commented example config file
    #[arg(long, conflicts_with_all = ["words", "message", "colors"])]
    #[serde(skip)]
    pub default_config: bool,

    /// Print short help
    #[arg(short = 'h')]
    #[serde(skip)]
    pub short_help: bool,

    /// Print help with the border styles and the color table
    #[arg(long)]
    #[serde(skip)]
    pub help: bool,
}

/// What a call of bruce is asked to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    ShortHelp,
    LongHelp,
    DefaultConfig,
    ColorTable,
    BorderList,
    PresetList,
    Banner,
}

impl Options {
    /// If several are asked for, the first one listed here wins.
    pub fn action(&self) -> Action {
        if self.short_help {
            Action::ShortHelp
        } else if self.help {
            Action::LongHelp
        } else if self.default_config {
            Action::DefaultConfig
        } else if self.colors {
            Action::ColorTable
        } else if self.borders {
            Action::BorderList
        } else if self.list_presets {
            Action::PresetList
        } else {
            Action::Banner
        }
    }
}

/// Border and text color. A higher level's `color` beats the specific keys of
/// a lower one: command line, then preset, then the file's general settings.
pub fn resolve_colors(cli: &Options, preset: &Options, file: &Options) -> (u8, u8) {
    let pick = |from_cli: Option<u8>, from_preset: Option<u8>, from_file: Option<u8>| {
        from_cli
            .or(cli.color)
            .or(from_preset)
            .or(preset.color)
            .or(from_file)
            .or(file.color)
            .unwrap_or(DEFAULT_COLOR)
    };
    (
        pick(cli.border_color, preset.border_color, file.border_color),
        pick(cli.text_color, preset.text_color, file.text_color),
    )
}

fn width_from_toml<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Width>, D::Error> {
    let text = match toml::Value::deserialize(deserializer)? {
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::String(s) => s,
        _ => return Err(D::Error::custom("width must be a number or a percentage")),
    };
    match Width::parse(&text).map_err(D::Error::custom)? {
        Width::Columns(n) if usize::from(n) < MIN_BOX_WIDTH => Err(D::Error::custom(format!(
            "width must be at least {MIN_BOX_WIDTH} columns"
        ))),
        width => Ok(Some(width)),
    }
}

fn parse_lines(s: &str) -> Result<u8, String> {
    number(s)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(|| "number of lines must be from 0 to 255".to_string())
}

fn parse_color(s: &str) -> Result<u8, String> {
    number(s)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(|| "color must be a number from 0 to 255".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_priority() {
        let action = |args: &[&str]| Options::parse_from([&["bruce"], args].concat()).action();
        assert_eq!(action(&["hi"]), Action::Banner);
        assert_eq!(action(&["--colors"]), Action::ColorTable);
        assert_eq!(action(&["--borders"]), Action::BorderList);
        assert_eq!(action(&["--presets"]), Action::PresetList);
        assert_eq!(action(&["--default-config"]), Action::DefaultConfig);
        assert_eq!(action(&["--colors", "--help"]), Action::LongHelp);
        assert_eq!(action(&["--help", "-h"]), Action::ShortHelp);
    }

    #[test]
    fn preset_colors() {
        let none = Options::default();
        let file = Options {
            border_color: Some(33),
            ..Options::default()
        };
        let preset = Options {
            color: Some(208),
            ..Options::default()
        };
        assert_eq!(resolve_colors(&none, &preset, &file), (208, 208));
        assert_eq!(resolve_colors(&none, &none, &file), (33, DEFAULT_COLOR));
    }

    #[test]
    fn color_precedence() {
        let parse = |args: &[&str]| Options::parse_from([&["bruce"], args].concat());
        let file = Options {
            color: Some(1),
            border_color: Some(2),
            ..Options::default()
        };
        let colors = |args: &[&str]| resolve_colors(&parse(args), &Options::default(), &file);
        assert_eq!(colors(&[]), (2, 1));
        assert_eq!(colors(&["-c", "9"]), (9, 9));
        assert_eq!(colors(&["-c", "9", "--text-color", "3"]), (9, 3));
        assert_eq!(
            colors(&["-c", "9", "--border-color", "4", "--text-color", "3"]),
            (4, 3)
        );
    }
}
