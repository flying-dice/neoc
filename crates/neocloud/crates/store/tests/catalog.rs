//! The catalog's persistence against a real Postgres (`NEOCLOUD_TEST_DATABASE_URL`, a superuser URL), so it is
//! ignored by default.

#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use neocloud_domain::sealed::Sealer;
use neocloud_ports::{Asset, Release};
use neocloud_store::{BuildOutcome, ListedRelease, NewSource, Store};

fn release(tag: &str, prerelease: bool, published: &str) -> Release {
    Release {
        tag: tag.to_owned(),
        name: tag.to_owned(),
        prerelease,
        published_at: Some(published.to_owned()),
        web_url: None,
        assets: Vec::new(),
    }
}

#[tokio::test]
#[ignore = "needs NEOCLOUD_TEST_DATABASE_URL"]
async fn a_catalog_app_is_stored_synced_claimed_and_built() {
    let url = std::env::var("NEOCLOUD_TEST_DATABASE_URL").unwrap();
    let store = Store::connect(&url, Sealer::new(Some("test key")).unwrap()).await.unwrap();
    let app = "catalog-test";
    store.remove_source(app).await.unwrap();

    assert!(store.source(app).await.unwrap().is_none());
    let new = NewSource {
        app,
        kind: "github",
        api: "https://api.github.com",
        location: "o/r",
        token: Some("tok"),
        who: "me",
        asset: "",
        auto_deploy: true,
        previews: true,
        hook_token: "hook",
        moved: false,
    };
    store.save_source(&new).await.unwrap();
    let source = store.source(app).await.unwrap().unwrap();
    assert_eq!((source.token.as_deref(), source.hook_token.as_str()), (Some("tok"), "hook"));

    // the sealed token is not stored as given
    let status = store.source_status(app).await.unwrap().unwrap();
    assert_eq!(status.who.as_deref(), Some("me"));

    let (stable, pre) =
        (release("v1", false, "2026-01-01T00:00:00Z"), release("v2-rc", true, "2026-02-01T00:00:00Z"));
    let asset = Asset { name: "a.tar.gz".into(), url: "https://x/a".into(), size: Some(3) };
    let listed = [
        ListedRelease { release: &stable, asset: Some(&asset), problem: None },
        ListedRelease { release: &pre, asset: None, problem: Some("no asset") },
    ];
    let found = store.record_releases(app, &listed, Some("etag-1")).await.unwrap();
    assert_eq!(found.iter().map(|n| n.tag.as_str()).collect::<Vec<_>>(), ["v1", "v2-rc"]);
    assert!(store.record_releases(app, &listed, Some("etag-2")).await.unwrap().is_empty());
    assert_eq!(store.source(app).await.unwrap().unwrap().etag.as_deref(), Some("etag-2"));

    let newest = store.newest_stable_release(app).await.unwrap().unwrap();
    assert_eq!((newest.tag.as_str(), newest.status.as_str()), ("v1", "available"));
    assert!(store.available_prereleases(app, None).await.unwrap().is_empty(), "the prerelease has no asset");

    assert!(store.claim_release(app, "v1").await.unwrap());
    assert!(
        !store.claim_release(app, "v1").await.unwrap(),
        "a second node can't claim a release being built"
    );
    let outcome = BuildOutcome {
        status: "deployed",
        revision: Some("abc"),
        version: Some("1.0.0"),
        failure: None,
        extra: &[],
        manifest: None,
    };
    store.finish_release(app, "v1", &outcome).await.unwrap();
    let built = store.release_to_build(app, "v1").await.unwrap().unwrap();
    assert_eq!((built.revision.as_deref(), built.asset_url.as_deref()), (Some("abc"), Some("https://x/a")));

    assert!(store.claim_fetch(app, 5.0).await.unwrap(), "checked_at starts at the epoch");
    assert!(!store.claim_fetch(app, 5.0).await.unwrap(), "a burst makes one fetch");
    assert_eq!(store.record_sync(app, Some("boom")).await.unwrap(), Some(None));
    assert_eq!(store.record_sync(app, None).await.unwrap(), Some(Some("boom".to_owned())));

    assert!(store.remove_source(app).await.unwrap());
    assert!(store.source_status(app).await.unwrap().is_none());
}
