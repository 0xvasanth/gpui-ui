//! Checks on strings that end up as file names or Rust code.
//!
//! Registry data may be remote, and item names, targets and init paths are
//! written into the user's project. The xtask runs [`validate_registry`] when
//! generating `registry.json`; the CLI runs it again before `add` or `diff`
//! fetch or write anything.

use std::collections::BTreeMap;

use anyhow::bail;

use crate::schema::Registry;

/// Rust keywords (strict and reserved, all editions) that can't be plain identifiers.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "try",
    "type", "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield",
];

/// A plain (non-raw, ASCII) Rust identifier that isn't a keyword or `_`.
pub fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && s != "_"
        && !KEYWORDS.contains(&s)
}

/// `ident(::ident)*`
pub fn is_rust_path(s: &str) -> bool {
    s.split("::").all(is_ident)
}

/// Item names: `[a-z0-9-]+`.
pub fn is_item_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Fails, naming the item, unless every item has a valid name, every file
/// target is a distinct `<ident>.rs` (not `mod.rs`) directly in the ui dir,
/// and every init function is a Rust path.
pub fn validate_registry(registry: &Registry) -> anyhow::Result<()> {
    let mut targets: BTreeMap<&str, &str> = BTreeMap::new();
    for item in &registry.items {
        let name = &item.name;
        if !is_item_name(name) {
            bail!(
                "registry item `{name}` has an invalid name; names may only contain a-z, 0-9 and `-`"
            );
        }
        for file in &item.files {
            let target = file.target.as_str();
            let stem = target.strip_suffix(".rs");
            if stem == Some("mod") {
                bail!(
                    "registry item `{name}` has target `{target}`; `mod.rs` belongs to the ui module itself"
                );
            }
            if !stem.is_some_and(is_ident) {
                bail!(
                    "registry item `{name}` has invalid target `{target}`; a target must be a single file name `<identifier>.rs`"
                );
            }
            if let Some(other) = targets.insert(target, name) {
                bail!("registry items `{other}` and `{name}` both have target `{target}`");
            }
        }
        if let Some(init) = &item.init
            && !is_rust_path(init)
        {
            bail!(
                "registry item `{name}` has invalid init `{init}`; it must be a Rust path like `dialog::init`"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers() {
        for ok in ["ui", "_ui", "button2", "dropdown_menu", "Ui"] {
            assert!(is_ident(ok), "{ok}");
        }
        for bad in [
            "", "_", "2ui", "my-ui", "ui.rs", "type", "mod", "crate", "self", "r#type", "ünï",
        ] {
            assert!(!is_ident(bad), "{bad}");
        }
    }

    #[test]
    fn rust_paths() {
        assert!(is_rust_path("theme::init"));
        assert!(is_rust_path("init"));
        for bad in [
            "",
            "::init",
            "theme::",
            "theme::::init",
            "theme::init()",
            "a b",
        ] {
            assert!(!is_rust_path(bad), "{bad}");
        }
    }

    #[test]
    fn item_names() {
        assert!(is_item_name("dropdown-menu"));
        assert!(is_item_name("h1"));
        for bad in ["", "Button", "a_b", "a/b", "a b", ".."] {
            assert!(!is_item_name(bad), "{bad}");
        }
    }
}
