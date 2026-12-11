//! Printing command results, with registry-controlled text made safe for
//! a terminal.

use std::borrow::Cow;
use std::fmt::Write;

use crate::commands::Report;
use crate::consts::CONFIG_FILE;

fn is_unsafe(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t') || is_format(c)
}

/// Unicode format characters (general category `Cf`, as of Unicode 16):
/// bidi controls that reorder what is shown ("Trojan Source"), zero-width
/// and invisible characters, and tag characters. U+200D (zero-width joiner)
/// is left out: it holds emoji sequences together and moves nothing.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'
            | '\u{0600}'..='\u{0605}'
            | '\u{061c}'
            | '\u{06dd}'
            | '\u{070f}'
            | '\u{0890}'..='\u{0891}'
            | '\u{08e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200c}'
            | '\u{200e}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

/// Replaces control characters (C0 incl. ESC and `\r`, DEL, C1) other than
/// `\n` and `\t`, and Unicode format characters such as bidi overrides, with
/// visible escapes, so remote text can't drive the terminal or reorder what
/// it shows.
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

/// `s` as one shell word: unchanged when it only holds `[0-9A-Za-z._@+/:-]`,
/// otherwise single-quoted (so `>=0.20, <0.23` is neither a redirect nor
/// two arguments). Registry validation already keeps `'` out of crate deps;
/// a stray one is still escaped.
pub fn shell_word(s: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._@+/:-".contains(c);
    let s = sanitize_for_terminal(s);
    if !s.is_empty() && s.chars().all(plain) {
        return s.into_owned();
    }
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The text `init` and `add` print for `report`.
pub fn render_report(report: &Report) -> String {
    let safe = sanitize_for_terminal;
    let mut out = String::new();
    for path in &report.written {
        let _ = writeln!(out, "wrote    {}", safe(&path.display().to_string()));
    }
    for path in &report.skipped {
        let shown = path.display().to_string();
        if path.as_os_str() == CONFIG_FILE {
            let _ = writeln!(out, "kept     {} (unchanged)", safe(&shown));
        } else if let Some(command) = &report.replace_with {
            let _ = writeln!(
                out,
                "kept     {} (exists; use `{}` to replace)",
                safe(&shown),
                safe(command)
            );
        } else {
            let _ = writeln!(
                out,
                "skipped  {} (exists; use --overwrite to replace)",
                safe(&shown)
            );
        }
    }
    for path in &report.installed {
        let _ = writeln!(
            out,
            "kept     {} (already installed)",
            safe(&path.display().to_string())
        );
    }
    for warning in &report.warnings {
        let _ = writeln!(out, "warning: {}", safe(warning));
    }
    if !report.crate_deps.is_empty() {
        let _ = writeln!(out, "\nAdd these crate dependencies:");
        for dep in &report.crate_deps {
            let arg = format!("{}@{}", dep.name, dep.version);
            let _ = writeln!(out, "  cargo add {}", shell_word(&arg));
        }
    }
    if !report.manual_steps.is_empty() {
        let _ = writeln!(out, "\nNext steps:");
        for (i, step) in report.manual_steps.iter().enumerate() {
            let _ = writeln!(out, "  {}. {}", i + 1, safe(step));
        }
    }
    out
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
    fn bidi_and_format_controls_become_visible() {
        // "Trojan Source": an RLO/PDI pair reorders what the terminal shows.
        assert_eq!(
            sanitize_for_terminal("ok\u{202e}evil\u{2069}"),
            "ok\\u{202e}evil\\u{2069}"
        );
        for c in [
            '\u{061c}',
            '\u{200e}',
            '\u{200f}',
            '\u{202a}',
            '\u{202b}',
            '\u{202c}',
            '\u{202d}',
            '\u{202e}',
            '\u{2066}',
            '\u{2067}',
            '\u{2068}',
            '\u{2069}',
            // Other format characters: zero-width space, word joiner, BOM,
            // Arabic number sign, interlinear annotation, tag characters.
            '\u{200b}',
            '\u{2060}',
            '\u{feff}',
            '\u{0600}',
            '\u{fff9}',
            '\u{e0041}',
        ] {
            let shown = sanitize_for_terminal(&format!("a{c}b")).into_owned();
            assert_eq!(
                shown,
                format!("a\\u{{{:x}}}b", c as u32),
                "U+{:04X}",
                c as u32
            );
        }
        // A zero-width joiner holds emoji sequences together; it is kept.
        let family = "\u{1f468}\u{200d}\u{1f469}";
        assert_eq!(sanitize_for_terminal(family), family);
    }

    #[test]
    fn newline_tab_and_utf8_are_kept() {
        let s = "a\tb\nc é → 日本";
        assert!(matches!(sanitize_for_terminal(s), Cow::Borrowed(_)));
        assert_eq!(sanitize_for_terminal(s), s);
    }

    #[test]
    fn skipped_file_suggests_overwrite_by_default() {
        let report = Report {
            skipped: vec!["src/ui/button.rs".into()],
            ..Report::default()
        };
        assert_eq!(
            render_report(&report),
            "skipped  src/ui/button.rs (exists; use --overwrite to replace)\n"
        );
    }

    #[test]
    fn skipped_file_names_replace_command_when_given() {
        let report = Report {
            skipped: vec![CONFIG_FILE.into(), "src/ui/theme.rs".into()],
            replace_with: Some("ui add theme --overwrite".into()),
            ..Report::default()
        };
        let out = render_report(&report);
        assert_eq!(
            out,
            "kept     ui.toml (unchanged)\n\
             kept     src/ui/theme.rs (exists; use `ui add theme --overwrite` to replace)\n"
        );
        assert!(!out.contains(" --overwrite to"), "{out}");
    }

    #[test]
    fn cargo_add_lines_are_single_shell_words() {
        use crate::schema::CrateDep;
        let dep = |name: &str, version: &str| CrateDep {
            name: name.into(),
            version: version.into(),
        };
        let report = Report {
            crate_deps: vec![
                dep("smallvec", "1.13.2"),
                dep("tree-sitter", ">=0.20, <0.23"),
                dep("x", "^0.3"),
            ],
            ..Report::default()
        };
        assert_eq!(
            render_report(&report),
            "\nAdd these crate dependencies:\n  \
             cargo add smallvec@1.13.2\n  \
             cargo add 'tree-sitter@>=0.20, <0.23'\n  \
             cargo add 'x@^0.3'\n"
        );
    }
}
