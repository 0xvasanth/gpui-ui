//! Removes `#[cfg(test)]` items from registry sources before they are copied.
//!
//! Registry files carry their own tests, which use GPUI's test context. That
//! is only exported with gpui's `test-support` feature, which a user's project
//! normally doesn't enable, so shipping those tests would break the user's
//! `cargo test`, `clippy --all-targets` and rust-analyzer.
//!
//! Like [`crate::rewrite`], this lexes the source into tokens (so text in
//! comments and strings never matches) and splices the original text, so
//! everything outside the removed items stays byte for byte.

use std::ops::Range;
use std::str::FromStr;

use anyhow::anyhow;
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

/// Drops every top-level item annotated `#[cfg(test)]` (with the attributes
/// around it), plus the line break after it and one following blank line.
pub fn strip_test_items(source: &str) -> anyhow::Result<String> {
    let tokens: Vec<TokenTree> = TokenStream::from_str(source)
        .map_err(|e| anyhow!("could not parse Rust source: {e}"))?
        .into_iter()
        .collect();

    let mut out = source.to_string();
    for range in test_item_ranges(&tokens).into_iter().rev() {
        let range = widen(&out, range);
        out.replace_range(range, "");
    }
    Ok(out)
}

/// Byte ranges of the top-level `#[cfg(test)]` items in `tokens` (a whole
/// file), each from its first attribute to its last token, in order. These
/// are exactly the items [`strip_test_items`] removes.
pub(crate) fn test_item_ranges(tokens: &[TokenTree]) -> Vec<Range<usize>> {
    let mut removals: Vec<Range<usize>> = Vec::new();
    let mut i = 0;
    // Start of the run of outer attributes the current token belongs to.
    let mut attrs_start: Option<usize> = None;
    let mut is_test = false;
    while i < tokens.len() {
        // `#![...]` (and `//!`, which lexes the same) belongs to the file,
        // not to the item that follows.
        if is_inner_attribute(&tokens[i..]) {
            attrs_start = None;
            is_test = false;
            i += 3;
            continue;
        }
        if let Some(group) = outer_attribute(&tokens[i..]) {
            attrs_start.get_or_insert(tokens[i].span().byte_range().start);
            is_test |= is_cfg_test(group);
            i += 2;
            continue;
        }
        let item_end = item_end(tokens, i);
        if is_test {
            let start = attrs_start.expect("set with is_test");
            let end = tokens[item_end - 1].span().byte_range().end;
            removals.push(start..end);
        }
        attrs_start = None;
        is_test = false;
        i = item_end;
    }
    removals
}

/// `#[...]` (not `#![...]`) at the start of `tokens`: returns the bracket group.
fn outer_attribute(tokens: &[TokenTree]) -> Option<&proc_macro2::Group> {
    match tokens {
        [TokenTree::Punct(hash), TokenTree::Group(group), ..]
            if hash.as_char() == '#' && group.delimiter() == Delimiter::Bracket =>
        {
            Some(group)
        }
        _ => None,
    }
}

/// `#![...]` at the start of `tokens`.
fn is_inner_attribute(tokens: &[TokenTree]) -> bool {
    matches!(
        tokens,
        [TokenTree::Punct(hash), TokenTree::Punct(bang), TokenTree::Group(group), ..]
            if hash.as_char() == '#'
                && bang.as_char() == '!'
                && group.delimiter() == Delimiter::Bracket
    )
}

/// Whether an attribute's bracket group is exactly `cfg(test)`.
fn is_cfg_test(attr: &proc_macro2::Group) -> bool {
    let inner: Vec<TokenTree> = attr.stream().into_iter().collect();
    let [TokenTree::Ident(cfg), TokenTree::Group(args)] = inner.as_slice() else {
        return false;
    };
    if cfg != "cfg" || args.delimiter() != Delimiter::Parenthesis {
        return false;
    }
    let args: Vec<TokenTree> = args.stream().into_iter().collect();
    matches!(args.as_slice(), [TokenTree::Ident(test)] if test == "test")
}

