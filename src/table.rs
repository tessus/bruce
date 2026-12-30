//! The tables of the 256 colors and of the border styles.

use clap::ValueEnum;

use crate::border::Border;
use crate::layout::{self, Align, Layout, Paint};

/// One small box per border style, labeled with its names.
pub fn borders() -> String {
    Border::value_variants()
        .iter()
        .filter_map(|&border| {
            let value = border.to_possible_value()?;
            let mut names = value.get_name_and_aliases();
            let name = names.next()?;
            let short = names.collect::<Vec<_>>().join(", ");
            let default = if border == Border::default() {
                ", default"
            } else {
                ""
            };
            let label = format!("{name} ({short}{default})");
            let paint = Paint::default();
            let layout = Layout {
                width: 28,
                align: Align::Left,
                border,
                title: None,
            };
            Some(layout::render(&label, &layout, &paint))
        })
        .collect()
}

/// Approximate brightness of a color, using the xterm defaults.
fn is_light(n: u8) -> bool {
    let (r, g, b) = match n {
        0..=6 => (n & 1, (n >> 1) & 1, (n >> 2) & 1),
        7 => return true,
        8 => return false,
        9..=15 => return n != 12,
        16..=231 => {
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            let i = n - 16;
            (level(i / 36), level(i / 6 % 6), level(i % 6))
        }
        232..=255 => return n >= 244,
    };
    if n <= 6 {
        return g == 1 && (r == 1 || b == 1);
    }
    299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b) > 128_000
}

fn cell(n: u8) -> String {
    let text = if is_light(n) { 16 } else { 231 };
    format!("\x1b[48;5;{n}m\x1b[38;5;{text}m{n:>3} \x1b[0m")
}

fn row(numbers: impl Iterator<Item = u8>) -> String {
    numbers.map(cell).collect::<String>() + "\n"
}

pub fn render() -> String {
    let mut out = String::from("Basic colors\n");
    out += &row(0..8);
    out += &row(8..16);
    out += "\nColor cube\n";
    // Two bands of three 6x6 blocks, so that it fits into 80 columns.
    for band in [16u8, 124] {
        for line in 0..6 {
            let blocks: Vec<String> = (0..3)
                .map(|block| {
                    let start = band + block * 36 + line * 6;
                    (start..start + 6).map(cell).collect()
                })
                .collect();
            out += &blocks.join("  ");
            out += "\n";
        }
        out += "\n";
    }
    out += "Grays\n";
    out += &row(232..244);
    out += &row(244..=255);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_every_color_once() {
        let table = render();
        for n in 0..=255u8 {
            assert_eq!(table.matches(&format!("\x1b[48;5;{n}m")).count(), 1, "{n}");
        }
    }
}
