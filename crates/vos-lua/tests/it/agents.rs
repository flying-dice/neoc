#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration-test helpers
//! The agent-facing part of the app API: the member directory (`app.members`), where an app lists the people and
//! agents of the host and provides its own agents, and the MCP tokens an app leases for an agent of its own
//! (`app.tools.lease`, `app.tools.release`).

use crate::common;

use common::{agent_ctx, db, id, package, user_ctx};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::Arc;
use vos_application::{
    ports::{AgentStore as _, AppData, AppRuntime, Lease, Notifier, PortResult, ToolLeases},
    testing::{
        ManualClock, MemAgentStore, MemDevices, MemMembers, RecordingShell, RecordingSink, SeededRandom,
    },
    DeviceService, MemberService, PairingPolicy, PortError,
};
use vos_domain::{Actor, Agent, AgentId, AppId, Grants, Notification};
use vos_lua::{AppVm, LuaRuntime, VmConfig};

/// The first line of every source here: the line numbers the tests name are the body's plus one.
const MANIFEST: &str = "-- probe";

/// A directory whose owner is Ada, with Claude on the host's roster.
async fn directory() -> Arc<MemberService> {
    let (clock, random) = (Arc::new(ManualClock::new(1_000)), Arc::new(SeededRandom::default()));
    let store = Arc::new(MemMembers::default());
    let devices = Arc::new(DeviceService::new(
        Arc::new(MemDevices::default()),
        store.clone(),
        clock.clone(),
        random.clone(),
        PairingPolicy::default(),
    ));
    let contacts = Arc::new(MemAgentStore::default());
    let claude = Agent {
        id: AgentId("claude".into()),
        name: "Claude".into(),
        avatar: Some("sparkles".into()),
        role: "Pair programmer".into(),
        grants: Grants::default(),
    };
    contacts.insert(&claude, None).await.unwrap();
    let members =
        MemberService::new(store, contacts, devices, Arc::new(RecordingSink::default()), clock, random);
    members.load("Ada").await.unwrap();
    Arc::new(members)
}

const DIRECTORY: &str = r#"
RPC.on_request("provide", function(args) app.members.provide(args.agents) return true end)
RPC.on_request("list", function() return app.members.list() end)
RPC.on_request("get", function(args) return app.members.get(args.id) or "nobody" end)
RPC.on_request("refused", function(args)
  local ok, err = pcall(app.members.provide, args.agents)
  return { ok = ok, err = tostring(err) }
end)
"#;

