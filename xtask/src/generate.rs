use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use cli::rewrite::{PathKind, PathUse, registry_paths};
use cli::schema::{CrateDep, ItemFile, ItemKind, Registry, RegistryItem};
use cli::validate::validate_registry;
use serde::Deserialize;

/// One registry item, as written in `crates/registry/items/<name>.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    name: String,
    kind: ItemKind,
    files: Vec<ItemFile>,
    #[serde(default)]
    registry_deps: Vec<String>,
    #[serde(default)]
    crate_deps: Vec<CrateDep>,
    init: Option<String>,
}

pub const REGISTRY_DIR: &str = "crates/registry";
/// Per-item manifests, relative to the repo root.
pub const ITEMS_DIR: &str = "crates/registry/items";

/// Reads every `items/*.toml` manifest (sorted by file name) and builds the
/// registry index, checking it the way the CLI will. Problems with one item
/// name its manifest file.
pub fn generate(repo_root: &Path) -> Result<Registry> {
    let manifests = read_manifests(repo_root)?;

    let names: BTreeSet<&str> = manifests.iter().map(|(_, m)| m.name.as_str()).collect();

    let mut items = Vec::new();
    let mut bodies = Vec::new();
    for (manifest, item) in &manifests {
        let check = || -> Result<()> {
            for dep in &item.registry_deps {
                if !names.contains(dep.as_str()) {
                    bail!("item `{}` depends on unknown item `{dep}`", item.name);
                }
            }
            Ok(())
        };
        check().with_context(|| manifest.clone())?;
        let mut files = Vec::new();
        for f in &item.files {
            let source = format!("{REGISTRY_DIR}/{}", f.source);
            check_layout(&item.name, &f.source, &f.target).with_context(|| manifest.clone())?;
            let path = repo_root.join(&source);
            let body = std::fs::read_to_string(&path).with_context(|| {
                format!(
                    "{manifest}: item `{}`: missing source file {source}",
                    item.name
                )
            })?;
            bodies.push((item.name.clone(), source.clone(), body));
            files.push(ItemFile {
                source,
                target: f.target.clone(),
            });
        }
        let registry_item = RegistryItem {
            name: item.name.clone(),
            kind: item.kind,
            files,
            registry_deps: item.registry_deps.clone(),
            crate_deps: item.crate_deps.clone(),
            init: item.init.clone(),
        };
        // The CLI's per-item checks, run on this item alone so the error
        // can name its manifest.
        let alone = Registry {
            schema: 1,
            version: String::new(),
            gpui: String::new(),
            items: vec![registry_item.clone()],
        };
        validate_registry(&alone).with_context(|| manifest.clone())?;
        check_init(&registry_item).with_context(|| manifest.clone())?;
        items.push(registry_item);
    }
    check_cycles(&items)?;
    check_paths(&items, &bodies)?;

    let registry = Registry {
        schema: 1,
        version: registry_version(repo_root)?,
        gpui: gpui_version(repo_root)?,
        items,
    };
    // The same checks the CLI runs before installing anything; this pass
    // catches what spans items, such as two items with one target.
    validate_registry(&registry).with_context(|| format!("invalid registry in {ITEMS_DIR}/"))?;
    Ok(registry)
}

/// `(repo-relative manifest path, manifest)` for every `items/*.toml`,
/// sorted by file name. Each manifest's `name` must match its file name.
fn read_manifests(repo_root: &Path) -> Result<Vec<(String, Manifest)>> {
    let dir = repo_root.join(ITEMS_DIR);
    let entries = std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?;
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry
            .with_context(|| format!("reading {}", dir.display()))?
            .path();
        if path.extension().is_some_and(|e| e == "toml") {
            paths.push(path);
        }
    }
    paths.sort();

    let mut manifests = Vec::new();
    for path in paths {
        let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
        let rel = format!("{ITEMS_DIR}/{file_name}");
        let text = std::fs::read_to_string(&path).with_context(|| format!("reading {rel}"))?;
        let manifest: Manifest = toml::from_str(&text).with_context(|| format!("parsing {rel}"))?;
        let stem = file_name.strip_suffix(".toml").unwrap();
        if manifest.name != stem {
            bail!(
                "{rel}: item name `{}` must match the manifest file name; rename the file to `{}.toml` or the item to `{stem}`",
                manifest.name,
                manifest.name
            );
        }
        manifests.push((rel, manifest));
    }
    if manifests.is_empty() {
        bail!("no item manifests found in {ITEMS_DIR}/");
    }
    Ok(manifests)
}

