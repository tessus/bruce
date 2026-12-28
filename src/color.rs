//! Deciding whether to use color, and the escape codes.

use crate::layout::Paint;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}

pub const DEFAULT_COLOR: u8 = 51;

/// The parts of the environment that matter, so that tests can set them.
#[derive(Default)]
pub struct Environment {
    pub force_color: Option<String>,
    pub no_color: Option<String>,
    pub term: Option<String>,
    pub stdout_is_terminal: bool,
}

/// Order: --color-mode, FORCE_COLOR, NO_COLOR, terminal detection.
/// (The config file's color_mode goes before detection in step two.)
pub fn enabled(mode: Option<ColorMode>, env: &Environment) -> bool {
    let detect = || env.stdout_is_terminal && env.term.as_deref() != Some("dumb");
    match mode {
        Some(ColorMode::Always) => true,
        Some(ColorMode::Never) => false,
        Some(ColorMode::Auto) => detect(),
        None if env
            .force_color
            .as_deref()
            .is_some_and(|v| !v.is_empty() && v != "0") =>
        {
            true
        }
        None if env.no_color.as_deref().is_some_and(|v| !v.is_empty()) => false,
        None => detect(),
    }
}

pub fn paint(border: u8, text: u8) -> Paint {
    Paint {
        border: format!("\x1b[38;5;{border}m"),
        text: format!("\x1b[38;5;{text}m"),
        reset: "\x1b[0m".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(force: Option<&str>, no: Option<&str>, term: &str, tty: bool) -> Environment {
        Environment {
            force_color: force.map(String::from),
            no_color: no.map(String::from),
            term: Some(term.into()),
            stdout_is_terminal: tty,
        }
    }

    #[test]
    fn precedence() {
        assert!(enabled(None, &env(None, None, "xterm", true)));
        assert!(!enabled(None, &env(None, None, "xterm", false)));
        assert!(!enabled(None, &env(None, None, "dumb", true)));
        assert!(!enabled(None, &env(None, Some("0"), "xterm", true)));
        assert!(enabled(None, &env(None, Some(""), "xterm", true)));
        assert!(enabled(None, &env(Some("1"), Some("1"), "dumb", false)));
        assert!(!enabled(None, &env(Some("0"), None, "xterm", false)));
        assert!(!enabled(
            Some(ColorMode::Never),
            &env(Some("1"), None, "xterm", true)
        ));
        assert!(enabled(
            Some(ColorMode::Always),
            &env(None, Some("1"), "dumb", false)
        ));
    }
}
