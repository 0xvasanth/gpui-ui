//! End-to-end tests for `init`, `add` and `list` against the local registry.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use cli::commands::init::Options;
use cli::commands::{add, init, list};
use cli::config::Config;
use cli::modfile::{self, Inserted};
use cli::output::render_report;
use cli::schema::{ItemFile, ItemKind, Registry, Releases};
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
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap();
    dir
}

/// The live registry index.
fn live_registry() -> Registry {
    serde_json::from_str(&fs::read_to_string(repo_root().join("registry.json")).unwrap()).unwrap()
}

/// `src/ui/<target>` for every file of `item`'s registry dependencies
/// (direct or not), in install order. Derived from the live registry so
/// tests don't break when an item gains a dependency.
fn dependency_files(item: &str) -> Vec<PathBuf> {
    let registry = live_registry();
    cli::resolve::resolve(&registry, &names(&[item]))
        .unwrap()
        .into_iter()
        .filter(|i| i.name != item)
        .flat_map(|i| i.files.iter().map(|f| Path::new("src/ui").join(&f.target)))
        .collect()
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
    let Inserted::Updated { text: once, .. } = modfile::insert(&generated, "button", None) else {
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
    let Inserted::Updated { text: out, .. } =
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
        if let Inserted::Updated { text: t, .. } = modfile::insert(&text, name, None) {
            text = t;
        }
    }
    let pos = |s: &str| text.find(s).unwrap();
    assert!(pos("pub mod theme;") < pos("pub mod button;"));
    assert!(pos("pub mod button;") < pos("pub mod input;"));
}

#[test]
fn modfile_insert_keeps_crlf_line_endings() {
    let crlf = modfile::generate().replace('\n', "\r\n");
    let Inserted::Updated { text, .. } =
        modfile::insert_item(&crlf, &["button"], Some("button::init"))
    else {
        panic!("should update");
    };
    assert!(text.contains("pub mod button;\r\n"), "{text:?}");
    assert!(text.contains("    button::init(cx);\r\n"), "{text:?}");
    assert!(text.ends_with("}\r\n"), "{text:?}");
    // Every line ending is CRLF: no bare `\n` anywhere.
    assert_eq!(
        text.matches('\n').count(),
        text.matches("\r\n").count(),
        "{text:?}"
    );
    // It equals the LF result with CRLF endings, and stays idempotent.
    let Inserted::Updated { text: lf, .. } =
        modfile::insert_item(&modfile::generate(), &["button"], Some("button::init"))
    else {
        panic!("should update");
    };
    assert_eq!(text, lf.replace('\n', "\r\n"));
    assert!(matches!(
        modfile::insert_item(&text, &["button"], Some("button::init")),
        Inserted::Unchanged
    ));
}

#[test]
fn add_keeps_crlf_mod_rs() {
    let dir = init_project();
    let modrs = dir.path().join("src/ui/mod.rs");
    let crlf = read(dir.path(), "src/ui/mod.rs").replace('\n', "\r\n");
    fs::write(&modrs, &crlf).unwrap();

    add::run(dir.path(), &names(&["button"]), false).unwrap();

    let after = read(dir.path(), "src/ui/mod.rs");
    assert!(after.contains("pub mod button;\r\n"), "{after:?}");
    assert_eq!(
        after.matches('\n').count(),
        after.matches("\r\n").count(),
        "{after:?}"
    );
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

#[test]
fn modfile_missing_init_marker_only_holds_back_init_line() {
    let user = modfile::generate().replace("    // ui:init\n", "");
    let Inserted::Updated { text, manual } = modfile::insert(&user, "button", Some("button::init"))
    else {
        panic!("pub mod line should still be inserted");
    };
    assert!(text.contains("// ui:modules\npub mod button;\n"), "{text}");
    assert!(!text.contains("button::init"), "{text}");
    assert_eq!(manual, vec!["button::init(cx);".to_string()]);
}

#[test]
fn modfile_missing_modules_marker_only_holds_back_mod_line() {
    let user = modfile::generate().replace("// ui:modules\n", "");
    let Inserted::Updated { text, manual } = modfile::insert(&user, "button", Some("button::init"))
    else {
        panic!("init line should still be inserted");
    };
    assert!(
        text.contains("    // ui:init\n    button::init(cx);\n"),
        "{text}"
    );
    assert!(!text.contains("pub mod button;"), "{text}");
    assert_eq!(manual, vec!["pub mod button;".to_string()]);
}

#[test]
fn modfile_both_markers_present_needs_no_manual_steps() {
    let Inserted::Updated { manual, .. } =
        modfile::insert(&modfile::generate(), "button", Some("button::init"))
    else {
        panic!("should update");
    };
    assert!(manual.is_empty(), "{manual:?}");
}

/// A generated mod.rs whose modules section holds `decl` and whose init
/// section holds `call`.
fn modrs_with(decl: &str, call: &str) -> String {
    modfile::generate()
        .replace("// ui:modules\n", &format!("// ui:modules\n{decl}\n"))
        .replace("    // ui:init\n", &format!("    // ui:init\n    {call}\n"))
}

#[test]
fn modfile_any_declaration_of_the_module_counts_as_present() {
    for decl in [
        "pub mod button;",
        "pub(crate) mod button;",
        "pub(super) mod button;",
        "pub(in crate::app) mod button;",
        "mod button;",
        "#[cfg(x)] pub mod button;",
        "#[cfg(x)] #[path = \"b.rs\"] mod button; // mine",
        "pub  mod  button ;",
        "pub mod button {",
        "pub mod r#button;",
    ] {
        let user = modrs_with(decl, "");
        assert_eq!(
            modfile::insert(&user, "button", None),
            Inserted::Unchanged,
            "{decl}"
        );
    }
}

#[test]
fn modfile_other_modules_do_not_count_as_present() {
    for decl in [
        "mod buttons;",
        "pub mod button_group;",
        "// pub mod button;",
        "pub use button;",
        "mod my_button;",
    ] {
        let user = modrs_with(decl, "");
        let Inserted::Updated { text, .. } = modfile::insert(&user, "button", None) else {
            panic!("{decl}: should insert");
        };
        assert!(text.contains("\npub mod button;\n"), "{decl}: {text}");
    }
}

#[test]
fn modfile_same_init_call_in_another_form_counts_as_present() {
    for call in [
        "button::init(cx);",
        "button::init(cx)",
        "button :: init( cx );",
        "button::init(cx); // mine",
    ] {
        let user = modrs_with("pub mod button;", call);
        assert_eq!(
            modfile::insert(&user, "button", Some("button::init")),
            Inserted::Unchanged,
            "{call}"
        );
    }
    // A different call is not the same one.
    let user = modrs_with("pub mod button;", "other::button::init(cx);");
    assert!(matches!(
        modfile::insert(&user, "button", Some("button::init")),
        Inserted::Updated { .. }
    ));
}

#[test]
fn modfile_generate_allows_dead_code_for_whole_module() {
    // Projects rarely use every variant/builder of a copied component; the ui
    // module must not flood a fresh project with dead-code warnings.
    let generated = modfile::generate();
    assert!(
        generated.starts_with("#![allow(dead_code)]\n"),
        "{generated}"
    );
    // Still a valid target for inserts, and the attribute stays first.
    let Inserted::Updated { text: out, .. } =
        modfile::insert(&generated, "theme", Some("theme::init"))
    else {
        panic!("should update");
    };
    assert!(out.starts_with("#![allow(dead_code)]\n"), "{out}");
}

// ---- init ----

#[test]
fn init_writes_config_theme_and_mod() {
    let dir = project();
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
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

    assert!(report.written.contains(&PathBuf::from("ui.toml")));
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
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap();

    assert_eq!(fs::read_to_string(&theme).unwrap(), "// my edits\n");
    assert_eq!(
        report.skipped,
        vec![PathBuf::from("ui.toml"), PathBuf::from("src/ui/theme.rs")]
    );
    assert!(report.written.is_empty());
    assert_eq!(read(dir.path(), "src/ui/mod.rs"), modrs_before);

    // `init` has no --overwrite flag: point at the command that does replace.
    let printed = render_report(&report);
    assert!(
        printed.contains("src/ui/theme.rs (exists; use `ui add theme --overwrite` to replace)"),
        "{printed}"
    );
    assert!(!printed.contains("use --overwrite"), "{printed}");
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
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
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
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("local"), "{msg}");
    assert!(
        msg.contains("--nearest") && msg.contains("--registry-version"),
        "{msg}"
    );
    assert!(!msg.contains("--force"), "{msg}");
    assert!(!dir.path().join("ui.toml").exists());

    // `--force` only overwrites a differing ui.toml; it never picks an
    // untested release.
    let err = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            force: true,
            ..Options::default()
        },
    )
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("no registry release matches"), "{msg}");
    assert!(!dir.path().join("ui.toml").exists());
    assert!(!dir.path().join("src").exists());

    // `--nearest` falls back to the nearest release, with a warning.
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            nearest: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("--nearest"),
        "{:?}",
        report.warnings
    );
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "local");
    assert!(dir.path().join("src/ui/theme.rs").is_file());
}

