//! Install a configured app release, or use the standalone package tools on the client and send the sealed revision.
#![allow(clippy::print_stdout)]

#[cfg(test)]
mod tests;

use crate::client::Client;
use anyhow::{Context as _, bail};
use neoc_package::ntar::Target;
use serde_json::json;
use std::{ffi::OsStr, path::Path, process::Command};

pub async fn run(client: &Client, name: &str, app: Option<&str>, dir: Option<&Path>) -> anyhow::Result<()> {
    let result = if let Some(app) = app {
        neocloud_domain::bundle::check_app(app).map_err(anyhow::Error::msg)?;
        let platform = client.send("GET", "/api/platform", None).await?;
        let target = platform["target"]
            .as_str()
            .and_then(Target::parse)
            .context("this node does not advertise a supported sealed-app target")?;
        let dir =
            dir.unwrap_or(Path::new(".")).canonicalize().context("locating the app source directory")?;
        let apps = client.send("GET", "/api/apps", None).await?;
        let revisions = apps["apps"].as_object().context("node did not return the active app revisions")?;
        let base = match revisions.get(app) {
            Some(value) => value.as_str().context("node did not return the app revision as a string")?,
            None => "",
        };
        let package = name.to_owned();
        let neoc = std::env::var_os("NEOC_BIN").unwrap_or_else(|| "neoc".into());
        let bytes = tokio::task::spawn_blocking(move || seal(&dir, &package, target, &neoc)).await??;
        client.install_package(app, name, base, bytes).await?
    } else {
        client.send("POST", "/api/installs", Some(json!({"name": name}))).await?
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

fn seal(project: &Path, name: &str, target: Target, neoc: &OsStr) -> anyhow::Result<Vec<u8>> {
    let output = tempfile::tempdir()?;
    let command = |command: &mut Command| -> anyhow::Result<()> {
        let status = command
            .current_dir(project)
            .output()
            .context("starting neoc: install the matching neoc executable or set NEOC_BIN")?;
        if !status.status.success() {
            bail!("could not prepare {name}: {}", String::from_utf8_lossy(&status.stderr).trim());
        }
        Ok(())
    };
    command(Command::new(neoc).args(["install", "--target", target.as_str(), "--", name]))?;
    command(Command::new(neoc).args(["build", "--target", target.as_str(), "--out"]).arg(output.path()))?;
    // A fresh output directory and exactly one target identify the newly built archive.
    let mut files = output.path().read_dir()?;
    let archive = files.next().transpose()?.context("neoc build produced no archive")?.path();
    if files.next().is_some() || !crate::package::is_ntar(&archive) {
        bail!("neoc build must produce one sealed app for {target}");
    }
    Ok(std::fs::read(archive)?)
}
