//! The per-project config file (`ui.toml`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::consts::{CONFIG_FILE, TOOL_NAME};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub registry: String,
    pub registry_version: String,
    /// Directory (relative to the project root) holding installed components.
    pub path: PathBuf,
    pub module: String,
    /// Whether `registry_version` was chosen by hand against the matching
    /// rule: `--nearest`, or a `--registry-version` that doesn't match the
    /// gpui dependency or isn't listed in releases.json. A pinned release is
    /// kept on re-runs without a gpui compatibility check; an explicitly
    /// chosen release that matches is stored unpinned.
    /// Configs written before this field existed count as unpinned.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

impl Config {
    pub fn load(root: &Path) -> Result<Config> {
        let file = root.join(CONFIG_FILE);
        let text = match std::fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => anyhow::bail!(
                "no {CONFIG_FILE} found in {}; run `{TOOL_NAME} init` first",
                root.display()
            ),
            Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
        };
        toml::from_str(&text).with_context(|| format!("parsing {}", file.display()))
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        let file = root.join(CONFIG_FILE);
        let text = toml::to_string_pretty(self).context("serializing config")?;
        std::fs::write(&file, text).with_context(|| format!("writing {}", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Config {
        Config {
            registry: "https://example.com/o/r".into(),
            registry_version: "0.1.0".into(),
            path: "src/ui".into(),
            module: "ui".into(),
            pinned: false,
        }
    }

    #[test]
    fn config_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let c = sample();
        c.save(dir.path()).unwrap();
        assert!(dir.path().join(crate::consts::CONFIG_FILE).exists());
        assert_eq!(Config::load(dir.path()).unwrap(), c);
    }

    #[test]
    fn pinned_is_written_only_when_set_and_defaults_to_false() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(crate::consts::CONFIG_FILE);
        sample().save(dir.path()).unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("pinned"));

        let pinned = Config {
            pinned: true,
            ..sample()
        };
        pinned.save(dir.path()).unwrap();
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("pinned = true")
        );
        assert_eq!(Config::load(dir.path()).unwrap(), pinned);

        // A config from before the field existed.
        std::fs::write(
            &file,
            "registry = \"r\"\nregistry_version = \"v\"\npath = \"src/ui\"\nmodule = \"crate::ui\"\n",
        )
        .unwrap();
        assert!(!Config::load(dir.path()).unwrap().pinned);
    }

    #[test]
    fn config_missing_says_run_init() {
        let dir = tempfile::tempdir().unwrap();
        let err = Config::load(dir.path()).unwrap_err();
        assert!(format!("{err:#}").contains("ui init"), "{err:#}");
    }

    #[test]
    fn config_invalid_toml_names_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(crate::consts::CONFIG_FILE), "registry = [").unwrap();
        let err = Config::load(dir.path()).unwrap_err();
        assert!(
            format!("{err:#}").contains(crate::consts::CONFIG_FILE),
            "{err:#}"
        );
    }
}