#[test]
fn init_explicit_registry_version_wins() {
    let dir = project();
    init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            registry_version: Some("v9.9.9"),
            ..Options::default()
        },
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
    // theme came along as a dependency but already exists: it is reported
    // as installed, not as a skipped file to --overwrite.
    assert_eq!(report.installed, vec![PathBuf::from("src/ui/theme.rs")]);
    assert!(report.skipped.is_empty());
    assert!(report.manual_steps.is_empty());
}

#[test]
fn add_strips_registry_test_modules() {
    // Registry tests use gpui's test-support API, which user projects don't
    // enable; shipping them would break the user's `cargo test`.
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    for file in ["src/ui/theme.rs", "src/ui/button.rs"] {
        let text = read(dir.path(), file);
        assert!(!text.contains("#[cfg(test)]"), "{file}:\n{text}");
        assert!(!text.contains("TestAppContext"), "{file}:\n{text}");
        assert!(text.ends_with("}\n") && !text.ends_with("\n\n"), "{file}");
    }
    // `diff` applies the same stripping, so a fresh copy is up to date.
    for d in diff::run(dir.path(), None, None).unwrap() {
        assert!(d.unified.is_empty(), "{}", d.unified);
    }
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
fn add_with_only_init_marker_removed_still_inserts_mod_line() {
    let dir = init_project();
    let modrs = dir.path().join("src/ui/mod.rs");
    let without_init_marker = read(dir.path(), "src/ui/mod.rs").replace("    // ui:init\n", "");
    assert!(without_init_marker.contains("// ui:modules"));
    fs::write(&modrs, &without_init_marker).unwrap();

    // Give button an init so both markers are needed.
    let source = EditedSource::new(|r| item_mut(r, "button").init = Some("button::init".into()));
    let config = Config::load(dir.path()).unwrap();
    let report = add::run_with(dir.path(), &config, &source, &names(&["button"]), false).unwrap();

    let after = read(dir.path(), "src/ui/mod.rs");
    let theme = after.find("pub mod theme;\n").expect(&after);
    let button = after.find("pub mod button;\n").expect(&after);
    assert!(theme < button, "{after}");
    assert!(!after.contains("button::init"), "{after}");
    assert!(report.written.contains(&PathBuf::from("src/ui/mod.rs")));
    assert_eq!(
        report.manual_steps,
        vec!["Add `button::init(cx);` to src/ui/mod.rs".to_string()]
    );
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

#[test]
fn add_with_non_utf8_mod_rs_writes_no_component_files() {
    let dir = init_project();
    let modrs = dir.path().join("src/ui/mod.rs");
    fs::write(&modrs, b"pub mod theme;\n\xff\xfe\n").unwrap();

    let err = add::run(dir.path(), &names(&["button"]), false).unwrap_err();
    assert!(format!("{err:#}").contains("mod.rs"), "{err:#}");
    assert!(!dir.path().join("src/ui/button.rs").exists());

    // With --overwrite, an existing file is not replaced either.
    let button = dir.path().join("src/ui/button.rs");
    fs::write(&button, "// mine\n").unwrap();
    add::run(dir.path(), &names(&["button"]), true).unwrap_err();
    assert_eq!(fs::read_to_string(&button).unwrap(), "// mine\n");
    assert_eq!(fs::read(&modrs).unwrap(), b"pub mod theme;\n\xff\xfe\n");
}

#[test]
fn add_with_unreadable_mod_rs_writes_no_component_files() {
    let dir = init_project();
    let modrs = dir.path().join("src/ui/mod.rs");
    // A directory where mod.rs should be: it exists but can't be read.
    fs::remove_file(&modrs).unwrap();
    fs::create_dir(&modrs).unwrap();

    let err = add::run(dir.path(), &names(&["button"]), false).unwrap_err();
    assert!(format!("{err:#}").contains("mod.rs"), "{err:#}");
    assert!(!dir.path().join("src/ui/button.rs").exists());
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
        pinned: false,
    };
    config.save(dir.path()).unwrap();
    // Dependencies are fetched first and button.rs last; fail on it, after
    // every other fetch succeeded.
    let source = FailingSource {
        inner: DirSource { root: repo_root() },
        fail_on: dependency_files("button").len() + 1,
        fetched: Cell::new(0),
    };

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
    // The registry grows with every component, so compare against the
    // index itself rather than a fixed list.
    let expected: Vec<(String, ItemKind)> = live_registry()
        .items
        .into_iter()
        .map(|i| (i.name, i.kind))
        .collect();
    assert_eq!(items, expected);
    assert!(items.contains(&("theme".to_string(), ItemKind::Theme)));
    assert!(items.contains(&("button".to_string(), ItemKind::Component)));
}

// ---- fix round 1 ----

#[test]
fn modfile_init_insert_stays_out_of_user_calls() {
    let user = "// ui:modules\npub mod theme;\n\npub fn init(cx: &mut gpui::App) {\n    // ui:init\n    theme::init(cx);\n    cx.observe(foo,\n        move |a, b| {}\n    );\n}\n";
    let Inserted::Updated { text: out, .. } = modfile::insert(user, "button", Some("button::init"))
    else {
        panic!("should update");
    };
    assert!(
        out.contains("    // ui:init\n    theme::init(cx);\n    button::init(cx);\n    cx.observe(foo,\n        move |a, b| {}\n    );\n}\n"),
        "{out}"
    );
}

#[test]
fn modfile_modules_insert_without_blank_line_before_fn() {
    let user =
        "// ui:modules\npub mod theme;\npub fn init(cx: &mut gpui::App) {\n    // ui:init\n}\n";
    let Inserted::Updated { text: out, .. } = modfile::insert(user, "button", None) else {
        panic!("should update");
    };
    assert!(
        out.starts_with("// ui:modules\npub mod theme;\npub mod button;\npub fn init("),
        "{out}"
    );
}

#[test]
fn modfile_line_with_trailing_comment_counts_as_present() {
    let user = "// ui:modules\npub mod button; // mine\n\npub fn init(cx: &mut gpui::App) {\n    // ui:init\n    button::init(cx); // also mine\n}\n";
    assert!(matches!(
        modfile::insert(user, "button", Some("button::init")),
        Inserted::Unchanged
    ));
}

#[test]
fn init_twice_with_different_flags() {
    let dir = project();
    init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/components"),
        &Options {
            module: Some("crate::components"),
            ..Options::default()
        },
    )
    .unwrap();
    let config_before = read(dir.path(), "ui.toml");

    let err = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("ui.toml") && msg.contains("--force"), "{msg}");
    assert_eq!(read(dir.path(), "ui.toml"), config_before);
    assert!(!dir.path().join("src/ui").exists());

    // --force overwrites it.
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            force: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(report.written.contains(&PathBuf::from("ui.toml")));
    assert_eq!(
        Config::load(dir.path()).unwrap().path,
        PathBuf::from("src/ui")
    );
    assert!(dir.path().join("src/ui/theme.rs").is_file());
}

