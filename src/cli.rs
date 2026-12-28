//! Command line definition.

use clap::Parser;

use crate::color::ColorMode;
use crate::layout::{Align, Width};

#[derive(Parser, Debug)]
#[command(
    name = "bruce",
    version,
    about = "Print a message in a colored, rounded box"
)]
pub struct Cli {
    /// Message; several words are joined with spaces. Read from stdin if omitted
    #[arg(value_name = "MESSAGE")]
    pub words: Vec<String>,

    /// Message, instead of positional arguments
    #[arg(
        short,
        long,
        value_name = "TEXT",
        conflicts_with = "words",
        allow_hyphen_values = true
    )]
    pub message: Option<String>,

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
    #[arg(short, long, value_name = "N|N%", value_parser = parse_width)]
    pub width: Option<Width>,

    /// Text alignment (also l, c, r)
    #[arg(short, long, value_enum, default_value = "left")]
    pub align: Align,

    /// When to use color
    #[arg(long, value_enum, value_name = "WHEN")]
    pub color_mode: Option<ColorMode>,
}

/// Digits only, read as decimal (so "08" is 8).
fn number(s: &str) -> Option<u32> {
    if s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn parse_color(s: &str) -> Result<u8, String> {
    number(s)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(|| "color must be a number from 0 to 255".to_string())
}

fn parse_width(s: &str) -> Result<Width, String> {
    if let Some(percent) = s.strip_suffix('%') {
        number(percent)
            .filter(|p| (1..=100).contains(p))
            .map(|p| Width::Percent(p as u8))
            .ok_or_else(|| "percentage must be from 1 to 100".to_string())
    } else {
        number(s)
            .and_then(|n| u16::try_from(n).ok())
            .map(Width::Columns)
            .ok_or_else(|| "width must be a number (up to 65535) or a percentage".to_string())
    }
}
