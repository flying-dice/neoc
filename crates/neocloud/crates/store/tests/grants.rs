//! Module grants against a real Postgres (`NEOCLOUD_TEST_DATABASE_URL`, a superuser URL), so it is ignored by default:
//! changing them, their announcement and their history.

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
async fn grants_change_announce_and_keep_their_history() {
    let url = std::env::var("NEOCLOUD_TEST_DATABASE_URL").unwrap();
    let sealer = || Sealer::new(None).unwrap();
    let store = Store::connect(&url, sealer()).await.unwrap();
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let app = "grants-test";
    sqlx::query("DELETE FROM app_grants WHERE app = $1").bind(app).execute(&pool).await.unwrap();
    sqlx::query("DELETE FROM grant_history WHERE app = $1").bind(app).execute(&pool).await.unwrap();

    // a plain deploy grants nothing; accepting a release grants as `install`
    let bundle: Bundle = serde_json::from_value(serde_json::json!({
        "files": { "main.luau": "local kv = require(\"neocloud:kv\")" }
    }))
    .unwrap();
    store.deploy(app, "first", &bundle, &GrantChange::Keep).await.unwrap();
    assert!(store.granted_modules(app).await.unwrap().is_empty(), "a plain deploy grants nothing");
    store
        .change_grants(app, &GrantChange::Add { modules: &strings(&["neocloud:kv"]), by: "install" })
        .await
        .unwrap();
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
    assert_eq!(by("neocloud:kv").await.as_deref(), Some("install"));

    // changes: add, replace (keeps who granted what stayed), revoke, and every change is announced
    let mut changes = store.listen(&[CHANNEL]).await.unwrap();
    store
        .change_grants(
            app,
            &GrantChange::Add { modules: &strings(&["@neoc/time", "neocloud:http"]), by: "console" },
        )
        .await
        .unwrap();
    assert_eq!(changes.recv().await.unwrap(), app);
    assert_eq!(
        store.granted_modules(app).await.unwrap(),
        set(&["neocloud:kv", "@neoc/time", "neocloud:http"])
    );
    store
        .change_grants(
            app,
            &GrantChange::Replace { modules: &strings(&["neocloud:kv", "@neoc/json"]), by: "cli" },
        )
        .await
        .unwrap();
    assert_eq!(changes.recv().await.unwrap(), app);
    assert_eq!(
        (by("neocloud:kv").await.as_deref(), by("@neoc/json").await.as_deref(), by("@neoc/time").await),
        (Some("install"), Some("cli"), None)
    );
    assert!(store.revoke_grant(app, "@neoc/json", "mcp").await.unwrap());
    assert_eq!(changes.recv().await.unwrap(), app);
    assert!(
        !store.revoke_grant(app, "@neoc/json", "mcp").await.unwrap(),
        "revoking what isn't granted is a no-op"
    );
    assert_eq!(store.all_granted().await.unwrap().get(app), Some(&set(&["neocloud:kv"])));

    // the history keeps who made each change, newest first: the replace revoked what it left out, the revoke was the agent's
    let history = store.grant_history(app, 100).await.unwrap();
    let latest: Vec<(&str, &str, &str)> =
        history.iter().take(2).map(|e| (e.module.as_str(), e.action.as_str(), e.by.as_str())).collect();
    assert_eq!(latest, [("@neoc/json", "revoked", "mcp"), ("@neoc/json", "granted", "cli")]);
    assert!(
        history.iter().any(|e| e.module == "neocloud:http" && e.action == "revoked" && e.by == "cli"),
        "what the replace left out was revoked"
    );
    assert!(history.iter().any(|e| e.module == "@neoc/time" && e.action == "granted" && e.by == "console"));
}