/// Real registry under the tag "local" only; `releases()` always fails.
struct TagCheckingSource {
    inner: DirSource,
}

impl Source for TagCheckingSource {
    fn releases(&self) -> Result<Releases> {
        Err(anyhow!("releases.json unreachable"))
    }
    fn registry(&self, tag: &str) -> Result<Registry> {
        if tag != "local" {
            return Err(anyhow!("no registry at tag {tag}"));
        }
        self.inner.registry(tag)
    }
    fn file(&self, tag: &str, path: &str) -> Result<String> {
        self.inner.file(tag, path)
    }
}

#[test]
fn init_with_registry_version_needs_no_releases_and_validates_tag() {
    let source = TagCheckingSource {
        inner: DirSource { root: repo_root() },
    };
    let dir = project();
    let err = init::run_with(
        dir.path(),
        &registry_arg(),
        &source,
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            registry_version: Some("v9.9.9"),
            ..Options::default()
        },
    )
    .unwrap_err();
    assert!(format!("{err:#}").contains("v9.9.9"), "{err:#}");
    assert!(!dir.path().join("ui.toml").exists());

    init::run_with(
        dir.path(),
        &registry_arg(),
        &source,
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            registry_version: Some("local"),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(dir.path().join("src/ui/theme.rs").is_file());
    // Not listed in (an unreachable) releases.json: chosen by hand, pinned.
    assert!(Config::load(dir.path()).unwrap().pinned);
}

/// Real registry with `button`'s file target replaced.
struct EvilTargetSource {
    inner: DirSource,
    target: RefCell<String>,
}

impl Source for EvilTargetSource {
    fn releases(&self) -> Result<Releases> {
        self.inner.releases()
    }
    fn registry(&self, tag: &str) -> Result<Registry> {
        let mut registry = self.inner.registry(tag)?;
        let button = registry
            .items
            .iter_mut()
            .find(|i| i.name == "button")
            .unwrap();
        button.files = vec![ItemFile {
            source: "crates/registry/src/components/button.rs".into(),
            target: self.target.borrow().clone(),
        }];
        Ok(registry)
    }
    fn file(&self, tag: &str, path: &str) -> Result<String> {
        self.inner.file(tag, path)
    }
}

fn local_config(path: &str) -> Config {
    Config {
        registry: registry_arg(),
        registry_version: "local".into(),
        path: PathBuf::from(path),
        module: "crate::ui".into(),
        pinned: false,
    }
}

fn assert_target_rejected(target: &str) {
    let dir = project();
    let config = local_config("src/ui");
    let source = EvilTargetSource {
        inner: DirSource { root: repo_root() },
        target: RefCell::new(target.to_string()),
    };
    let err = add::run_with(dir.path(), &config, &source, &names(&["button"]), false).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("button") && msg.contains(target), "{msg}");
    assert!(
        !dir.path().join("src").exists(),
        "nothing should be written"
    );
    assert!(!dir.path().join("evil.rs").exists());
}

#[test]
fn add_rejects_parent_dir_target() {
    assert_target_rejected("../evil.rs");
}

#[test]
fn add_rejects_absolute_target() {
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("evil.rs");
    assert_target_rejected(target.to_str().unwrap());
    assert!(!target.exists());
}

#[test]
fn add_rejects_config_path_outside_project() {
    let parent = tempfile::tempdir().unwrap();
    let dir = parent.path().join("app");
    fs::create_dir(&dir).unwrap();
    let config = local_config("../outside");
    let source = DirSource { root: repo_root() };
    let err = add::run_with(&dir, &config, &source, &names(&["button"]), false).unwrap_err();
    assert!(format!("{err:#}").contains("../outside"), "{err:#}");
    assert!(!parent.path().join("outside").exists());
}

#[test]
fn init_rejects_path_outside_project() {
    let dir = project();
    let err = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("../outside"),
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap_err();
    assert!(format!("{err:#}").contains("../outside"), "{err:#}");
    assert!(!dir.path().join("ui.toml").exists());
}

// ---- diff ----

use cli::commands::diff;

