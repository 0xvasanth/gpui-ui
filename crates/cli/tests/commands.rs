//! End-to-end tests for `init`, `add` and `list` against the local registry.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use cli::commands::{add, init, list};
use cli::config::Config;
use cli::modfile::{self, Inserted};
use cli::schema::{ItemKind, Registry, Releases};
use cli::source::{DirSource, Source};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn registry_arg() -> String {
    repo_root().display().to_string()
}

/// A temp project whose Cargo.toml depends on `gpui = "0.3.0"`.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\ngpui = \"0.3.0\"\n",
    )
    .unwrap();
    dir
}

fn init_project() -> tempfile::TempDir {
    let dir = project();
    init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        "crate::ui",
        None,
        false,
    )
    .unwrap();
    dir
}

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

// ---- modfile ----

#[test]
fn modfile_insert_is_idempotent() {
    let generated = modfile::generate();
    let Inserted::Updated(once) = modfile::insert(&generated, "button", None) else {
        panic!("first insert should update");
    };
    assert!(matches!(
        modfile::insert(&once, "button", None),
        Inserted::Unchanged
    ));
    assert_eq!(once.matches("pub mod button;").count(), 1);
}

#[test]
fn modfile_insert_adds_init_call_inside_init_fn() {
    let Inserted::Updated(out) =
        modfile::insert(&modfile::generate(), "theme", Some("theme::init"))
    else {
        panic!("should update");
    };
    assert!(out.contains("pub mod theme;\n"));
    // The call sits inside `init`, indented like the marker.
    let fn_start = out.find("pub fn init").unwrap();
    let call = out.find("    theme::init(cx);\n").unwrap();
    assert!(call > fn_start);
    assert!(out[call..].contains('}'));
    // Idempotent with init, too.
    assert!(matches!(
        modfile::insert(&out, "theme", Some("theme::init")),
        Inserted::Unchanged
    ));
}

#[test]
fn modfile_insert_keeps_insertion_order() {
    let mut text = modfile::generate();
    for name in ["theme", "button", "input"] {
        if let Inserted::Updated(t) = modfile::insert(&text, name, None) {
            text = t;
        }
    }
    let pos = |s: &str| text.find(s).unwrap();
    assert!(pos("pub mod theme;") < pos("pub mod button;"));
    assert!(pos("pub mod button;") < pos("pub mod input;"));
}

#[test]
fn modfile_without_markers_returns_lines() {
    let user = "pub mod theme;\n\npub fn init(cx: &mut gpui::App) {\n    theme::init(cx);\n}\n";
    match modfile::insert(user, "button", None) {
        Inserted::NoMarkers { lines } => assert_eq!(lines, vec!["pub mod button;".to_string()]),
        other => panic!("expected NoMarkers, got {other:?}"),
    }
    // Already-present lines are not asked for again.
    assert!(matches!(
        modfile::insert(user, "theme", Some("theme::init")),
        Inserted::Unchanged
    ));
}

// ---- init ----

#[test]
fn init_writes_config_theme_and_mod() {
    let dir = project();
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        "crate::ui",
        None,
        false,
    )
    .unwrap();

    assert!(dir.path().join("ui.toml").is_file());
    let config = Config::load(dir.path()).unwrap();
    assert_eq!(config.registry_version, "local");
    assert_eq!(config.path, PathBuf::from("src/ui"));
    assert_eq!(config.module, "crate::ui");

    let modrs = read(dir.path(), "src/ui/mod.rs");
    assert!(modrs.contains("pub mod theme;"));
    assert!(modrs.contains("theme::init(cx);"));
    let theme = read(dir.path(), "src/ui/theme.rs");
    assert!(!theme.contains("crate::theme"));

    assert!(report.written.contains(&PathBuf::from("src/ui/theme.rs")));
    assert!(report.written.contains(&PathBuf::from("src/ui/mod.rs")));
    assert!(report.skipped.is_empty());
    assert!(report.warnings.is_empty());
    assert_eq!(
        report.manual_steps.last().unwrap(),
        "Add `ui::init(cx);` to your app setup"
    );
    assert!(report.manual_steps.iter().any(|s| s.contains("`mod ui;`")));
}

#[test]
fn init_twice_keeps_user_edits() {
    let dir = init_project();
    let theme = dir.path().join("src/ui/theme.rs");
    fs::write(&theme, "// my edits\n").unwrap();
    let modrs_before = read(dir.path(), "src/ui/mod.rs");

    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        "crate::ui",
        None,
        false,
    )
    .unwrap();

    assert_eq!(fs::read_to_string(&theme).unwrap(), "// my edits\n");
    assert_eq!(report.skipped, vec![PathBuf::from("src/ui/theme.rs")]);
    assert!(!report.written.contains(&PathBuf::from("src/ui/theme.rs")));
    assert_eq!(read(dir.path(), "src/ui/mod.rs"), modrs_before);
}

#[test]
fn init_without_gpui_errors() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = \"1\"\n",
    )
    .unwrap();
    let err = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        "crate::ui",
        None,
        false,
    )
    .unwrap_err();
    assert!(format!("{err:#}").contains("gpui"), "{err:#}");
    assert!(!dir.path().join("ui.toml").exists());
    assert!(!dir.path().join("src").exists());
}

#[test]
fn init_with_unmatched_gpui_errors_naming_nearest() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\ngpui = \"0.9\"\n",
    )
    .unwrap();
    let err = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        "crate::ui",
        None,
        false,
    )
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("local"), "{msg}");
    assert!(msg.contains("--registry-version"), "{msg}");
    assert!(!dir.path().join("ui.toml").exists());

    // `--force` falls back to the nearest release, with a warning.
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        "crate::ui",
        None,
        true,
    )
    .unwrap();
    assert_eq!(report.warnings.len(), 1);
    assert!(dir.path().join("src/ui/theme.rs").is_file());
}

