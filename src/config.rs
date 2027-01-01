//! Config files. General settings come from one file only; presets may also
//! come from the system file. Nothing is merged.

use std::collections::BTreeMap;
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
    let mut options: Options =
        toml::from_str(text).map_err(|e| format!("{}: {e}", path.display()))?;
    // Each unknown key with an optional hint.
    let mut unknown: Vec<(String, String)> = options
        .unknown
        .keys()
        .map(|key| (key.clone(), String::new()))
        .collect();
    // A title can only be set in a preset.
    if options.title.take().is_some() {
        unknown.push(("title".into(), String::new()));
    }
    for (name, preset) in &mut options.presets {
        for (key, value) in &preset.unknown {
            // TOML reads `[preset.a.b]` as a table `b` inside the preset `a`.
            let hint = if value.is_table() {
                format!(" (for a dot in a preset name, use [preset.\"{name}.{key}\"])")
            } else {
                String::new()
            };
            unknown.push((format!("preset.{name}.{key}"), hint));
        }
        if !preset.presets.is_empty() {
            unknown.push((format!("preset.{name}.preset"), String::new()));
        }
        preset.presets.clear();
    }
    let warnings = unknown
        .iter()
        .map(|(key, hint)| format!("{}: unknown key `{key}`{hint}", path.display()))
        .collect();
    Ok((options, warnings))
}

/// What was read.
#[derive(Default, Debug)]
pub struct Config {
    pub options: Options,
    pub warnings: Vec<String>,
    path: Option<PathBuf>,
    /// A further file that may provide presets
    system: Option<PathBuf>,
}

fn read_file(path: &Path) -> Result<Option<(Options, Vec<String>)>, String> {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text, path).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// All presets with the file they come from, and the warnings of the system
/// file if it had to be read.
type Presets = BTreeMap<String, (PathBuf, Options)>;

pub fn presets(config: &Config) -> Result<(Presets, Vec<String>), String> {
    let mut all = Presets::new();
    let mut warnings = Vec::new();
    let mut add = |path: &Path, options: Options| {
        for (name, preset) in options.presets {
            all.insert(name, (path.to_path_buf(), preset));
        }
    };
    let system = match &config.system {
        Some(path) => read_file(path)?.map(|read| (path, read)),
        None => None,
    };
    if let Some((path, (options, found))) = system {
        warnings = found;
        add(path, options);
    }
    // Added last, so that it replaces a system preset of the same name.
    if let Some(path) = &config.path {
        add(path, config.options.clone());
    }
    Ok((all, warnings))
}

/// The system file is only read if the preset is not in the first file.
pub fn find_preset(config: &Config, name: &str) -> Result<(Options, Vec<String>), String> {
    if let Some(preset) = config.options.presets.get(name) {
        return Ok((preset.clone(), Vec::new()));
    }
    let (mut all, warnings) = presets(config)?;
    match all.remove(name) {
        Some((_, preset)) => Ok((preset, warnings)),
        None => {
            let names: Vec<String> = all.into_keys().collect();
            let available = if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            };
            Err(format!("unknown preset `{name}` (available: {available})"))
        }
    }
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
fn first_existing(files: &[PathBuf]) -> Result<Config, String> {
    for (index, path) in files.iter().enumerate() {
        if let Some((options, warnings)) = read_file(path)? {
            let system = files[index + 1..].last().cloned();
            return Ok(Config {
                options,
                warnings,
                path: Some(path.clone()),
                system,
            });
        }
    }
    Ok(Config::default())
}

/// `file` is `--config`, which must exist; `disabled` is `--no-config`.
pub fn load(file: Option<&Path>, disabled: bool) -> Result<Config, String> {
    match file {
        _ if disabled => Ok(Config::default()),
        Some(path) => {
            let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let (options, warnings) = parse(&text, path)?;
            Ok(Config {
                options,
                warnings,
                path: Some(path.to_path_buf()),
                system: None,
            })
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
            position,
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
            presets: _,
            preset: _,
            list_presets: _,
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
        assert!(position.is_some());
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

        let config = first_existing(&[user.clone(), system.clone()])
            .unwrap()
            .options;
        assert_eq!((config.color, config.text_color), (Some(1), None));
        let config = first_existing(&[missing, system.clone()]).unwrap().options;
        assert_eq!(config.color, Some(2));
        fs::write(&user, "color =").unwrap();
        assert!(first_existing(&[user, system]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn presets_from_both_files() {
        let dir = env::temp_dir().join(format!("bruce-preset-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let files = [dir.join("user"), dir.join("system")];
        fs::write(&files[0], "[preset.a]\ncolor = 1\n").unwrap();
        fs::write(
            &files[1],
            "color = 9\n[preset.a]\ntext_color = 2\n[preset.b]\ncolor = 3\n",
        )
        .unwrap();
        let config = first_existing(&files).unwrap();
        assert_eq!(config.options.color, None);

        let (a, _) = find_preset(&config, "a").unwrap();
        assert_eq!((a.color, a.text_color), (Some(1), None));
        assert_eq!(find_preset(&config, "b").unwrap().0.color, Some(3));
        let error = find_preset(&config, "c").unwrap_err();
        assert!(error.contains("available: a, b"), "{error}");

        // A broken system file only matters if it has to be read.
        fs::write(&files[1], "color =").unwrap();
        assert!(find_preset(&config, "a").is_ok());
        assert!(find_preset(&config, "b").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preset_keys() {
        let (options, warnings) = read(
            "title = \"top\"\n[preset.w]\ntitle = \"W\"\nmessage = \"m\"\n[preset.w.preset.x]\n",
        )
        .unwrap();
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert_eq!(options.title, None);
        assert_eq!(options.presets["w"].title.as_deref(), Some("W"));
        let error = read("[preset.w]\ncolor = 300").unwrap_err();
        assert!(error.contains("line 2"), "{error}");
    }

    #[test]
    fn dotted_preset_names() {
        let (_, warnings) = read("[preset.app.warning]\ncolor = 1").unwrap();
        assert!(
            warnings[0].contains("use [preset.\"app.warning\"]"),
            "{warnings:?}"
        );
        let (options, warnings) = read("[preset.\"app.warning\"]\ncolor = 1").unwrap();
        assert!(warnings.is_empty() && options.presets.contains_key("app.warning"));
    }

    #[test]
    fn example_preset_is_valid() {
        let example: String = DEFAULT_CONFIG
            .lines()
            .filter_map(|line| line.strip_prefix("#   "))
            .map(|line| format!("{line}\n"))
            .collect();
        let (options, warnings) = read(&example).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(options.presets.contains_key("warning"));
    }
}
