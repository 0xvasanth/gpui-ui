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
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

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

/// A path in a registry source that [`rewrite`] cares about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathUse {
    /// 1-based line of the path's first token.
    pub line: usize,
    pub kind: PathKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathKind {
    /// `crate::theme…`
    Theme,
    /// `crate::components::<name>…`
    Component(String),
    /// Any other `crate::` path (`crate::{…}`, `crate::components::{…}`,
    /// `crate::components::*`, `crate::utils…`); [`rewrite`] leaves these
    /// unchanged, so they would not resolve in the user's crate. Holds the
    /// path as far as it was read, e.g. `crate::components::{…}`.
    Unsupported(String),
    /// `super::…`, which points somewhere else once the file is copied.
    Super,
}

/// Every `crate::` and `super::` path in `source`, outside the top-level
/// `#[cfg(test)]` items that are stripped before copying. Comments, doc
/// comments and strings never match.
pub fn registry_paths(source: &str) -> anyhow::Result<Vec<PathUse>> {
    let tokens: Vec<TokenTree> = TokenStream::from_str(source)
        .map_err(|e| anyhow!("could not parse Rust source: {e}"))?
        .into_iter()
        .collect();
    let tests = crate::strip::test_item_ranges(&tokens);
    let mut uses = Vec::new();
    collect_paths(&tokens, &mut uses);
    uses.retain(|(at, _)| !tests.iter().any(|r| r.contains(at)));
    Ok(uses.into_iter().map(|(_, path)| path).collect())
}

fn collect_paths(tokens: &[TokenTree], uses: &mut Vec<(usize, PathUse)>) {
    for (i, token) in tokens.iter().enumerate() {
        if let TokenTree::Group(group) = token {
            let inner: Vec<TokenTree> = group.stream().into_iter().collect();
            collect_paths(&inner, uses);
            continue;
        }
        let rest = &tokens[i + 1..];
        let kind = if is_ident(token, "super") && is_path_sep(rest) {
            PathKind::Super
        } else if is_ident(token, "crate") && is_path_sep(rest) {
            crate_path_kind(&rest[2..])
        } else {
            continue;
        };
        let span = token.span();
        uses.push((
            span.byte_range().start,
            PathUse {
                line: span.start().line,
                kind,
            },
        ));
    }
}

/// Classifies a `crate::` path from the tokens after `crate::`, matching
/// exactly the forms [`collect_edits`] rewrites.
fn crate_path_kind(tokens: &[TokenTree]) -> PathKind {
    match tokens {
        [first, ..] if is_ident(first, "theme") => PathKind::Theme,
        [first, rest @ ..] if is_ident(first, "components") && is_path_sep(rest) => {
            match &rest[2..] {
                [TokenTree::Ident(name), ..] => PathKind::Component(name.to_string()),
                [next, ..] => PathKind::Unsupported(format!("crate::components::{}", shown(next))),
                [] => PathKind::Unsupported("crate::components::".into()),
            }
        }
        [first, ..] if is_ident(first, "components") => {
            PathKind::Unsupported("crate::components".into())
        }
        [next, ..] => PathKind::Unsupported(format!("crate::{}", shown(next))),
        [] => PathKind::Unsupported("crate::".into()),
    }
}

/// A token as shown in an error: groups are abbreviated to `{…}` etc.
fn shown(token: &TokenTree) -> String {
    match token {
        TokenTree::Group(g) => match g.delimiter() {
            Delimiter::Brace => "{…}".into(),
            Delimiter::Bracket => "[…]".into(),
            Delimiter::Parenthesis => "(…)".into(),
            Delimiter::None => "…".into(),
        },
        other => other.to_string(),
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

    fn kinds(source: &str) -> Vec<(usize, PathKind)> {
        registry_paths(source)
            .unwrap()
            .into_iter()
            .map(|p| (p.line, p.kind))
            .collect()
    }

    #[test]
    fn registry_paths_classifies_supported_forms() {
        let src = "\
use crate::theme::{ActiveTheme, Theme};
use crate::components::button::Button;
fn f() { crate::theme::init(cx); crate :: components :: input::Input::new(); }
";
        assert_eq!(
            kinds(src),
            vec![
                (1, PathKind::Theme),
                (2, PathKind::Component("button".into())),
                (3, PathKind::Theme),
                (3, PathKind::Component("input".into())),
            ]
        );
    }

    #[test]
    fn registry_paths_flags_forms_rewrite_cannot_handle() {
        let src = "\
use crate::{theme::ActiveTheme};
use crate::components::{button, input};
use crate::components::*;
use crate::utils::helper;
fn f() { let x = crate::components; }
use super::sibling;
";
        assert_eq!(
            kinds(src),
            vec![
                (1, PathKind::Unsupported("crate::{…}".into())),
                (2, PathKind::Unsupported("crate::components::{…}".into())),
                (3, PathKind::Unsupported("crate::components::*".into())),
                (4, PathKind::Unsupported("crate::utils".into())),
                (5, PathKind::Unsupported("crate::components".into())),
                (6, PathKind::Super),
            ]
        );
    }

    #[test]
    fn registry_paths_ignores_comments_strings_visibility_and_test_items() {
        let src = "\
//! crate::utils
// crate::{x}
pub(crate) fn f() { let s = \"super::x crate::utils\"; }
pub(super) struct S;
impl S {
    #[cfg(test)]
    fn nested() { super::x(); }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::x;
}
";
        // A nested `#[cfg(test)]` item is copied, so it still counts.
        assert_eq!(kinds(src), vec![(7, PathKind::Super)]);
    }

    #[test]
    fn registry_paths_real_sources_are_supported() {
        for src in [
            include_str!("../../registry/src/theme.rs"),
            include_str!("../../registry/src/components/button.rs"),
        ] {
            for path in registry_paths(src).unwrap() {
                assert!(
                    matches!(path.kind, PathKind::Theme | PathKind::Component(_)),
                    "{path:?}"
                );
            }
        }
    }
}
