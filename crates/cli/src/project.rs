use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow, bail};
use semver::{Version, VersionReq};

/// How the user's project depends on `gpui`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuiDep {
    CratesIo(VersionReq),
    Git { url: String, rev: Option<String> },
    Path(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub gpui: GpuiDep,
    /// The `[dependencies]` key gpui is under: `gpui`, or another name when
    /// renamed with `package = "gpui"`. Copied code always says `gpui::`.
    pub gpui_key: String,
    /// The gpui version in the project's Cargo.lock (next to the manifest,
    /// or at the workspace root), if there is one and it can be read.
    pub locked_gpui: Option<Version>,
}

/// Reads `dir/Cargo.toml` and works out how it depends on `gpui`.
pub fn detect(dir: &Path) -> anyhow::Result<Project> {
    let manifest = dir.join("Cargo.toml");
    let manifest_table = read_table(&manifest)?;
    let deps = manifest_table
        .get("dependencies")
        .and_then(|d| d.as_table());

    // The nearest workspace's `[workspace.dependencies]`, read on first use.
    let mut workspace: Option<Result<(toml::Table, PathBuf), String>> = None;
    for (key, dep) in deps.into_iter().flatten() {
        if is_workspace_inherited(dep) {
            // Cargo ignores `package` next to `workspace = true`: a rename
            // must be in the workspace entry.
            let found = workspace.get_or_insert_with(|| {
                workspace_dependencies(dir, &manifest_table).map_err(|e| format!("{e:#}"))
            });
            let ws_dep = match found {
                Ok((table, path)) => match table.get(key) {
                    Some(ws_dep) => ws_dep,
                    None if key == "gpui" => bail!(
                        "`{key}` uses `workspace = true` but is not in [workspace.dependencies] of {}",
                        path.display()
                    ),
                    None => continue,
                },
                Err(e) if key == "gpui" => bail!("{e}"),
                Err(_) => continue,
            };
            if is_gpui(key, ws_dep) {
                let gpui = parse_dep(ws_dep)
                    .with_context(|| format!("invalid workspace dependency `{key}`"))?;
                return Ok(project(dir, &manifest_table, gpui, key));
            }
        } else if is_gpui(key, dep) {
            let gpui = parse_dep(dep)
                .with_context(|| format!("invalid `{key}` dependency in {}", manifest.display()))?;
            return Ok(project(dir, &manifest_table, gpui, key));
        }
    }
    bail!(
        "no `gpui` dependency found in [dependencies] of {}",
        manifest.display()
    )
}

fn project(dir: &Path, manifest: &toml::Table, gpui: GpuiDep, key: &str) -> Project {
    let locked_gpui = lockfile(dir, manifest).and_then(|lock| locked_gpui(&lock, &gpui));
    Project {
        root: dir.to_path_buf(),
        gpui,
        gpui_key: key.to_string(),
        locked_gpui,
    }
}

/// The project's Cargo.lock: next to its manifest, or else at the root of
/// the workspace it belongs to. `None` if there is none.
fn lockfile(dir: &Path, manifest: &toml::Table) -> Option<PathBuf> {
    let own = dir.join("Cargo.lock");
    if own.is_file() {
        return Some(own);
    }
    let (_, workspace_manifest) = workspace_dependencies(dir, manifest).ok()?;
    let lock = workspace_manifest.parent()?.join("Cargo.lock");
    lock.is_file().then_some(lock)
}

/// The `gpui` version locked in `lock`. With several, the highest one the
/// requirement admits (or the highest overall for git and path
/// dependencies). `None` when the file can't be read or parsed, or has no
/// gpui: detection never fails over the lockfile.
fn locked_gpui(lock: &Path, dep: &GpuiDep) -> Option<Version> {
    let table: toml::Table = std::fs::read_to_string(lock).ok()?.parse().ok()?;
    table
        .get("package")?
        .as_array()?
        .iter()
        .filter(|p| p.get("name").and_then(|n| n.as_str()) == Some("gpui"))
        .filter_map(|p| Version::parse(p.get("version")?.as_str()?).ok())
        .filter(|v| match dep {
            GpuiDep::CratesIo(req) => req.matches(v),
            GpuiDep::Git { .. } | GpuiDep::Path(_) => true,
        })
        .max()
}

