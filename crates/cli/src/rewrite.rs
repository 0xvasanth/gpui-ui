//! Rewrites registry-internal `crate::` paths for a user's ui module.
//!
//! Registry sources refer to each other as `crate::theme…` and
//! `crate::components::<name>…`. Once copied into a project, theme and
//! components live flat in one module (e.g. `crate::ui`), so those become
//! `<module>::theme…` and `<module>::<name>…`.
//!
//! The source is lexed into tokens so only real paths match; comments, doc
//! comments and string literals are never touched. Edits are spliced into
//! the original text, so all other formatting survives byte for byte.

use std::ops::Range;
use std::str::FromStr;

use anyhow::anyhow;
use proc_macro2::{Spacing, TokenStream, TokenTree};

pub fn rewrite(source: &str, module: &str) -> anyhow::Result<String> {
    let tokens =
        TokenStream::from_str(source).map_err(|e| anyhow!("could not parse Rust source: {e}"))?;

    let mut edits = Vec::new();
    collect_edits(tokens, module, &mut edits);

    // Matches are disjoint; apply back to front so earlier offsets stay valid.
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = source.to_string();
    for (range, replacement) in edits.into_iter().rev() {
        out.replace_range(range, &replacement);
    }
    Ok(out)
}

fn collect_edits(tokens: TokenStream, module: &str, edits: &mut Vec<(Range<usize>, String)>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut i = 0;
    while i < tokens.len() {
        if let TokenTree::Group(group) = &tokens[i] {
            collect_edits(group.stream(), module, edits);
            i += 1;
            continue;
        }
        if !is_ident(&tokens[i], "crate") || !is_path_sep(&tokens[i + 1..]) {
            i += 1;
            continue;
        }
        let start = tokens[i].span().byte_range().start;
        match tokens.get(i + 3) {
            // `crate :: theme` -> `<module>::theme`
            Some(theme) if is_ident(theme, "theme") => {
                let end = theme.span().byte_range().end;
                edits.push((start..end, format!("{module}::theme")));
                i += 4;
            }
            // `crate :: components :: <x>` -> `<module>::<x>`
            Some(components)
                if is_ident(components, "components")
                    && is_path_sep(&tokens[i + 4..])
                    && matches!(tokens.get(i + 6), Some(TokenTree::Ident(_))) =>
            {
                let end = tokens[i + 6].span().byte_range().start;
                edits.push((start..end, format!("{module}::")));
                i += 6;
            }
            _ => i += 1,
        }
    }
}

fn is_ident(token: &TokenTree, name: &str) -> bool {
    matches!(token, TokenTree::Ident(ident) if ident == name)
}

