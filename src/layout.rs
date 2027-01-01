//! Wrapping, alignment and box drawing. No I/O and no color detection here.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::border::Border;

pub const MIN_BOX_WIDTH: usize = 6;
const TAB: &str = "    ";

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[value(name = "left", alias = "l")]
    #[serde(alias = "l")]
    Left,
    #[value(name = "center", alias = "c")]
    #[serde(alias = "c")]
    Center,
    #[value(name = "right", alias = "r")]
    #[serde(alias = "r")]
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Columns(u16),
    Percent(u8),
}

impl Width {
    /// `N` or `N%`.
    pub fn parse(s: &str) -> Result<Width, String> {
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
}

/// Digits only, read as decimal (so "08" is 8).
pub fn number(s: &str) -> Option<u32> {
    if s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

/// ANSI sequences to put around border and text; empty strings mean no color.
#[derive(Default)]
pub struct Paint {
    pub border_color: String,
    pub text_color: String,
    pub reset: String,
}

/// Resolve the box width. `-w` is used as given, a width from a config file is
/// capped at the terminal width, and without either the defaults apply.
pub fn box_width(
    explicit: Option<Width>,
    configured: Option<Width>,
    terminal: usize,
    min_width: usize,
) -> Result<usize, String> {
    let Some(width) = explicit.or(configured) else {
        return Ok((terminal / 2)
            .max(min_width)
            .min(terminal)
            .max(MIN_BOX_WIDTH));
    };
    let columns = match width {
        Width::Columns(n) => usize::from(n),
        Width::Percent(p) => terminal * usize::from(p) / 100,
    };
    if columns < MIN_BOX_WIDTH {
        return Err(format!(
            "width must be at least {MIN_BOX_WIDTH} columns, got {columns}"
        ));
    }
    if explicit.is_some() {
        Ok(columns)
    } else {
        Ok(columns.min(terminal).max(MIN_BOX_WIDTH))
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

/// How the box looks, apart from its colors.
#[derive(Clone, Copy, Debug)]
pub struct Layout<'a> {
    pub width: usize,
    pub align: Align,
    pub border: Border,
    /// Only shown if the border is visible.
    pub title: Option<&'a str>,
}

/// Cut `title` to `room` columns, ending in `ellipsis`.
/// `None` if not even the ellipsis fits.
fn shorten(title: &str, room: usize, ellipsis: &str) -> Option<String> {
    if room == 0 {
        None
    } else if display_width(title) <= room {
        Some(title.to_string())
    } else {
        let keep = room.checked_sub(display_width(ellipsis))?;
        Some(format!(
            "{}{ellipsis}",
            &title[..fitting_prefix(title, keep)]
        ))
    }
}

/// The top or bottom line of the frame, with an optional title.
fn edge(
    left: char,
    fill: char,
    right: char,
    width: usize,
    title: Option<(&str, &str)>,
    paint: &Paint,
) -> String {
    let Paint {
        border_color,
        text_color,
        reset,
    } = paint;
    let line = |n: usize| fill.to_string().repeat(n);
    // Corners, one fill character on each side and two spaces.
    let room = width.saturating_sub(6);
    let title = title.and_then(|(title, ellipsis)| shorten(title, room, ellipsis));
    match title {
        Some(title) => {
            let rest = line(width - 5 - display_width(&title));
            format!(
                "{border_color}{left}{fill} {reset}{text_color}{title}{reset}\
                 {border_color} {rest}{right}{reset}\n"
            )
        }
        None => format!("{border_color}{left}{}{right}{reset}\n", line(width - 2)),
    }
}

pub fn render(message: &str, layout: &Layout, paint: &Paint) -> String {
    let Layout {
        width,
        align,
        border,
        title,
    } = *layout;
    let text_width = width - border.frame_width();
    // A hidden border hides its title, too.
    let chars = border.chars();
    let title = title.filter(|_| border != Border::Hidden);
    let ellipsis = if border == Border::Ascii {
        "..."
    } else {
        "…"
    };
    let Paint {
        border_color,
        text_color,
        reset,
    } = paint;

    let mut out = String::new();
    if let Some(c) = &chars {
        let title = title.map(|title| (title, ellipsis));
        out += &edge(c.top_left, c.horizontal, c.top_right, width, title, paint);
    }
    for line in message.split('\n') {
        for wrapped in wrap(line, text_width, align) {
            let body = pad(&wrapped, text_width, align);
            let body = format!("{text_color}{body}{reset}");
            match &chars {
                Some(c) => {
                    let side = format!("{border_color}{}{reset}", c.vertical);
                    out.push_str(&format!("{side} {body} {side}\n"));
                }
                None => out.push_str(&format!("{body}\n")),
            }
        }
    }
    if let Some(c) = &chars {
        let (left, right) = (c.bottom_left, c.bottom_right);
        out += &edge(left, c.horizontal, right, width, None, paint);
    }
    out
}

/// Move a rendered box to its position in the terminal. A box that is as wide
/// as the terminal, or wider, stays where it is.
pub fn place(banner: &str, box_width: usize, terminal: usize, position: Align) -> String {
    let free = terminal.saturating_sub(box_width);
    let indent = " ".repeat(match position {
        Align::Left => 0,
        Align::Center => free / 2,
        Align::Right => free,
    });
    banner
        .split_inclusive('\n')
        .map(|line| format!("{indent}{line}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::ValueEnum;

    fn boxed(width: usize, align: Align, border: Border, title: Option<&str>) -> Layout<'_> {
        Layout {
            width,
            align,
            border,
            title,
        }
    }

    fn plain(message: &str, width: usize, align: Align) -> String {
        render(
            message,
            &boxed(width, align, Border::Rounded, None),
            &Paint::default(),
        )
    }

    #[test]
    fn every_line_has_the_box_width() {
        let message =
            "안녕하세요 Über Café Sí Änderungen 日本語 ✅ 👨‍👩‍👧 a\tb superlongwordwithoutbreaks";
        for width in MIN_BOX_WIDTH..40 {
            for align in [Align::Left, Align::Center, Align::Right] {
                for border in Border::value_variants() {
                    let paint = Paint::default();
                    for line in render(
                        message,
                        &boxed(width, align, *border, Some("Ünï 日本語 title")),
                        &paint,
                    )
                    .lines()
                    {
                        assert_eq!(display_width(line), width, "{border:?} {line:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn border_styles() {
        let draw = |border| {
            render(
                "hi",
                &boxed(6, Align::Left, border, None),
                &Paint::default(),
            )
        };
        assert_eq!(draw(Border::Off), "hi    \n");
        assert_eq!(draw(Border::Hidden), "      \n  hi  \n      \n");
        assert_eq!(draw(Border::Thick), "┏━━━━┓\n┃ hi ┃\n┗━━━━┛\n");
        assert_eq!(draw(Border::Ascii), "+----+\n| hi |\n+----+\n");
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
        let columns = |n| Some(Width::Columns(n));
        let default = |terminal| box_width(None, None, terminal, 50);
        assert_eq!(default(200), Ok(100));
        assert_eq!(default(80), Ok(50));
        assert_eq!(default(30), Ok(30));
        assert_eq!(default(3), Ok(6));
        assert_eq!(box_width(columns(120), columns(20), 80, 50), Ok(120));
        assert_eq!(box_width(None, columns(120), 80, 50), Ok(80));
        assert_eq!(box_width(None, columns(20), 80, 50), Ok(20));
        assert_eq!(box_width(Some(Width::Percent(25)), None, 81, 50), Ok(20));
        assert!(box_width(columns(5), None, 80, 50).is_err());
    }

    #[test]
    fn positions() {
        assert_eq!(place("ab\ncd\n", 2, 7, Align::Left), "ab\ncd\n");
        assert_eq!(place("ab\ncd\n", 2, 7, Align::Center), "  ab\n  cd\n");
        assert_eq!(place("ab\n", 2, 7, Align::Right), "     ab\n");
        assert_eq!(place("ab\n", 9, 7, Align::Right), "ab\n");
    }

    #[test]
    fn titles() {
        let top = |width, border, title| {
            let layout = boxed(width, Align::Left, border, Some(title));
            let out = render("hi", &layout, &Paint::default());
            out.lines().next().unwrap().to_string()
        };
        assert_eq!(top(14, Border::Rounded, "Deploy"), "╭─ Deploy ───╮");
        assert_eq!(top(12, Border::Rounded, "Deploy"), "╭─ Deploy ─╮");
        assert_eq!(top(11, Border::Rounded, "Deploy"), "╭─ Depl… ─╮");
        assert_eq!(top(11, Border::Ascii, "Deploy"), "+- De... -+");
        assert_eq!(top(8, Border::Ascii, "Deploy"), "+------+");
        assert_eq!(top(6, Border::Rounded, "Deploy"), "╭────╮");
        assert_eq!(top(14, Border::Hidden, "Deploy"), " ".repeat(14));
        assert_eq!(top(14, Border::Off, "Deploy"), "hi            ");
    }
}