fn dir_listing(root: &Path) -> Vec<(PathBuf, std::time::SystemTime, u64)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, std::time::SystemTime, u64)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::metadata(&path).unwrap();
            if meta.is_dir() {
                walk(&path, out);
            } else {
                out.push((path, meta.modified().unwrap(), meta.len()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}

#[test]
fn diff_untouched_file_is_empty() {
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let diffs = diff::run(dir.path(), Some("button"), None).unwrap();
    assert_eq!(diffs.len(), 1);
    assert_eq!(diffs[0].path, PathBuf::from("src/ui/button.rs"));
    assert!(diffs[0].unified.is_empty(), "{}", diffs[0].unified);
}

#[test]
fn diff_shows_user_edit() {
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let original = read(dir.path(), "src/ui/button.rs");
    let line = original
        .lines()
        .find(|l| l.contains("use crate::ui::theme::"))
        .unwrap()
        .to_string();
    let edited = original.replacen(&line, "// my edit", 1);
    fs::write(dir.path().join("src/ui/button.rs"), edited).unwrap();

    let diffs = diff::run(dir.path(), Some("button"), None).unwrap();
    let u = &diffs[0].unified;
    assert!(u.contains("--- a/src/ui/button.rs"), "{u}");
    assert!(u.contains("+++ b/src/ui/button.rs"), "{u}");
    assert!(u.contains(&format!("-{line}")), "{u}");
    assert!(u.contains("+// my edit"), "{u}");
}

#[test]
fn diff_against_with_local_registry_errors_without_comparing() {
    let dir = init_project();
    let config = Config::load(dir.path()).unwrap();
    let source = CountingSource {
        inner: DirSource { root: repo_root() },
        calls: Cell::new(0),
    };
    let err = diff::run_with(dir.path(), &config, &source, None, Some("v0.0.9")).unwrap_err();
    assert_eq!(
        format!("{err:#}"),
        "--against needs a remote registry; a local registry has only its working tree"
    );
    assert_eq!(source.calls.get(), 0, "nothing fetched or compared");
    // Through `run` (local path registry in ui.toml) too.
    let err = diff::run(dir.path(), None, Some("v0.0.9")).unwrap_err();
    assert!(
        format!("{err:#}").contains("--against needs a remote registry"),
        "{err:#}"
    );
    // Without --against, the working tree is the configured registry.
    diff::run_with(dir.path(), &config, &source, None, None).unwrap();
}

#[test]
fn diff_against_unsafe_tag_errors_without_fetching() {
    let dir = init_project();
    let config = Config::load(dir.path()).unwrap();
    // Port 1 refuses connections: the tag error shows nothing was fetched.
    let source = cli::source::HttpSource::new("http://127.0.0.1:1/x");
    let err =
        diff::run_with(dir.path(), &config, &source, None, Some("../../other/main")).unwrap_err();
    assert!(
        format!("{err:#}").contains("invalid registry version `../../other/main`"),
        "{err:#}"
    );
}

#[test]
fn init_with_unsafe_registry_version_saves_nothing() {
    let dir = project();
    for tag in ["../other", "/v1", "v1?x", "v1#x", "v1%2f", "a\\b"] {
        let err = init::run(
            dir.path(),
            &registry_arg(),
            Path::new("src/ui"),
            &Options {
                registry_version: Some(tag),
                ..Options::default()
            },
        )
        .unwrap_err();
        assert!(
            format!("{err:#}").contains("invalid registry version"),
            "{tag}: {err:#}"
        );
        assert!(!dir.path().join("ui.toml").exists(), "{tag}");
        assert!(!dir.path().join("src").exists(), "{tag}");
    }
}

#[test]
fn diff_skips_not_installed_items() {
    // init installs theme only; button was never added.
    let dir = init_project();
    let diffs = diff::run(dir.path(), None, None).unwrap();
    assert_eq!(
        diffs.iter().map(|d| d.item.as_str()).collect::<Vec<_>>(),
        vec!["theme"]
    );
    assert!(diffs[0].unified.is_empty());
    // A known but not installed item yields nothing, and no error.
    assert!(
        diff::run(dir.path(), Some("button"), None)
            .unwrap()
            .is_empty()
    );
    // Once installed it shows up.
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let diffs = diff::run(dir.path(), None, None).unwrap();
    assert!(diffs.iter().any(|d| d.item == "button"));
}

#[test]
fn diff_unknown_item_errors() {
    let dir = init_project();
    let err = diff::run(dir.path(), Some("nope"), None).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("unknown item") && msg.contains("nope"),
        "{msg}"
    );
    assert!(msg.contains("button"), "lists available items: {msg}");
}

#[test]
fn diff_without_config_errors() {
    let dir = project();
    assert!(diff::run(dir.path(), None, None).is_err());
}

#[test]
fn diff_writes_nothing() {
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let p = dir.path().join("src/ui/button.rs");
    fs::write(
        &p,
        format!("{}// edit\n", read(dir.path(), "src/ui/button.rs")),
    )
    .unwrap();
    let before = dir_listing(dir.path());
    let diffs = diff::run(dir.path(), None, None).unwrap();
    assert!(diffs.iter().any(|d| !d.unified.is_empty()));
    assert_eq!(dir_listing(dir.path()), before);
}

#[test]
fn diff_rejects_config_path_outside_project() {
    let parent = tempfile::tempdir().unwrap();
    let dir = parent.path().join("app");
    fs::create_dir(&dir).unwrap();
    let source = DirSource { root: repo_root() };
    let err = diff::run_with(&dir, &local_config("../outside"), &source, None, None).unwrap_err();
    assert!(format!("{err:#}").contains("../outside"), "{err:#}");
}

#[test]
fn diff_rejects_escaping_target_before_reading() {
    let dir = project();
    let source = EvilTargetSource {
        inner: DirSource { root: repo_root() },
        target: RefCell::new("../evil.rs".to_string()),
    };
    let err = diff::run_with(
        dir.path(),
        &local_config("src/ui"),
        &source,
        Some("button"),
        None,
    )
    .unwrap_err();
    assert!(format!("{err:#}").contains("../evil.rs"), "{err:#}");
}

// ---- registry validation ----

/// Real registry, edited by `edit` before it is handed out.
struct EditedSource {
    inner: DirSource,
    edit: fn(&mut Registry),
    fetched: Cell<usize>,
}

impl EditedSource {
    fn new(edit: fn(&mut Registry)) -> Self {
        EditedSource {
            inner: DirSource { root: repo_root() },
            edit,
            fetched: Cell::new(0),
        }
    }
}

impl Source for EditedSource {
    fn releases(&self) -> Result<Releases> {
        self.inner.releases()
    }
    fn registry(&self, tag: &str) -> Result<Registry> {
        let mut registry = self.inner.registry(tag)?;
        (self.edit)(&mut registry);
        Ok(registry)
    }
    fn file(&self, tag: &str, path: &str) -> Result<String> {
        self.fetched.set(self.fetched.get() + 1);
        self.inner.file(tag, path)
    }
}

fn item_mut<'a>(registry: &'a mut Registry, name: &str) -> &'a mut cli::schema::RegistryItem {
    registry.items.iter_mut().find(|i| i.name == name).unwrap()
}

/// `add` and `diff` both refuse the edited registry, naming `item` and
/// `needle`, before fetching or writing anything.
fn assert_registry_rejected(edit: fn(&mut Registry), item: &str, needle: &str) {
    let dir = project();
    let config = local_config("src/ui");
    config.save(dir.path()).unwrap();

    let source = EditedSource::new(edit);
    let err = add::run_with(dir.path(), &config, &source, &names(&["button"]), false).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains(item) && msg.contains(needle), "{msg}");
    assert_eq!(source.fetched.get(), 0, "nothing fetched");
    assert!(!dir.path().join("src").exists(), "nothing written");

    let source = EditedSource::new(edit);
    let err = diff::run_with(dir.path(), &config, &source, None, None).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains(item) && msg.contains(needle), "{msg}");
    assert_eq!(source.fetched.get(), 0, "nothing fetched");
}

#[test]
fn registry_target_mod_rs_rejected() {
    assert_registry_rejected(
        |r| item_mut(r, "button").files[0].target = "mod.rs".into(),
        "button",
        "mod.rs",
    );
}

#[test]
fn registry_target_in_subdir_rejected() {
    assert_registry_rejected(
        |r| item_mut(r, "button").files[0].target = "widgets/button.rs".into(),
        "button",
        "widgets/button.rs",
    );
}

