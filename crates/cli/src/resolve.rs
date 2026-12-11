//! Registry dependency resolution.

use std::collections::HashSet;

use anyhow::bail;

use crate::schema::{Registry, RegistryItem};

/// Expands `requested` with its registry dependencies (transitively).
///
/// Dependencies come before the items that need them, every item appears
/// once, and otherwise the requested order is kept.
pub fn resolve<'a>(
    registry: &'a Registry,
    requested: &[String],
) -> anyhow::Result<Vec<&'a RegistryItem>> {
    let unknown: Vec<&str> = requested
        .iter()
        .filter(|name| find(registry, name).is_none())
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        let available: Vec<&str> = registry.items.iter().map(|i| i.name.as_str()).collect();
        bail!(
            "unknown component(s): {}. Available: {}",
            unknown.join(", "),
            available.join(", ")
        );
    }

    let mut visited = HashSet::new();
    let mut out = Vec::new();
    for name in requested {
        visit(registry, name, &mut visited, &mut out)?;
    }
    Ok(out)
}

fn find<'a>(registry: &'a Registry, name: &str) -> Option<&'a RegistryItem> {
    registry.items.iter().find(|item| item.name == name)
}

/// Depth-first post-order walk. Marking an item visited before descending
/// means a (malformed) cyclic registry terminates instead of looping.
fn visit<'a>(
    registry: &'a Registry,
    name: &str,
    visited: &mut HashSet<&'a str>,
    out: &mut Vec<&'a RegistryItem>,
) -> anyhow::Result<()> {
    let Some(item) = find(registry, name) else {
        bail!("registry item `{name}` is not in the registry");
    };
    if !visited.insert(item.name.as_str()) {
        return Ok(());
    }
    for dep in &item.registry_deps {
        visit(registry, dep, visited, out)?;
    }
    out.push(item);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{ItemFile, ItemKind};

    fn item(name: &str, kind: ItemKind, deps: &[&str]) -> RegistryItem {
        RegistryItem {
            name: name.into(),
            kind,
            files: vec![ItemFile {
                source: format!("crates/registry/src/{name}.rs"),
                target: format!("{name}.rs"),
            }],
            registry_deps: deps.iter().map(|d| d.to_string()).collect(),
            crate_deps: vec![],
            init: None,
        }
    }

    fn registry(items: Vec<RegistryItem>) -> Registry {
        Registry {
            schema: 1,
            version: "0.1.0".into(),
            gpui: "0.3.0".into(),
            items,
        }
    }

    fn sample() -> Registry {
        registry(vec![
            item("theme", ItemKind::Theme, &[]),
            item("button", ItemKind::Component, &["theme"]),
        ])
    }

    fn names(items: &[&RegistryItem]) -> Vec<String> {
        items.iter().map(|i| i.name.clone()).collect()
    }

    fn req(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn resolve_pulls_in_deps_first() {
        let reg = sample();
        let out = resolve(&reg, &req(&["button"])).unwrap();
        assert_eq!(names(&out), ["theme", "button"]);
    }

    #[test]
    fn resolve_dedupes() {
        let reg = sample();
        let out = resolve(&reg, &req(&["button", "theme"])).unwrap();
        assert_eq!(names(&out), ["theme", "button"]);
    }

    #[test]
    fn resolve_dedupes_repeated_request() {
        let reg = sample();
        let out = resolve(&reg, &req(&["button", "button"])).unwrap();
        assert_eq!(names(&out), ["theme", "button"]);
    }

    #[test]
    fn resolve_unknown_lists_available() {
        let reg = sample();
        let err = resolve(&reg, &req(&["card"])).unwrap_err().to_string();
        assert!(err.contains("card"), "{err}");
        assert!(err.contains("button"), "{err}");
        assert!(err.contains("theme"), "{err}");
    }

    #[test]
    fn resolve_keeps_requested_order_and_shared_deps_once() {
        let reg = registry(vec![
            item("theme", ItemKind::Theme, &[]),
            item("icon", ItemKind::Util, &["theme"]),
            item("button", ItemKind::Component, &["theme", "icon"]),
            item("input", ItemKind::Component, &["theme"]),
        ]);
        let out = resolve(&reg, &req(&["input", "button"])).unwrap();
        assert_eq!(names(&out), ["theme", "input", "icon", "button"]);
    }

    #[test]
    fn resolve_transitive_deps() {
        let reg = registry(vec![
            item("theme", ItemKind::Theme, &[]),
            item("button", ItemKind::Component, &["theme"]),
            item("dialog", ItemKind::Component, &["button"]),
        ]);
        let out = resolve(&reg, &req(&["dialog"])).unwrap();
        assert_eq!(names(&out), ["theme", "button", "dialog"]);
    }

    #[test]
    fn resolve_terminates_on_cycle() {
        let reg = registry(vec![
            item("a", ItemKind::Component, &["b"]),
            item("b", ItemKind::Component, &["a"]),
        ]);
        let out = resolve(&reg, &req(&["a"])).unwrap();
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn resolve_errors_on_unknown_dependency() {
        let reg = registry(vec![item("button", ItemKind::Component, &["theme"])]);
        let err = resolve(&reg, &req(&["button"])).unwrap_err().to_string();
        assert!(err.contains("theme"), "{err}");
    }

    #[test]
    fn resolve_empty_request() {
        let reg = sample();
        assert!(resolve(&reg, &[]).unwrap().is_empty());
    }
}