fn read_table(path: &Path) -> anyhow::Result<toml::Table> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("could not read Cargo.toml at {}", path.display()))?;
    text.parse::<toml::Table>()
        .with_context(|| format!("could not parse {}", path.display()))
}

/// Whether the dependency `key = dep` is the `gpui` crate: renamed to it
/// with `package = "gpui"`, or keyed `gpui` with no `package`.
fn is_gpui(key: &str, dep: &toml::Value) -> bool {
    match dep.get("package").and_then(|p| p.as_str()) {
        Some(package) => package == "gpui",
        None => key == "gpui",
    }
}

fn is_workspace_inherited(dep: &toml::Value) -> bool {
    dep.get("workspace").and_then(|w| w.as_bool()) == Some(true)
}

/// `[workspace.dependencies]` (empty if absent) of the nearest workspace
/// manifest, and that manifest's path: the project's own manifest if it
/// declares `[workspace]`, otherwise the closest ancestor's.
fn workspace_dependencies(dir: &Path, own: &toml::Table) -> anyhow::Result<(toml::Table, PathBuf)> {
    let deps = |table: &toml::Table| {
        let workspace = table.get("workspace")?.as_table()?;
        Some(
            workspace
                .get("dependencies")
                .and_then(|d| d.as_table())
                .cloned()
                .unwrap_or_default(),
        )
    };

    let own_path = dir.join("Cargo.toml");
    if let Some(found) = deps(own) {
        return Ok((found, own_path));
    }
    let start = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    for ancestor in start.ancestors().skip(1) {
        let candidate = ancestor.join("Cargo.toml");
        if !candidate.is_file() {
            continue;
        }
        if let Some(found) = deps(&read_table(&candidate)?) {
            return Ok((found, candidate));
        }
    }
    bail!(
        "a dependency uses `workspace = true` but no workspace Cargo.toml was found at or above {}",
        dir.display()
    )
}

fn parse_dep(dep: &toml::Value) -> anyhow::Result<GpuiDep> {
    if let Some(version) = dep.as_str() {
        return crates_io(version);
    }
    let table = dep
        .as_table()
        .ok_or_else(|| anyhow!("expected a version string or table"))?;
    let string = |name: &str| table.get(name).and_then(|v| v.as_str());
    if let Some(url) = string("git") {
        return Ok(GpuiDep::Git {
            url: url.to_string(),
            rev: string("rev").map(str::to_string),
        });
    }
    if let Some(path) = string("path") {
        return Ok(GpuiDep::Path(PathBuf::from(path)));
    }
    match string("version") {
        Some(version) => crates_io(version),
        None => bail!("no `version`, `git` or `path` specified"),
    }
}