#[test]
fn registry_target_not_ident_rs_rejected() {
    assert_registry_rejected(
        |r| item_mut(r, "button").files[0].target = "my-button.rs".into(),
        "button",
        "my-button.rs",
    );
    assert_registry_rejected(
        |r| item_mut(r, "button").files[0].target = "button.txt".into(),
        "button",
        "button.txt",
    );
    assert_registry_rejected(
        |r| item_mut(r, "button").files[0].target = "type.rs".into(),
        "button",
        "type.rs",
    );
}

#[test]
fn registry_duplicate_target_rejected() {
    assert_registry_rejected(
        |r| item_mut(r, "button").files[0].target = "theme.rs".into(),
        "button",
        "theme.rs",
    );
}

#[test]
fn registry_crate_dep_with_shell_syntax_rejected() {
    assert_registry_rejected(
        |r| {
            item_mut(r, "button").crate_deps = vec![cli::schema::CrateDep {
                name: "foo; rm -rf ~".into(),
                version: "1".into(),
            }]
        },
        "button",
        "foo; rm -rf ~",
    );
    assert_registry_rejected(
        |r| {
            item_mut(r, "button").crate_deps = vec![cli::schema::CrateDep {
                name: "foo".into(),
                version: "1; rm -rf ~".into(),
            }]
        },
        "button",
        "1; rm -rf ~",
    );
}

#[test]
fn registry_init_not_a_path_rejected() {
    assert_registry_rejected(
        |r| item_mut(r, "button").init = Some("button::init(cx); evil".into()),
        "button",
        "button::init(cx); evil",
    );
    assert_registry_rejected(
        |r| item_mut(r, "button").init = Some("::button::init".into()),
        "button",
        "::button::init",
    );
}

#[test]
fn registry_bad_item_name_rejected() {
    assert_registry_rejected(
        |r| {
            item_mut(r, "theme").name = "Theme\u{1b}[31m".into();
            item_mut(r, "button").registry_deps = vec!["Theme\u{1b}[31m".into()];
        },
        "Theme",
        "name",
    );
}

// ---- --overwrite applies only to named items ----

#[test]
fn add_overwrite_leaves_dependency_files_alone() {
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let theme = dir.path().join("src/ui/theme.rs");
    let button = dir.path().join("src/ui/button.rs");
    fs::write(&theme, "// my theme\n").unwrap();
    fs::write(&button, "// my button\n").unwrap();

    let report = add::run(dir.path(), &names(&["button"]), true).unwrap();

    assert_eq!(fs::read_to_string(&theme).unwrap(), "// my theme\n");
    assert!(
        fs::read_to_string(&button)
            .unwrap()
            .contains("use crate::ui::theme::")
    );
    assert_eq!(report.written, vec![PathBuf::from("src/ui/button.rs")]);
    assert_eq!(report.installed, dependency_files("button"));
    assert!(report.skipped.is_empty());
}

#[test]
fn add_overwrite_replaces_dependency_when_named() {
    // `add --all --overwrite` names every item, so everything is replaced.
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let theme = dir.path().join("src/ui/theme.rs");
    let button = dir.path().join("src/ui/button.rs");
    fs::write(&theme, "// my theme\n").unwrap();
    fs::write(&button, "// my button\n").unwrap();

    let all: Vec<String> = list::run(dir.path())
        .unwrap()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let report = add::run(dir.path(), &all, true).unwrap();

    assert_ne!(fs::read_to_string(&theme).unwrap(), "// my theme\n");
    assert_ne!(fs::read_to_string(&button).unwrap(), "// my button\n");
    assert!(report.installed.is_empty());
    assert!(report.skipped.is_empty());
}

#[test]
fn add_named_existing_without_overwrite_is_skipped_dependency_is_installed() {
    let dir = init_project();
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    let report = add::run(dir.path(), &names(&["button"]), false).unwrap();
    assert_eq!(report.skipped, vec![PathBuf::from("src/ui/button.rs")]);
    assert_eq!(report.installed, dependency_files("button"));
}

#[test]
fn add_output_has_no_overwrite_hint_for_dependencies() {
    let dir = init_project();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ui"))
        .args(["add", "button"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("src/ui/theme.rs (already installed)"),
        "{stdout}"
    );
    assert!(!stdout.contains("--overwrite"), "{stdout}");

    // The hint stays for a file of an item the user named.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ui"))
        .args(["add", "button"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("src/ui/button.rs (exists; use --overwrite to replace)"),
        "{stdout}"
    );
}

// ---- renamed gpui dependency ----

#[test]
fn init_with_renamed_gpui_asks_for_extern_crate_alias() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nmy_gpui = { package = \"gpui\", version = \"0.3.0\" }\n",
    )
    .unwrap();
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(
        report.manual_steps.contains(
            &"Add `extern crate my_gpui as gpui;` to src/main.rs (or src/lib.rs)".to_string()
        ),
        "{:?}",
        report.manual_steps
    );
}

#[test]
fn init_with_plain_gpui_has_no_extern_crate_step() {
    let dir = project();
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(
        !report
            .manual_steps
            .iter()
            .any(|s| s.contains("extern crate")),
        "{:?}",
        report.manual_steps
    );
}

#[test]
fn init_with_dashed_renamed_gpui_uses_crate_name() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmy-gpui = { package = \"gpui\", version = \"0.3.0\" }\n",
    )
    .unwrap();
    let report = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            module: Some("crate::ui"),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(
        report
            .manual_steps
            .iter()
            .any(|s| s.contains("`extern crate my_gpui as gpui;`")),
        "{:?}",
        report.manual_steps
    );
}

// ---- --path / --module ----

fn init_at(dir: &Path, path: &str, module: Option<&str>) -> anyhow::Result<cli::commands::Report> {
    init::run(
        dir,
        &registry_arg(),
        Path::new(path),
        &Options {
            module,
            ..Options::default()
        },
    )
}

fn assert_nothing_written(dir: &Path) {
    assert!(!dir.join("ui.toml").exists(), "ui.toml written");
    assert!(!dir.join("src").exists(), "src/ written");
}

#[test]
fn init_accepts_dot_slash_path_and_saves_it_normalized() {
    let dir = project();
    init_at(dir.path(), "./src/ui", None).unwrap();
    let config = Config::load(dir.path()).unwrap();
    assert_eq!(config.path, PathBuf::from("src/ui"));
    assert_eq!(config.module, "crate::ui");
    assert!(dir.path().join("src/ui/theme.rs").is_file());

    let dir = project();
    init_at(dir.path(), "src/./ui/.", Some("crate::ui")).unwrap();
    assert_eq!(
        Config::load(dir.path()).unwrap().path,
        PathBuf::from("src/ui")
    );
}

#[test]
fn init_derives_module_from_path() {
    let dir = project();
    let report = init_at(dir.path(), "src/widgets", None).unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().module, "crate::widgets");
    assert_eq!(
        report.manual_steps,
        vec![
            "Add `mod widgets;` to src/main.rs (or src/lib.rs)".to_string(),
            "Add `widgets::init(cx);` to your app setup".to_string(),
        ]
    );
    add::run(dir.path(), &names(&["button"]), false).unwrap();
    assert!(read(dir.path(), "src/widgets/button.rs").contains("use crate::widgets::theme::"));
}

