//! The console at `/console/*`: the embedded build, or `NEOCLOUD_CONSOLE_DIR` when set (a console under development).

use crate::Assets;
use axum::{
    body::Body,
    http::{HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use std::{
    path::{Component, Path, PathBuf},
    sync::Arc,
};

/// `rel` under `root`, only when every part of it is a plain name: no `..`, no root, no drive prefix.
fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    rel.components().all(|part| matches!(part, Component::Normal(_))).then(|| root.join(rel))
}

/// Unknown paths get `index.html`, so the console's own routes survive a reload.
pub async fn serve(dir: Option<PathBuf>, assets: Arc<dyn Assets>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches("/console").trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let (bytes, served) = match &dir {
        Some(dir) => {
            let Some(file) = safe_join(dir, path) else {
                return (StatusCode::NOT_FOUND, "no such file").into_response();
            };
            match tokio::fs::read(file).await {
                Ok(bytes) => (Some(bytes), path),
                Err(_) => (tokio::fs::read(dir.join("index.html")).await.ok(), "index.html"),
            }
        }
        None => match assets.console_file(path) {
            Some(bytes) => (Some(bytes), path),
            None => (assets.console_file("index.html"), "index.html"),
        },
    };
    let Some(bytes) = bytes else {
        return (StatusCode::NOT_FOUND, "the console is not available").into_response();
    };
    let mime = mime_guess::from_path(served).first_or_octet_stream();
    // hashed assets never change; index.html must always be fresh
    let cache =
        if served.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let mut response = Response::new(Body::from(bytes));
    if let Ok(value) = HeaderValue::from_str(mime.as_ref()) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_refuses_anything_but_plain_names() {
        let root = Path::new("/srv/console");
        assert_eq!(safe_join(root, "assets/app.js"), Some(PathBuf::from("/srv/console/assets/app.js")));
        assert_eq!(safe_join(root, "../../etc/passwd"), None);
        assert_eq!(safe_join(root, "assets/../../x"), None);
        assert_eq!(safe_join(root, "/etc/passwd"), None);
    }
}
