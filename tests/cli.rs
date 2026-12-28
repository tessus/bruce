use std::io::Write;
use std::process::{Command, Output, Stdio};

fn bruce(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bruce"))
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