/// Index one past the last token of the item starting at `start`.
///
/// `const`, `static`, `use`, `type` and `extern crate` items end at their
/// first top-level `;`; braces before it belong to the expression or path
/// (`const X: T = S { a: 1 }.m();`, `use a::{b, c};`).
///
/// Every other item ends at its first top-level `;` or at the first `{...}`
/// block outside `<...>` generics (and a `;` right after that block). Brace
/// groups inside generics are const arguments or defaults, as in
/// `fn f() -> Foo<{ N }> {}`. Outside an expression, a top-level `<` or `>`
/// is always a generics bracket, apart from the `>` of `->`.
fn item_end(tokens: &[TokenTree], start: usize) -> usize {
    let semicolon_only = ends_at_semicolon(&tokens[start..]);
    let mut depth = 0usize;
    let mut i = start;
    while i < tokens.len() {
        match &tokens[i] {
            TokenTree::Punct(p) if p.as_char() == ';' => return i + 1,
            TokenTree::Punct(p) if p.as_char() == '<' && !semicolon_only => depth += 1,
            TokenTree::Punct(p) if p.as_char() == '>' && !semicolon_only => {
                let arrow = i > start
                    && matches!(
                        &tokens[i - 1],
                        TokenTree::Punct(prev)
                            if prev.as_char() == '-' && prev.spacing() == Spacing::Joint
                    );
                if !arrow {
                    depth = depth.saturating_sub(1);
                }
            }
            TokenTree::Group(g)
                if g.delimiter() == Delimiter::Brace && !semicolon_only && depth == 0 =>
            {
                let after = i + 1;
                return match tokens.get(after) {
                    Some(TokenTree::Punct(p)) if p.as_char() == ';' => after + 1,
                    _ => after,
                };
            }
            _ => {}
        }
        i += 1;
    }
    tokens.len()
}

/// Whether the item at the start of `tokens` is one that always ends with a
/// `;`: `const` (but not `const fn`), `static`, `use`, `type` or
/// `extern crate`.
fn ends_at_semicolon(tokens: &[TokenTree]) -> bool {
    let mut saw_const = false;
    for token in tokens {
        match token {
            TokenTree::Ident(ident) => match ident.to_string().as_str() {
                "static" | "use" | "type" | "crate" => return true,
                "const" => saw_const = true,
                "fn" => return false,
                "pub" | "unsafe" | "async" | "extern" | "default" | "safe" => {}
                _ => return saw_const,
            },
            // `pub(crate)` and `extern "C"`.
            TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => {}
            TokenTree::Literal(_) => {}
            _ => return saw_const,
        }
    }
    saw_const
}

