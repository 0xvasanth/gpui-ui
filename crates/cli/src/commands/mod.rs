//! The CLI's subcommands. Each returns a [`Report`] for `main` to print.

pub mod add;
pub mod init;
pub mod list;

use std::path::{Path, PathBuf};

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
