//! Remove everything from a message that would break the box.

use std::iter::Peekable;
use std::str::Chars;

/// Turn `\r\n` into a newline, and drop ANSI sequences and all other
/// control characters except newline and tab.
pub fn sanitize(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut chars = message.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' | '\t' => out.push(c),
            '\x1b' => skip_escape(&mut chars),
            // This also drops the '\r' of "\r\n".
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Consume what follows an ESC.
fn skip_escape(chars: &mut Peekable<Chars>) {
    match chars.peek() {
        // CSI: parameters and intermediates, then one final character
        Some('[') => {
            chars.next();
            while chars.next_if(|c| (' '..='?').contains(c)).is_some() {}
            chars.next_if(|c| ('@'..='~').contains(c));
        }
        // OSC, DCS, SOS, PM, APC: a string ended by BEL or ESC \
        // An unterminated one ends at the line break, to keep the other lines.
        Some(']' | 'P' | 'X' | '^' | '_') => {
            chars.next();
            while let Some(c) = chars.next_if(|&c| c != '\n') {
                if c == '\x07' {
                    break;
                }
                if c == '\x1b' {
                    chars.next_if_eq(&'\\');
                    break;
                }
            }
        }
        // Other sequences, such as ESC ( B
        _ => {
            while chars.next_if(|c| (' '..='/').contains(c)).is_some() {}
            chars.next_if(|c| ('0'..='~').contains(c));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_endings_and_controls() {
        assert_eq!(sanitize("a\r\nb\rc\x07\x00\td"), "a\nbc\td");
    }

    #[test]
    fn ansi_sequences() {
        assert_eq!(sanitize("\x1b[1;38;5;51mred\x1b[0m"), "red");
        assert_eq!(
            sanitize("\x1b]8;;https://x.y\x1b\\link\x1b]8;;\x07"),
            "link"
        );
        assert_eq!(sanitize("\x1b(Bplain\x1b"), "plain");
        assert_eq!(sanitize("\x1b]0;open\nnext"), "\nnext");
    }
}
