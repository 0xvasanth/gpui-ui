mod codegen;
mod generate;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use cli::consts::DEFAULT_REGISTRY_URL;
use cli::schema::Releases;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the repo root")
        .to_path_buf()
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("registry") => {
            let check = match args.get(1).map(String::as_str) {
                None => false,
                Some("--check") => true,
                Some(other) => bail!("unknown flag `{other}`"),
            };
            registry(&repo_root(), check)
        }
        Some("release-check") if args.len() == 1 => release_check(&repo_root()),
        Some("--help" | "-h" | "help") => {
            print!("{USAGE}");
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  registry [--check]  Regenerate the files built from crates/registry/items:
                      registry.json, crates/registry/src/components/mod.rs,
                      crates/registry/src/init.rs and
                      crates/gallery/src/pages/mod.rs
                      (--check: fail if any is out of date instead).
  release-check       Fail, listing every reason, unless a release can be
                      published: DEFAULT_REGISTRY_URL must not be the
                      OWNER/REPO placeholder and releases.json must list at
                      least one release. Not part of CI; run it from the
                      release workflow.
";

/// Why the repo at `root` is not ready to publish a release, given the
/// CLI's default registry URL. Empty when it is ready.
fn release_problems(root: &Path, default_registry: &str) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    if default_registry.contains("OWNER/REPO") {
        problems.push(format!(
            "DEFAULT_REGISTRY_URL in crates/cli/src/consts.rs is still the placeholder `{default_registry}`; set the real registry URL"
        ));
    }
    let path = root.join("releases.json");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let releases: Releases =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    if releases.releases.is_empty() {
        problems
            .push("releases.json lists no releases; add the release being published".to_string());
    }
    Ok(problems)
}

/// `cargo xtask release-check`: fails, listing every reason, unless the
/// repo is ready to publish a release.
fn release_check(root: &Path) -> Result<()> {
    let problems = release_problems(root, DEFAULT_REGISTRY_URL)?;
    if !problems.is_empty() {
        let list: Vec<String> = problems.iter().map(|p| format!("  - {p}")).collect();
        bail!("not ready to release:\n{}", list.join("\n"));
    }
    println!("ready to release");
    Ok(())
}

fn registry(root: &Path, check: bool) -> Result<()> {
    let files = codegen::generated_files(root)?;
    if check {
        let stale = codegen::stale(root, &files);
        if !stale.is_empty() {
            bail!(
                "out of date (run `cargo xtask registry`):\n  {}",
                stale.join("\n  ")
            );
        }
        println!("{} generated files are up to date", files.len());
    } else {
        codegen::write_all(root, &files)?;
        for (path, _) in &files {
            println!("wrote {path}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::release_problems;

    fn repo_with_releases(releases_json: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("releases.json"), releases_json).unwrap();
        dir
    }

    const ONE_RELEASE: &str =
        r#"{"schema": 1, "releases": [{"tag": "v0.1.0", "version": "0.1.0", "gpui": "0.3.0"}]}"#;

    #[test]
    fn release_check_flags_placeholder_registry_url() {
        let dir = repo_with_releases(ONE_RELEASE);
        let problems =
            release_problems(dir.path(), "https://raw.githubusercontent.com/OWNER/REPO").unwrap();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("DEFAULT_REGISTRY_URL") && problems[0].contains("OWNER/REPO"),
            "{problems:?}"
        );
    }

    #[test]
    fn release_check_flags_empty_releases() {
        let dir = repo_with_releases(r#"{"schema": 1, "releases": []}"#);
        let problems =
            release_problems(dir.path(), "https://raw.githubusercontent.com/acme/ui").unwrap();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("releases.json") && problems[0].contains("no releases"),
            "{problems:?}"
        );
    }

    #[test]
    fn release_check_lists_every_problem_and_passes_when_ready() {
        let dir = repo_with_releases(r#"{"schema": 1, "releases": []}"#);
        let problems =
            release_problems(dir.path(), "https://raw.githubusercontent.com/OWNER/REPO").unwrap();
        assert_eq!(problems.len(), 2, "{problems:?}");

        let dir = repo_with_releases(ONE_RELEASE);
        let problems =
            release_problems(dir.path(), "https://raw.githubusercontent.com/acme/ui").unwrap();
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn release_check_reports_unreadable_releases_json() {
        let dir = tempfile::tempdir().unwrap();
        let err = release_problems(dir.path(), "https://x/acme/ui").unwrap_err();
        assert!(format!("{err:#}").contains("releases.json"), "{err:#}");
    }

    /// Workspace crates (lockfile packages without a `source`) must all use
    /// the same major of `toml`, so manifests are parsed one way everywhere.
    #[test]
    fn workspace_crates_share_one_toml_major() {
        let lock = std::fs::read_to_string(super::repo_root().join("Cargo.lock")).unwrap();
        let lock: toml::Table = lock.parse().unwrap();
        let mut majors = BTreeSet::new();
        for package in lock["package"].as_array().unwrap() {
            if package.get("source").is_some() {
                continue;
            }
            let deps = package.get("dependencies").and_then(|d| d.as_array());
            for dep in deps.into_iter().flatten() {
                let dep = dep.as_str().unwrap();
                if dep == "toml" || dep.starts_with("toml ") {
                    let name = package["name"].as_str().unwrap();
                    // `toml 0.9.12+spec-1.1.0` -> `0.9`; a bare `toml` means
                    // only one version is locked, so it can't disagree.
                    let version = dep.strip_prefix("toml ").unwrap_or("only");
                    let major: Vec<&str> = version.split('.').take(2).collect();
                    majors.insert((major.join("."), name.to_string()));
                }
            }
        }
        let distinct: BTreeSet<&str> = majors.iter().map(|(m, _)| m.as_str()).collect();
        assert!(
            distinct.len() <= 1,
            "workspace crates use several toml majors: {majors:?}"
        );
    }
}