/// Widens a removal to whole lines: leading indentation, the rest of the last
/// line and its line break, then one following blank line. If nothing but
/// whitespace follows, blank lines before the item go too, so the file still
/// ends with a single newline.
fn widen(text: &str, range: Range<usize>) -> Range<usize> {
    let mut start = range.start;
    let line_start = text[..start].rfind('\n').map_or(0, |n| n + 1);
    if text[line_start..start]
        .chars()
        .all(|c| c == ' ' || c == '\t')
    {
        start = line_start;
    }

    let mut end = range.end;
    let rest_of_line = |from: usize| {
        let line = &text[from..];
        let len = line.find('\n').map_or(line.len(), |n| n + 1);
        (&line[..len], from + len)
    };
    let (tail, next) = rest_of_line(end);
    if tail.trim().is_empty() {
        end = next;
        let (blank, next) = rest_of_line(end);
        if !blank.is_empty() && blank.trim().is_empty() {
            end = next;
        }
    }

    if text[end..].trim().is_empty() {
        end = text.len();
        // Keep the newline that ends the previous item.
        let before = text[..start].trim_end();
        start = before.len() + text[before.len()..start].find('\n').map_or(0, |n| n + 1);
        if before.is_empty() {
            start = 0;
        }
    }
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(source: &str) -> String {
        strip_test_items(source).unwrap()
    }

    #[test]
    fn removes_trailing_test_module() {
        let src = "\
use gpui::App;

pub fn init(cx: &mut App) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn works(cx: &mut gpui::TestAppContext) {}
}
";
        assert_eq!(
            strip(src),
            "use gpui::App;\n\npub fn init(cx: &mut App) {}\n"
        );
    }

    #[test]
    fn removes_test_item_between_items_and_one_blank_line() {
        let src = "\
fn a() {}

#[cfg(test)]
fn helper() -> u8 { 1 }

fn b() {}
";
        assert_eq!(strip(src), "fn a() {}\n\nfn b() {}\n");
    }

    #[test]
    fn removes_semicolon_items_and_surrounding_attributes() {
        let src = "\
#[allow(unused)]
#[cfg(test)]
use std::cell::Cell;
#[cfg(test)]
#[derive(Debug)]
struct Probe(u8);
#[cfg(test)]
const N: u8 = { 1 };
fn keep() {}
";
        assert_eq!(strip(src), "fn keep() {}\n");
    }

    #[test]
    fn keeps_cfg_not_test_and_other_cfgs() {
        let src = "\
#[cfg(not(test))]
fn real() {}

#[cfg(all(test, feature = \"x\"))]
fn gated() {}

#[cfg(feature = \"test\")]
fn feature_named_test() {}
";
        assert_eq!(strip(src), src);
    }

    #[test]
    fn keeps_everything_else_byte_identical() {
        let src = "\
//! Module doc mentioning #[cfg(test)].
#![allow(clippy::all)]

/// Doc comment.
#[derive(Clone)]
pub struct Theme { a: u8 }   // trailing comment

const S: &str = \"#[cfg(test)] mod tests {}\";
/* block
   #[cfg(test)] */
impl Theme {
    #[cfg(test)]
    fn nested_is_left_alone() {}
}
";
        assert_eq!(strip(src), src);
        let with_tests =
            format!("{src}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn t() {{}}\n}}\n");
        assert_eq!(strip(&with_tests), src);
    }

    #[test]
    fn removes_test_module_after_inner_doc_comment() {
        let src = "//! docs\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n";
        assert_eq!(strip(src), "//! docs\n");
    }

    #[test]
    fn removes_test_module_after_inner_attributes() {
        let src = "\
//! Module doc.
//! More doc.
#![allow(dead_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub fn keep() {}

#[cfg(test)]
mod tests {}
";
        assert_eq!(
            strip(src),
            "//! Module doc.\n//! More doc.\n#![allow(dead_code)]\n#![cfg_attr(docsrs, feature(doc_cfg))]\n\npub fn keep() {}\n"
        );
        // A test item right after the inner attributes goes too.
        let src = "#![allow(dead_code)]\n#[cfg(test)]\nuse std::cell::Cell;\nfn keep() {}\n";
        assert_eq!(strip(src), "#![allow(dead_code)]\nfn keep() {}\n");
    }

    #[test]
    fn braces_in_a_signature_do_not_end_the_item() {
        let src = "\
#[cfg(test)]
fn f() -> Foo<{ N }> {}
fn keep() -> Foo<{ N }> {}
#[cfg(test)]
impl<const M: usize> Tr for Foo<{ M }> where Foo<{ M }>: Clone, {}
#[cfg(test)]
struct S<const D: usize = { 3 }> { a: [u8; D] }
#[cfg(test)]
pub(crate) const fn g<F: Fn(u8) -> u8>(f: F) -> Bar<{ 1 }> { f(1) }
fn keep2() {}
";
        assert_eq!(strip(src), "fn keep() -> Foo<{ N }> {}\nfn keep2() {}\n");
    }

    #[test]
    fn braces_in_an_expression_do_not_end_the_item() {
        let src = "\
#[cfg(test)]
const X: T = S { a: 1 }.m();
static Y: T = S { a: 1 }.m();
#[cfg(test)]
static Z: bool = S { a: 1 }.n() < 2;
#[cfg(test)]
use a::{b, c};
#[cfg(test)]
type A = Foo<{ N }>;
#[cfg(test)]
extern crate alloc;
fn keep() {}
";
        assert_eq!(strip(src), "static Y: T = S { a: 1 }.m();\nfn keep() {}\n");
    }

    #[test]
    fn file_without_tests_is_unchanged() {
        for src in ["", "\n", "fn a() {}", "use x;\nfn a() {}\n"] {
            assert_eq!(strip(src), src);
        }
    }

    #[test]
    fn test_only_file_becomes_empty() {
        assert_eq!(strip("#[cfg(test)]\nmod tests {}\n"), "");
    }

    #[test]
    fn lex_error_is_reported() {
        let err = strip_test_items("fn f() { \"unterminated").unwrap_err();
        assert!(err.to_string().contains("could not parse"), "{err}");
    }

    #[test]
    fn real_registry_sources_lose_their_tests() {
        for src in [
            include_str!("../../registry/src/theme.rs"),
            include_str!("../../registry/src/components/button.rs"),
        ] {
            assert!(src.contains("#[cfg(test)]"));
            let out = strip(src);
            assert!(!out.contains("#[cfg(test)]"), "{out}");
            assert!(!out.contains("TestAppContext"), "{out}");
            assert!(out.ends_with("}\n") && !out.ends_with("\n\n"), "{out:?}");
            // Only the tail of the file was dropped.
            assert!(src.starts_with(&out));
            out.parse::<TokenStream>().expect("output still lexes");
        }
    }
}
