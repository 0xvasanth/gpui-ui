/// The tool's name. Placeholder; change it here only.
pub const TOOL_NAME: &str = "ui";
/// Default base URL of the component registry. Still a placeholder until
/// the project is named: `init` refuses it (see
/// [`default_registry_is_placeholder`]) and `cargo xtask release-check`
/// fails until it is replaced.
pub const DEFAULT_REGISTRY_URL: &str = "https://raw.githubusercontent.com/OWNER/REPO";
/// Name of the per-project config file.
pub const CONFIG_FILE: &str = "ui.toml";
/// Default ui directory for `init --path`, relative to the project root.
pub const DEFAULT_PATH: &str = "src/ui";

/// Whether [`DEFAULT_REGISTRY_URL`] is still the `OWNER/REPO` placeholder,
/// i.e. this build has no usable default registry.
pub fn default_registry_is_placeholder() -> bool {
    DEFAULT_REGISTRY_URL.contains("OWNER/REPO")
}
/// The newest `schema` of registry.json and releases.json this build reads.
pub const SUPPORTED_SCHEMA: u32 = 1;