async fn with_directory(members: &Arc<MemberService>) -> AppVm {
    let config = VmConfig { members: members.clone(), ..VmConfig::default() };
    AppVm::load(
        &id("probe"),
        package(
            &format!(
                "{MANIFEST}
{DIRECTORY}"
            ),
            &[],
        ),
        db(),
        config,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn an_app_lists_the_people_and_agents_and_provides_its_own() {
    let members = directory().await;
    let vm = with_directory(&members).await;
    let picture = "data:image/png;base64,iVBORw0KGgo=";
    let agents = json!([
        { "id": "scout", "name": "Scout", "avatar": picture, "role": "Finds leads" },
        { "id": "closer", "name": "Closer" },
    ]);
    assert_eq!(ask(&vm, "provide", json!({ "agents": agents })).await, json!(true));

    let listed = ask(&vm, "list", json!({})).await;
    let listed = listed.as_array().unwrap();
    let ids: Vec<&str> = listed.iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(
        &ids[1..],
        ["claude", "probe:scout", "probe:closer"],
        "the people, the host's agents, the app's"
    );
    assert_eq!(listed[0]["owner"], true);
    assert_eq!(listed[0]["kind"], "user");
    assert_eq!(listed[0].get("provider"), None, "a person has no provider");
    assert_eq!(
        listed[2],
        json!({ "id": "probe:scout", "kind": "agent", "name": "Scout", "avatar": picture, "role": "Finds leads",
            "state": "active", "owner": false, "created_at": 1_000, "provider": "probe" })
    );
    assert_eq!(listed[1].get("provider"), None, "nor does the host's agent contact");

    let scout = ask(&vm, "get", json!({ "id": "probe:scout" })).await;
    assert_eq!(scout["name"], "Scout");
    assert_eq!(ask(&vm, "get", json!({ "id": "ghost" })).await, json!("nobody"), "no such member is nil");

    // one it no longer provides stays, deactivated
    ask(&vm, "provide", json!({ "agents": [{ "id": "scout", "name": "Scout" }] })).await;
    let closer = ask(&vm, "get", json!({ "id": "probe:closer" })).await;
    assert_eq!(closer["state"], "deactivated");
}

#[tokio::test]
async fn what_an_app_provides_is_checked_and_a_read_only_call_may_not() {
    let members = directory().await;
    let vm = with_directory(&members).await;
    for (agents, why) in [
        (json!([{ "id": "", "name": "Scout" }]), "an app's agent needs an id"),
        (json!([{ "id": "scout", "name": " " }]), "name must be 1-60 characters"),
        (json!([{ "id": "scout", "name": "Scout" }, { "id": "scout", "name": "Again" }]), "listed twice"),
        (json!([{ "id": "scout", "name": "Scout", "avatar": "data:image/svg+xml;base64,PHN2Zz4=" }]), "PNG"),
        (json!([{ "id": "scout", "name": "Scout", "grants": "all" }]), "grants"),
    ] {
        let out = ask(&vm, "refused", json!({ "agents": agents })).await;
        assert_eq!(out["ok"], false, "{agents}");
        let err = out["err"].as_str().unwrap();
        assert!(err.contains(why), "{agents}: {err}");
    }
    let ro = common::serve_ro(&vm, "provide", json!({ "agents": [] }), &agent_ctx(0)).await.unwrap_err();
    assert!(ro.to_string().contains("read-only"), "{ro}");
    let app = AppId::parse("probe").unwrap();
    assert!(
        members.list().await.unwrap().iter().all(|m| m.provider.as_ref() != Some(&app)),
        "nothing was provided"
    );
}

/// What the app asked of the host's leases, in order.
#[derive(Default)]
struct Desk(Mutex<Vec<String>>);
impl Desk {
    fn asked(&self) -> Vec<String> {
        self.0.lock().clone()
    }
}
#[async_trait::async_trait]
impl ToolLeases for Desk {
    fn lease(&self, app: &AppId, agent: &Actor, host: Option<&str>) -> PortResult<Lease> {
        let host = host.unwrap_or("127.0.0.1");
        if host == "bad" {
            return Err(PortError::Rejected("`bad` is not a host name or an IP address".into()));
        }
        self.0.lock().push(format!("lease {app} {} {} {host}", agent.id, agent.name));
        Ok(Lease { token: format!("vos_{}", agent.id), url: format!("http://{host}:7400/mcp") })
    }
    async fn release(&self, app: &AppId, token: &str) -> bool {
        self.0.lock().push(format!("release {app} {token}"));
        true
    }
    async fn release_all(&self, app: &AppId) {
        self.0.lock().push(format!("release_all {app}"));
    }
}

const BROKER: &str = r#"
RPC.on_request("lease", function(args) return app.tools.lease(args.agent, args.opts) end)
RPC.on_request("release", function(args) app.tools.release(args.token); return true end)
RPC.on_request("refused", function(args)
  local ok, err = pcall(app.tools.lease, args.agent, args.opts)
  return { ok = ok, err = tostring(err) }
end)
"#;

async fn with_desk(desk: &Arc<Desk>) -> AppVm {
    let config = VmConfig { leases: desk.clone(), ..VmConfig::default() };
    AppVm::load(
        &id("probe"),
        package(
            &format!(
                "{MANIFEST}
{BROKER}"
            ),
            &[],
        ),
        db(),
        config,
    )
    .await
    .unwrap()
}

async fn ask(vm: &AppVm, method: &str, args: Value) -> Value {
    common::serve(vm, method, args, &user_ctx(0)).await.unwrap()
}

#[tokio::test]
async fn an_app_leases_a_token_for_its_own_agent_and_releases_it() {
    let desk = Arc::new(Desk::default());
    let vm = with_desk(&desk).await;
    let ada = json!({ "id": "ada", "name": "Ada" });

    // the agent is the one `app.tools.call` names: under the app's id
    let lease = ask(&vm, "lease", json!({ "agent": ada, "opts": { "host": "100.64.0.7" } })).await;
    assert_eq!(lease, json!({ "token": "vos_probe:ada", "url": "http://100.64.0.7:7400/mcp" }));
    let own = ask(&vm, "lease", json!({ "agent": ada })).await;
    assert_eq!(own["url"], "http://127.0.0.1:7400/mcp", "the host's own address when none is given");

    assert_eq!(ask(&vm, "release", json!({ "token": "vos_probe:ada" })).await, json!(true));
    assert_eq!(
        desk.asked(),
        [
            "lease probe probe:ada Ada 100.64.0.7",
            "lease probe probe:ada Ada 127.0.0.1",
            "release probe vos_probe:ada"
        ]
    );
}

#[tokio::test]
async fn a_lease_is_refused_for_a_bad_agent_a_bad_option_and_in_a_read_only_call() {
    let desk = Arc::new(Desk::default());
    let vm = with_desk(&desk).await;
    for (args, why) in [
        (json!({ "agent": { "id": "", "name": "Ada" } }), "needs `id`"),
        (json!({ "agent": { "id": "ada", "name": "x".repeat(201) } }), "needs `name`"),
        (json!({ "agent": { "id": "ada" } }), "name"),
        (json!({ "agent": { "id": "ada", "name": "Ada" }, "opts": { "port": 1 } }), "port"),
        (json!({ "agent": { "id": "ada", "name": "Ada" }, "opts": { "host": "bad" } }), "not a host name"),
    ] {
        let out = ask(&vm, "refused", args.clone()).await;
        assert_eq!(out["ok"], false, "{args}");
        assert!(out["err"].as_str().unwrap().contains(why), "{args}: {out}");
    }
    let ro =
        common::serve_ro(&vm, "lease", json!({ "agent": { "id": "ada", "name": "Ada" } }), &agent_ctx(0))
            .await
            .unwrap_err();
    assert!(ro.to_string().contains("read-only"), "{ro}");
    let ro = common::serve_ro(&vm, "release", json!({ "token": "t" }), &agent_ctx(0)).await.unwrap_err();
    assert!(ro.to_string().contains("read-only"), "{ro}");
    assert!(desk.asked().is_empty(), "nothing was leased or released");
}

struct Quiet;
#[async_trait::async_trait]
impl Notifier for Quiet {
    async fn notify(&self, _n: Notification) -> PortResult<()> {
        Ok(())
    }
}

#[tokio::test]
async fn an_apps_leases_go_when_its_backend_stops_or_is_replaced() {
    let desk = Arc::new(Desk::default());
    let runtime =
        LuaRuntime::new(Arc::new(Quiet), Arc::new(RecordingShell::default())).with_leases(desk.clone());
    let load = || async {
        let data: Arc<dyn AppData> = db();
        runtime
            .load(
                &id("probe"),
                package(
                    &format!(
                        "{MANIFEST}
{BROKER}"
                    ),
                    &[],
                ),
                data,
            )
            .await
            .unwrap();
    };
    load().await;
    assert!(desk.asked().is_empty(), "a first start revokes nothing");
    load().await;
    assert_eq!(desk.asked(), ["release_all probe"], "a reload stops the old backend");
    runtime.unload(&id("probe")).await.unwrap();
    assert_eq!(desk.asked(), ["release_all probe", "release_all probe"]);
    runtime.unload(&id("probe")).await.unwrap();
    assert_eq!(desk.asked().len(), 2, "no backend, nothing to stop");
}
