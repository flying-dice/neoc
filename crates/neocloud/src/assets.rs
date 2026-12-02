//! Everything the binary carries with it: the console (built by `build.rs`) and the app templates that
//! `neocloud init` writes out (the `examples/` directory).

use axum::{
    body::Body,
    http::{HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;
use std::path::PathBuf;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/console/dist"]
struct Console;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/examples"]
#[exclude = "*/node_modules/*"]
pub struct Templates;

/// Serve the console at `/console/*`: the embedded build, or `NEOCLOUD_CONSOLE_DIR` when set (a console under
/// development). Unknown paths get `index.html`, so the console's own routes survive a reload.
pub async fn console(dir: Option<PathBuf>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches("/console").trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let (bytes, served) = match &dir {
        Some(dir) => match tokio::fs::read(dir.join(path)).await {
            Ok(bytes) => (Some(bytes), path),
            Err(_) => (tokio::fs::read(dir.join("index.html")).await.ok(), "index.html"),
        },
        None => match Console::get(path) {
            Some(file) => (Some(file.data.into_owned()), path),
            None => (Console::get("index.html").map(|f| f.data.into_owned()), "index.html"),
        },
    };
    let Some(bytes) = bytes else {
        return (StatusCode::NOT_FOUND, "the console is not available").into_response();
    };
    let mime = mime_guess::from_path(served).first_or_octet_stream();
    // hashed assets never change; index.html must always be fresh
    let cache = if served.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let mut response = Response::new(Body::from(bytes));
    if let Ok(value) = HeaderValue::from_str(mime.as_ref()) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}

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
        } else if (path.ends_with(".luau") || path.starts_with("public/"))
            && let Ok(text) = String::from_utf8(bytes)
        {
            sources.insert(path, serde_json::Value::String(text));
        }
    }
    body.insert("files".to_owned(), serde_json::Value::Object(sources));
    Some(serde_json::Value::Object(body))
}
