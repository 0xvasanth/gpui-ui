use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use similar::TextDiff;

use super::{ensure_contained, relative};
use crate::config::Config;
use crate::rewrite::rewrite;
use crate::schema::RegistryItem;
use crate::source::{Source, source_for};

/// How one installed file differs from upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    /// Registry item the file belongs to.
    pub item: String,
    /// Path relative to the project root.
    pub path: PathBuf,
    /// Unified diff (`a/` = upstream, `b/` = yours); empty when identical.
    pub unified: String,
}

/// Diffs installed files against upstream at `against` (default: the
/// configured registry version). Read-only.
pub fn run(dir: &Path, item: Option<&str>, against: Option<&str>) -> anyhow::Result<Vec<FileDiff>> {
    let config = Config::load(dir)?;
    run_with(
        dir,
        &config,
        source_for(&config.registry).as_ref(),
        item,
        against,
    )
}

/// [`run`] with an explicit config and source.
pub fn run_with(
    dir: &Path,
    config: &Config,
    source: &dyn Source,
    item: Option<&str>,
    against: Option<&str>,
) -> anyhow::Result<Vec<FileDiff>> {
    ensure_contained(&config.path, "configured `path`")?;
    let tag = against.unwrap_or(&config.registry_version);
    let registry = source.registry(tag)?;

    let items: Vec<&RegistryItem> = match item {
        Some(name) => {
            let Some(found) = registry.items.iter().find(|i| i.name == name) else {
                let available: Vec<&str> = registry.items.iter().map(|i| i.name.as_str()).collect();
                bail!("unknown item `{name}`. Available: {}", available.join(", "));
            };
            vec![found]
        }
        None => registry.items.iter().collect(),
    };

    // Registry data may be remote: never let a target escape the ui dir.
    for it in &items {
        for file in &it.files {
            ensure_contained(
                Path::new(&file.target),
                &format!("target of registry item `{}`", it.name),
            )?;
        }
    }

    let ui_dir = dir.join(&config.path);
    let mut diffs = Vec::new();
    for it in items {
        for file in &it.files {
            let local_path = ui_dir.join(&file.target);
            let local = match std::fs::read_to_string(&local_path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => {
                    return Err(e).with_context(|| format!("reading {}", local_path.display()));
                }
            };
            let upstream = source
                .file(tag, &file.source)
                .with_context(|| format!("fetching `{}` for `{}`", file.source, it.name))?;
            let upstream = rewrite(&upstream, &config.module)
                .with_context(|| format!("rewriting `{}`", file.source))?;
            let path = relative(dir, &local_path);
            let unified = unified(&upstream, &local, &path);
            diffs.push(FileDiff {
                item: it.name.clone(),
                path,
                unified,
            });
        }
    }
    Ok(diffs)
}

fn unified(upstream: &str, local: &str, path: &Path) -> String {
    if upstream == local {
        return String::new();
    }
    let p = path.display().to_string();
    TextDiff::from_lines(upstream, local)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{p}"), &format!("b/{p}"))
        .to_string()
}
