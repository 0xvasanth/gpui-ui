use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

use super::{Report, add, ensure_contained, normalize, relative};
use crate::config::Config;
use crate::consts::{CONFIG_FILE, DEFAULT_PATH, DEFAULT_REGISTRY_URL, TOOL_NAME};
use crate::output::shell_word;
use crate::project::{GpuiDep, detect};
use crate::schema::Releases;
use crate::source::{Source, source_for};
use crate::validate::is_ident;
use crate::version::{Pick, is_acceptable, pick_release};

/// The registry item `init` installs.
const THEME: &str = "theme";

/// `init`'s optional flags.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// `--module`: checked against the path; derived from it when `None`.
    pub module: Option<&'a str>,
    /// `--registry-version`: use this tag instead of picking one.
    pub registry_version: Option<&'a str>,
    /// `--force`: overwrite an existing ui.toml with different settings.
    pub force: bool,
    /// `--nearest`: use the nearest release when none matches the gpui
    /// dependency.
    pub nearest: bool,
}

/// Sets a GPUI project up: writes the config, `mod.rs` and the theme.
pub fn run(
    dir: &Path,
    registry: &str,
    path: &Path,
    options: &Options<'_>,
) -> anyhow::Result<Report> {
    run_with(dir, registry, source_for(registry).as_ref(), path, options)
}

/// [`run`] with an explicit source.
pub fn run_with(
    dir: &Path,
    registry: &str,
    source: &dyn Source,
    path: &Path,
    options: &Options<'_>,
) -> anyhow::Result<Report> {
    let Options {
        module,
        registry_version,
        force,
        nearest,
    } = *options;
    let (path, module) = locate(path, module)?;
    let project = detect(dir)?;
    ensure_no_module_file(&project.root, &path)?;
    let mut warnings = Vec::new();

    let config_file = project.root.join(CONFIG_FILE);
    // `Some(config)` when ui.toml exists and parses. An unreadable or
    // malformed one is reported as such, not as "different settings";
    // --force replaces it.
    let existing = if config_file.exists() {
        match Config::load(&project.root) {
            Ok(current) => Some(current),
            Err(_) if force => None,
            Err(e) => bail!(
                "{e:#}\n{} exists but could not be read; fix it, or pass --force to replace it",
                config_file.display()
            ),
        }
    } else {
        None
    };

    let tag = match registry_version {
        // An explicit tag wins; just make sure it exists.
        Some(explicit) => {
            source
                .registry(explicit)
                .with_context(|| format!("registry version `{explicit}` is not available"))?;
            explicit.to_string()
        }
        None => {
            let releases = source.releases()?;
            let picked = pick_tag(&releases, &project.gpui, nearest, &mut warnings)?;
            let mut config = Config {
                registry: registry.to_string(),
                registry_version: picked.clone(),
                path: path.clone(),
                module: module.clone(),
            };
            match &existing {
                // Same settings apart from the release: a newer release came
                // out since the last run. Keep the stored one while it still
                // suits the project; switching is an explicit choice.
                Some(current) if !force && current.registry_version != picked => {
                    config.registry_version = current.registry_version.clone();
                    if config != *current {
                        picked
                    } else if is_acceptable(&releases, &project.gpui, &current.registry_version) {
                        warnings.push(format!(
                            "a newer release {picked} is available; run `{}` to switch",
                            switch_command(&config, &picked)
                        ));
                        current.registry_version.clone()
                    } else {
                        bail!(
                            "{} uses registry release {}, which is no longer published or no longer matches your gpui dependency; the matching release is {picked}. Run `{}` to switch",
                            config_file.display(),
                            current.registry_version,
                            switch_command(&config, &picked)
                        );
                    }
                }
                _ => picked,
            }
        }
    };

    let config = Config {
        registry: registry.to_string(),
        registry_version: tag,
        path: path.clone(),
        module: module.clone(),
    };
    let save_config = match &existing {
        Some(current) if *current == config => false,
        Some(_) if !force => bail!(
            "{} already exists with different settings; re-run `{TOOL_NAME} init` with the same flags, edit it by hand, or pass --force to overwrite it",
            config_file.display()
        ),
        _ => true,
    };

    // `add` fetches and rewrites everything before writing anything, so a
    // failed fetch leaves the project untouched; ui.toml is saved only once
    // the theme is in place.
    let mut report = add::run_with(&project.root, &config, source, &[THEME.to_string()], false)?;
    let config_rel = relative(&project.root, &config_file);
    if save_config {
        config.save(&project.root)?;
        report.written.insert(0, config_rel);
    } else {
        report.skipped.insert(0, config_rel);
    }
    // Re-running `init` never replaces the theme, and `init` has no
    // --overwrite flag; `add` is the way to do it.
    report.replace_with = Some(format!("{TOOL_NAME} add {THEME} --overwrite"));
    warnings.append(&mut report.warnings);
    report.warnings = warnings;

    if project.gpui_key != "gpui" {
        // Copied code refers to `gpui::`; alias the renamed crate once (a
        // `-` in the dependency key is `_` in the crate name).
        report.manual_steps.push(format!(
            "Add `extern crate {} as gpui;` to src/main.rs (or src/lib.rs)",
            project.gpui_key.replace('-', "_")
        ));
    }
    report.manual_steps.extend(module_steps(&module));
    Ok(report)
}

