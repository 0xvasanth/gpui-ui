use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use cli::commands::diff::FileDiff;
use cli::commands::{self, Report};
use cli::consts::{CONFIG_FILE, DEFAULT_REGISTRY_URL, TOOL_NAME};
use cli::output::sanitize_for_terminal as safe;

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
        #[arg(long, default_value = "src/ui")]
        path: PathBuf,
        /// Rust module path of that directory (default: derived from --path,
        /// e.g. src/app/ui -> crate::app::ui).
        #[arg(long)]
        module: Option<String>,
        /// Use this registry release instead of the one matching your gpui.
        #[arg(long)]
        registry_version: Option<String>,
        /// Use the nearest release when none matches your gpui.
        #[arg(long)]
        force: bool,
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
        } => {
            let report = commands::init::run(
                &dir,
                &registry,
                &path,
                module.as_deref(),
                registry_version.as_deref(),
                force,
            )?;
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
    for path in &report.written {
        println!("wrote    {}", safe(&path.display().to_string()));
    }
    for path in &report.skipped {
        if path.as_os_str() == CONFIG_FILE {
            println!("kept     {} (unchanged)", safe(&path.display().to_string()));
        } else {
            println!(
                "skipped  {} (exists; use --overwrite to replace)",
                safe(&path.display().to_string())
            );
        }
    }
    for path in &report.installed {
        println!(
            "kept     {} (already installed)",
            safe(&path.display().to_string())
        );
    }
    for warning in &report.warnings {
        println!("warning: {}", safe(warning));
    }
    if !report.crate_deps.is_empty() {
        println!("\nAdd these crate dependencies:");
        for dep in &report.crate_deps {
            println!("  cargo add {}@{}", safe(&dep.name), safe(&dep.version));
        }
    }
    if !report.manual_steps.is_empty() {
        println!("\nNext steps:");
        for (i, step) in report.manual_steps.iter().enumerate() {
            println!("  {}. {}", i + 1, safe(step));
        }
    }
}
