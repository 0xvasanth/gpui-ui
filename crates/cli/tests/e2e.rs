//! End-to-end compile gate: `ui init` + `ui add --all` must yield code that
//! builds in a fresh GPUI project that is not part of this workspace.
//!
//! Slow (first run compiles gpui), so it is `#[ignore]`d:
//! `cargo test -p cli --test e2e -- --ignored`

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MAIN_RS: &str = r#"mod ui;

use gpui::{Context, IntoElement, Render, Window, WindowOptions, prelude::*};

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        ui::button::Button::new("b").label("Hi")
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        ui::init(cx);
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Demo))
            .detach_and_log_err(cx);
    });
}
"#;

const CARGO_TOML: &str = "[package]\nname = \"e2e_app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
[dependencies]\ngpui = \"0.3.0\"\ngpui_platform = { version = \"0.3.0\", features = [\"runtime_shaders\"] }\n";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The channel pinned in the workspace's rust-toolchain.toml; the temp project
/// is outside the repo so that file does not apply to it.
fn pinned_toolchain() -> String {
    let text = fs::read_to_string(workspace_root().join("rust-toolchain.toml")).unwrap();
    text.lines()
        .find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "channel").then(|| v.trim().trim_matches('"').to_string())
        })
        .expect("channel in rust-toolchain.toml")
}

fn run_ok(mut cmd: Command, what: &str) {
    let out = cmd
        .output()
        .unwrap_or_else(|e| panic!("failed to spawn `{what}`: {e}"));
    assert!(
        out.status.success(),
        "`{what}` failed ({})\n--- stdout ---\n{}\n--- stderr ---\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn ui(project: &Path, args: &[&str]) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ui"));
    cmd.args(args).current_dir(project);
    run_ok(cmd, &format!("ui {}", args.join(" ")));
}

#[test]
#[ignore = "slow: compiles gpui in a fresh project"]
fn fresh_project_init_add_all_builds() {
    let root = workspace_root();
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path();
    fs::create_dir(project.join("src")).unwrap();
    fs::write(project.join("Cargo.toml"), CARGO_TOML).unwrap();
    fs::write(project.join("src/main.rs"), MAIN_RS).unwrap();
    // Pin transitive deps to the workspace's resolution so upstream releases
    // can't break CI; cargo prunes entries the temp project doesn't use.
    fs::copy(root.join("Cargo.lock"), project.join("Cargo.lock")).unwrap();

    let registry = root.display().to_string();
    ui(project, &["init", "--registry", &registry]);
    ui(project, &["add", "--all"]);

    let ui_mod = fs::read_to_string(project.join("src/ui/mod.rs")).unwrap();
    assert!(ui_mod.contains("pub mod button;"), "mod.rs:\n{ui_mod}");
    assert!(ui_mod.contains("theme::init(cx);"), "mod.rs:\n{ui_mod}");
    let button = fs::read_to_string(project.join("src/ui/button.rs")).unwrap();
    assert!(button.contains("crate::ui::theme"), "button.rs:\n{button}");

    // Both the app and its test build must be warning-free: users run
    // `cargo test` / clippy on code we copied in. Dependencies are lint-capped,
    // so `-Dwarnings` only bites on the project's own (copied) code.
    let target = root.join("target/e2e");
    run_ok(cargo(project, &target, &["build"]), "cargo build");
    run_ok(
        cargo(project, &target, &["test", "--no-run"]),
        "cargo test --no-run",
    );
}

/// `cargo <args>` in `project`, isolated from the outer cargo invocation.
fn cargo(project: &Path, target: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.args(args)
        .current_dir(project)
        .env("CARGO_TARGET_DIR", target)
        .env("RUSTUP_TOOLCHAIN", pinned_toolchain())
        .env("RUSTFLAGS", "-Dwarnings")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("CARGO_MANIFEST_DIR");
    for (key, _) in std::env::vars_os().filter_map(|(k, v)| Some((k.to_str()?.to_string(), v))) {
        if key.starts_with("CARGO_PKG_") || key.starts_with("CARGO_BIN_EXE_") {
            cmd.env_remove(key);
        }
    }
    cmd
}
