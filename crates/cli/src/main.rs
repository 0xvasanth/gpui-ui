use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use cli::commands::diff::FileDiff;
use cli::commands::{self, Report};
use cli::consts::{CONFIG_FILE, DEFAULT_REGISTRY_URL, TOOL_NAME};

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
        /// Rust module path of that directory.
        #[arg(long, default_value = "crate::ui")]
        module: String,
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
        /// Replace files that already exist.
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
            eprintln!("error: {e:#}");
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
                &module,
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
            print_diffs(&diffs);
        }
        Command::List => {
            for (name, kind) in commands::list::run(&dir)? {
                println!("{name:<20} {}", format!("{kind:?}").to_lowercase());
            }
        }
    }
    Ok(())
}

fn print_diffs(diffs: &[FileDiff]) {
    if diffs.is_empty() {
        println!("nothing installed");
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
            println!("{item}: up to date");
        }
        for d in changed {
            print!("{}", d.unified);
        }
    }
}

fn print_report(report: &Report) {
    for path in &report.written {
        println!("wrote    {}", path.display());
    }
    for path in &report.skipped {
        if path.as_os_str() == CONFIG_FILE {
            println!("kept     {} (unchanged)", path.display());
        } else {
            println!(
                "skipped  {} (exists; use --overwrite to replace)",
                path.display()
            );
        }
    }
    for warning in &report.warnings {
        println!("warning: {warning}");
    }
    if !report.crate_deps.is_empty() {
        println!("\nAdd these crate dependencies:");
        for dep in &report.crate_deps {
            println!("  cargo add {}@{}", dep.name, dep.version);
        }
    }
    if !report.manual_steps.is_empty() {
        println!("\nNext steps:");
        for (i, step) in report.manual_steps.iter().enumerate() {
            println!("  {}. {step}", i + 1);
        }
    }
}