/// Normalizes `--path` and works out (or checks) `--module` from it.
///
/// The ui dir must be a module directory under `src/`, so its module path
/// follows from its location: `src/app/ui` is `crate::app::ui`.
fn locate(path: &Path, module: Option<&str>) -> anyhow::Result<(PathBuf, String)> {
    ensure_contained(path, "--path")?;
    let path = normalize(path);
    let segments: Vec<&str> = path
        .components()
        .map(|c| c.as_os_str().to_str().unwrap_or(""))
        .collect();
    let under_src = match segments.split_first() {
        Some((&"src", rest)) if !rest.is_empty() => rest,
        _ => bail!(
            "--path `{}` must be a directory under src/ (e.g. src/ui): the ui module's files live in the crate's module tree",
            path.display()
        ),
    };
    if let Some(bad) = under_src.iter().find(|s| !is_ident(s)) {
        bail!(
            "--path `{}`: `{bad}` is not a valid Rust module name; use letters, digits and `_` (e.g. src/ui)",
            path.display()
        );
    }
    let derived = format!("crate::{}", under_src.join("::"));

    let Some(module) = module else {
        return Ok((path, derived));
    };
    let valid = module
        .strip_prefix("crate::")
        .is_some_and(|rest| rest.split("::").all(is_ident));
    if !valid {
        bail!(
            "invalid --module `{module}`: it must be `crate::` followed by `::`-separated identifiers, e.g. crate::ui"
        );
    }
    if module != derived {
        bail!(
            "--module `{module}` does not match --path `{}`: files in that directory are module `{derived}`. Pass matching values, or leave out --module to derive it",
            path.display()
        );
    }
    Ok((path, derived))
}

/// Refuses a target dir whose module already has a `<dir>.rs` file: with
/// `<dir>/mod.rs` added the module would have two files, which rustc rejects.
fn ensure_no_module_file(root: &Path, path: &Path) -> anyhow::Result<()> {
    let file = path.with_extension("rs");
    if root.join(&file).exists() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        bail!(
            "{} already exists; adding {}/mod.rs would give module `{name}` two files (error E0761). Choose another directory with --path (e.g. --path src/components)",
            file.display(),
            path.display()
        );
    }
    Ok(())
}

/// What the user must add by hand to hook the ui module up.
fn module_steps(module: &str) -> Vec<String> {
    let from_root = module.strip_prefix("crate::").unwrap_or(module);
    let (parents, name) = match from_root.rsplit_once("::") {
        Some((parents, name)) => (Some(parents), name),
        None => (None, from_root),
    };
    let declare = match parents {
        None => format!("Add `mod {name};` to src/main.rs (or src/lib.rs)"),
        Some(parents) => {
            let dir = format!("src/{}", parents.replace("::", "/"));
            format!("Add `pub mod {name};` to {dir}/mod.rs (or {dir}.rs)")
        }
    };
    vec![
        declare,
        format!("Add `{from_root}::init(cx);` to your app setup"),
    ]
}

/// The `init` command that moves a project with `config` to release `tag`.
/// Flags at their defaults are left out.
fn switch_command(config: &Config, tag: &str) -> String {
    let mut command = format!("{TOOL_NAME} init");
    if config.registry != DEFAULT_REGISTRY_URL {
        command += &format!(" --registry {}", shell_word(&config.registry));
    }
    if config.path != Path::new(DEFAULT_PATH) {
        command += &format!(" --path {}", shell_word(&config.path.display().to_string()));
    }
    command + &format!(" --registry-version {} --force", shell_word(tag))
}

/// Picks the registry release matching the project's gpui dependency.
fn pick_tag(
    releases: &Releases,
    gpui: &GpuiDep,
    nearest: bool,
    warnings: &mut Vec<String>,
) -> anyhow::Result<String> {
    Ok(match pick_release(releases, gpui) {
        Pick::Matched(release) => release.tag,
        Pick::Untested { release, warning } => {
            warnings.push(warning);
            release.tag
        }
        Pick::NoMatch { nearest: Some(n) } if nearest => {
            warnings.push(format!(
                "no release matches your gpui dependency; using nearest {} (tested against gpui {}) because of --nearest",
                n.tag, n.gpui
            ));
            n.tag
        }
        Pick::NoMatch { nearest: Some(n) } => bail!(
            "no registry release matches your gpui dependency; nearest release is {} (gpui {}). Pass --nearest to use it, or --registry-version <tag> to choose one",
            n.tag,
            n.gpui
        ),
        Pick::NoMatch { nearest: None } => bail!(
            "no registry release matches your gpui dependency; no releases published. Pass --registry-version <tag> to choose one"
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(registry: &str, path: &str) -> Config {
        Config {
            registry: registry.into(),
            registry_version: "v1".into(),
            path: path.into(),
            module: "crate::x".into(),
        }
    }

    #[test]
    fn switch_command_leaves_out_default_flags() {
        assert_eq!(
            switch_command(&config(DEFAULT_REGISTRY_URL, DEFAULT_PATH), "v2"),
            "ui init --registry-version v2 --force"
        );
        assert_eq!(
            switch_command(&config("../my registry", "src/app/ui"), "v2"),
            "ui init --registry '../my registry' --path src/app/ui --registry-version v2 --force"
        );
    }
}
