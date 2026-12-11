use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use cli::schema::{CrateDep, ItemFile, ItemKind, Registry, RegistryItem};
use cli::validate::validate_registry;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    item: Vec<ManifestItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestItem {
    name: String,
    kind: ItemKind,
    files: Vec<ItemFile>,
    #[serde(default)]
    registry_deps: Vec<String>,
    #[serde(default)]
    crate_deps: Vec<CrateDep>,
    init: Option<String>,
}

const REGISTRY_DIR: &str = "crates/registry";

pub fn generate(repo_root: &Path) -> Result<Registry> {
    let manifest_path = repo_root.join(REGISTRY_DIR).join("registry.toml");
    let text = std::fs::read_to_string(&manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let manifest: Manifest =
        toml::from_str(&text).with_context(|| format!("parsing {}", manifest_path.display()))?;

    let names: BTreeSet<&str> = manifest.item.iter().map(|i| i.name.as_str()).collect();
    if names.len() != manifest.item.len() {
        bail!("duplicate item names in registry.toml");
    }

    let mut items = Vec::new();
    for item in &manifest.item {
        for dep in &item.registry_deps {
            if !names.contains(dep.as_str()) {
                bail!("item `{}` depends on unknown item `{dep}`", item.name);
            }
        }
        let mut files = Vec::new();
        for f in &item.files {
            let source = format!("{REGISTRY_DIR}/{}", f.source);
            let path = repo_root.join(&source);
            let body = std::fs::read_to_string(&path)
                .with_context(|| format!("item `{}`: missing source file {source}", item.name))?;
            check_imports(&source, &body)?;
            files.push(ItemFile {
                source,
                target: f.target.clone(),
            });
        }
        items.push(RegistryItem {
            name: item.name.clone(),
            kind: item.kind,
            files,
            registry_deps: item.registry_deps.clone(),
            crate_deps: item.crate_deps.clone(),
            init: item.init.clone(),
        });
    }
    check_cycles(&items)?;

    let registry = Registry {
        schema: 1,
        version: registry_version(repo_root)?,
        gpui: gpui_version(repo_root)?,
        items,
    };
    // The same checks the CLI runs before installing anything.
    validate_registry(&registry).context("invalid registry.toml")?;
    Ok(registry)
}

/// Rejects `crate::{` and `super::`. Scanning stops at the first
/// `#[cfg(test)]` line, so `use super::*;` is fine in test modules.
fn check_imports(file: &str, body: &str) -> Result<()> {
    for (idx, line) in body.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        if line.contains("crate::{") {
            bail!(
                "{file}:{}: grouped `crate::{{...}}` import; use full `crate::theme...` paths",
                idx + 1
            );
        }
        if line.contains("super::") {
            bail!(
                "{file}:{}: `super::` import; use full `crate::...` paths",
                idx + 1
            );
        }
    }
    Ok(())
}

fn check_cycles(items: &[RegistryItem]) -> Result<()> {
    let deps: BTreeMap<&str, &[String]> = items
        .iter()
        .map(|i| (i.name.as_str(), i.registry_deps.as_slice()))
        .collect();

    fn visit<'a>(
        name: &'a str,
        deps: &BTreeMap<&'a str, &'a [String]>,
        stack: &mut Vec<&'a str>,
        done: &mut BTreeSet<&'a str>,
    ) -> Result<()> {
        if done.contains(name) {
            return Ok(());
        }
        if let Some(pos) = stack.iter().position(|n| *n == name) {
            let mut path: Vec<&str> = stack[pos..].to_vec();
            path.push(name);
            bail!("dependency cycle: {}", path.join(" -> "));
        }
        stack.push(name);
        for dep in deps[name] {
            visit(dep, deps, stack, done)?;
        }
        stack.pop();
        done.insert(name);
        Ok(())
    }

    let mut done = BTreeSet::new();
    for name in deps.keys() {
        visit(name, &deps, &mut Vec::new(), &mut done)?;
    }
    Ok(())
}

fn read_toml(path: &Path) -> Result<toml::Table> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    text.parse::<toml::Table>()
        .with_context(|| format!("parsing {}", path.display()))
}