/// Sources live where their in-repo module path matches what the CLI
/// rewrites: `src/theme.rs` (`crate::theme`) or `src/components/<m>.rs`
/// (`crate::components::<m>`), copied to `<m>.rs`.
fn check_layout(item: &str, source: &str, target: &str) -> Result<()> {
    if source == "src/theme.rs" && target == "theme.rs" {
        return Ok(());
    }
    let module = source
        .strip_prefix("src/components/")
        .and_then(|rest| rest.strip_suffix(".rs"))
        .filter(|m| !m.contains('/'));
    match module {
        Some(module) if format!("{module}.rs") == target => Ok(()),
        Some(module) => bail!(
            "item `{item}`: source `{source}` is copied to `{target}`; the target must be `{module}.rs` so `crate::components::{module}` paths still resolve"
        ),
        None => bail!(
            "item `{item}`: source `{source}` must be `src/theme.rs` or `src/components/<module>.rs`"
        ),
    }
}

/// An item's `init` must live in one of the item's own files: the first
/// path segment names the module (`dialog::init` is in `dialog.rs`).
fn check_init(item: &RegistryItem) -> Result<()> {
    let Some(init) = &item.init else {
        return Ok(());
    };
    let module = init.split("::").next().unwrap_or_default();
    let own = item
        .files
        .iter()
        .any(|f| f.target.strip_suffix(".rs") == Some(module));
    if !own {
        bail!(
            "item `{}`: init `{init}` must be a function in the item's own files (module `{module}` is not one of them)",
            item.name
        );
    }
    Ok(())
}

/// Checks the `crate::` and `super::` paths of every registry source
/// (`bodies` holds `(item, source path, text)`), outside the `#[cfg(test)]`
/// items that are stripped before copying:
///
/// - Only `crate::theme…` and `crate::components::<module>…` are allowed:
///   they are the forms the CLI rewrites for the user's ui module. Anything
///   else would be copied unchanged and not resolve in the user's crate.
/// - `super::` is rejected: it points elsewhere once the file is copied.
/// - The item providing a referenced module (`theme.rs`, `<module>.rs`) must
///   be the item itself or in its transitive `registry_deps`, so `add`
///   installs it too.
///
/// Every problem is reported, each with its file and line.
fn check_paths(items: &[RegistryItem], bodies: &[(String, String, String)]) -> Result<()> {
    let provider: BTreeMap<&str, &str> = items
        .iter()
        .flat_map(|item| {
            item.files
                .iter()
                .filter_map(move |f| Some((f.target.strip_suffix(".rs")?, item.name.as_str())))
        })
        .collect();

    let mut problems = Vec::new();
    for (item, file, body) in bodies {
        let deps = transitive_deps(items, item);
        let uses = registry_paths(body).with_context(|| format!("item `{item}`: {file}"))?;
        for PathUse { line, kind } in uses {
            let at = format!("{file}:{line}");
            let (module, path) = match kind {
                PathKind::Super => {
                    problems.push(format!(
                        "{at}: `super::` path; use a full `crate::theme…` or `crate::components::<name>…` path"
                    ));
                    continue;
                }
                PathKind::Unsupported(path) => {
                    problems.push(format!(
                        "{at}: `{path}` can't be rewritten for the user's crate; only `crate::theme…` and `crate::components::<name>…` paths are allowed (no grouped `{{…}}` or `*` imports)"
                    ));
                    continue;
                }
                PathKind::Theme => ("theme".to_string(), "crate::theme".to_string()),
                PathKind::Component(name) => {
                    let path = format!("crate::components::{name}");
                    (name, path)
                }
            };
            match provider.get(module.as_str()) {
                None => problems.push(format!(
                    "{at}: `{path}`: no registry item installs `{module}.rs`"
                )),
                Some(dep) if *dep != item && !deps.contains(*dep) => problems.push(format!(
                    "{at}: item `{item}` uses `{path}` but `{dep}` is not in its registry_deps (directly or transitively)"
                )),
                Some(_) => {}
            }
        }
    }
    if !problems.is_empty() {
        bail!("{}", problems.join("\n"));
    }
    Ok(())
}

