use std::path::Path;

use anyhow::{Context, bail};

use super::{Report, add, ensure_contained, relative};
use crate::config::Config;
use crate::consts::{CONFIG_FILE, TOOL_NAME};
use crate::project::{GpuiDep, detect};
use crate::source::{Source, source_for};
use crate::version::{Pick, pick_release};

/// Sets a GPUI project up: writes the config, `mod.rs` and the theme.
pub fn run(
    dir: &Path,
    registry: &str,
    path: &Path,
    module: &str,
    registry_version: Option<&str>,
    force: bool,
) -> anyhow::Result<Report> {
    run_with(
        dir,
        registry,
        source_for(registry).as_ref(),
        path,
        module,
        registry_version,
        force,
    )
}

/// [`run`] with an explicit source.
pub fn run_with(
    dir: &Path,
    registry: &str,
    source: &dyn Source,
    path: &Path,
    module: &str,
    registry_version: Option<&str>,
    force: bool,
) -> anyhow::Result<Report> {
    ensure_contained(path, "--path")?;
    let project = detect(dir)?;
    let mut warnings = Vec::new();

    let tag = match registry_version {
        // An explicit tag wins; just make sure it exists.
        Some(explicit) => {
            source
                .registry(explicit)
                .with_context(|| format!("registry version `{explicit}` is not available"))?;
            explicit.to_string()
        }
        None => pick_tag(source, &project.gpui, force, &mut warnings)?,
    };

    let config = Config {
        registry: registry.to_string(),
        registry_version: tag,
        path: path.to_path_buf(),
        module: module.to_string(),
    };
    let config_file = project.root.join(CONFIG_FILE);
    let existing = config_file
        .exists()
        .then(|| Config::load(&project.root).ok());
    let mut config_report = Report::default();
    match existing {
        Some(Some(current)) if current == config => {
            config_report
                .skipped
                .push(relative(&project.root, &config_file));
        }
        Some(_) if !force => bail!(
            "{} already exists with different settings; re-run `{TOOL_NAME} init` with the same flags, edit it by hand, or pass --force to overwrite it",
            config_file.display()
        ),
        _ => {
            config.save(&project.root)?;
            config_report
                .written
                .push(relative(&project.root, &config_file));
        }
    }

    let mut report = add::run_with(
        &project.root,
        &config,
        source,
        &["theme".to_string()],
        false,
    )?;
    config_report.written.append(&mut report.written);
    config_report.skipped.append(&mut report.skipped);
    report.written = config_report.written;
    report.skipped = config_report.skipped;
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
    let name = module.rsplit("::").next().unwrap_or(module);
    report
        .manual_steps
        .push(format!("Add `mod {name};` to src/main.rs (or src/lib.rs)"));
    report
        .manual_steps
        .push(format!("Add `{name}::init(cx);` to your app setup"));
    Ok(report)
}

/// Picks the registry release matching the project's gpui dependency.
fn pick_tag(
    source: &dyn Source,
    gpui: &GpuiDep,
    force: bool,
    warnings: &mut Vec<String>,
) -> anyhow::Result<String> {
    let releases = source.releases()?;
    Ok(match pick_release(&releases, gpui) {
        Pick::Matched(release) => release.tag,
        Pick::Untested { release, warning } => {
            warnings.push(warning);
            release.tag
        }
        Pick::NoMatch { nearest: Some(n) } if force => {
            warnings.push(format!(
                "no release matches your gpui dependency; using nearest {} (tested against gpui {}) because of --force",
                n.tag, n.gpui
            ));
            n.tag
        }
        Pick::NoMatch { nearest } => {
            let nearest = match nearest {
                Some(n) => format!("nearest release is {} (gpui {})", n.tag, n.gpui),
                None => "no releases published".to_string(),
            };
            bail!(
                "no registry release matches your gpui dependency; {nearest}. Pass --registry-version <tag> to choose one (or --force to use the nearest)"
            );
        }
    })
}