#[test]
fn init_nested_path_names_parent_module_file() {
    let dir = project();
    let report = init_at(dir.path(), "src/app/ui", None).unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().module, "crate::app::ui");
    assert_eq!(
        report.manual_steps,
        vec![
            "Add `pub mod ui;` to src/app/mod.rs (or src/app.rs)".to_string(),
            "Add `app::ui::init(cx);` to your app setup".to_string(),
        ]
    );
}

#[test]
fn init_rejects_module_not_matching_path() {
    let dir = project();
    let err = init_at(dir.path(), "src/ui", Some("crate::widgets")).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("crate::widgets") && msg.contains("src/ui") && msg.contains("crate::ui"),
        "{msg}"
    );
    assert_nothing_written(dir.path());
}

#[test]
fn init_rejects_invalid_module() {
    for bad in [
        "ui",
        "crate::",
        "crate::my-ui",
        "self::ui",
        "crate::type",
        "crate::ui; evil",
    ] {
        let dir = project();
        let err = init_at(dir.path(), "src/ui", Some(bad)).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains(bad) && msg.contains("--module"),
            "{bad}: {msg}"
        );
        assert_nothing_written(dir.path());
    }
}

#[test]
fn init_rejects_path_that_is_not_a_module_under_src() {
    for (bad, needle) in [
        ("ui", "src/"),
        ("src", "src/"),
        ("src/my-ui", "my-ui"),
        ("lib/ui", "src/"),
    ] {
        let dir = project();
        let err = init_at(dir.path(), bad, None).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("--path") && msg.contains(needle),
            "{bad}: {msg}"
        );
        assert_nothing_written(dir.path());
    }
}

#[test]
fn init_path_errors_name_the_offending_component() {
    let dir = project();
    let err = init_at(dir.path(), "src/../ui", None).unwrap_err();
    assert!(format!("{err:#}").contains("`..`"), "{err:#}");
    let err = init_at(dir.path(), "/tmp/ui", None).unwrap_err();
    assert!(format!("{err:#}").contains("absolute"), "{err:#}");
    let err = init_at(dir.path(), ".", None).unwrap_err();
    assert!(format!("{err:#}").contains("--path"), "{err:#}");
    assert_nothing_written(dir.path());
}

// ---- existing <path>.rs ----

#[test]
fn init_refuses_when_module_file_exists_next_to_target_dir() {
    let dir = project();
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/ui.rs"), "// mine\n").unwrap();

    let err = init_at(dir.path(), "src/ui", None).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("src/ui.rs") && msg.contains("E0761") && msg.contains("--path"),
        "{msg}"
    );
    assert!(!dir.path().join("ui.toml").exists());
    assert!(!dir.path().join("src/ui").exists());
    assert_eq!(read(dir.path(), "src/ui.rs"), "// mine\n");

    // Another directory works.
    init_at(dir.path(), "src/components", None).unwrap();
    assert!(dir.path().join("src/components/theme.rs").is_file());
}

// ---- re-running init after a new release ----

/// Real registry files under any tag, with a releases list the test controls.
struct ReleasesSource {
    inner: DirSource,
    releases: RefCell<Vec<cli::schema::Release>>,
}

impl ReleasesSource {
    fn new(releases: &[(&str, &str)]) -> Self {
        let source = ReleasesSource {
            inner: DirSource { root: repo_root() },
            releases: RefCell::new(Vec::new()),
        };
        source.set(releases);
        source
    }
    /// `(tag, gpui)` pairs; release versions follow list order.
    fn set(&self, releases: &[(&str, &str)]) {
        *self.releases.borrow_mut() = releases
            .iter()
            .enumerate()
            .map(|(i, (tag, gpui))| cli::schema::Release {
                tag: tag.to_string(),
                version: format!("0.{}.0", i + 1),
                gpui: gpui.to_string(),
            })
            .collect();
    }
}

impl Source for ReleasesSource {
    fn releases(&self) -> Result<Releases> {
        Ok(Releases {
            schema: 1,
            releases: self.releases.borrow().clone(),
        })
    }
    fn registry(&self, _tag: &str) -> Result<Registry> {
        self.inner.registry("local")
    }
    fn file(&self, _tag: &str, path: &str) -> Result<String> {
        self.inner.file("local", path)
    }
}

fn init_from(
    dir: &Path,
    source: &ReleasesSource,
    options: &Options,
) -> Result<cli::commands::Report> {
    init::run_with(dir, &registry_arg(), source, Path::new("src/ui"), options)
}

fn set_gpui(dir: &Path, version: &str) {
    fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\ngpui = \"{version}\"\n"),
    )
    .unwrap();
}

#[test]
fn init_rerun_keeps_stored_release_when_a_newer_one_appears() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-old", "0.3.0")]);
    init_from(dir.path(), &source, &Options::default()).unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "v-old");
    let config_before = read(dir.path(), "ui.toml");

    source.set(&[("v-old", "0.3.0"), ("v-new", "0.3.0")]);
    let report = init_from(dir.path(), &source, &Options::default()).unwrap();

    assert_eq!(read(dir.path(), "ui.toml"), config_before);
    assert!(report.skipped.contains(&PathBuf::from("ui.toml")));
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    let warning = &report.warnings[0];
    assert!(
        warning.starts_with("a newer release v-new is available; run `ui init ")
            && warning.ends_with(" --registry-version v-new --force` to switch"),
        "{warning}"
    );

    // The suggested command does switch.
    init_from(
        dir.path(),
        &source,
        &Options {
            registry_version: Some("v-new"),
            force: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "v-new");
    // v-new matches gpui, so following the advice doesn't pin it...
    let config = read(dir.path(), "ui.toml");
    assert!(!config.contains("pinned"), "{config}");

    // ...and it stays under the compatibility check: once gpui moves past
    // it, a plain re-run refuses instead of keeping it.
    set_gpui(dir.path(), "0.4");
    source.set(&[("v-old", "0.3.0"), ("v-new", "0.3.0"), ("v-next", "0.4.0")]);
    let err = init_from(dir.path(), &source, &Options::default()).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("v-new") && msg.contains("no longer matches") && msg.contains("v-next"),
        "{msg}"
    );
    assert_eq!(read(dir.path(), "ui.toml"), config);
}

#[test]
fn init_rerun_errors_when_stored_release_no_longer_matches() {
    let dir = project();
    set_gpui(dir.path(), "0.2");
    let source = ReleasesSource::new(&[("v-old", "0.2.0")]);
    init_from(dir.path(), &source, &Options::default()).unwrap();
    let config_before = read(dir.path(), "ui.toml");

    // The user moved to gpui 0.3, which only the new release supports.
    set_gpui(dir.path(), "0.3");
    source.set(&[("v-old", "0.2.0"), ("v-new", "0.3.0")]);
    let err = init_from(dir.path(), &source, &Options::default()).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("v-old")
            && msg.contains("v-new")
            && msg.contains("`ui init ")
            && msg.contains(" --registry-version v-new --force` to switch"),
        "{msg}"
    );
    assert_eq!(read(dir.path(), "ui.toml"), config_before);

    // A stored tag that was withdrawn from releases.json doesn't match either.
    set_gpui(dir.path(), "0.2");
    source.set(&[("v-other", "0.2.0")]);
    let err = init_from(dir.path(), &source, &Options::default()).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("v-old") && msg.contains("v-other"), "{msg}");
}

