#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration-test helpers
//! Members through the real wiring: the host's code signs in as the owner, an invited person pairs as
//! themself, deactivating them signs them out, an app's agents join the directory, a deleted agent contact stays
//! in it deactivated, and a host from before members gives its devices to the owner at start.

use crate::common;

use common::{connect_rpc, next_json, pair, start, Running};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

async fn session(r: &Running, cookie: &str) -> Value {
    let res = reqwest::Client::new().get(r.url("/session")).header("cookie", cookie).send().await.unwrap();
    res.json().await.unwrap()
}

async fn rpc(ws: &mut common::Socket, id: i64, method: &str, params: Value) -> Value {
    ws.send(Message::text(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}).to_string()))
        .await
        .unwrap();
    loop {
        let m = next_json(ws).await;
        if m["id"] == id {
            return m;
        }
    }
}

/// Exchange `code` over HTTP; the session cookie.
async fn pair_with(r: &Running, code: &str) -> reqwest::Response {
    reqwest::Client::new()
        .post(r.url("/pair"))
        .json(&json!({ "code": code, "deviceName": "Phone" }))
        .send()
        .await
        .unwrap()
}

fn cookie_of(res: &reqwest::Response) -> String {
    let set = res.headers().get("set-cookie").unwrap().to_str().unwrap();
    set.split(';').next().unwrap().to_owned()
}

#[tokio::test]
async fn the_hosts_code_signs_in_as_the_owner() {
    let r = start(|_| {}).await;
    let cookie = pair(&r, "Mac").await;
    let who = session(&r, &cookie).await;
    let owner = r.host.members.owner().unwrap();
    assert_eq!(who["paired"], true);
    assert_eq!(who["member"]["id"], owner.id.0.as_str());
    assert_eq!((&who["member"]["name"], &who["member"]["owner"]), (&json!("Ada"), &json!(true)));
    assert_eq!(who["device"]["member"], owner.id.0.as_str());

    let mut ws = connect_rpc(r.addr, Some(&cookie), None).await.unwrap();
    let devices = rpc(&mut ws, 1, "host.devices.list", json!({})).await;
    assert_eq!(devices["result"]["devices"][0]["member"], owner.id.0.as_str());
    r.stop().await;
}

#[tokio::test]
async fn an_invited_person_pairs_as_themself_and_deactivating_them_signs_them_out() {
    let r = start(|_| {}).await;
    let ada = pair(&r, "Mac").await;
    let mut ada_ws = connect_rpc(r.addr, Some(&ada), None).await.unwrap();
    let invited = rpc(&mut ada_ws, 1, "host.members.invite", json!({ "name": "Grace" })).await;
    let grace_id = invited["result"]["member"]["id"].as_str().unwrap().to_owned();
    let code = invited["result"]["code"].as_str().unwrap().to_owned();

    let res = pair_with(&r, &code).await;
    assert_eq!(res.status(), 200);
    let grace = cookie_of(&res);
    assert_eq!(session(&r, &grace).await["member"]["id"], grace_id.as_str());
    let mut grace_ws = connect_rpc(r.addr, Some(&grace), None).await.unwrap();
    let me = rpc(&mut grace_ws, 1, "host.members.me", json!({})).await;
    assert_eq!(me["result"]["member"]["name"], "Grace");
    let spare = rpc(&mut grace_ws, 2, "host.members.code", json!({})).await["result"]["code"].clone();

    let gone = rpc(&mut ada_ws, 2, "host.members.deactivate", json!({ "id": grace_id })).await;
    assert_eq!(gone["result"]["member"]["state"], "deactivated", "{gone}");
    let hung_up = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match grace_ws.next().await {
                None | Some(Err(_) | Ok(Message::Close(_))) => return,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert!(hung_up.is_ok(), "her socket was hung up on");
    assert_eq!(session(&r, &grace).await, json!({ "paired": false }));
    assert_eq!(
        pair_with(&r, spare.as_str().unwrap()).await.status(),
        401,
        "her outstanding code pairs nothing"
    );
    let listed = rpc(&mut ada_ws, 3, "host.members.list", json!({})).await;
    assert!(listed["result"]["members"].as_array().unwrap().iter().any(|m| m["id"] == grace_id.as_str()));
    r.stop().await;
}

/// An app's backend provides its agents (`app.members.provide`): the shell lists them as members of the
/// directory, provided by the app, and hears that it changed.
#[tokio::test]
async fn the_agents_an_app_provides_are_members_the_shell_lists() {
    let r = start(|_| {}).await;
    let url = common::publish_package(
        &common::temp("crew").join("pkg"),
        "crew",
        "app.luau",
        &[(
            "app.luau",
            br#"RPC.on_request("_provide", function(args) app.members.provide(args.agents) return true end)"#
                .to_vec(),
        )],
    );
    r.host.service.install_from_url(&url).await.unwrap();
    let cookie = pair(&r, "Mac").await;
    let mut ws = connect_rpc(r.addr, Some(&cookie), None).await.unwrap();

    let owner = r.host.members.owner().unwrap().actor();
    let crew = vos_domain::AppId::parse("crew").unwrap();
    let agents = json!({ "agents": [{ "id": "scout", "name": "Scout", "role": "Finds leads" }] });
    r.host.service.call_handler(owner, &crew, "_provide", agents, None).await.unwrap();
    let heard = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let m = next_json(&mut ws).await;
            if m["method"] == "host.members.changed" {
                return m["params"]["id"].clone();
            }
        }
    })
    .await;
    assert_eq!(heard.unwrap(), "crew:scout");

    let listed = rpc(&mut ws, 1, "host.members.list", json!({})).await;
    let scout =
        listed["result"]["members"].as_array().unwrap().iter().find(|m| m["id"] == "crew:scout").cloned();
    let scout = scout.expect("the app's agent is listed");
    assert_eq!(
        (&scout["kind"], &scout["name"], &scout["provider"]),
        (&json!("agent"), &json!("Scout"), &json!("crew"))
    );
    r.stop().await;
}

