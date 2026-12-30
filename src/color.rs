//! Deciding whether to use color, and the escape codes.

use crate::layout::Paint;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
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

/// Order: --color-mode, FORCE_COLOR, NO_COLOR, config, terminal detection.
pub fn enabled(cli: Option<ColorMode>, config: Option<ColorMode>, env: &Environment) -> bool {
    let detect = || env.stdout_is_terminal && env.term.as_deref() != Some("dumb");
    let forced = env
        .force_color
        .as_deref()
        .is_some_and(|v| !v.is_empty() && v != "0");
    let refused = env.no_color.as_deref().is_some_and(|v| !v.is_empty());
    let mode = match cli {
        Some(mode) => mode,
        None if forced => ColorMode::Always,
        None if refused => ColorMode::Never,
        None => config.unwrap_or(ColorMode::Auto),
    };
    match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => detect(),
    }
}

pub fn paint(border: u8, text: u8) -> Paint {
    Paint {
        border_color: format!("\x1b[38;5;{border}m"),
        text_color: format!("\x1b[38;5;{text}m"),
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
    fn config_ranks_below_environment() {
        let plain = env(None, None, "xterm", false);
        assert!(enabled(None, Some(ColorMode::Always), &plain));
        let refused = env(None, Some("1"), "xterm", true);
        assert!(!enabled(None, Some(ColorMode::Always), &refused));
        let auto = Some(ColorMode::Auto);
        assert!(!enabled(auto, Some(ColorMode::Always), &plain));
    }

    #[test]
    fn precedence() {
        assert!(enabled(None, None, &env(None, None, "xterm", true)));
        assert!(!enabled(None, None, &env(None, None, "xterm", false)));
        assert!(!enabled(None, None, &env(None, None, "dumb", true)));
        assert!(!enabled(None, None, &env(None, Some("0"), "xterm", true)));
        assert!(enabled(None, None, &env(None, Some(""), "xterm", true)));
        assert!(enabled(
            None,
            None,
            &env(Some("1"), Some("1"), "dumb", false)
        ));
        assert!(!enabled(None, None, &env(Some("0"), None, "xterm", false)));
        assert!(!enabled(
            Some(ColorMode::Never),
            None,
            &env(Some("1"), None, "xterm", true)
        ));
        assert!(enabled(
            Some(ColorMode::Always),
            None,
            &env(None, Some("1"), "dumb", false)
        ));
    }
}
