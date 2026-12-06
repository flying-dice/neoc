//! Everything the binary carries with it: the console (built by `build.rs`) and the app templates that
//! `neocloud init` writes out (the `examples/` directory: only templates a user starts from belong there, since every
//! directory in it is offered; test fixtures live in `spec/neocloud/fixtures/`). The control API reaches them through
//! its `Assets` trait.

use neoc_package::Package;
use neocloud_api::Assets;
use neocloud_domain::bundle::AppFiles;
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/console/dist"]
struct Console;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/examples"]
#[exclude = "*/node_modules/*"]
pub struct Templates;

/// The template names `neocloud init --template` accepts (each top-level directory under `examples/`).
pub fn template_names() -> Vec<String> {
    let mut names: Vec<String> =
        Templates::iter().filter_map(|path| path.split('/').next().map(str::to_owned)).collect();
    names.sort();
    names.dedup();
    names
}

/// A template's files, relative to its directory.
pub fn template(name: &str) -> Vec<(String, Vec<u8>)> {
    let prefix = format!("{name}/");
    Templates::iter()
        .filter_map(|path| {
            let relative = path.strip_prefix(&prefix)?.to_owned();
            Some((relative, Templates::get(&path)?.data.into_owned()))
        })
        .collect()
}

/// A template as a deployment body's settings, read as every deploy is (`AppFiles::from_package`: `allow` as `apis`,
/// `main` as `entry`, native libraries refused, the name left to the caller). `None` for an unknown template.
pub fn template_bundle(name: &str) -> Option<Result<serde_json::Map<String, serde_json::Value>, String>> {
    let files = template(name);
    if files.is_empty() {
        return None;
    }
    Some(AppFiles::from_package(Package::from_files(files)).map(|app| app.body))
}

/// The assets embedded in this binary, offered to the control API.
pub struct Embedded;

impl Assets for Embedded {
    fn console_file(&self, path: &str) -> Option<Vec<u8>> {
        Console::get(path).map(|file| file.data.into_owned())
    }

    fn template_names(&self) -> Vec<String> {
        template_names()
    }

    fn template_bundle(
        &self,
        name: &str,
    ) -> Option<Result<serde_json::Map<String, serde_json::Value>, String>> {
        template_bundle(name)
    }
}
