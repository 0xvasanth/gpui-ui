use std::path::Path;

use anyhow::bail;

use super::{Report, add};
use crate::config::Config;
use crate::project::detect;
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
    let project = detect(dir)?;
    let releases = source.releases()?;
    let mut warnings = Vec::new();

    let tag = match (registry_version, pick_release(&releases, &project.gpui)) {
        (Some(explicit), _) => explicit.to_string(),
        (None, Pick::Matched(release)) => release.tag,
        (None, Pick::Untested { release, warning }) => {
            warnings.push(warning);
            release.tag
        }
        (None, Pick::NoMatch { nearest: Some(n) }) if force => {
            warnings.push(format!(
                "no release matches your gpui dependency; using nearest {} (tested against gpui {}) because of --force",
                n.tag, n.gpui
            ));
            n.tag
        }
        (None, Pick::NoMatch { nearest }) => {
            let nearest = match nearest {
                Some(n) => format!("nearest release is {} (gpui {})", n.tag, n.gpui),
                None => "no releases published".to_string(),
            };
            bail!(
                "no registry release matches your gpui dependency; {nearest}. Pass --registry-version <tag> to choose one (or --force to use the nearest)"
            );
        }
    };

    let config = Config {
        registry: registry.to_string(),
        registry_version: tag,
        path: path.to_path_buf(),
        module: module.to_string(),
    };
    config.save(&project.root)?;

    let mut report = add::run_with(
        &project.root,
        &config,
        source,
        &["theme".to_string()],
        false,
    )?;
    warnings.append(&mut report.warnings);
    report.warnings = warnings;

    let name = module.rsplit("::").next().unwrap_or(module);
    report
        .manual_steps
        .push(format!("Add `mod {name};` to src/main.rs (or src/lib.rs)"));
    report
        .manual_steps
        .push(format!("Add `{name}::init(cx);` to your app setup"));
    Ok(report)
}
