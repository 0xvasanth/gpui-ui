mod generate;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the repo root")
        .to_path_buf()
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("registry") => {
            let check = match args.get(1).map(String::as_str) {
                None => false,
                Some("--check") => true,
                Some(other) => bail!("unknown flag `{other}`"),
            };
            registry(&repo_root(), check)
        }
        _ => bail!("usage: cargo xtask registry [--check]"),
    }
}

fn registry(root: &Path, check: bool) -> Result<()> {
    let registry = generate::generate(root)?;
    let mut json = serde_json::to_string_pretty(&registry)?;
    json.push('\n');
    let path = root.join("registry.json");
    if check {
        let on_disk = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        if on_disk != json {
            bail!("registry.json is out of date; run `cargo xtask registry`");
        }
        println!("registry.json is up to date");
    } else {
        std::fs::write(&path, json).with_context(|| format!("writing {}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}
