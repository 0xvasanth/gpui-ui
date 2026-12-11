mod generate;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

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
        _ => bail!("usage: cargo xtask registry [--check]"),
    }
}

fn registry(root: &Path, check: bool) -> Result<()> {
    let registry = generate::generate(root)?;
    let mut json = serde_json::to_string_pretty(&registry)?;
    json.push('\n');
    let path = root.join("registry.json");
    if check {
        let on_disk = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        if on_disk != json {
            bail!("registry.json is out of date; run `cargo xtask registry`");
        }
        println!("registry.json is up to date");
    } else {
        std::fs::write(&path, json).with_context(|| format!("writing {}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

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
