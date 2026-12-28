//! Wrapping, alignment and box drawing. No I/O and no color detection here.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub const MIN_BOX_WIDTH: usize = 6;
/// Two border characters and two spaces of padding.
const FRAME: usize = 4;
const TAB: &str = "    ";

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Align {
    #[value(name = "left", alias = "l")]
    Left,
    #[value(name = "center", alias = "c")]
    Center,
    #[value(name = "right", alias = "r")]
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Columns(u16),
    Percent(u8),
}

/// ANSI sequences to put around border and text; empty strings mean no color.
#[derive(Default)]
pub struct Paint {
    pub border: String,
    pub text: String,
    pub reset: String,
}

/// Resolve the box width from `-w` or, without it, from the defaults.
pub fn box_width(
    explicit: Option<Width>,
    terminal: usize,
    min_width: usize,
) -> Result<usize, String> {
    match explicit {
        Some(width) => {
            let columns = match width {
                Width::Columns(n) => usize::from(n),
                Width::Percent(p) => terminal * usize::from(p) / 100,
            };
            if columns < MIN_BOX_WIDTH {
                return Err(format!(
                    "width must be at least {MIN_BOX_WIDTH} columns, got {columns}"
                ));
            }
            Ok(columns)
        }
        None => Ok((terminal / 2)
            .max(min_width)
            .min(terminal)
            .max(MIN_BOX_WIDTH)),
    }
}

/// Remove trailing newlines unless they are to be kept.
/// Returns `None` if the message is empty or only newlines.
pub fn prepare(message: &str, keep_trailing_newlines: bool) -> Option<&str> {
    let trimmed = message.trim_end_matches('\n');
    if trimmed.is_empty() {
        None
    } else if keep_trailing_newlines {
        Some(message)
    } else {
        Some(trimmed)
    }
}

fn display_width(s: &str) -> usize {
    s.graphemes(true).map(UnicodeWidthStr::width).sum()
}

/// Byte length of the longest prefix that fits into `width` columns.
fn fitting_prefix(s: &str, width: usize) -> usize {
    let mut used = 0;
    for (index, grapheme) in s.grapheme_indices(true) {
        used += grapheme.width();
        if used > width {
            return index;
        }
    }
    s.len()
}

/// Wrap one line (without newlines) to `width` columns. `width` must be >= 2.
fn wrap(line: &str, width: usize, align: Align) -> Vec<String> {
    let line = line.replace('\t', TAB);
    let mut rest = match align {
        Align::Left => line.as_str(),
        Align::Center | Align::Right => line.trim_start_matches(' '),
    };
    let mut out = Vec::new();

    while display_width(rest) > width {
        let fit = fitting_prefix(rest, width);
        let cut = if rest[fit..].starts_with(' ') {
            fit
        } else {
            match rest[..fit].rfind(' ') {
                Some(space) => space,
                None => fit, // a word longer than the box: split it
            }
        };
        let chunk = rest[..cut].trim_end_matches(' ');
        // An all-space chunk would only produce a blank line: drop it.
        if !chunk.is_empty() {
            out.push(chunk.to_string());
        }
        rest = rest[cut..].trim_start_matches(' ');
        if rest.is_empty() {
            return out;
        }
    }
    out.push(rest.to_string());
    out
}

fn pad(text: &str, width: usize, align: Align) -> String {
    let free = width.saturating_sub(display_width(text));
    let left = match align {
        Align::Left => 0,
        Align::Center => free / 2,
        Align::Right => free,
    };
    format!("{}{text}{}", " ".repeat(left), " ".repeat(free - left))
}

pub fn render(message: &str, box_width: usize, align: Align, paint: &Paint) -> String {
    let text_width = box_width - FRAME;
    let bar = "─".repeat(box_width - 2);
    let Paint {
        border,
        text,
        reset,
    } = paint;

    let mut out = format!("{border}╭{bar}╮{reset}\n");
    for line in message.split('\n') {
        for wrapped in wrap(line, text_width, align) {
            let body = pad(&wrapped, text_width, align);
            out.push_str(&format!(
                "{border}│{reset} {text}{body}{reset} {border}│{reset}\n"
            ));
        }
    }
    out.push_str(&format!("{border}╰{bar}╯{reset}\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(message: &str, width: usize, align: Align) -> String {
        render(message, width, align, &Paint::default())
    }

    #[test]
    fn every_line_has_the_box_width() {
        let message =
            "안녕하세요 Über Café Sí Änderungen 日本語 ✅ 👨‍👩‍👧 a\tb superlongwordwithoutbreaks";
        for width in MIN_BOX_WIDTH..40 {
            for align in [Align::Left, Align::Center, Align::Right] {
                for line in plain(message, width, align).lines() {
                    assert_eq!(display_width(line), width, "{align:?} {line:?}");
                }
            }
        }
    }

    #[test]
    fn wraps_at_spaces_and_trims_them() {
        assert_eq!(
            wrap("hello world again", 12, Align::Right),
            ["hello world", "again"]
        );
        assert_eq!(wrap("ääää öööö", 9, Align::Left), ["ääää öööö"]);
        assert_eq!(wrap("a  b", 10, Align::Left), ["a  b"]);
    }

    #[test]
    fn splits_long_words() {
        assert_eq!(wrap("abcdefgh", 3, Align::Left), ["abc", "def", "gh"]);
        assert_eq!(wrap("알았어", 3, Align::Left), ["알", "았", "어"]);
        assert_eq!(wrap("日本語", 3, Align::Left), ["日", "本", "語"]);
    }

    #[test]
    fn leading_spaces_depend_on_alignment() {
        assert_eq!(wrap("  hi", 10, Align::Left), ["  hi"]);
        assert_eq!(wrap("  hi", 10, Align::Center), ["hi"]);
        assert_eq!(wrap("  hi", 10, Align::Right), ["hi"]);
        assert_eq!(wrap("      word", 6, Align::Left), ["word"]);
    }

    #[test]
    fn keeps_empty_lines() {
        assert_eq!(plain("a\n\nb", 6, Align::Left).lines().count(), 5);
    }

    #[test]
    fn trailing_newlines() {
        assert_eq!(prepare("a\n\n", false), Some("a"));
        assert_eq!(prepare("a\n\n", true), Some("a\n\n"));
        assert_eq!(prepare("\n\n", true), None);
        assert_eq!(prepare("", false), None);
    }

    #[test]
    fn width_rules() {
        assert_eq!(box_width(None, 200, 50), Ok(100));
        assert_eq!(box_width(None, 80, 50), Ok(50));
        assert_eq!(box_width(None, 30, 50), Ok(30));
        assert_eq!(box_width(None, 3, 50), Ok(6));
        assert_eq!(box_width(Some(Width::Columns(120)), 80, 50), Ok(120));
        assert_eq!(box_width(Some(Width::Percent(25)), 81, 50), Ok(20));
        assert!(box_width(Some(Width::Columns(5)), 80, 50).is_err());
    }
}