/// Whether `tokens` starts with a `::` path separator.
fn is_path_sep(tokens: &[TokenTree]) -> bool {
    matches!(
        tokens,
        [TokenTree::Punct(a), TokenTree::Punct(b), ..]
            if a.as_char() == ':' && a.spacing() == Spacing::Joint && b.as_char() == ':'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(source: &str) -> String {
        rewrite(source, "crate::ui").unwrap()
    }

    #[test]
    fn rewrite_use_statements() {
        assert_eq!(
            ui("use crate::theme::ActiveTheme;"),
            "use crate::ui::theme::ActiveTheme;"
        );
        assert_eq!(
            ui("use crate::components::button::Button;"),
            "use crate::ui::button::Button;"
        );
        assert_eq!(
            ui("use crate::theme::{ActiveTheme, Theme};"),
            "use crate::ui::theme::{ActiveTheme, Theme};"
        );
    }

    #[test]
    fn rewrite_inline_paths() {
        assert_eq!(
            ui("fn f(cx: &mut App) { crate::theme::init(cx); }"),
            "fn f(cx: &mut App) { crate::ui::theme::init(cx); }"
        );
        assert_eq!(
            ui("let b = crate::components::button::Button::new(\"x\");"),
            "let b = crate::ui::button::Button::new(\"x\");"
        );
        // Nested inside groups and as a bare function path.
        assert_eq!(
            ui("cx.update(crate::theme::init);"),
            "cx.update(crate::ui::theme::init);"
        );
    }

    #[test]
    fn rewrite_leaves_strings_and_comments() {
        let src = concat!(
            "let s = \"crate::theme\";\n",
            "let r = r#\"crate::components::button\"#;\n",
            "// crate::theme\n",
            "/* crate::components::button::Button */\n",
        );
        assert_eq!(ui(src), src);
    }

    #[test]
    fn rewrite_leaves_doc_comments() {
        let src = "/// see crate::theme\n//! crate::components::button\nfn f() {}\n";
        assert_eq!(ui(src), src);
    }

    #[test]
    fn rewrite_preserves_formatting() {
        let src = "\
//! Button.

use gpui::*;
use crate::theme::{ActiveTheme, Theme}; // trailing comment

/* block
   comment */
pub fn render(cx: &mut App) {
    // crate::theme stays here
    let t = crate::theme::Theme::default();
    let b = crate::components::button::Button::new(\"crate::theme\");
}
";
        let expected = "\
//! Button.

use gpui::*;
use crate::ui::theme::{ActiveTheme, Theme}; // trailing comment

/* block
   comment */
pub fn render(cx: &mut App) {
    // crate::theme stays here
    let t = crate::ui::theme::Theme::default();
    let b = crate::ui::button::Button::new(\"crate::theme\");
}
";
        assert_eq!(ui(src), expected);
    }

    #[test]
    fn rewrite_custom_module() {
        assert_eq!(
            rewrite("use crate::theme::Theme;", "crate::widgets::ui").unwrap(),
            "use crate::widgets::ui::theme::Theme;"
        );
        assert_eq!(
            rewrite(
                "use crate::components::button::Button;",
                "crate::widgets::ui"
            )
            .unwrap(),
            "use crate::widgets::ui::button::Button;"
        );
    }

    #[test]
    fn rewrite_normalizes_spaced_paths() {
        assert_eq!(
            ui("use crate :: theme :: Theme;"),
            "use crate::ui::theme :: Theme;"
        );
        assert_eq!(
            ui("use crate :: components :: button::Button;"),
            "use crate::ui::button::Button;"
        );
    }

    #[test]
    fn rewrite_leaves_unrelated_paths() {
        let src = "use crate::other::theme; use my_crate::theme::X; use self::theme; let crate_theme = 1; use crate::components;";
        assert_eq!(ui(src), src);
    }

    #[test]
    fn rewrite_handles_multibyte_text_before_paths() {
        assert_eq!(
            ui("// héllo ✓\nlet s = \"日本\"; crate::theme::init(cx);"),
            "// héllo ✓\nlet s = \"日本\"; crate::ui::theme::init(cx);"
        );
    }

    #[test]
    fn rewrite_after_byte_order_mark() {
        assert_eq!(
            ui("\u{feff}use crate::theme::Theme;"),
            "\u{feff}use crate::ui::theme::Theme;"
        );
    }

    #[test]
    fn rewrite_lex_error() {
        let err = rewrite("fn f() { \"unterminated", "crate::ui").unwrap_err();
        assert!(
            err.to_string().contains("could not parse Rust source"),
            "{err}"
        );
    }

    #[test]
    fn rewrite_real_button_source() {
        let src = include_str!("../../registry/src/components/button.rs");
        let out = ui(src);
        let mut rest = out.as_str();
        while let Some(i) = rest.find("crate::theme") {
            // Every remaining occurrence must be in the rewritten form, unless
            // it sits in a comment or string (button.rs has none today).
            assert!(
                rest[..i].ends_with("ui::"),
                "unrewritten path near: {}",
                &rest[i..]
            );
            rest = &rest[i + 1..];
        }
        assert!(!out.contains("crate::components::"));
        assert!(out.contains("crate::ui::theme::"));
        out.parse::<proc_macro2::TokenStream>()
            .expect("output still lexes");
    }
}
