//! Making registry-controlled text safe to print to a terminal.

use std::borrow::Cow;
use std::fmt::Write;

fn is_unsafe(c: char) -> bool {
    c.is_control() && c != '\n' && c != '\t'
}

/// Replaces control characters (C0 incl. ESC and `\r`, DEL, C1) other than
/// `\n` and `\t` with visible escapes, so remote text can't drive the terminal.
pub fn sanitize_for_terminal(s: &str) -> Cow<'_, str> {
    if !s.chars().any(is_unsafe) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        if is_unsafe(c) {
            let n = c as u32;
            if n < 0x80 {
                let _ = write!(out, "\\x{n:02x}");
            } else {
                let _ = write!(out, "\\u{{{n:x}}}");
            }
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_sequences_become_visible() {
        assert_eq!(
            sanitize_for_terminal("a\x1b[31mred\x1b[0m"),
            "a\\x1b[31mred\\x1b[0m"
        );
        assert_eq!(sanitize_for_terminal("x\r\x7f\0"), "x\\x0d\\x7f\\x00");
        assert_eq!(
            sanitize_for_terminal("\u{9b}31m\u{80}"),
            "\\u{9b}31m\\u{80}"
        );
    }

    #[test]
    fn newline_tab_and_utf8_are_kept() {
        let s = "a\tb\nc é → 日本";
        assert!(matches!(sanitize_for_terminal(s), Cow::Borrowed(_)));
        assert_eq!(sanitize_for_terminal(s), s);
    }
}
