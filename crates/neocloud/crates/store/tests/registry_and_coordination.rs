//! The adapter registry and the coordination port against a real Postgres (`NEOCLOUD_TEST_DATABASE_URL`), so it is
//! ignored by default.

#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use neocloud_domain::sealed::Sealer;
use neocloud_ports::{AdapterRegistry, Coordination, Message, NewAdapter};
use neocloud_store::Store;
use serde_json::json;

async fn store() -> Store {
    let url = std::env::var("NEOCLOUD_TEST_DATABASE_URL").unwrap();
    Store::connect(&url, Sealer::new(None).unwrap()).await.unwrap()
}

#[tokio::test]
#[ignore = "needs NEOCLOUD_TEST_DATABASE_URL"]
async fn adapters_are_installed_listed_announced_and_removed() {
    let store = store().await;
    let mut changes = store.changes().await.unwrap();
    let adapter = NewAdapter {
        name: "registry-test".into(),
        port: "telemetry".into(),
        source: "return {}".into(),
        config: json!({}),
        grants: vec!["example.com".into()],
        active: true,
    };
    let installed = store.install(adapter).await.unwrap();
    assert_eq!((installed.bytes, installed.sha256.len()), (9, 64));
    assert_eq!(changes.next().await.as_deref(), Some("registry-test"), "every node hears of an install");
    assert!(
        store
            .active("telemetry")
            .await
            .unwrap()
            .iter()
            .any(|s| s.name == "registry-test" && s.grants == ["example.com"])
    );
    assert!(store.set_active("registry-test", false).await.unwrap());
    assert!(!store.active("telemetry").await.unwrap().iter().any(|s| s.name == "registry-test"));
    assert!(!store.set_active("no-such", true).await.unwrap());
    assert!(store.list().await.unwrap().iter().any(|a| a.name == "registry-test" && !a.active));
    assert!(store.remove("registry-test").await.unwrap());
    assert!(!store.remove("registry-test").await.unwrap());
}

#[tokio::test]
#[ignore = "needs NEOCLOUD_TEST_DATABASE_URL"]
async fn partitions_are_leased_committed_and_dead_letters_kept() {
    let store = store().await;
    let topic = "coordination-test";
    store.release(topic, 0, "a").await.unwrap();
    store.release(topic, 0, "b").await.unwrap();
    assert!(store.lease(topic, 0, "a", 60.0, true).await.unwrap());
    assert!(!store.lease(topic, 0, "b", 60.0, true).await.unwrap(), "a live lease is not taken");
    assert!(
        store.lease(topic, 0, "a", 60.0, false).await.unwrap(),
        "the holder renews even without takeover"
    );

    store.commit(topic, 0, 7, "b").await.unwrap();
    assert_eq!(store.committed(topic, 0).await.unwrap(), None, "only the lease holder commits");
    store.commit(topic, 0, 7, "a").await.unwrap();
    store.commit(topic, 0, 3, "a").await.unwrap();
    assert_eq!(store.committed(topic, 0).await.unwrap(), Some(7), "commits only move forward");
    store.reset(topic, 0, 1).await.unwrap();
    assert_eq!(store.committed(topic, 0).await.unwrap(), Some(1));
    store.release(topic, 0, "a").await.unwrap();

    let message = Message {
        id: 1,
        app: "coordination-app".into(),
        queue: "q".into(),
        body: json!({ "n": 1 }),
        attempts: 3,
    };
    store.dead_letter(&message, "gave up").await.unwrap();
    assert_eq!(store.dead_letters("coordination-app").await.unwrap()[0].reason, "gave up");
    assert_eq!(
        store.take_dead_letters("coordination-app").await.unwrap(),
        vec![("q".to_owned(), json!({ "n": 1 }))]
    );
    assert!(store.dead_letters("coordination-app").await.unwrap().is_empty());
}
