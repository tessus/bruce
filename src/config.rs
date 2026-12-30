//! Config files. Only one is read; there is no merging.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::options::Options;

/// The example config printed by `--default-config`.
pub const DEFAULT_CONFIG: &str = include_str!("../bruce.toml");

const SYSTEM_FILE: &str = "/etc/bruce.toml";

/// The parsed config, and a warning for each unknown key.
fn parse(text: &str, path: &Path) -> Result<(Options, Vec<String>), String> {
    let options: Options = toml::from_str(text).map_err(|e| format!("{}: {e}", path.display()))?;
    let warnings = options
        .unknown
        .keys()
        .map(|key| format!("{}: unknown key `{key}`", path.display()))
        .collect();
    Ok((options, warnings))
}

/// The user file and the system file, in order of preference.
fn default_files() -> Vec<PathBuf> {
    // The XDG specification says to ignore empty and relative values.
    let user_dir = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    user_dir
        .map(|dir| dir.join("bruce.toml"))
        .into_iter()
        .chain([PathBuf::from(SYSTEM_FILE)])
        .collect()
}

/// Read the first file that exists. A broken one does not fall through.
fn first_existing(files: &[PathBuf]) -> Result<(Options, Vec<String>), String> {
    for path in files {
        match fs::read_to_string(path) {
            Ok(text) => return parse(&text, path),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok((Options::default(), Vec::new()))
}

/// `file` is `--config`, which must exist; `disabled` is `--no-config`.
pub fn load(file: Option<&Path>, disabled: bool) -> Result<(Options, Vec<String>), String> {
    match file {
        _ if disabled => Ok((Options::default(), Vec::new())),
        Some(path) => {
            let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            parse(&text, path)
        }
        None => first_existing(&default_files()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::border::Border;
    use crate::layout::{Align, Width};

    fn read(text: &str) -> Result<(Options, Vec<String>), String> {
        parse(text, Path::new("test.toml"))
    }

    #[test]
    fn all_keys() {
        let (config, warnings) = read(
            "color = 51\nborder_color = 33\ntext_color = 255\ncolor_mode = \"auto\"\n\
             width = \"50%\"\nmin_width = 50\nalign = \"c\"\nborder = \"off\"\nbefore = 1\nafter = 2\nkeep_trailing_newlines = true\n",
        )
        .unwrap();
        assert!(warnings.is_empty());
        assert_eq!(config.width, Some(Width::Percent(50)));
        assert_eq!(config.align, Some(Align::Center));
        assert_eq!((config.before, config.after), (Some(1), Some(2)));
        assert_eq!(config.border, Some(Border::Off));
        for (value, border) in [
            ("o", Border::Off),
            ("none", Border::Off),
            ("t", Border::Thick),
        ] {
            let text = format!("border = \"{value}\"");
            assert_eq!(read(&text).unwrap().0.border, Some(border));
        }
        assert_eq!(
            read("width = 40").unwrap().0.width,
            Some(Width::Columns(40))
        );
    }

    #[test]
    fn errors_name_file_and_line() {
        for bad in [
            "color = 300",
            "width = 5",
            "align = \"x\"",
            "color_mode = 1",
            "a =",
        ] {
            let error = read(&format!("\n{bad}\n")).unwrap_err();
            assert!(error.contains("test.toml"), "{error}");
            assert!(error.contains("line 2"), "{error}");
        }
    }

    /// Remove the '#' from the lines that have the form `# key = value`.
    fn uncomment(text: &str) -> String {
        text.lines()
            .filter_map(|line| line.strip_prefix("# "))
            .filter(|line| {
                line.split_once(" = ")
                    .is_some_and(|(key, _)| key.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
            })
            .map(|line| format!("{line}\n"))
            .collect()
    }

    #[test]
    fn default_config_sets_nothing() {
        let table: toml::Table = toml::from_str(DEFAULT_CONFIG).unwrap();
        assert!(table.is_empty());
    }

    #[test]
    fn default_config_covers_every_key() {
        // No `..` here: a new field must be added to one of the two groups.
        let Options {
            // Config keys, each of which bruce.toml has to mention
            color,
            border_color,
            text_color,
            width,
            align,
            border,
            before,
            after,
            color_mode,
            min_width,
            keep_trailing_newlines,
            unknown,
            // Command line only
            words: _,
            message: _,
            config: _,
            no_config: _,
            colors: _,
            borders: _,
            title: _,
            default_config: _,
            short_help: _,
            help: _,
        } = read(&uncomment(DEFAULT_CONFIG)).unwrap().0;

        assert!(color.is_some());
        assert!(border_color.is_some());
        assert!(text_color.is_some());
        assert!(width.is_some());
        assert!(align.is_some());
        assert!(border.is_some());
        assert!(before.is_some());
        assert!(after.is_some());
        assert!(color_mode.is_some());
        assert!(min_width.is_some());
        assert!(keep_trailing_newlines.is_some());
        assert!(unknown.is_empty(), "{unknown:?}");
    }

    #[test]
    fn unknown_keys_warn() {
        // Command line only options are not config keys.
        let (options, warnings) = read("colour = 1\nmessage = \"x\"\nhelp = true").unwrap();
        assert_eq!(warnings.len(), 3);
        assert!(options.message.is_none() && !options.help);
    }

    #[test]
    fn only_the_first_existing_file_counts() {
        let dir = env::temp_dir().join(format!("bruce-unit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (missing, user, system) = (dir.join("no"), dir.join("user"), dir.join("system"));
        fs::write(&user, "color = 1").unwrap();
        fs::write(&system, "color = 2\ntext_color = 3").unwrap();

        let (config, _) = first_existing(&[user.clone(), system.clone()]).unwrap();
        assert_eq!((config.color, config.text_color), (Some(1), None));
        let (config, _) = first_existing(&[missing, system.clone()]).unwrap();
        assert_eq!(config.color, Some(2));
        fs::write(&user, "color =").unwrap();
        assert!(first_existing(&[user, system]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
