use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow, bail};
use semver::VersionReq;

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
}

/// Reads `dir/Cargo.toml` and works out how it depends on `gpui`.
pub fn detect(dir: &Path) -> anyhow::Result<Project> {
    let manifest = dir.join("Cargo.toml");
    let manifest_table = read_table(&manifest)?;
    let (key, dep) = find_gpui(&manifest_table).ok_or_else(|| {
        anyhow!(
            "no `gpui` dependency found in [dependencies] of {}",
            manifest.display()
        )
    })?;

    let gpui = if is_workspace_inherited(dep) {
        let ws_dep = workspace_dependency(dir, &manifest_table, key)?;
        parse_dep(&ws_dep).with_context(|| format!("invalid workspace dependency `{key}`"))?
    } else {
        parse_dep(dep)
            .with_context(|| format!("invalid `{key}` dependency in {}", manifest.display()))?
    };

    Ok(Project {
        root: dir.to_path_buf(),
        gpui,
        gpui_key: key.to_string(),
    })
}

fn read_table(path: &Path) -> anyhow::Result<toml::Table> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("could not read Cargo.toml at {}", path.display()))?;
    text.parse::<toml::Table>()
        .with_context(|| format!("could not parse {}", path.display()))
}

/// Finds the entry in `[dependencies]` keyed `gpui` or renamed via `package = "gpui"`.
fn find_gpui(manifest: &toml::Table) -> Option<(&str, &toml::Value)> {
    let deps = manifest.get("dependencies")?.as_table()?;
    deps.iter()
        .find(|(key, value)| {
            *key == "gpui" || value.get("package").and_then(|p| p.as_str()) == Some("gpui")
        })
        .map(|(key, value)| (key.as_str(), value))
}

fn is_workspace_inherited(dep: &toml::Value) -> bool {
    dep.get("workspace").and_then(|w| w.as_bool()) == Some(true)
}

/// Looks `key` up in `[workspace.dependencies]` of the nearest workspace manifest: the
/// project's own manifest if it declares `[workspace]`, otherwise the closest ancestor's.
fn workspace_dependency(dir: &Path, own: &toml::Table, key: &str) -> anyhow::Result<toml::Value> {
    let lookup = |table: &toml::Table, manifest: &Path| {
        let workspace = table.get("workspace")?.as_table()?;
        Some(
            workspace
                .get("dependencies")
                .and_then(|d| d.get(key))
                .cloned()
                .ok_or_else(|| {
                    anyhow!(
                        "`{key}` uses `workspace = true` but is not in [workspace.dependencies] of {}",
                        manifest.display()
                    )
                }),
        )
    };

    if let Some(found) = lookup(own, &dir.join("Cargo.toml")) {
        return found;
    }
    let start = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    for ancestor in start.ancestors().skip(1) {
        let candidate = ancestor.join("Cargo.toml");
        if !candidate.is_file() {
            continue;
        }
        if let Some(found) = lookup(&read_table(&candidate)?, &candidate) {
            return found;
        }
    }
    bail!(
        "`{key}` uses `workspace = true` but no workspace Cargo.toml was found at or above {}",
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

    #[test]
    fn renamed_and_workspace_inherited() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "Cargo.toml",
            "[workspace]\nmembers=[\"app\"]\n[workspace.dependencies]\n\
             my_gpui = { package = \"gpui\", version = \"0.3.2\" }\n",
        );
        let member = root.path().join("app");
        fs::create_dir_all(&member).unwrap();
        write(
            &member,
            "Cargo.toml",
            "[dependencies]\nmy_gpui = { package = \"gpui\", workspace = true }\n",
        );
        let p = detect(&member).unwrap();
        assert_eq!(p.gpui, req("^0.3.2"));
        assert_eq!(p.gpui_key, "my_gpui");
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
