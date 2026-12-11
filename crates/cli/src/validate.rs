//! Checks on strings that end up as file names or Rust code.
//!
//! Registry data may be remote: item names, targets and init paths are
//! written into the user's project, and file sources are joined onto the
//! registry checkout or URL. The xtask runs [`validate_registry`] when
//! generating `registry.json`; the CLI runs it again before `add` or `diff`
//! fetch or write anything.

use std::collections::{BTreeMap, BTreeSet};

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

/// A crates.io crate name as cargo accepts it: ASCII letters, digits, `-`
/// and `_`, starting with a letter, at most 64 characters.
pub fn is_crate_name(s: &str) -> bool {
    s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A cargo version requirement (`1`, `^0.3`, `>=0.20, <0.23`, `=1.0.0-rc.1`)
/// made only of `[0-9A-Za-z.^~*<>=, +-]`, so it can't carry shell syntax.
pub fn is_version_req(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii_alphanumeric() || ".^~*<>=, +-".contains(c))
        && semver::VersionReq::parse(s).is_ok()
}

/// A registry file's `source`: a non-empty relative path made only of plain
/// components (no `.`, `..`, root or prefix), without `?`, `#`, `\` or `%`.
/// It is joined onto the registry checkout or into a URL, so it must not be
/// able to point outside the registry or change the URL's meaning.
pub fn is_source_path(s: &str) -> bool {
    use std::path::{Component, Path};
    !s.is_empty()
        && !s.contains(['?', '#', '\\', '%'])
        && Path::new(s)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// A registry release tag (a git ref): `/`-separated segments of
/// `[A-Za-z0-9._-]`, none empty, `.` or `..`. It becomes a URL path
/// segment, so it must not be able to leave `{base}/{tag}/` or carry a
/// query or fragment.
pub fn is_tag(s: &str) -> bool {
    s.split('/').all(|segment| {
        !segment.is_empty()
            && segment != "."
            && segment != ".."
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    })
}

/// [`is_tag`], as an error naming the tag.
pub fn check_tag(tag: &str) -> anyhow::Result<()> {
    if !is_tag(tag) {
        bail!(
            "invalid registry version `{tag}`: a tag may only use letters, digits, `.`, `_`, `-` and `/`, with no empty, `.` or `..` segment"
        );
    }
    Ok(())
}

/// Fails, naming the item, unless every item has a valid, unique name, every file
/// source is a plain relative path (see [`is_source_path`]), every file
/// target is a distinct `<ident>.rs` (not `mod.rs`) directly in the ui dir,
/// every init function is a Rust path, and every crate dependency has a
/// valid crate name and version requirement (they are printed as
/// `cargo add` commands for the user to run).
pub fn validate_registry(registry: &Registry) -> anyhow::Result<()> {
    let mut targets: BTreeMap<&str, &str> = BTreeMap::new();
    let mut names = BTreeSet::new();
    for item in &registry.items {
        let name = &item.name;
        if !is_item_name(name) {
            bail!(
                "registry item `{name}` has an invalid name; names may only contain a-z, 0-9 and `-`"
            );
        }
        if !names.insert(name.as_str()) {
            bail!("registry item `{name}` appears more than once; item names must be unique");
        }
        for file in &item.files {
            if !is_source_path(&file.source) {
                bail!(
                    "registry item `{name}` has invalid source `{}`; a source must be a relative path inside the registry, without `..`, `.`, a leading `/`, or any of `?`, `#`, `\\`, `%`",
                    file.source
                );
            }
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
        for dep in &item.crate_deps {
            if !is_crate_name(&dep.name) {
                bail!(
                    "registry item `{name}` has invalid crate dependency name `{}`; crate names use ASCII letters, digits, `-` and `_`, start with a letter and are at most 64 characters",
                    dep.name
                );
            }
            if !is_version_req(&dep.version) {
                bail!(
                    "registry item `{name}` has invalid version `{}` for crate dependency `{}`; it must be a cargo version requirement like `1.2` or `>=0.3, <0.5`",
                    dep.version,
                    dep.name
                );
            }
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
    fn tags() {
        for ok in ["main", "v0.1.0", "v1_0-rc.1", "release/v1", "A.b-C_9"] {
            check_tag(ok).unwrap_or_else(|e| panic!("{ok}: {e:#}"));
        }
        for bad in [
            "", "/v1", "../other", "a/../b", "v1/..", "v1?raw=1", "v1#frag", "v%2e%2e", "a\\b",
            "v 1", "v1;id", "a//b", "v1/",
        ] {
            let e = check_tag(bad).expect_err(&format!("{bad:?} should be rejected"));
            assert!(
                format!("{e:#}").contains("invalid registry version"),
                "{bad:?}: {e:#}"
            );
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

    fn registry_with_dep(name: &str, version: &str) -> Registry {
        use crate::schema::{CrateDep, ItemFile, ItemKind, RegistryItem};
        Registry {
            schema: 1,
            version: "0.1.0".into(),
            gpui: "0.3.0".into(),
            items: vec![RegistryItem {
                name: "chart".into(),
                kind: ItemKind::Component,
                files: vec![ItemFile {
                    source: "src/components/chart.rs".into(),
                    target: "chart.rs".into(),
                }],
                registry_deps: vec![],
                crate_deps: vec![CrateDep {
                    name: name.into(),
                    version: version.into(),
                }],
                init: None,
            }],
        }
    }

    fn registry_with_source(source: &str) -> Registry {
        let mut registry = registry_with_dep("smallvec", "1");
        registry.items[0].files[0].source = source.into();
        registry
    }

    #[test]
    fn unsafe_file_sources_are_rejected() {
        for bad in [
            "",
            "../outside.rs",
            "src/../../outside.rs",
            "src/components/..",
            "./src/chart.rs",
            "/etc/passwd",
            "/src/chart.rs",
            "src/chart.rs?raw=1",
            "src/chart.rs#frag",
            "src\\chart.rs",
            "src/%2e%2e/chart.rs",
        ] {
            let e = validate_registry(&registry_with_source(bad))
                .expect_err(&format!("{bad:?} should be rejected"));
            let msg = format!("{e:#}");
            assert!(
                msg.contains("chart") && msg.contains("source"),
                "{bad:?}: {msg}"
            );
        }
    }

    #[test]
    fn plain_relative_file_sources_pass() {
        for ok in ["src/components/chart.rs", "chart.rs", "a/b-c/d_e.rs"] {
            validate_registry(&registry_with_source(ok)).unwrap_or_else(|e| panic!("{ok}: {e:#}"));
        }
    }

    #[test]
    fn real_registry_passes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let json = std::fs::read_to_string(root.join("registry.json")).unwrap();
        let registry: Registry = serde_json::from_str(&json).unwrap();
        assert!(!registry.items.is_empty());
        validate_registry(&registry).unwrap();
    }

    #[test]
    fn duplicate_item_names_are_rejected() {
        let mut registry = registry_with_dep("smallvec", "1");
        let mut second = registry.items[0].clone();
        second.files[0].target = "chart2.rs".into();
        registry.items.push(second);
        let e = validate_registry(&registry).unwrap_err();
        let msg = format!("{e:#}");
        assert!(
            msg.contains("chart") && msg.contains("more than once"),
            "{msg}"
        );

        // Distinct names with distinct targets are fine.
        registry.items[1].name = "chart-two".into();
        validate_registry(&registry).unwrap();
    }

    #[test]
    fn valid_crate_deps_pass() {
        for (name, version) in [
            ("smallvec", "1"),
            ("serde_json", "^1.0.120"),
            ("tree-sitter", ">=0.20, <0.23"),
            ("a1", "~0.3.2"),
            ("x", "*"),
            ("pre", "=1.0.0-alpha.1+build.5"),
        ] {
            validate_registry(&registry_with_dep(name, version))
                .unwrap_or_else(|e| panic!("{name}@{version}: {e:#}"));
        }
    }

    #[test]
    fn shell_metacharacters_in_crate_deps_are_rejected() {
        for (name, version) in [("foo; rm -rf ~", "1"), ("foo", "foo; rm -rf ~")] {
            let e = validate_registry(&registry_with_dep(name, version)).unwrap_err();
            let msg = format!("{e:#}");
            assert!(
                msg.contains("chart") && msg.contains("foo; rm -rf ~"),
                "{msg}"
            );
        }
    }

    #[test]
    fn invalid_crate_dep_names_and_versions_are_rejected() {
        let long = "a".repeat(65);
        for name in [
            "", "1abc", "_foo", "-foo", "foo bar", "foo$", "fóo", "foo/bar", &long,
        ] {
            assert!(
                validate_registry(&registry_with_dep(name, "1")).is_err(),
                "{name:?}"
            );
        }
        validate_registry(&registry_with_dep(&"a".repeat(64), "1")).unwrap();
        for version in [
            "",
            "not a version",
            "1.0 || 2.0",
            "$(id)",
            "1`id`",
            "1\n2",
            ">=1 & <2",
        ] {
            assert!(
                validate_registry(&registry_with_dep("foo", version)).is_err(),
                "{version:?}"
            );
        }
    }
}
