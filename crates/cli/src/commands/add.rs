use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow};

use super::{Report, ensure_contained, fetch_rewritten, relative};
use crate::config::Config;
use crate::modfile::{self, Inserted};
use crate::resolve::resolve;
use crate::source::{Source, source_for};
use crate::validate::validate_registry;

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
/// `overwrite` only applies to the items in `items`: files of dependencies
/// pulled in along the way are never replaced once they exist.
///
/// Every file is fetched and rewritten, and the new `mod.rs` worked out,
/// before anything touches the disk, so a failed fetch or an unreadable
/// `mod.rs` leaves the project untouched.
pub fn run_with(
    dir: &Path,
    config: &Config,
    source: &dyn Source,
    items: &[String],
    overwrite: bool,
) -> anyhow::Result<Report> {
    ensure_contained(&config.path, "configured `path`")?;
    let registry = source.registry(&config.registry_version)?;
    validate_registry(&registry)?;
    let resolved = resolve(&registry, items)?;
    let ui_dir = dir.join(&config.path);

    // Fetch + rewrite everything in memory first.
    // (path, text, whether the user named the item)
    let mut files: Vec<(PathBuf, String, bool)> = Vec::new();
    for item in &resolved {
        for file in &item.files {
            let text = fetch_rewritten(
                source,
                &config.registry_version,
                &file.source,
                &config.module,
                &item.name,
            )?;
            let named = items.contains(&item.name);
            files.push((ui_dir.join(&file.target), text, named));
        }
    }

    // Work out mod.rs (once for everything) before writing, so an
    // unreadable mod.rs leaves the project untouched too.
    let modrs_path = ui_dir.join("mod.rs");
    let existed = modrs_path.exists();
    let original = if existed {
        std::fs::read_to_string(&modrs_path)
            .with_context(|| format!("reading {}", modrs_path.display()))?
    } else {
        modfile::generate()
    };
    let mut modrs_text = original.clone();
    let mut manual = Vec::new();
    for item in &resolved {
        // A `pub mod` line per file, the init call once per item.
        let modules = item
            .files
            .iter()
            .map(|file| {
                Path::new(&file.target)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| anyhow!("invalid target `{}` in `{}`", file.target, item.name))
            })
            .collect::<anyhow::Result<Vec<&str>>>()?;
        match modfile::insert_item(&modrs_text, &modules, item.init.as_deref()) {
            Inserted::Updated {
                text: updated,
                manual: missing,
            } => {
                modrs_text = updated;
                manual.extend(missing);
            }
            Inserted::Unchanged => {}
            Inserted::NoMarkers { lines } => manual.extend(lines),
        }
    }

    let mut report = Report::default();
    for (path, text, named) in files {
        if path.exists() {
            if !named {
                report.installed.push(relative(dir, &path));
                continue;
            }
            if !overwrite {
                report.skipped.push(relative(dir, &path));
                continue;
            }
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        report.written.push(relative(dir, &path));
    }

    if !existed || modrs_text != original {
        std::fs::create_dir_all(&ui_dir)
            .with_context(|| format!("creating {}", ui_dir.display()))?;
        std::fs::write(&modrs_path, &modrs_text)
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
