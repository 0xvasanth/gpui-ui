use std::path::Path;

use crate::config::Config;
use crate::schema::ItemKind;
use crate::source::{Source, source_for};

/// The registry's items, in registry order.
pub fn run(dir: &Path) -> anyhow::Result<Vec<(String, ItemKind)>> {
    let config = Config::load(dir)?;
    run_with(&config, source_for(&config.registry).as_ref())
}

pub fn run_with(config: &Config, source: &dyn Source) -> anyhow::Result<Vec<(String, ItemKind)>> {
    let registry = source.registry(&config.registry_version)?;
    Ok(registry
        .items
        .into_iter()
        .map(|item| (item.name, item.kind))
        .collect())
}
