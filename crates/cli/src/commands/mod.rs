//! The CLI's subcommands. Each returns a [`Report`] for `main` to print.

pub mod add;
pub mod diff;
pub mod init;
pub mod list;

use std::path::{Component, Path, PathBuf};

use anyhow::bail;

use crate::schema::CrateDep;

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
