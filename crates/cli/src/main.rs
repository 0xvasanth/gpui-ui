use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use cli::commands::diff::FileDiff;
use cli::commands::{self, Report};
use cli::consts::{DEFAULT_PATH, DEFAULT_REGISTRY_URL, TOOL_NAME};
use cli::output::{render_report, sanitize_for_terminal as safe};

#[derive(Parser)]
#[command(name = TOOL_NAME, version, about = "Copy GPUI components into your project")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Set this project up: write the config, the ui module and the theme.
    Init {
        /// Registry base URL, or a path to a local registry checkout.
        #[arg(long, default_value = DEFAULT_REGISTRY_URL)]
        registry: String,
        /// Directory for installed components, relative to the project root.
        #[arg(long, default_value = DEFAULT_PATH)]
        path: PathBuf,
        /// Rust module path of that directory (default: derived from --path,
        /// e.g. src/app/ui -> crate::app::ui).
        #[arg(long)]
        module: Option<String>,
        /// Use this registry release instead of the one matching your gpui.
        #[arg(long)]
        registry_version: Option<String>,
        /// Overwrite an existing ui.toml that has different settings.
        #[arg(long)]
        force: bool,
        /// Use the nearest release when none matches your gpui (untested).
        #[arg(long)]
        nearest: bool,
    },
    /// Copy components (and what they depend on) into the project.
    Add {
        /// Components to add.
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        items: Vec<String>,
        /// Add every component in the registry.
        #[arg(long)]
        all: bool,
        /// Replace existing files of the named components (files of
        /// dependencies you didn't name are never replaced).
        #[arg(long)]
        overwrite: bool,
    },
    /// Show how your copies differ from upstream.
    Diff {
        /// Component to diff (default: every installed component).
        item: Option<String>,
        /// Compare against this registry release instead of the configured one.
        #[arg(long)]
        against: Option<String>,
    },
    /// List the components available in the registry.
    List,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {}", safe(&format!("{e:#}")));
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<()> {
    let dir = std::env::current_dir()?;
    match cli.command {
        Command::Init {
            registry,
            path,
            module,
            registry_version,
            force,
            nearest,
        } => {
            let options = commands::init::Options {
                module: module.as_deref(),
                registry_version: registry_version.as_deref(),
                force,
                nearest,
            };
            let report = commands::init::run(&dir, &registry, &path, &options)?;
            print_report(&report);
        }
        Command::Add {
            items,
            all,
            overwrite,
        } => {
            let items = if all {
                commands::list::run(&dir)?
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect()
            } else {
                items
            };
            print_report(&commands::add::run(&dir, &items, overwrite)?);
        }
        Command::Diff { item, against } => {
            let diffs = commands::diff::run(&dir, item.as_deref(), against.as_deref())?;
            print_diffs(&diffs, item.as_deref());
        }
        Command::List => {
            for (name, kind) in commands::list::run(&dir)? {
                println!("{:<20} {}", safe(&name), format!("{kind:?}").to_lowercase());
            }
        }
    }
    Ok(())
}

fn print_diffs(diffs: &[FileDiff], item: Option<&str>) {
    if diffs.is_empty() {
        match item {
            Some(name) => println!("`{}` is not installed", safe(name)),
            None => println!("nothing installed"),
        }
        return;
    }
    let mut seen: Vec<&str> = Vec::new();
    for d in diffs {
        if !seen.contains(&d.item.as_str()) {
            seen.push(&d.item);
        }
    }
    for item in seen {
        let changed: Vec<&FileDiff> = diffs
            .iter()
            .filter(|d| d.item == item && !d.unified.is_empty())
            .collect();
        if changed.is_empty() {
            println!("{}: up to date", safe(item));
        }
        for d in changed {
            print!("{}", safe(&d.unified));
        }
    }
}

fn print_report(report: &Report) {
    print!("{}", render_report(report));
}