#[test]
fn init_rerun_with_nearest_switches_from_a_release_that_no_longer_matches() {
    let dir = project();
    set_gpui(dir.path(), "0.2");
    let source = ReleasesSource::new(&[("v-old", "0.2.0")]);
    init_from(dir.path(), &source, &Options::default()).unwrap();
    let config_before = read(dir.path(), "ui.toml");
    assert!(!config_before.contains("pinned"), "{config_before}");

    // gpui moved to a series no release supports: nothing matches.
    set_gpui(dir.path(), "0.9");
    source.set(&[("v-old", "0.2.0"), ("v-near", "0.5.0")]);

    // Without --nearest it refuses, naming the nearest release but never
    // calling it "the matching release".
    let err = init_from(dir.path(), &source, &Options::default()).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("v-near") && msg.contains("--nearest"), "{msg}");
    assert!(!msg.contains("matching release"), "{msg}");
    assert_eq!(read(dir.path(), "ui.toml"), config_before);

    // With --nearest it switches to the nearest release and pins it.
    let nearest = Options {
        nearest: true,
        ..Options::default()
    };
    let report = init_from(dir.path(), &source, &nearest).unwrap();
    let config = Config::load(dir.path()).unwrap();
    assert_eq!(config.registry_version, "v-near");
    assert!(config.pinned);
    assert!(report.written.contains(&PathBuf::from("ui.toml")));
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    let warning = &report.warnings[0];
    assert!(
        warning.contains("using nearest v-near") && warning.contains("--nearest"),
        "{warning}"
    );
    assert!(!warning.contains("matching release"), "{warning}");

    // A further re-run keeps the pinned nearest release unchanged.
    let config_after = read(dir.path(), "ui.toml");
    init_from(dir.path(), &source, &nearest).unwrap();
    assert_eq!(read(dir.path(), "ui.toml"), config_after);
}

#[test]
fn init_rerun_with_nearest_switches_from_a_withdrawn_release() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-old", "0.3.0")]);
    init_from(dir.path(), &source, &Options::default()).unwrap();

    // The stored tag is withdrawn and nothing matches the new gpui.
    set_gpui(dir.path(), "0.9");
    source.set(&[("v-other", "0.4.0")]);
    let report = init_from(
        dir.path(),
        &source,
        &Options {
            nearest: true,
            ..Options::default()
        },
    )
    .unwrap();
    let config = Config::load(dir.path()).unwrap();
    assert_eq!(config.registry_version, "v-other");
    assert!(config.pinned);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
}

#[test]
fn init_rerun_suggestion_keeps_custom_path() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-old", "0.3.0")]);
    let at_components = |dir: &Path| {
        init::run_with(
            dir,
            &registry_arg(),
            &source,
            Path::new("src/components"),
            &Options::default(),
        )
    };
    at_components(dir.path()).unwrap();
    source.set(&[("v-old", "0.3.0"), ("v-new", "0.3.0")]);
    let report = at_components(dir.path()).unwrap();
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("--path src/components --registry-version v-new --force"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn init_in_member_with_workspace_renamed_gpui_asks_for_alias() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\"]\n\n[workspace.dependencies]\nmy_gpui = { version = \"0.3.0\", package = \"gpui\" }\n",
    )
    .unwrap();
    let member = root.path().join("app");
    fs::create_dir(&member).unwrap();
    fs::write(
        member.join("Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nmy_gpui.workspace = true\n",
    )
    .unwrap();
    let report = init::run(
        &member,
        &registry_arg(),
        Path::new("src/ui"),
        &Options::default(),
    )
    .unwrap();
    assert!(
        report.manual_steps.contains(
            &"Add `extern crate my_gpui as gpui;` to src/main.rs (or src/lib.rs)".to_string()
        ),
        "{:?}",
        report.manual_steps
    );
}

#[test]
fn init_failed_theme_fetch_leaves_no_partial_setup() {
    let dir = project();
    let source = FailingSource {
        inner: DirSource { root: repo_root() },
        fail_on: 1,
        fetched: Cell::new(0),
    };
    let err = init::run_with(
        dir.path(),
        &registry_arg(),
        &source,
        Path::new("src/ui"),
        &Options::default(),
    )
    .unwrap_err();
    assert!(
        format!("{err:#}").contains("simulated network failure"),
        "{err:#}"
    );
    assert!(!dir.path().join("ui.toml").exists(), "ui.toml written");
    assert!(!dir.path().join("src/ui").exists(), "src/ui written");

    // Nothing is left behind that would block a retry.
    init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options::default(),
    )
    .unwrap();
    assert!(dir.path().join("ui.toml").is_file());
}

#[test]
fn init_with_malformed_ui_toml_reports_parse_error() {
    let dir = project();
    let config_file = dir.path().join("ui.toml");
    fs::write(&config_file, "registry = \"x\"\nthis is = = not toml\n").unwrap();

    let err = init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options::default(),
    )
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains(&config_file.display().to_string()), "{msg}");
    assert!(msg.contains("TOML parse error"), "{msg}");
    assert!(!msg.contains("different settings"), "{msg}");
    assert!(msg.contains("or pass --force to replace it"), "{msg}");
    assert_eq!(
        fs::read_to_string(&config_file).unwrap(),
        "registry = \"x\"\nthis is = = not toml\n"
    );
    assert!(!dir.path().join("src").exists());

    // --force replaces it.
    init::run(
        dir.path(),
        &registry_arg(),
        Path::new("src/ui"),
        &Options {
            force: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(
        Config::load(dir.path()).unwrap().path,
        PathBuf::from("src/ui")
    );
}

// ---- releases chosen on purpose (pinned) ----

#[test]
fn init_rerun_after_nearest_keeps_stored_release_when_a_closer_one_appears() {
    let dir = project();
    set_gpui(dir.path(), "0.9");
    let nearest = Options {
        nearest: true,
        ..Options::default()
    };
    let source = ReleasesSource::new(&[("v-a", "0.3.0")]);
    init_from(dir.path(), &source, &nearest).unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "v-a");
    let config_before = read(dir.path(), "ui.toml");
    assert!(config_before.contains("pinned = true"), "{config_before}");

    source.set(&[("v-a", "0.3.0"), ("v-b", "0.5.0")]);
    init_from(dir.path(), &source, &nearest).unwrap();
    assert_eq!(read(dir.path(), "ui.toml"), config_before);
}

