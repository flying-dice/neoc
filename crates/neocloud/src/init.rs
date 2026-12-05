//! `neocloud init`: write an app directory from a bundled template.

#![allow(clippy::print_stdout)]

use crate::{assets, terminal::paint};
use anyhow::bail;
use neocloud_domain::bundle::valid_app;
use serde_json::{Map, Value, json};
use std::path::Path;

pub fn run(dir: &Path, template: &str, force: bool) -> anyhow::Result<()> {
    let files = assets::template(template);
    if files.is_empty() {
        bail!("no template `{template}`: use one of {}", assets::template_names().join(", "));
    }
    let name = dir.file_name().map_or_default(|n| n.to_string_lossy().to_lowercase());
    if !valid_app(&name) {
        bail!("`{name}` can't be an app name: use lowercase letters, digits and inner hyphens");
    }
    if dir.exists() && std::fs::read_dir(dir)?.next().is_some() && !force {
        bail!("{} already has files (use --force to write into it)", dir.display());
    }
    for (path, bytes) in files {
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if path == "neocloud.json" {
            // the app takes the directory's name
            let mut settings: Map<String, Value> = serde_json::from_slice(&bytes).unwrap_or_default();
            settings.insert("app".to_owned(), json!(name));
            std::fs::write(&target, serde_json::to_string_pretty(&settings)? + "\n")?;
        } else {
            std::fs::write(&target, bytes)?;
        }
    }
    if !dir.join("neocloud.json").exists() {
        std::fs::write(
            dir.join("neocloud.json"),
            serde_json::to_string_pretty(&json!({ "app": name }))? + "\n",
        )?;
    }
    println!("{} created {} from the {template} template", paint("32", "✓"), dir.display());
    println!("  neocloud dev {}", dir.display());
    Ok(())
}