fn crates_io(version: &str) -> anyhow::Result<GpuiDep> {
    let req = VersionReq::parse(version)
        .with_context(|| format!("invalid version requirement `{version}`"))?;
    Ok(GpuiDep::CratesIo(req))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(dir: &Path, name: &str, body: &str) {
        fs::write(dir.join(name), body).unwrap();
    }

    fn req(s: &str) -> GpuiDep {
        GpuiDep::CratesIo(VersionReq::parse(s).unwrap())
    }

    #[test]
    fn crates_io_string_version() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "Cargo.toml",
            "[package]\nname=\"a\"\n[dependencies]\ngpui = \"0.3.0\"\n",
        );
        let p = detect(d.path()).unwrap();
        assert_eq!(p.gpui, req("^0.3.0"));
        assert_eq!(p.root, d.path());
    }

    #[test]
    fn crates_io_table_version() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "Cargo.toml",
            "[dependencies]\ngpui = { version = \"0.3\", features = [\"x11\"] }\n",
        );
        assert_eq!(detect(d.path()).unwrap().gpui, req("^0.3"));
    }

    #[test]
    fn git_dependency() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "Cargo.toml",
            "[dependencies]\ngpui = { git = \"https://github.com/zed-industries/gpui\", rev = \"abc\" }\n",
        );
        assert_eq!(
            detect(d.path()).unwrap().gpui,
            GpuiDep::Git {
                url: "https://github.com/zed-industries/gpui".into(),
                rev: Some("abc".into())
            }
        );
    }

    #[test]
    fn git_dependency_with_branch_has_no_rev() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "Cargo.toml",
            "[dependencies]\ngpui = { git = \"https://example.com/g\", branch = \"main\" }\n",
        );
        assert_eq!(
            detect(d.path()).unwrap().gpui,
            GpuiDep::Git {
                url: "https://example.com/g".into(),
                rev: None
            }
        );
    }

    #[test]
    fn path_dependency() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "Cargo.toml",
            "[dependencies]\ngpui = { path = \"../gpui\" }\n",
        );
        assert_eq!(
            detect(d.path()).unwrap().gpui,
            GpuiDep::Path(PathBuf::from("../gpui"))
        );
    }

    #[test]
    fn workspace_inherited() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "Cargo.toml",
            "[workspace]\nmembers=[\"app\"]\n[workspace.dependencies]\ngpui = \"0.3.1\"\n",
        );
        let member = root.path().join("crates/app");
        fs::create_dir_all(&member).unwrap();
        write(
            &member,
            "Cargo.toml",
            "[dependencies]\ngpui.workspace = true\n",
        );
        let p = detect(&member).unwrap();
        assert_eq!(p.gpui, req("^0.3.1"));
        assert_eq!(p.root, member);
    }

    #[test]
    fn workspace_inherited_missing_from_workspace_errors() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "Cargo.toml",
            "[workspace]\nmembers=[\"app\"]\n",
        );
        let member = root.path().join("app");
        fs::create_dir_all(&member).unwrap();
        write(
            &member,
            "Cargo.toml",
            "[dependencies]\ngpui = { workspace = true }\n",
        );
        let err = detect(&member).unwrap_err().to_string();
        assert!(err.contains("workspace"), "{err}");
    }

    #[test]
    fn workspace_root_package_inherits_from_itself() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "Cargo.toml",
            "[package]\nname=\"app\"\n[dependencies]\ngpui = { workspace = true }\n\
             [workspace]\n[workspace.dependencies]\ngpui = \"0.3.4\"\n",
        );
        assert_eq!(detect(root.path()).unwrap().gpui, req("^0.3.4"));
    }

    /// A workspace whose `[workspace.dependencies]` is `ws_deps`, with one
    /// member whose `[dependencies]` is `member_deps`; returns (root, member).
    fn workspace(ws_deps: &str, member_deps: &str) -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "Cargo.toml",
            &format!("[workspace]\nmembers=[\"app\"]\n[workspace.dependencies]\n{ws_deps}"),
        );
        let member = root.path().join("app");
        fs::create_dir_all(&member).unwrap();
        write(
            &member,
            "Cargo.toml",
            &format!("[package]\nname=\"app\"\n[dependencies]\n{member_deps}"),
        );
        (root, member)
    }

    #[test]
    fn renamed_in_workspace_and_inherited() {
        // The form Cargo accepts: the rename lives in the workspace root.
        let (_root, member) = workspace(
            "serde = \"1\"\nmy_gpui = { version = \"0.3.2\", package = \"gpui\" }\n",
            "serde.workspace = true\nmy_gpui.workspace = true\n",
        );
        let p = detect(&member).unwrap();
        assert_eq!(p.gpui, req("^0.3.2"));
        assert_eq!(p.gpui_key, "my_gpui");

        let (_root, member) = workspace(
            "my-gpui = { git = \"https://example.com/g\", package = \"gpui\" }\n",
            "my-gpui = { workspace = true, features = [\"x\"] }\n",
        );
        let p = detect(&member).unwrap();
        assert_eq!(p.gpui_key, "my-gpui");
        assert!(matches!(p.gpui, GpuiDep::Git { .. }), "{:?}", p.gpui);
    }

    #[test]
    fn member_level_package_on_inherited_dep_is_not_relied_on() {
        // Cargo ignores `package` next to `workspace = true`; only the
        // workspace entry decides what crate it is.
        let (_root, member) = workspace(
            "my_gpui = { version = \"0.3.2\", package = \"not-gpui\" }\n",
            "my_gpui = { package = \"gpui\", workspace = true }\n",
        );
        let err = format!("{:#}", detect(&member).unwrap_err());
        assert!(err.contains("no `gpui` dependency"), "{err}");
    }

    #[test]
    fn inherited_gpui_key_renamed_to_other_crate_is_not_gpui() {
        let (_root, member) = workspace(
            "gpui = { version = \"1\", package = \"something-else\" }\n",
            "gpui.workspace = true\n",
        );
        let err = format!("{:#}", detect(&member).unwrap_err());
        assert!(err.contains("no `gpui` dependency"), "{err}");
    }

    #[test]
    fn unrelated_inherited_dep_without_workspace_is_ignored() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "Cargo.toml",
            "[dependencies]\nserde.workspace = true\ngpui = \"0.3\"\n",
        );
        assert_eq!(detect(d.path()).unwrap().gpui, req("^0.3"));
    }

    fn lock(dir: &Path, gpui_versions: &[&str]) {
        let mut text = String::from("version = 4\n");
        for v in gpui_versions {
            text += &format!("\n[[package]]\nname = \"gpui\"\nversion = \"{v}\"\n");
        }
        text += "\n[[package]]\nname = \"serde\"\nversion = \"1.0.200\"\n";
        write(dir, "Cargo.lock", &text);
    }

    #[test]
    fn locked_gpui_is_read_next_to_the_manifest() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[dependencies]\ngpui = \">=0.3\"\n");
        assert_eq!(detect(d.path()).unwrap().locked_gpui, None);
        lock(d.path(), &["0.3.1"]);
        assert_eq!(
            detect(d.path()).unwrap().locked_gpui,
            Some(Version::new(0, 3, 1))
        );
        // Several gpui: the highest the requirement admits.
        write(d.path(), "Cargo.toml", "[dependencies]\ngpui = \"0.2\"\n");
        lock(d.path(), &["0.2.4", "0.3.1"]);
        assert_eq!(
            detect(d.path()).unwrap().locked_gpui,
            Some(Version::new(0, 2, 4))
        );
    }

    #[test]
    fn locked_gpui_is_read_at_the_workspace_root() {
        let (root, member) = workspace("gpui = \"0.3\"\n", "gpui.workspace = true\n");
        lock(root.path(), &["0.3.7"]);
        assert_eq!(
            detect(&member).unwrap().locked_gpui,
            Some(Version::new(0, 3, 7))
        );
        // A member that doesn't inherit gpui is still in the workspace.
        write(
            &member,
            "Cargo.toml",
            "[package]\nname=\"app\"\n[dependencies]\ngpui = \"0.3\"\n",
        );
        assert_eq!(
            detect(&member).unwrap().locked_gpui,
            Some(Version::new(0, 3, 7))
        );
    }

    #[test]
    fn unreadable_lockfile_is_ignored() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[dependencies]\ngpui = \"0.3\"\n");
        for junk in [
            "not = = toml",
            "[[package]]\nname = \"gpui\"\nversion = \"x\"\n",
        ] {
            write(d.path(), "Cargo.lock", junk);
            let p = detect(d.path()).unwrap();
            assert_eq!(p.locked_gpui, None);
            assert_eq!(p.gpui, req("^0.3"));
        }
    }

    #[test]
    fn renamed_dependency() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "Cargo.toml",
            "[dependencies]\nmy_gpui = { package = \"gpui\", version = \"0.3\" }\n",
        );
        let p = detect(d.path()).unwrap();
        assert_eq!(p.gpui, req("^0.3"));
        assert_eq!(p.gpui_key, "my_gpui");
    }

    #[test]
    fn plain_dependency_key_is_gpui() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[dependencies]\ngpui = \"0.3\"\n");
        assert_eq!(detect(d.path()).unwrap().gpui_key, "gpui");
    }

    #[test]
    fn no_cargo_toml_errors() {
        let d = tempfile::tempdir().unwrap();
        let err = detect(d.path()).unwrap_err().to_string();
        assert!(err.contains("Cargo.toml"), "{err}");
        assert!(err.contains(&d.path().display().to_string()), "{err}");
    }

    #[test]
    fn no_gpui_dependency_errors() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[dependencies]\nserde = \"1\"\n");
        let err = detect(d.path()).unwrap_err().to_string();
        assert!(err.contains("gpui"), "{err}");
    }
}
