//! Module grants against a real Postgres (`NEOCLOUD_TEST_DATABASE_URL`, a superuser URL), so it is ignored by default:
//! changing them, their announcement, and the one-time migration of apps that predate them.

#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use neocloud_domain::{bundle::Bundle, sealed::Sealer};
use neocloud_store::{CHANNEL, GrantChange, Store};
use std::collections::BTreeSet;

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[tokio::test]
#[ignore = "needs NEOCLOUD_TEST_DATABASE_URL"]
async fn grants_change_announce_and_migrate_once() {
    let url = std::env::var("NEOCLOUD_TEST_DATABASE_URL").unwrap();
    let sealer = || Sealer::new(None).unwrap();
    let store = Store::connect(&url, sealer()).await.unwrap();
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let app = "grants-test";
    sqlx::query("DELETE FROM app_grants WHERE app = $1").bind(app).execute(&pool).await.unwrap();
    sqlx::query("DELETE FROM grant_history WHERE app = $1").bind(app).execute(&pool).await.unwrap();

    // an app deployed before grants: its code requires modules it never declared
    let old: Bundle = serde_json::from_value(serde_json::json!({
        "files": { "main.luau": "local kv = require(\"neocloud:kv\")\nlocal json = require('lib:json')\nlocal x = require(\"lib:compile\")" }
    }))
    .unwrap();
    store.deploy(app, "old", &old, &GrantChange::Keep).await.unwrap();
    assert!(store.granted_modules(app).await.unwrap().is_empty(), "a plain deploy grants nothing");

    // a node that meets this store for the first time grants what the active bundle requires, and only once
    sqlx::query("DELETE FROM platform_settings WHERE name = 'zero_trust_migrated'")
        .execute(&pool)
        .await
        .unwrap();
    let node = Store::connect(&url, sealer()).await.unwrap();
    assert_eq!(node.granted_modules(app).await.unwrap(), set(&["neocloud:kv", "lib:json"]));
    let by = |module: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT granted_by FROM app_grants WHERE app = $1 AND module = $2",
            )
            .bind(app)
            .bind(module)
            .fetch_optional(&pool)
            .await
            .unwrap()
        }
    };
    assert_eq!(
        (by("neocloud:kv").await.as_deref(), by("lib:json").await.as_deref()),
        (Some("migration"), Some("migration"))
    );
    node.revoke_grant(app, "lib:json", "console").await.unwrap();
    let again = Store::connect(&url, sealer()).await.unwrap();
    assert_eq!(
        again.granted_modules(app).await.unwrap(),
        set(&["neocloud:kv"]),
        "the migration doesn't run again"
    );

    // changes: add, replace (keeps who granted what stayed), revoke, and every change is announced
    let mut changes = store.listen(&[CHANNEL]).await.unwrap();
    store
        .change_grants(
            app,
            &GrantChange::Add { modules: &strings(&["std:time", "neocloud:http"]), by: "console" },
        )
        .await
        .unwrap();
    assert_eq!(changes.recv().await.unwrap(), app);
    assert_eq!(store.granted_modules(app).await.unwrap(), set(&["neocloud:kv", "std:time", "neocloud:http"]));
    store
        .change_grants(
            app,
            &GrantChange::Replace { modules: &strings(&["neocloud:kv", "lib:json"]), by: "cli" },
        )
        .await
        .unwrap();
    assert_eq!(changes.recv().await.unwrap(), app);
    assert_eq!(
        (by("neocloud:kv").await.as_deref(), by("lib:json").await.as_deref(), by("std:time").await),
        (Some("migration"), Some("cli"), None)
    );
    assert!(store.revoke_grant(app, "lib:json", "mcp").await.unwrap());
    assert_eq!(changes.recv().await.unwrap(), app);
    assert!(
        !store.revoke_grant(app, "lib:json", "mcp").await.unwrap(),
        "revoking what isn't granted is a no-op"
    );
    assert_eq!(store.all_granted().await.unwrap().get(app), Some(&set(&["neocloud:kv"])));

    // the history keeps who made each change, newest first: the replace revoked what it left out, the revoke was the agent's
    let history = store.grant_history(app, 100).await.unwrap();
    let latest: Vec<(&str, &str, &str)> =
        history.iter().take(2).map(|e| (e.module.as_str(), e.action.as_str(), e.by.as_str())).collect();
    assert_eq!(latest, [("lib:json", "revoked", "mcp"), ("lib:json", "granted", "cli")]);
    assert!(
        history.iter().any(|e| e.module == "neocloud:http" && e.action == "revoked" && e.by == "cli"),
        "what the replace left out was revoked"
    );
    assert!(history.iter().any(|e| e.module == "std:time" && e.action == "granted" && e.by == "console"));
}
