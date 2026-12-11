//! The CLI's subcommands. Each returns a [`Report`] for `main` to print.

pub mod add;
pub mod diff;
pub mod init;
pub mod list;

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, bail};

use crate::rewrite::rewrite;
use crate::schema::{CrateDep, RegistryItem};
use crate::source::Source;
use crate::strip::strip_test_items;

/// What a command did and what the user still has to do.
/// Paths are relative to the project root where possible.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub written: Vec<PathBuf>,
    pub skipped: Vec<PathBuf>,
    pub warnings: Vec<String>,
    pub manual_steps: Vec<String>,
    pub crate_deps: Vec<CrateDep>,
}

/// `path` relative to `root`, or `path` unchanged if it isn't under `root`.
pub(crate) fn relative(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

/// Fails unless `path` is a non-empty relative path made only of normal
/// components (no root, prefix, `.` or `..`), so joining it onto a directory
/// can never leave that directory.
pub(crate) fn ensure_contained(path: &Path, what: &str) -> anyhow::Result<()> {
    let ok = path.components().next().is_some()
        && path.components().all(|c| matches!(c, Component::Normal(_)));
    if !ok {
        bail!(
            "{what} `{}` must be a relative path inside the project (no absolute paths or `..`)",
            path.display()
        );
    }
    Ok(())
}

/// Registry data may be remote: fails if any item's file target could escape
/// the ui dir. Shared by every command that maps targets onto disk.
pub(crate) fn ensure_targets_contained<'a>(
    items: impl IntoIterator<Item = &'a RegistryItem>,
) -> anyhow::Result<()> {
    for item in items {
        for file in &item.files {
            ensure_contained(
                Path::new(&file.target),
                &format!("target of registry item `{}`", item.name),
            )?;
        }
    }
    Ok(())
}

/// Fetches `source_path` at `tag`, drops its `#[cfg(test)]` items and applies
/// the module-path rewrite. `add` and `diff` both go through here so a fresh
/// copy always diffs clean.
pub(crate) fn fetch_rewritten(
    source: &dyn Source,
    tag: &str,
    source_path: &str,
    module: &str,
    item_name: &str,
) -> anyhow::Result<String> {
    let text = source
        .file(tag, source_path)
        .with_context(|| format!("fetching `{source_path}` for `{item_name}`"))?;
    let text =
        strip_test_items(&text).with_context(|| format!("removing tests from `{source_path}`"))?;
    rewrite(&text, module).with_context(|| format!("rewriting `{source_path}`"))
}
