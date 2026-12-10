use super::run;
use crate::client::Client;
use axum::{
    Json, Router,
    http::StatusCode,
    routing::{get, post},
};
use serde_json::{Value, json};
use std::path::Path;
use tokio::net::TcpListener;

async fn node(routes: Router) -> Client {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    Client::new(&format!("http://{address}"), None)
}

#[tokio::test]
async fn the_node_must_advertise_a_supported_target_before_preparing_a_dependency() {
    for platform in [json!({}), json!({"target":"unavailable"})] {
        let client =
            node(Router::new().route("/api/platform", get(move || async move { Json(platform) }))).await;
        let error = run(&client, "owner/colour", Some("paint"), None).await.unwrap_err();
        assert!(error.to_string().contains("supported sealed-app target"));
    }
}

#[tokio::test]
async fn an_unavailable_source_directory_stops_the_client_before_admission() {
    let root = tempfile::tempdir().unwrap();
    let client =
        node(Router::new().route("/api/platform", get(|| async { Json(json!({"target":"linux_x64"})) })))
            .await;
    let error = run(&client, "colour", Some("paint"), Some(&root.path().join("missing"))).await.unwrap_err();
    assert!(error.to_string().contains("locating the app source directory"));
}

#[tokio::test]
async fn configured_app_failures_return_the_nodes_reason_and_status() {
    let client = node(Router::new().route(
        "/api/installs",
        post(|Json(request): Json<Value>| async move {
            assert_eq!(request, json!({"name":"paint"}));
            (StatusCode::NOT_FOUND, Json(json!({"error":"release is unavailable"})))
        }),
    ))
    .await;
    let error = run(&client, "paint", None, Some(Path::new("."))).await.unwrap_err();
    assert!(error.to_string().contains("release is unavailable (404"));
}

#[tokio::test]
async fn an_unreadable_revision_listing_never_becomes_an_unconditional_install() {
    let dir = tempfile::tempdir().unwrap();
    for listing in [json!({}), json!({"apps":{"paint":49}})] {
        let client = node(
            Router::new()
                .route("/api/platform", get(|| async { Json(json!({"target":"linux_x64"})) }))
                .route("/api/apps", get(move || async move { Json(listing) })),
        )
        .await;
        let failure = run(&client, "colour", Some("paint"), Some(dir.path())).await.unwrap_err();
        assert!(failure.to_string().contains("revision"));
    }
}

#[tokio::test]
async fn the_client_sends_the_base_even_when_the_app_has_no_live_revision() {
    use axum::{body::Bytes, extract::Query};
    use std::collections::BTreeMap;

    for base in ["", "first"] {
        let client = node(Router::new().route(
            "/api/installs",
            post(move |Query(query): Query<BTreeMap<String, String>>, bytes: Bytes| async move {
                assert_eq!(query["base_revision"], base);
                assert_eq!(query["app"], "paint");
                assert_eq!(query["name"], "team/colour@v1");
                assert_eq!(bytes.as_ref(), b"archive");
                (StatusCode::CONFLICT, Json(json!({"error":"live revision changed"})))
            }),
        ))
        .await;
        let failure =
            client.install_package("paint", "team/colour@v1", base, b"archive".to_vec()).await.unwrap_err();
        assert!(failure.to_string().contains("live revision changed (409"));
    }
}

#[cfg(unix)]
#[test]
fn only_one_successfully_built_archive_is_returned_for_admission() {
    use neoc_package::ntar::Target;
    use std::{fs, os::unix::fs::PermissionsExt};

    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let exe = dir.join("fixture-neoc");
    let prepare = || super::seal(dir, "colour", Target::LinuxX64, exe.as_os_str());
    assert!(prepare().unwrap_err().to_string().contains("starting neoc"));
    fs::write(
        &exe,
        r#"#!/bin/sh
set -eu
mode=$(cat mode)
case "$1" in
    install)
        test "$*" = "install --target linux_x64 -- colour"
        if [ "$mode" = install-error ]; then echo "unknown package" >&2; exit 1; fi ;;
    build)
        test "$2 $3 $4" = "--target linux_x64 --out"
        case "$mode" in
            build-error) echo "build failed" >&2; exit 1 ;;
            empty) ;;
            wrong) echo "report" > "$5/report.txt" ;;
            multiple) touch "$5/a.app.ntar" "$5/b.app.ntar" ;;
            valid) printf "sealed fixture" > "$5/a.app.ntar" ;;
            *) exit 2 ;;
        esac ;;
    *) exit 2 ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    for (mode, expected) in [
        ("install-error", "could not prepare colour: unknown package"),
        ("build-error", "could not prepare colour: build failed"),
        ("empty", "neoc build produced no archive"),
        ("wrong", "neoc build must produce one sealed app"),
        ("multiple", "neoc build must produce one sealed app"),
    ] {
        fs::write(dir.join("mode"), mode).unwrap();
        assert!(prepare().unwrap_err().to_string().contains(expected), "{mode}");
    }
    fs::write(dir.join("mode"), "valid").unwrap();
    assert_eq!(prepare().unwrap(), b"sealed fixture");
}
