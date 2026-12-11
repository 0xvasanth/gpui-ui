use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

use super::{Report, add, ensure_contained, normalize, relative};
use crate::config::Config;
use crate::consts::{
    CONFIG_FILE, DEFAULT_PATH, DEFAULT_REGISTRY_URL, TOOL_NAME, default_registry_is_placeholder,
};
use crate::output::shell_word;
use crate::project::{Project, detect};
use crate::schema::Releases;
use crate::source::{Source, source_for};
use crate::validate::{check_tag, is_ident};
use crate::version::{Pick, invalid_releases, is_acceptable, pick_release};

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
    if registry == DEFAULT_REGISTRY_URL && default_registry_is_placeholder() {
        bail!(
            "No default registry is configured in this build yet; pass `--registry <url-or-path>`."
        );
    }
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

    let base = Config {
        registry: registry.to_string(),
        registry_version: String::new(),
        path: path.clone(),
        module: module.clone(),
        pinned: false,
    };
    // A ui.toml with another registry, path or module is the problem to
    // report, before anything about releases.
    if let Some(current) = &existing
        && !force
        && !same_settings(current, &base)
    {
        bail!(different_settings(&config_file));
    }
    // Set when --nearest moves a stored release that no longer matches.
    let mut switched = false;
    let (tag, pinned) = match registry_version {
        // An explicit tag wins; just make sure it exists.
        Some(explicit) => {
            check_tag(explicit)?;
            source
                .registry(explicit)
                .with_context(|| format!("registry version `{explicit}` is not available"))?;
            // Pinned only when chosen against the matching rule: a tag that
            // doesn't match the gpui dependency, or that releases.json
            // doesn't list (or can't be read). A matching tag stays under the
            // compatibility check on later re-runs.
            let matches = source.releases().is_ok_and(|releases| {
                is_acceptable(
                    &releases,
                    &project.gpui,
                    project.locked_gpui.as_ref(),
                    explicit,
                )
            });
            (explicit.to_string(), !matches)
        }
        None => {
            let releases = source.releases()?;
            let invalid = invalid_releases(&releases);
            if !invalid.is_empty() && invalid.len() == releases.releases.len() {
                bail!(
                    "releases.json has no usable releases:\n  {}",
                    invalid.join("\n  ")
                );
            }
            warnings.extend(invalid);
            // The stored config, when this run would otherwise only change
            // its release: switching releases is an explicit choice.
            let stored = existing
                .as_ref()
                .filter(|current| !force && same_settings(current, &base));
            match stored {
                Some(current) if current.pinned => {
                    keep_pinned(&releases, &project, current, &config_file, &mut warnings)?
                }
                _ => {
                    let (picked, pinned) = pick_tag(&releases, &project, nearest, &mut warnings)?;
                    match stored {
                        Some(current) if current.registry_version != picked => {
                            if is_acceptable(
                                &releases,
                                &project.gpui,
                                project.locked_gpui.as_ref(),
                                &current.registry_version,
                            ) {
                                warnings.push(format!(
                                    "a newer release {picked} is available; run `{}` to switch",
                                    switch_command(current, &picked)
                                ));
                                (current.registry_version.clone(), false)
                            } else if pinned {
                                // Nothing matches and --nearest asked for the
                                // nearest release: switch to it (pick_tag has
                                // already warned) and pin it.
                                switched = true;
                                (picked, true)
                            } else {
                                bail!(
                                    "{} uses registry release {}, which is no longer published or no longer matches your gpui dependency; the matching release is {picked}. Run `{}` to switch",
                                    config_file.display(),
                                    current.registry_version,
                                    switch_command(current, &picked)
                                );
                            }
                        }
                        _ => (picked, pinned),
                    }
                }
            }
        }
    };

    let config = Config {
        registry_version: tag,
        pinned,
        ..base
    };
    let save_config = match &existing {
        Some(current) if *current == config => false,
        // Anything but `pinned` differs, other than a release --nearest
        // just switched. (When only `pinned` differs, e.g. in a config from
        // before it existed, it is rewritten below to record how the
        // release was chosen.)
        Some(current)
            if !force
                && !(same_settings(current, &config)
                    && (switched || current.registry_version == config.registry_version)) =>
        {
            bail!(different_settings(&config_file))
        }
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

fn different_settings(config_file: &Path) -> String {
    format!(
        "{} already exists with different settings; re-run `{TOOL_NAME} init` with the same flags, edit it by hand, or pass --force to overwrite it",
        config_file.display()
    )
}

/// Whether two configs agree on everything but the release and how it was
/// chosen.
fn same_settings(a: &Config, b: &Config) -> bool {
    a.registry == b.registry && a.path == b.path && a.module == b.module
}

/// Keeps `current`'s pinned release (one that didn't match the gpui
/// dependency when chosen with `--registry-version` or `--nearest`) on a re-run without `--registry-version`, as long as
/// releases.json still lists it. It is not checked against the gpui
/// dependency again; the warning says so when it doesn't match, or names
/// the release that now does.
fn keep_pinned(
    releases: &Releases,
    project: &Project,
    current: &Config,
    config_file: &Path,
    warnings: &mut Vec<String>,
) -> anyhow::Result<(String, bool)> {
    let tag = &current.registry_version;
    let locked = project.locked_gpui.as_ref();
    let matching = match pick_release(releases, &project.gpui, locked) {
        Pick::Matched(r) | Pick::Untested { release: r, .. } => Some(r.tag),
        Pick::NoMatch { .. } => None,
    };
    if !releases.releases.iter().any(|r| r.tag == *tag) {
        let switch = match &matching {
            Some(m) => format!(
                "run `{}` to switch to {m}, the release matching your gpui",
                switch_command(current, m)
            ),
            None => {
                format!("run `{TOOL_NAME} init --registry-version <tag> --force` to choose another")
            }
        };
        bail!(
            "{} pins registry release {tag} (chosen with --registry-version or --nearest), which releases.json no longer lists. Pass --registry-version {tag} to keep using it, or {switch}",
            config_file.display()
        );
    }
    match matching {
        Some(m) if m != *tag => warnings.push(format!(
            "keeping registry release {tag} from {CONFIG_FILE} (chosen with --registry-version or --nearest); {m} matches your gpui dependency, run `{}` to switch",
            switch_command(current, &m)
        )),
        _ if !is_acceptable(releases, &project.gpui, locked, tag) => warnings.push(format!(
            "keeping registry release {tag} from {CONFIG_FILE} (chosen with --registry-version or --nearest); it is not tested against your gpui dependency"
        )),
        _ => {}
    }
    Ok((tag.clone(), true))
}

/// Picks the registry release matching the project's gpui dependency, and
/// whether it was chosen by hand (`--nearest`) rather than matched.
fn pick_tag(
    releases: &Releases,
    project: &Project,
    nearest: bool,
    warnings: &mut Vec<String>,
) -> anyhow::Result<(String, bool)> {
    Ok(
        match pick_release(releases, &project.gpui, project.locked_gpui.as_ref()) {
            Pick::Matched(release) => (release.tag, false),
            Pick::Untested { release, warning } => {
                warnings.push(warning);
                (release.tag, false)
            }
            Pick::NoMatch { nearest: Some(n) } if nearest => {
                warnings.push(format!(
                "no release matches your gpui dependency; using nearest {} (tested against gpui {}) because of --nearest",
                n.tag, n.gpui
            ));
                (n.tag, true)
            }
            Pick::NoMatch { nearest: Some(n) } => bail!(
                "no registry release matches your gpui dependency; nearest release is {} (gpui {}). Pass --nearest to use it, or --registry-version <tag> to choose one",
                n.tag,
                n.gpui
            ),
            Pick::NoMatch { nearest: None } => bail!(
                "no registry release matches your gpui dependency; no releases published. Pass --registry-version <tag> to choose one"
            ),
        },
    )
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
            pinned: false,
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
