use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow};

use super::{Report, ensure_contained, relative};
use crate::config::Config;
use crate::modfile::{self, Inserted};
use crate::resolve::resolve;
use crate::rewrite::rewrite;
use crate::source::{Source, source_for};

/// Copies `items` (and their registry deps) into the project's ui dir.
pub fn run(dir: &Path, items: &[String], overwrite: bool) -> anyhow::Result<Report> {
    let config = Config::load(dir)?;
    run_with(
        dir,
        &config,
        source_for(&config.registry).as_ref(),
        items,
        overwrite,
    )
}

/// [`run`] with an explicit config and source.
///
/// Every file is fetched and rewritten before anything touches the disk, so a
/// failed fetch leaves the project untouched.
pub fn run_with(
    dir: &Path,
    config: &Config,
    source: &dyn Source,
    items: &[String],
    overwrite: bool,
) -> anyhow::Result<Report> {
    ensure_contained(&config.path, "configured `path`")?;
    let registry = source.registry(&config.registry_version)?;
    let resolved = resolve(&registry, items)?;
    let ui_dir = dir.join(&config.path);

    // Registry data may be remote: never let a target escape the ui dir.
    for item in &resolved {
        for file in &item.files {
            ensure_contained(
                Path::new(&file.target),
                &format!("target of registry item `{}`", item.name),
            )?;
        }
    }

    // Fetch + rewrite everything in memory first.
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    for item in &resolved {
        for file in &item.files {
            let text = source
                .file(&config.registry_version, &file.source)
                .with_context(|| format!("fetching `{}` for `{}`", file.source, item.name))?;
            let text = rewrite(&text, &config.module)
                .with_context(|| format!("rewriting `{}`", file.source))?;
            files.push((ui_dir.join(&file.target), text));
        }
    }

    let mut report = Report::default();
    for (path, text) in files {
        if path.exists() && !overwrite {
            report.skipped.push(relative(dir, &path));
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        report.written.push(relative(dir, &path));
    }

    // Update mod.rs once for everything.
    let modrs_path = ui_dir.join("mod.rs");
    let existed = modrs_path.exists();
    let original = if existed {
        std::fs::read_to_string(&modrs_path)
            .with_context(|| format!("reading {}", modrs_path.display()))?
    } else {
        modfile::generate()
    };
    let mut text = original.clone();
    let mut manual = Vec::new();
    for item in &resolved {
        for file in &item.files {
            let module = Path::new(&file.target)
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| anyhow!("invalid target `{}` in `{}`", file.target, item.name))?;
            match modfile::insert(&text, module, item.init.as_deref()) {
                Inserted::Updated(updated) => text = updated,
                Inserted::Unchanged => {}
                Inserted::NoMarkers { lines } => manual.extend(lines),
            }
        }
    }
    if !existed || text != original {
        std::fs::create_dir_all(&ui_dir)
            .with_context(|| format!("creating {}", ui_dir.display()))?;
        std::fs::write(&modrs_path, &text)
            .with_context(|| format!("writing {}", modrs_path.display()))?;
        report.written.push(relative(dir, &modrs_path));
    }
    let modrs_rel = relative(dir, &modrs_path);
    for line in manual {
        report
            .manual_steps
            .push(format!("Add `{line}` to {}", modrs_rel.display()));
    }

    for item in &resolved {
        for dep in &item.crate_deps {
            if !report.crate_deps.contains(dep) {
                report.crate_deps.push(dep.clone());
            }
        }
    }
    Ok(report)
}