/// Names of every item `name` depends on, directly or not.
fn transitive_deps<'a>(items: &'a [RegistryItem], name: &str) -> BTreeSet<&'a str> {
    let by_name: BTreeMap<&str, &RegistryItem> =
        items.iter().map(|i| (i.name.as_str(), i)).collect();
    let mut seen = BTreeSet::new();
    let mut stack: Vec<&str> = by_name
        .get(name)
        .map(|i| i.registry_deps.iter().map(String::as_str).collect())
        .unwrap_or_default();
    while let Some(dep) = stack.pop() {
        if let Some(item) = by_name.get(dep)
            && seen.insert(item.name.as_str())
        {
            stack.extend(item.registry_deps.iter().map(String::as_str));
        }
    }
    seen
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
    let version = gpui
        .as_str()
        .or_else(|| gpui.get("version").and_then(|v| v.as_str()))
        .ok_or_else(|| anyhow!("{}: gpui has no version", path.display()))?;
    // registry.json records the gpui a release was tested against; the CLI
    // reads it as a semver version and skips anything else.
    if semver::Version::parse(version).is_err() {
        bail!(
            "{}: [workspace.dependencies] gpui is `{version}`; pin an exact x.y.z version (e.g. \"0.3.0\") so registry.json records the gpui this release is tested against",
            path.display()
        );
    }
    Ok(version.to_string())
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

    /// Writes each `[[item]]` table of `manifests` to
    /// `items/<name>.toml` (without the `[[item]]` header), so fixtures
    /// can list several items in one string.
    fn write_items(root: &Path, manifests: &str) {
        fs::create_dir_all(root.join(ITEMS_DIR)).unwrap();
        for table in manifests.split("[[item]]").skip(1) {
            let name = table
                .lines()
                .find_map(|l| l.strip_prefix("name = \""))
                .and_then(|l| l.strip_suffix('"'))
                .expect("fixture item has a name");
            write(root, &format!("{ITEMS_DIR}/{name}.toml"), table);
        }
    }

    fn repo(manifest: &str, sources: &[(&str, &str)]) -> TempDir {
        repo_with_gpui("\"0.3.0\"", manifest, sources)
    }

    /// A repo whose `[workspace.dependencies] gpui` is the TOML value `gpui`.
    fn repo_with_gpui(gpui: &str, manifest: &str, sources: &[(&str, &str)]) -> TempDir {
        let dir = TempDir::new().unwrap();
        let r = dir.path();
        write(
            r,
            "Cargo.toml",
            &format!(
                "[workspace]\n[workspace.package]\nversion = \"0.2.0\"\n[workspace.dependencies]\ngpui = {gpui}\n"
            ),
        );
        write(
            r,
            "crates/registry/Cargo.toml",
            "[package]\nname = \"registry\"\nversion.workspace = true\n",
        );
        write_items(r, manifest);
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
        assert_eq!(reg.gpui, "0.3.0");
        assert_eq!(reg.version, "0.2.0");
        // Sorted by manifest file name, not by order of writing.
        let names: Vec<&str> = reg.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["button", "theme"]);
        assert_eq!(reg.items[0].registry_deps, vec!["theme"]);
        assert_eq!(reg.items[1].init.as_deref(), Some("theme::init"));
        assert_eq!(reg.items[0].init, None);
        assert_eq!(
            reg.items[0].files[0].source,
            "crates/registry/src/components/button.rs"
        );
        assert_eq!(reg.items[0].files[0].target, "button.rs");
    }

    #[test]
    fn missing_source_file_is_error() {
        let dir = repo(MANIFEST, &[("src/theme.rs", "")]);
        let e = err(generate(dir.path()));
        assert!(
            e.contains("src/components/button.rs") && e.contains("items/button.toml"),
            "{e}"
        );
    }

    #[test]
    fn manifest_name_must_match_file_name() {
        let dir = default_repo();
        fs::rename(
            dir.path().join(ITEMS_DIR).join("button.toml"),
            dir.path().join(ITEMS_DIR).join("btn.toml"),
        )
        .unwrap();
        let e = err(generate(dir.path()));
        assert!(
            e.contains("crates/registry/items/btn.toml") && e.contains("`button`"),
            "{e}"
        );
    }

    #[test]
    fn manifest_parse_error_names_the_file() {
        let dir = default_repo();
        write(
            dir.path(),
            &format!("{ITEMS_DIR}/button.toml"),
            "name = \"button\"\nkind = \"component\"\nfiles = []\ncolour = \"red\"\n",
        );
        let e = err(generate(dir.path()));
        assert!(
            e.contains("crates/registry/items/button.toml") && e.contains("colour"),
            "{e}"
        );
    }

    #[test]
    fn non_toml_files_in_items_are_ignored() {
        let dir = default_repo();
        write(dir.path(), &format!("{ITEMS_DIR}/README.md"), "notes\n");
        assert_eq!(generate(dir.path()).unwrap().items.len(), 2);
    }

    #[test]
    fn missing_or_empty_items_dir_is_error() {
        let dir = default_repo();
        let items = dir.path().join(ITEMS_DIR);
        for f in fs::read_dir(&items).unwrap() {
            fs::remove_file(f.unwrap().path()).unwrap();
        }
        let e = err(generate(dir.path()));
        assert!(e.contains("no item manifests"), "{e}");
        fs::remove_dir(&items).unwrap();
        let e = err(generate(dir.path()));
        assert!(e.contains("crates/registry/items"), "{e}");
    }

    #[test]
    fn source_must_be_theme_or_a_component_module() {
        for (source, target) in [
            ("src/button.rs", "button.rs"),
            ("src/components/ui/button.rs", "button.rs"),
            ("src/components/button.rs", "btn.rs"),
        ] {
            let m = MANIFEST.replace(
                "{ source = \"src/components/button.rs\", target = \"button.rs\" }",
                &format!("{{ source = \"{source}\", target = \"{target}\" }}"),
            );
            let dir = repo(
                &m,
                &[
                    ("src/theme.rs", ""),
                    (source, ""),
                    ("src/components/button.rs", ""),
                ],
            );
            let e = err(generate(dir.path()));
            assert!(
                e.contains("items/button.toml") && e.contains(source),
                "{source} -> {target}: {e}"
            );
        }
    }

    #[test]
    fn init_must_be_in_the_items_own_file() {
        let m = MANIFEST.replace(
            "registry_deps = [\"theme\"]\ncrate_deps = []\n",
            "registry_deps = [\"theme\"]\ncrate_deps = []\ninit = \"theme::init\"\n",
        );
        let e = generate_with(&m);
        assert!(
            e.contains("items/button.toml") && e.contains("theme::init"),
            "{e}"
        );
    }

    #[test]
    fn unknown_registry_dep_is_error() {
        let m = MANIFEST.replace("[\"theme\"]", "[\"nope\"]");
        let dir = repo(
            &m,
            &[("src/theme.rs", ""), ("src/components/button.rs", "")],
        );
        let e = err(generate(dir.path()));
        assert!(e.contains("items/button.toml") && e.contains("nope"), "{e}");
    }

    #[test]
    fn dependency_cycle_is_error() {
        let m = r#"
[[item]]
name = "a"
kind = "util"
files = [{ source = "src/components/a.rs", target = "a.rs" }]
registry_deps = ["b"]
crate_deps = []

[[item]]
name = "b"
kind = "util"
files = [{ source = "src/components/b.rs", target = "b.rs" }]
registry_deps = ["a"]
crate_deps = []
"#;
        let dir = repo(
            m,
            &[("src/components/a.rs", ""), ("src/components/b.rs", "")],
        );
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

    fn reject(button: &str) -> String {
        let dir = repo(
            MANIFEST,
            &[
                ("src/theme.rs", "pub fn init() {}\n"),
                ("src/components/button.rs", button),
            ],
        );
        err(generate(dir.path()))
    }

    #[test]
    fn crate_paths_rewrite_cannot_handle_are_rejected() {
        for (src, line, shown) in [
            (
                "use crate::components::{button, input};\n",
                1,
                "crate::components::{…}",
            ),
            (
                "// x\n\nuse crate::components::*;\n",
                3,
                "crate::components::*",
            ),
            ("use crate::utils::helper;\n", 1, "crate::utils"),
            (
                "fn f() {\n    crate :: {theme::init}(cx);\n}\n",
                2,
                "crate::{…}",
            ),
            ("pub use crate::components;\n", 1, "crate::components"),
        ] {
            let e = reject(src);
            assert!(
                e.contains(&format!("src/components/button.rs:{line}:")) && e.contains(shown),
                "{src:?}: {e}"
            );
        }
    }

    #[test]
    fn super_after_a_test_item_is_rejected() {
        // The old line scan stopped at the first `#[cfg(test)]` line.
        let e = reject("#[cfg(test)]\nfn helper() {}\n\nuse super::x;\n");
        assert!(
            e.contains("src/components/button.rs:4:") && e.contains("super::"),
            "{e}"
        );
    }

    #[test]
    fn all_bad_paths_are_reported() {
        let e = reject("use crate::utils::a;\nuse super::b;\n");
        assert!(
            e.contains("button.rs:1:") && e.contains("button.rs:2:"),
            "{e}"
        );
    }

    const THREE: &str = r#"
[[item]]
name = "theme"
kind = "theme"
files = [{ source = "src/theme.rs", target = "theme.rs" }]

[[item]]
name = "text-input"
kind = "component"
files = [{ source = "src/components/input.rs", target = "input.rs" }]
registry_deps = ["theme"]

[[item]]
name = "button"
kind = "component"
files = [{ source = "src/components/button.rs", target = "button.rs" }]
registry_deps = ["theme"]

[[item]]
name = "form"
kind = "component"
files = [{ source = "src/components/form.rs", target = "form.rs" }]
registry_deps = ["button"]
"#;

    fn three(input: &str, button: &str, form: &str) -> Result<Registry> {
        let dir = repo(
            THREE,
            &[
                ("src/theme.rs", "use crate::theme::Theme;\n"),
                ("src/components/input.rs", input),
                ("src/components/button.rs", button),
                ("src/components/form.rs", form),
            ],
        );
        generate(dir.path())
    }

    #[test]
    fn component_path_must_be_a_registry_dep() {
        let e = err(three("", "use crate::components::input::Input;\n", ""));
        assert!(
            e.contains("`button`") && e.contains("`text-input`") && e.contains("button.rs:1"),
            "{e}"
        );
    }

    #[test]
    fn transitive_and_own_component_paths_are_allowed() {
        // form -> button -> theme: form may use theme and button; button
        // may name its own module.
        three(
            "",
            "use crate::components::button::Button;\n",
            "use crate::theme::Theme;\nuse crate::components::button::Button;\n",
        )
        .unwrap();
    }

    #[test]
    fn theme_path_needs_theme_dep() {
        let m = THREE.replace(
            "registry_deps = [\"theme\"]\n\n[[item]]\nname = \"button\"",
            "registry_deps = []\n\n[[item]]\nname = \"button\"",
        );
        let dir = repo(
            &m,
            &[
                ("src/theme.rs", ""),
                ("src/components/input.rs", "use crate::theme::Theme;\n"),
                ("src/components/button.rs", ""),
                ("src/components/form.rs", ""),
            ],
        );
        let e = err(generate(dir.path()));
        assert!(e.contains("`text-input`") && e.contains("`theme`"), "{e}");
    }

    #[test]
    fn unknown_component_module_is_rejected() {
        let e = err(three("", "", "use crate::components::nope::X;\n"));
        assert!(e.contains("form.rs:1") && e.contains("nope"), "{e}");
    }

    #[test]
    fn real_registry_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        generate(root).unwrap();
    }

    #[test]
    fn gpui_must_be_an_exact_version() {
        let sources = [
            ("src/theme.rs", "pub fn init() {}\n"),
            ("src/components/button.rs", ""),
        ];
        for gpui in [
            "\"0.3\"",
            "\"^0.3.0\"",
            "{ version = \"~0.3.1\" }",
            "\"=0.3.0\"",
        ] {
            let dir = repo_with_gpui(gpui, MANIFEST, &sources);
            let e = err(generate(dir.path()));
            assert!(
                e.contains("[workspace.dependencies]") && e.contains("exact"),
                "{gpui}: {e}"
            );
        }
        for gpui in ["\"0.3.0\"", "{ version = \"0.3.1\", features = [] }"] {
            let dir = repo_with_gpui(gpui, MANIFEST, &sources);
            generate(dir.path()).unwrap_or_else(|e| panic!("{gpui}: {e:#}"));
        }
    }
}
