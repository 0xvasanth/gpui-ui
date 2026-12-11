//! Printing command results, with registry-controlled text made safe for
//! a terminal.

use std::borrow::Cow;
use std::fmt::Write;

use crate::commands::Report;
use crate::consts::CONFIG_FILE;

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
            let _ = writeln!(
                out,
                "  cargo add {}@{}",
                safe(&dep.name),
                safe(&dep.version)
            );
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
}