/// A host from before members: a device paired, no person. The first start makes the owner and gives them the
/// device.
#[tokio::test]
async fn a_host_from_before_members_gives_its_paired_devices_to_the_owner_at_start() {
    let tmp = common::temp("members-upgrade");
    let data = tmp.join("data");
    vos_host::startup::prepare_data_dir(&data).unwrap();
    drop(vos_sqlite::SqliteSystemDb::open(Some(&data.join("system.db"))).unwrap());
    let raw = vos_sqlite::AppDb::open_system(Some(&data.join("system.db")), &[]).unwrap();
    raw.exec(
        "INSERT INTO sessions(id, token_hash, name, created_at, last_seen) VALUES('old', ?1, 'Old iPad', 1, 1)"
            .into(),
        vec![json!(vos_domain::hash_token("old-token"))],
    )
    .await
    .unwrap();
    drop(raw);

    let r = start(|c| {
        c.data_dir = Some(data.clone());
        c.owner_name = "Jo".into();
    })
    .await;
    let who = session(&r, "vos_session=old-token").await;
    assert_eq!(who["paired"], true, "{who}");
    assert_eq!((&who["member"]["name"], &who["member"]["owner"]), (&json!("Jo"), &json!(true)));
    r.stop().await;

    // a later start keeps the owner, whatever the account is called now
    let r = start(|c| {
        c.data_dir = Some(data.clone());
        c.owner_name = "Someone Else".into();
    })
    .await;
    assert_eq!(session(&r, "vos_session=old-token").await["member"]["name"], "Jo");
    r.stop().await;
    let _ = std::fs::remove_dir_all(tmp);
}

/// A host agent contact that is deleted is revoked but stays a member, deactivated with its name and avatar: the
/// shell lists it so, and an app that stored its id still finds it (`app.members.get`).
#[tokio::test]
async fn a_deleted_agent_contact_stays_a_deactivated_member_an_app_still_finds() {
    let r = start(|_| {}).await;
    let url = common::publish_package(
        &common::temp("lookup").join("pkg"),
        "lookup",
        "app.luau",
        &[(
            "app.luau",
            br#"RPC.on_request("_get", function(args) return app.members.get(args.id) end)"#.to_vec(),
        )],
    );
    r.host.service.install_from_url(&url).await.unwrap();
    let cookie = pair(&r, "Mac").await;
    let mut ws = connect_rpc(r.addr, Some(&cookie), None).await.unwrap();

    let created =
        rpc(&mut ws, 1, "agents.create", json!({ "name": "Code Reviewer", "avatar": "sparkles" })).await;
    let token = created["result"]["token"].as_str().unwrap().to_owned();
    let deleted = rpc(&mut ws, 2, "agents.delete", json!({ "id": "code-reviewer" })).await;
    assert!(deleted.get("error").is_none(), "{deleted}");

    assert_eq!(rpc(&mut ws, 3, "agents.list", json!({})).await["result"]["agents"], json!([]));
    let listed = rpc(&mut ws, 4, "host.members.list", json!({})).await;
    let kept = listed["result"]["members"].as_array().unwrap().iter().find(|m| m["id"] == "code-reviewer");
    let kept = kept.expect("still a member").clone();
    assert_eq!(
        (&kept["kind"], &kept["name"], &kept["avatar"], &kept["state"]),
        (&json!("agent"), &json!("Code Reviewer"), &json!("sparkles"), &json!("deactivated"))
    );

    let owner = r.host.members.owner().unwrap().actor();
    let lookup = vos_domain::AppId::parse("lookup").unwrap();
    let found =
        r.host.service.call_handler(owner, &lookup, "_get", json!({ "id": "code-reviewer" }), None).await;
    let found = found.unwrap();
    assert_eq!(
        (&found["name"], &found["state"]),
        (&json!("Code Reviewer"), &json!("deactivated")),
        "{found}"
    );

    let mcp = reqwest::Client::new()
        .post(r.url("/mcp"))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(mcp.status(), 401, "it can no longer act");
    r.stop().await;
}
