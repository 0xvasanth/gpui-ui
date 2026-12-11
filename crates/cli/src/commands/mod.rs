//! The CLI's subcommands. Each returns a [`Report`] for `main` to print.

pub mod add;
pub mod diff;
pub mod init;
pub mod list;

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, bail};

use crate::rewrite::rewrite;
use crate::schema::CrateDep;
use crate::source::Source;
use crate::strip::strip_test_items;

/// What a command did and what the user still has to do.
/// Paths are relative to the project root where possible.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub written: Vec<PathBuf>,
    /// Existing files of items the user asked for, left alone (no --overwrite).
    pub skipped: Vec<PathBuf>,
    /// Existing files of dependencies the user didn't name. Never replaced,
    /// even with --overwrite, since they may hold the user's customizations.
    pub installed: Vec<PathBuf>,
    /// The command that replaces a skipped file, when plain `--overwrite`
    /// isn't it (`init` has no such flag; its theme is replaced through
    /// `add theme --overwrite`).
    pub replace_with: Option<String>,
    pub warnings: Vec<String>,
    pub manual_steps: Vec<String>,
    pub crate_deps: Vec<CrateDep>,
}

/// `path` relative to `root`, or `path` unchanged if it isn't under `root`.
pub(crate) fn relative(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

/// Fails unless `path` is a relative path naming something below the
/// directory it is joined onto: `.` components are fine, but `..`, a root or
/// a drive prefix could leave that directory, so they are rejected.
pub(crate) fn ensure_contained(path: &Path, what: &str) -> anyhow::Result<()> {
    let shown = path.display();
    let mut named = false;
    for component in path.components() {
        match component {
            Component::Normal(_) => named = true,
            Component::CurDir => {}
            Component::ParentDir => {
                bail!("{what} `{shown}` must stay inside the project, but contains `..`")
            }
            Component::RootDir | Component::Prefix(_) => {
                bail!("{what} `{shown}` must be relative to the project root, not an absolute path")
            }
        }
    }
    if !named {
        bail!("{what} `{shown}` must name a directory inside the project");
    }
    Ok(())
}

/// `path` without `.` components (`./src/./ui` -> `src/ui`).
pub(crate) fn normalize(path: &Path) -> PathBuf {
    path.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect()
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
