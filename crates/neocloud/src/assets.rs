//! Everything the binary carries with it: the console (built by `build.rs`) and the app templates that
//! `neocloud init` writes out (the `examples/` directory: only templates a user starts from belong there, since every
//! directory in it is offered; test fixtures live in `spec/neocloud/fixtures/`). The control API reaches them through
//! its `Assets` trait.

use neocloud_api::Assets;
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

/// A template as a deployment body: its `.luau` modules and `public/` files, plus its `neocloud.json` settings (less
/// the name, which the caller picks). `None` for an unknown template.
pub fn template_bundle(name: &str) -> Option<serde_json::Value> {
    let files = template(name);
    if files.is_empty() {
        return None;
    }
    let mut body = serde_json::Map::new();
    let mut sources = serde_json::Map::new();
    for (path, bytes) in files {
        if path == "neocloud.json" {
            if let Ok(serde_json::Value::Object(settings)) = serde_json::from_slice(&bytes) {
                body.extend(settings.into_iter().filter(|(key, _)| key != "app"));
            }
        } else if neocloud_domain::bundle::wanted(&path)
            && let Ok(text) = String::from_utf8(bytes)
        {
            sources.insert(path, serde_json::Value::String(text));
        }
    }
    body.insert("files".to_owned(), serde_json::Value::Object(sources));
    Some(serde_json::Value::Object(body))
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

    fn template_bundle(&self, name: &str) -> Option<serde_json::Value> {
        template_bundle(name)
    }
}
