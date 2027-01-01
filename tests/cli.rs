use std::io::Write;
use std::process::{Command, Output, Stdio};

fn bruce(args: &[&str], stdin: &str) -> Output {
    // Tests must not depend on the config files of this machine.
    let isolated: &[&str] = if args.contains(&"--config") {
        &[]
    } else {
        &["--no-config"]
    };
    let mut child = Command::new(env!("CARGO_BIN_EXE_bruce"))
        .args(isolated)
        .args(args)
        .env_remove("FORCE_COLOR")
        .env_remove("NO_COLOR")
        .env("COLUMNS", "80")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The program may exit without reading stdin.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn out(args: &[&str], stdin: &str) -> String {
    let output = bruce(args, stdin);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn message_sources_give_the_same_banner() {
    let expected = "╭────────────────╮\n│ Hello World    │\n╰────────────────╯\n";
    assert_eq!(out(&["-w", "18", "Hello", "World"], ""), expected);
    assert_eq!(out(&["-w", "18", "-m", "Hello World"], ""), expected);
    assert_eq!(out(&["-w", "18"], "Hello World\n\n"), expected);
}

#[test]
fn hyphen_messages() {
    assert!(out(&["-m", "-x-"], "").contains("-x-"));
    assert!(out(&["--", "-x-"], "").contains("-x-"));
}

#[test]
fn color_switch() {
    assert!(!out(&["hi"], "").contains('\x1b'));
    let colored = out(
        &[
            "--color-mode",
            "always",
            "-c",
            "08",
            "--text-color",
            "200",
            "hi",
        ],
        "",
    );
    assert!(colored.contains("\x1b[38;5;8m"));
    assert!(colored.contains("\x1b[38;5;200m"));
}

#[test]
fn errors() {
    for args in [
        &["-m", "a", "b"][..],
        &["-c", "256", "a"],
        &["-c", "red", "a"],
        &["-w", "5", "a"],
        &["-w", "0%", "a"],
        &["-a", "x", "a"],
        &[""],
        &[],
    ] {
        let output = bruce(args, "");
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn control_characters_do_not_reach_the_box() {
    let expected = "╭────────╮\n│ a      │\n│ red    │\n╰────────╯\n";
    assert_eq!(out(&["-w", "10"], "a\r\n\x1b[31mred\x1b[0m\r\n"), expected);
}

#[test]
fn config_file_and_overrides() {
    let file = std::env::temp_dir().join(format!("bruce-cli-{}.toml", std::process::id()));
    std::fs::write(
        &file,
        "border_color = 1\ntext_color = 2\ncolor_mode = \"always\"\n\
         width = 12\nalign = \"r\"\nkeep_trailing_newlines = true\ncolour = 3\n",
    )
    .unwrap();
    let path = file.to_str().unwrap();

    let output = bruce(&["--config", path], "hi\n");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("\x1b[38;5;1m") && text.contains("\x1b[38;5;2m"));
    assert_eq!(text.lines().count(), 4);
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown key `colour`"));

    let text = out(&["--config", path, "-c", "9", "-a", "l", "hi"], "");
    assert!(text.contains("\x1b[38;5;9m"));
    assert!(!text.contains("\x1b[38;5;1m") && !text.contains("\x1b[38;5;2m"));
    assert!(text.contains("hi      "));
    std::fs::remove_file(file).unwrap();
}

#[test]
fn help_and_color_table() {
    assert!(!out(&["-h"], "").contains("Color table"));
    assert!(out(&["--help"], "").contains("Color table not shown"));
    let help = out(&["--help", "--color-mode", "always"], "");
    assert!(help.contains("--no-config") && help.contains("\x1b[48;5;255m"));
    assert!(help.find("rounded (r, default)") < help.find("\x1b[48;5;"));
    assert!(out(&["--colors", "--color-mode", "always"], "").contains("Grays"));
    assert!(
        !bruce(&["--config", "/nonexistent", "hi"], "")
            .status
            .success()
    );
}

#[test]
fn default_config_ignores_a_broken_config() {
    let printed = out(&["--config", "/nonexistent", "--default-config"], "");
    assert_eq!(printed, include_str!("../bruce.toml"));
}

#[test]
fn border_list() {
    let list = out(&["--borders", "--color-mode", "always"], "");
    for name in [
        "none", "hidden", "normal", "rounded", "thick", "double", "ascii",
    ] {
        assert!(list.contains(name), "{name}");
    }
    assert!(!list.contains('\x1b'));
    assert!(!bruce(&["--borders", "hi"], "").status.success());
}

#[test]
fn title() {
    let expected = "╭─ a b ────╮\n│ hi       │\n╰──────────╯\n";
    assert_eq!(out(&["-w", "12", "-t", "a\n\x1b[31mb", "hi"], ""), expected);
    assert!(out(&["-w", "12", "-t", "", "hi"], "").starts_with("╭──────────╮"));
    assert!(!out(&["-b", "none", "-t", "gone", "hi"], "").contains("gone"));
    assert!(!bruce(&["-t", "only a title"], "").status.success());
}

#[test]
fn lines_before_and_after() {
    let out_plain = out(
        &[
            "-w",
            "6",
            "-B",
            "2",
            "-A",
            "1",
            "--color-mode",
            "always",
            "a",
        ],
        "",
    );
    assert!(out_plain.starts_with("\n\n\x1b") && out_plain.ends_with("\x1b[0m\n\n"));
    let hidden = out(&["-w", "6", "-B", "3", "-b", "h", "a"], "");
    assert_eq!(hidden, "\n\n\n      \n  a   \n      \n");
    assert!(!bruce(&["-B", "256", "a"], "").status.success());
}

#[test]
fn presets() {
    let file = std::env::temp_dir().join(format!("bruce-presets-{}.toml", std::process::id()));
    std::fs::write(
        &file,
        "align = \"r\"\nborder = \"ascii\"\n[preset.warn]\ntitle = \"W\"\n\
         border = \"thick\"\nwidth = 200\n",
    )
    .unwrap();
    let path = file.to_str().unwrap();

    let text = out(&["--config", path, "-p", "warn", "hi"], "");
    assert!(
        text.starts_with("┏━ W ━") && text.contains("hi ┃"),
        "{text}"
    );
    assert_eq!(text.lines().next().unwrap().chars().count(), 80);
    let text = out(
        &["--config", path, "-p", "warn", "-t", "T", "-b", "n", "hi"],
        "",
    );
    assert!(text.starts_with("┌─ T ─"), "{text}");
    assert!(out(&["--config", path, "--presets"], "").starts_with("warn  "));
    assert_eq!(out(&["--presets"], ""), "No presets defined.\n");
    assert!(
        !bruce(&["--config", path, "-p", "nope", "hi"], "")
            .status
            .success()
    );
    std::fs::remove_file(file).unwrap();
}

#[test]
fn position() {
    let banner = out(&["-w", "10", "-P", "r", "-B", "1", "hi"], "");
    let pad = " ".repeat(70);
    assert!(banner.starts_with(&format!("\n{pad}╭")), "{banner}");
    assert!(
        out(&["-w", "10", "--position", "center", "hi"], "")
            .starts_with(&format!("{}╭", " ".repeat(35)))
    );
}