#[test]
fn init_rerun_after_registry_version_keeps_stored_release() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-old", "0.2.0"), ("v-new", "0.3.0")]);
    init_from(
        dir.path(),
        &source,
        &Options {
            registry_version: Some("v-old"),
            ..Options::default()
        },
    )
    .unwrap();
    let config_before = read(dir.path(), "ui.toml");
    assert!(config_before.contains("pinned = true"), "{config_before}");

    // A plain re-run keeps the pinned release, though v-new matches gpui.
    let report = init_from(dir.path(), &source, &Options::default()).unwrap();
    assert_eq!(read(dir.path(), "ui.toml"), config_before);
    assert!(report.skipped.contains(&PathBuf::from("ui.toml")));
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("v-old") && report.warnings[0].contains("v-new"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn init_rerun_with_pinned_release_gone_from_releases_errors() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-old", "0.2.0"), ("v-new", "0.3.0")]);
    init_from(
        dir.path(),
        &source,
        &Options {
            registry_version: Some("v-old"),
            ..Options::default()
        },
    )
    .unwrap();
    let config_before = read(dir.path(), "ui.toml");

    source.set(&[("v-new", "0.3.0")]);
    let err = init_from(dir.path(), &source, &Options::default()).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("v-old")
            && msg.contains("releases.json")
            && msg.contains("--registry-version v-old")
            && msg.contains("--registry-version v-new --force"),
        "{msg}"
    );
    assert_eq!(read(dir.path(), "ui.toml"), config_before);
}

#[test]
fn plain_init_does_not_pin() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-a", "0.3.0")]);
    init_from(dir.path(), &source, &Options::default()).unwrap();
    assert!(!read(dir.path(), "ui.toml").contains("pinned"));
}

#[test]
fn init_reports_conflicting_ui_toml_before_release_problems() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-a", "0.3.0")]);
    init_from(dir.path(), &source, &Options::default()).unwrap();
    let config_before = read(dir.path(), "ui.toml");

    // Different --path, and no release matches the gpui any more.
    set_gpui(dir.path(), "0.9");
    let err = init::run_with(
        dir.path(),
        &registry_arg(),
        &source,
        Path::new("src/components"),
        &Options::default(),
    )
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("already exists with different settings"),
        "{msg}"
    );
    assert!(!msg.contains("no registry release matches"), "{msg}");
    assert_eq!(read(dir.path(), "ui.toml"), config_before);
}

/// Real registry; counts every call.
struct CountingSource {
    inner: DirSource,
    calls: Cell<usize>,
}

impl Source for CountingSource {
    fn supports_tags(&self) -> bool {
        self.inner.supports_tags()
    }
    fn releases(&self) -> Result<Releases> {
        self.calls.set(self.calls.get() + 1);
        self.inner.releases()
    }
    fn registry(&self, tag: &str) -> Result<Registry> {
        self.calls.set(self.calls.get() + 1);
        self.inner.registry(tag)
    }
    fn file(&self, tag: &str, path: &str) -> Result<String> {
        self.calls.set(self.calls.get() + 1);
        self.inner.file(tag, path)
    }
}

#[test]
fn init_with_placeholder_default_registry_fails_without_fetching() {
    assert!(
        cli::consts::default_registry_is_placeholder(),
        "DEFAULT_REGISTRY_URL is real now: drop this test (it covers the placeholder build)"
    );
    let dir = project();
    let source = CountingSource {
        inner: DirSource { root: repo_root() },
        calls: Cell::new(0),
    };
    for options in [
        Options::default(),
        Options {
            registry_version: Some("local"),
            ..Options::default()
        },
    ] {
        let err = init::run_with(
            dir.path(),
            cli::consts::DEFAULT_REGISTRY_URL,
            &source,
            Path::new("src/ui"),
            &options,
        )
        .unwrap_err();
        assert_eq!(
            format!("{err:#}"),
            "No default registry is configured in this build yet; pass `--registry <url-or-path>`."
        );
    }
    assert_eq!(source.calls.get(), 0, "no registry request");
    assert!(!dir.path().join("ui.toml").exists());
    assert!(!dir.path().join("src").exists());

    // An explicit registry still works.
    init::run_with(
        dir.path(),
        &registry_arg(),
        &source,
        Path::new("src/ui"),
        &Options::default(),
    )
    .unwrap();
}

#[test]
fn init_warns_about_releases_it_cannot_read() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-req", "0.3"), ("v-good", "0.3.0")]);
    let report = init_from(dir.path(), &source, &Options::default()).unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "v-good");
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("v-req") && report.warnings[0].contains("`0.3`"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn init_with_only_unreadable_releases_says_why() {
    let dir = project();
    let source = ReleasesSource::new(&[("v-req", "^0.3.0")]);
    let err = init_from(dir.path(), &source, &Options::default()).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("v-req") && msg.contains("^0.3.0") && !msg.contains("no releases published"),
        "{msg}"
    );
    assert!(!dir.path().join("ui.toml").exists());
}

#[test]
fn init_matches_the_gpui_cargo_resolves() {
    let source = ReleasesSource::new(&[("v-03", "0.3.0"), ("v-04", "0.4.0")]);

    // No Cargo.lock: `>=0.3` resolves to the newest gpui, 0.4.
    let dir = project();
    set_gpui(dir.path(), ">=0.3");
    init_from(dir.path(), &source, &Options::default()).unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "v-04");

    // Cargo.lock pins 0.3.1: that is what the project builds with.
    let dir = project();
    set_gpui(dir.path(), ">=0.3");
    fs::write(
        dir.path().join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"gpui\"\nversion = \"0.3.1\"\n",
    )
    .unwrap();
    init_from(dir.path(), &source, &Options::default()).unwrap();
    assert_eq!(Config::load(dir.path()).unwrap().registry_version, "v-03");
}

#[test]
fn add_item_with_several_files_handles_init_once() {
    let dir = init_project();
    let modrs = dir.path().join("src/ui/mod.rs");
    let without_init_marker = read(dir.path(), "src/ui/mod.rs").replace("    // ui:init\n", "");
    fs::write(&modrs, &without_init_marker).unwrap();

    // button with two files and an init.
    let source = EditedSource::new(|r| {
        let button = item_mut(r, "button");
        let source = button.files[0].source.clone();
        button.files.push(ItemFile {
            source,
            target: "button_extra.rs".into(),
        });
        button.init = Some("button::init".into());
    });
    let config = Config::load(dir.path()).unwrap();
    let report = add::run_with(dir.path(), &config, &source, &names(&["button"]), false).unwrap();

    let after = read(dir.path(), "src/ui/mod.rs");
    assert!(
        after.contains("pub mod button;\npub mod button_extra;\n"),
        "{after}"
    );
    assert_eq!(
        report.manual_steps,
        vec!["Add `button::init(cx);` to src/ui/mod.rs".to_string()]
    );

    // With the marker back, the init call is inserted exactly once.
    fs::write(
        &modrs,
        read(dir.path(), "src/ui/mod.rs").replace(
            "pub fn init(cx: &mut gpui::App) {\n",
            "pub fn init(cx: &mut gpui::App) {\n    // ui:init\n",
        ),
    )
    .unwrap();
    let report = add::run_with(dir.path(), &config, &source, &names(&["button"]), false).unwrap();
    assert!(report.manual_steps.is_empty(), "{:?}", report.manual_steps);
    assert_eq!(
        read(dir.path(), "src/ui/mod.rs")
            .matches("button::init(cx);")
            .count(),
        1
    );
}
