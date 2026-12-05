//! App SQL can't leave its role. Needs a Postgres superuser URL in `NEOCLOUD_TEST_DATABASE_URL`, so it is ignored
//! by default: `NEOCLOUD_TEST_DATABASE_URL=postgres://postgres:pw@127.0.0.1:5432/postgres cargo test -p neocloud-store -- --ignored`.

#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use neocloud_domain::sealed::Sealer;
use neocloud_ports::SqlPort;
use neocloud_store::Store;
use serde_json::{Value, json};

fn statement(sql: &str, rows: bool) -> (String, Vec<Value>, bool) {
    (sql.to_owned(), Vec::new(), rows)
}

#[tokio::test]
#[ignore = "needs NEOCLOUD_TEST_DATABASE_URL"]
async fn app_sql_cannot_regain_platform_privileges_or_reach_another_app() {
    let url = std::env::var("NEOCLOUD_TEST_DATABASE_URL").unwrap();
    let store = Store::connect(&url, Sealer::new(None).unwrap()).await.unwrap();
    let sql = store.sql();
    sql.exec("sbx-a", "DROP TABLE IF EXISTS t; CREATE TABLE t (v text)", vec![]).await.unwrap();
    sql.exec("sbx-a", "INSERT INTO t VALUES ('a-secret')", vec![]).await.unwrap();
    sql.exec("sbx-b", "DROP TABLE IF EXISTS t; CREATE TABLE t (v text)", vec![]).await.unwrap();

    // RESET ROLE lands on the app's own login, which has no privileges
    let result = sql
        .batch(
            "sbx-b",
            vec![
                statement("RESET ROLE", false),
                statement("SELECT current_user::text AS u, session_user::text AS s", true),
            ],
        )
        .await
        .unwrap();
    assert_eq!(result[1]["rows"], json!([{ "u": "nc_app_sbx_b", "s": "nc_app_sbx_b" }]));
    sql.exec("sbx-b", "RESET ROLE; RESET SESSION AUTHORIZATION", vec![]).await.unwrap();

    for attack in [
        "SET ROLE postgres",
        "SET ROLE nc_app_sbx_a",
        "SET SESSION AUTHORIZATION postgres",
        "SELECT * FROM nc_app_sbx_a.t",
        "SELECT * FROM public.secrets",
        "SELECT * FROM public.apps",
        "CREATE TABLE public.leak (v text)",
    ] {
        assert!(sql.exec("sbx-b", attack, vec![]).await.is_err(), "exec allowed: {attack}");
        assert!(
            sql.batch("sbx-b", vec![statement("RESET ROLE", false), statement(attack, false)]).await.is_err(),
            "batch allowed: {attack}"
        );
    }
    // the refused batch left nothing behind, and the other app's data is intact
    let rows = sql.query("sbx-a", "SELECT v FROM t", vec![]).await.unwrap();
    assert_eq!(rows, json!([{ "v": "a-secret" }]));

    // a read-only binding stays read-only, whatever the statement tries
    for attempt in [
        "SELECT set_config('transaction_read_only', 'off', true)",
        "DELETE FROM t RETURNING v",
        "INSERT INTO t VALUES ('x') RETURNING v",
    ] {
        assert!(sql.query_read_only("sbx-a", attempt, vec![]).await.is_err(), "read-only allowed: {attempt}");
    }
    assert_eq!(
        sql.query("sbx-a", "SELECT count(*)::int AS n FROM t", vec![]).await.unwrap(),
        json!([{ "n": 1 }])
    );
}