fn registry_version(root: &Path) -> Result<String> {
    let path = root.join(REGISTRY_DIR).join("Cargo.toml");
    let doc = read_toml(&path)?;
    let version = doc
        .get("package")
        .and_then(|p| p.get("version"))
        .ok_or_else(|| anyhow!("{}: no [package] version", path.display()))?;
    if let Some(v) = version.as_str() {
        return Ok(v.to_string());
    }
    if version.get("workspace").and_then(|w| w.as_bool()) == Some(true) {
        let root_path = root.join("Cargo.toml");
        let root_doc = read_toml(&root_path)?;
        return root_doc
            .get("workspace")
            .and_then(|w| w.get("package"))
            .and_then(|p| p.get("version"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| anyhow!("{}: no [workspace.package] version", root_path.display()));
    }
    bail!("{}: unsupported version field", path.display())
}

fn gpui_version(root: &Path) -> Result<String> {
    let path = root.join("Cargo.toml");
    let doc = read_toml(&path)?;
    let gpui = doc
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(|d| d.get("gpui"))
        .ok_or_else(|| anyhow!("{}: no [workspace.dependencies] gpui", path.display()))?;
    gpui.as_str()
        .or_else(|| gpui.get("version").and_then(|v| v.as_str()))
        .map(str::to_string)
        .ok_or_else(|| anyhow!("{}: gpui has no version", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    const MANIFEST: &str = r#"
[[item]]
name = "theme"
kind = "theme"
files = [{ source = "src/theme.rs", target = "theme.rs" }]
registry_deps = []
crate_deps = []
init = "theme::init"

[[item]]
name = "button"
kind = "component"
files = [{ source = "src/components/button.rs", target = "button.rs" }]
registry_deps = ["theme"]
crate_deps = []
"#;

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn repo(manifest: &str, sources: &[(&str, &str)]) -> TempDir {
        let dir = TempDir::new().unwrap();
        let r = dir.path();
        write(
            r,
            "Cargo.toml",
            "[workspace]\n[workspace.package]\nversion = \"0.2.0\"\n[workspace.dependencies]\ngpui = \"0.3.0\"\n",
        );
        write(
            r,
            "crates/registry/Cargo.toml",
            "[package]\nname = \"registry\"\nversion.workspace = true\n",
        );
        write(r, "crates/registry/registry.toml", manifest);
        for (p, body) in sources {
            write(r, &format!("crates/registry/{p}"), body);
        }
        dir
    }

    fn default_repo() -> TempDir {
        repo(
            MANIFEST,
            &[
                ("src/theme.rs", "pub fn init() {}\n"),
                (
                    "src/components/button.rs",
                    "use crate::theme::Theme;\n#[cfg(test)]\nmod tests {\n    use super::*;\n}\n",
                ),
            ],
        )
    }

    fn err(r: Result<Registry>) -> String {
        format!("{:#}", r.unwrap_err())
    }

    #[test]
    fn generates_items_and_gpui_version() {
        let dir = default_repo();
        let reg = generate(dir.path()).unwrap();
        assert_eq!(reg.items.len(), 2);
        assert_eq!(reg.gpui, "0.3.0");
        assert_eq!(reg.version, "0.2.0");
        assert_eq!(reg.items[1].registry_deps, vec!["theme"]);
        assert_eq!(reg.items[0].init.as_deref(), Some("theme::init"));
        assert_eq!(reg.items[1].init, None);
        assert_eq!(
            reg.items[1].files[0].source,
            "crates/registry/src/components/button.rs"
        );
        assert_eq!(reg.items[1].files[0].target, "button.rs");
    }

    #[test]
    fn missing_source_file_is_error() {
        let dir = repo(MANIFEST, &[("src/theme.rs", "")]);
        let e = err(generate(dir.path()));
        assert!(e.contains("src/components/button.rs"), "{e}");
    }

    #[test]
    fn unknown_registry_dep_is_error() {
        let m = MANIFEST.replace("[\"theme\"]", "[\"nope\"]");
        let dir = repo(
            &m,
            &[("src/theme.rs", ""), ("src/components/button.rs", "")],
        );
        let e = err(generate(dir.path()));
        assert!(e.contains("button") && e.contains("nope"), "{e}");
    }

    #[test]
    fn dependency_cycle_is_error() {
        let m = r#"
[[item]]
name = "a"
kind = "util"
files = [{ source = "src/a.rs", target = "a.rs" }]
registry_deps = ["b"]
crate_deps = []

[[item]]
name = "b"
kind = "util"
files = [{ source = "src/b.rs", target = "b.rs" }]
registry_deps = ["a"]
crate_deps = []
"#;
        let dir = repo(m, &[("src/a.rs", ""), ("src/b.rs", "")]);
        let e = err(generate(dir.path()));
        assert!(e.contains("cycle"), "{e}");
    }

    #[test]
    fn grouped_crate_import_is_rejected() {
        let dir = repo(
            MANIFEST,
            &[
                ("src/theme.rs", ""),
                (
                    "src/components/button.rs",
                    "// ok\nuse crate::{theme::ActiveTheme};\n",
                ),
            ],
        );
        let e = err(generate(dir.path()));
        assert!(e.contains("button.rs") && e.contains(":2"), "{e}");
    }

    #[test]
    fn super_import_is_rejected() {
        let dir = repo(
            MANIFEST,
            &[
                ("src/theme.rs", "use super::x;\n"),
                ("src/components/button.rs", ""),
            ],
        );
        let e = err(generate(dir.path()));
        assert!(e.contains("theme.rs") && e.contains(":1"), "{e}");
    }

    #[test]
    fn super_import_allowed_in_test_module() {
        let dir = default_repo();
        assert!(generate(dir.path()).is_ok());
    }

    fn generate_with(manifest: &str) -> String {
        let dir = repo(
            manifest,
            &[
                ("src/theme.rs", "pub fn init() {}\n"),
                ("src/components/button.rs", ""),
            ],
        );
        err(generate(dir.path()))
    }

    #[test]
    fn target_must_be_single_ident_file() {
        for bad in [
            "mod.rs",
            "ui/button.rs",
            "../button.rs",
            "my-button.rs",
            "button",
        ] {
            let m = MANIFEST.replace("target = \"button.rs\"", &format!("target = \"{bad}\""));
            let e = generate_with(&m);
            assert!(e.contains("button") && e.contains(bad), "{bad}: {e}");
        }
    }

    #[test]
    fn duplicate_target_is_error() {
        let m = MANIFEST.replace("target = \"button.rs\"", "target = \"theme.rs\"");
        let e = generate_with(&m);
        assert!(e.contains("theme.rs") && e.contains("button"), "{e}");
    }

    #[test]
    fn init_must_be_rust_path() {
        let m = MANIFEST.replace("init = \"theme::init\"", "init = \"theme::init(cx)\"");
        let e = generate_with(&m);
        assert!(e.contains("theme") && e.contains("theme::init(cx)"), "{e}");
    }

    #[test]
    fn item_name_must_be_lowercase_dashes() {
        let m = MANIFEST.replace("name = \"button\"", "name = \"Big Button\"");
        let e = generate_with(&m);
        assert!(e.contains("Big Button") && e.contains("name"), "{e}");
    }
}