#[test]
fn init_explicit_registry_version_wins() {
    let dir = project();
    init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        "crate::ui",
        Some("v9.9.9"),
        false,
    )
    .unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "v9.9.9");
}

// ---- add ----

#[test]
fn add_button_writes_rewritten_file() {
    let dir = init_project();
    let report = add::run(dir.path(), &names(&["button"]), false).unwrap();

    let button = read(dir.path(), "src/ui/button.rs");
    assert!(button.contains("use crate::ui::theme::"));
    assert!(!button.contains("crate::theme"));
    assert!(read(dir.path(), "src/ui/mod.rs").contains("pub mod button;"));
    assert!(report.written.contains(&PathBuf::from("src/ui/button.rs")));
    // theme came along as a dependency but already exists.
    assert_eq!(report.skipped, vec![PathBuf::from("src/ui/theme.rs")]);
    assert!(report.manual_steps.is_empty());
}

#[test]
fn add_existing_without_overwrite_skips() {
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let button = dir.path().join("src/ui/button.rs");
    fs::write(&button, "// mine\n").unwrap();

    let report = add::run(dir.path(), &names(&["button"]), false).unwrap();

    assert_eq!(fs::read_to_string(&button).unwrap(), "// mine\n");
    assert!(report.skipped.contains(&PathBuf::from("src/ui/button.rs")));
    assert!(report.written.is_empty());
    assert_eq!(
        read(dir.path(), "src/ui/mod.rs")
            .matches("pub mod button;")
            .count(),
        1
    );
}

#[test]
fn add_with_overwrite_replaces() {
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let button = dir.path().join("src/ui/button.rs");
    fs::write(&button, "// mine\n").unwrap();

    let report = add::run(dir.path(), &names(&["button"]), true).unwrap();

    assert!(
        fs::read_to_string(&button)
            .unwrap()
            .contains("use crate::ui::theme::")
    );
    assert!(report.written.contains(&PathBuf::from("src/ui/button.rs")));
    assert!(report.skipped.is_empty());
}

#[test]
fn add_with_markers_removed_reports_manual_lines() {
    let dir = init_project();
    let modrs = dir.path().join("src/ui/mod.rs");
    let custom = "pub mod theme;\n\npub fn init(cx: &mut gpui::App) {\n    theme::init(cx);\n}\n";
    fs::write(&modrs, custom).unwrap();

    let report = add::run(dir.path(), &names(&["button"]), false).unwrap();

    assert!(dir.path().join("src/ui/button.rs").is_file());
    assert_eq!(fs::read_to_string(&modrs).unwrap(), custom);
    assert!(
        report
            .manual_steps
            .iter()
            .any(|s| s.contains("pub mod button;")),
        "{:?}",
        report.manual_steps
    );
    // Lines already present aren't asked for.
    assert!(!report.manual_steps.iter().any(|s| s.contains("theme")));
}

#[test]
fn add_without_mod_rs_generates_it() {
    let dir = init_project();
    fs::remove_file(dir.path().join("src/ui/mod.rs")).unwrap();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let modrs = read(dir.path(), "src/ui/mod.rs");
    assert!(modrs.contains("pub mod theme;"));
    assert!(modrs.contains("theme::init(cx);"));
    assert!(modrs.contains("pub mod button;"));
}

/// Serves the real registry but fails on the `fail_on`-th file fetch.
struct FailingSource {
    inner: DirSource,
    fail_on: usize,
    fetched: Cell<usize>,
}

impl Source for FailingSource {
    fn releases(&self) -> Result<Releases> {
        self.inner.releases()
    }
    fn registry(&self, tag: &str) -> Result<Registry> {
        self.inner.registry(tag)
    }
    fn file(&self, tag: &str, path: &str) -> Result<String> {
        let n = self.fetched.get() + 1;
        self.fetched.set(n);
        if n == self.fail_on {
            return Err(anyhow!("simulated network failure"));
        }
        self.inner.file(tag, path)
    }
}

#[test]
fn add_failed_fetch_writes_nothing() {
    let dir = project();
    let config = Config {
        registry: registry_arg(),
        registry_version: "local".into(),
        path: PathBuf::from("src/ui"),
        module: "crate::ui".into(),
    };
    config.save(dir.path()).unwrap();
    let source = FailingSource {
        inner: DirSource { root: repo_root() },
        fail_on: 2,
        fetched: Cell::new(0),
    };

    // button depends on theme: theme.rs is fetched 1st, button.rs 2nd.
    let err = add::run_with(dir.path(), &config, &source, &names(&["button"]), false).unwrap_err();

    let msg = format!("{err:#}");
    assert!(
        msg.contains("crates/registry/src/components/button.rs"),
        "{msg}"
    );
    assert!(
        !dir.path().join("src").exists(),
        "nothing should be written"
    );
}

#[test]
fn add_unknown_item_errors() {
    let dir = init_project();
    let err = add::run(dir.path(), &names(&["nope"]), false).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("nope"), "{msg}");
    assert!(!dir.path().join("src/ui/nope.rs").exists());
}

#[test]
fn add_without_config_errors() {
    let dir = project();
    let err = add::run(dir.path(), &names(&["button"]), false).unwrap_err();
    assert!(format!("{err:#}").contains("init"));
}

// ---- list ----

#[test]
fn list_returns_items_in_registry_order() {
    let dir = init_project();
    let items = list::run(dir.path()).unwrap();
    assert_eq!(
        items,
        vec![
            ("theme".to_string(), ItemKind::Theme),
            ("button".to_string(), ItemKind::Component),
        ]
    );
}
