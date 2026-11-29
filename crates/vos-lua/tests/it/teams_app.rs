#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration tests
//! Teams (`apps/teams`) under the real runtime, beside Agents (`apps/agents`) and the fake ACP agent of
//! `agents_app.rs`: channels, their people and agents, messages with mentions, what each person has read, and a
//! mention of an agent that has it answer in the channel through the Agents app (`ask_agent`), heard as it writes. Each
//! request is held to its app's contract (`openrpc.json`), and so is each notification Teams sends its windows.

use crate::{agents_app::FakeAgent, common};

use common::{built_project, checked, contract, db, id};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use vos_application::{
    contract::AppContract,
    ports::{AppMembers, AppRuntime as _, CallContext, Notifier, PortResult},
    testing::RecordingShell,
    PortError, ProvidedAgent,
};
use vos_domain::{Actor, AppId, Member, MemberId, MemberKind, MemberState, Notification};
use vos_lua::LuaRuntime;

const ADA: &str = "a1a1a1a1a1a1a1a1";
const GRACE: &str = "b2b2b2b2b2b2b2b2";
const LINUS: &str = "c3c3c3c3c3c3c3c3";

// ---- the host ----------------------------------------------------------------------------------------------------

/// The host's member directory: three people (Linus deactivated), and the agents apps provide. Its list can be held,
/// as a slow host's would be: an app reading it then waits.
struct Directory {
    members: Mutex<Vec<Member>>,
    hold: Mutex<Hold>,
}

/// A hold on the directory's list: on once `through` is set, and that many more reads pass before the rest wait.
#[derive(Default)]
struct Hold {
    through: Option<usize>,
    waiting: usize,
}

impl Directory {
    fn new() -> Self {
        let mut linus = Member::user(MemberId(LINUS.into()), "Linus Torvalds", 0);
        linus.state = MemberState::Deactivated;
        Self {
            members: Mutex::new(vec![
                Member::user(MemberId(ADA.into()), "Ada Lovelace", 0),
                Member::user(MemberId(GRACE.into()), "Grace Hopper", 0),
                linus,
            ]),
            hold: Mutex::default(),
        }
    }

    /// Hold the list: the next `through` reads pass, the ones after wait until [`Directory::release`].
    fn hold_after(&self, through: usize) {
        *self.hold.lock() = Hold { through: Some(through), waiting: 0 };
    }

    /// Once a read waits on the hold.
    async fn until_held(&self) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        while self.hold.lock().waiting == 0 {
            assert!(tokio::time::Instant::now() < deadline, "nothing read the directory");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    fn release(&self) {
        self.hold.lock().through = None;
    }

    async fn wait_if_held(&self) {
        let held = {
            let mut hold = self.hold.lock();
            let Hold { through, waiting } = &mut *hold;
            match through {
                Some(0) => {
                    *waiting += 1;
                    true
                }
                Some(left) => {
                    *left -= 1;
                    false
                }
                None => false,
            }
        };
        if held {
            while self.hold.lock().through.is_some() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
    }
}

#[async_trait::async_trait]
impl AppMembers for Directory {
    async fn list(&self) -> PortResult<Vec<Member>> {
        self.wait_if_held().await;
        Ok(self.members.lock().clone())
    }

    async fn get(&self, id: &MemberId) -> PortResult<Option<Member>> {
        Ok(self.members.lock().iter().find(|m| &m.id == id).cloned())
    }

    async fn provide(&self, app: &AppId, agents: Vec<ProvidedAgent>) -> PortResult<()> {
        let mut all = self.members.lock();
        let prefix = format!("{app}:");
        for member in all.iter_mut().filter(|m| m.id.0.starts_with(&prefix)) {
            member.state = MemberState::Deactivated;
        }
        for agent in agents {
            let member = Member {
                id: MemberId(format!("{app}:{}", agent.id)),
                kind: MemberKind::Agent,
                name: agent.name,
                avatar: agent.avatar,
                role: agent.role,
                state: MemberState::Active,
                owner: false,
                created_at: 0,
                provider: Some(app.clone()),
            };
            match all.iter_mut().find(|m| m.id == member.id) {
                Some(kept) => *kept = member,
                None => all.push(member),
            }
        }
        Ok(())
    }
}

/// Every `app.notify`, as the host was given it.
#[derive(Default)]
struct Told(Mutex<Vec<Notification>>);

#[async_trait::async_trait]
impl Notifier for Told {
    async fn notify(&self, notification: Notification) -> PortResult<()> {
        self.0.lock().push(notification);
        Ok(())
    }
}

fn person(id: &str, name: &str) -> CallContext {
    CallContext { actor: Actor::user(id, name), now_ms: 0 }
}

/// Agents, Teams and the fake agent, on one runtime with the directory.
struct Rig {
    rt: LuaRuntime,
    agents: AppContract,
    teams: AppContract,
    directory: Arc<Directory>,
    shell: Arc<RecordingShell>,
    told: Arc<Told>,
    agent: FakeAgent,
}

impl Rig {
    async fn open() -> Self {
        let shell = Arc::new(RecordingShell::default());
        let told = Arc::new(Told::default());
        let directory = Arc::new(Directory::new());
        let rt = LuaRuntime::new(told.clone(), shell.clone()).with_members(directory.clone());
        rt.load(&id("agents"), built_project("apps/agents"), db()).await.unwrap();
        rt.load(&id("teams"), built_project("apps/teams"), db()).await.unwrap();
        Self {
            rt,
            agents: contract("apps/agents"),
            teams: contract("apps/teams"),
            directory,
            shell,
            told,
            agent: FakeAgent::start().await,
        }
    }

    /// A call of Teams by `ctx`'s actor.
    async fn call(&self, ctx: CallContext, method: &str, args: Value) -> PortResult<Value> {
        checked(&self.rt, &id("teams"), &self.teams, ctx, method, args).await
    }

    /// Ada's call of Teams, from her page.
    async fn ada(&self, method: &str, args: Value) -> PortResult<Value> {
        self.call(person(ADA, "Ada Lovelace"), method, args).await
    }

    async fn grace(&self, method: &str, args: Value) -> PortResult<Value> {
        self.call(person(GRACE, "Grace Hopper"), method, args).await
    }

    /// The Agents app's page.
    async fn in_agents(&self, method: &str, args: Value) -> PortResult<Value> {
        checked(&self.rt, &id("agents"), &self.agents, person(ADA, "Ada Lovelace"), method, args).await
    }

    /// Add a remote agent at `url` in the Agents app, and answer with its member id (`agents:<id>`).
    async fn add_agent(&self, name: &str, url: &str) -> String {
        let all = self
            .in_agents("_add_agent", json!({ "kind": "remote", "name": name, "url": url }))
            .await
            .unwrap();
        let added = all.as_array().unwrap().iter().find(|a| a["name"] == name).unwrap();
        format!("agents:{}", added["id"].as_str().unwrap())
    }

    /// Ada starts a channel with these agents, and answers with its id.
    async fn channel(&self, name: &str, agents: &[&str]) -> i64 {
        let channel = self.ada("_create_channel", json!({ "name": name })).await.unwrap();
        let id = channel["id"].as_i64().unwrap();
        for agent in agents {
            self.ada("_add_agent", json!({ "channel": id, "agent": agent })).await.unwrap();
        }
        id
    }

    async fn send(&self, channel: i64, text: &str) -> Value {
        self.ada("_send", json!({ "channel": channel, "text": text })).await.unwrap()
    }

    /// The channel as Ada opens it, once `done` says it is as awaited.
    async fn until(&self, channel: i64, done: impl Fn(&Value) -> bool) -> Value {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let view = self.ada("_open", json!({ "channel": channel })).await.unwrap();
            if done(&view) {
                return view;
            }
            assert!(tokio::time::Instant::now() < deadline, "not so in time: {view:#}");
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    /// The channel once no agent answers in it any more.
    async fn settled(&self, channel: i64) -> Value {
        self.until(channel, |view| view["runs"].as_array().unwrap().is_empty()).await
    }

    /// What Teams told its windows so far, each held to its contract: `(name, params)`.
    fn heard(&self) -> Vec<(String, Value)> {
        let events = self.shell.events.lock().unwrap().clone();
        let heard: Vec<(String, Value)> = events
            .into_iter()
            .filter(|(app, _, _)| app == "teams")
            .map(|(_, name, data)| (name, data))
            .collect();
        for (name, params) in &heard {
            self.teams.check_notification(name, params).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        heard
    }

    /// The notifications for `to`, as `(title, body)`.
    fn told(&self, to: &str) -> Vec<(String, String)> {
        self.told
            .0
            .lock()
            .iter()
            .filter(|n| n.to.as_ref().is_some_and(|m| m.0 == to))
            .map(|n| (n.title.clone(), n.body.clone().unwrap_or_default()))
            .collect()
    }
}

/// The messages of a view: `(author, kind, state, text)`.
fn messages(view: &Value) -> Vec<(String, String, String, String)> {
    view["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let field = |key: &str| m[key].as_str().unwrap().to_owned();
            (field("author"), field("kind"), field("state"), field("text"))
        })
        .collect()
}

/// What `ctx:fail` said.
fn refusal(result: PortResult<Value>) -> String {
    match result {
        Err(PortError::Rejected(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// ---- the journeys ------------------------------------------------------------------------------------------------

/// A person starts a channel and names it as a channel is named; a message mentions people by name and by reference,
/// which makes the active ones people of the channel and tells them, never its author; what each has read is theirs;
/// an agent lists, reads and posts with the tools; nothing is sent in an archived channel.
#[tokio::test]
async fn channels_their_people_mentions_and_what_each_has_read() {
    let rig = Rig::open().await;
    let channel = rig.ada("_create_channel", json!({ "name": "general" })).await.unwrap();
    let general = channel["id"].as_i64().unwrap();
    assert_eq!(channel["people"], json!([ADA]), "who starts it is one of its people");
    assert_eq!(channel["agents"], json!([]));

    for (name, said) in [
        ("General", "Another channel is called #General."),
        ("two words", "letters, digits and dashes"),
        ("", "A channel needs a name."),
        (&"a".repeat(81), "at most 80 characters"),
    ] {
        assert!(refusal(rig.ada("_create_channel", json!({ "name": name })).await).contains(said), "{name}");
    }
    rig.ada("_create_channel", json!({ "name": "design-2026" })).await.unwrap();
    let renamed =
        rig.ada("_rename_channel", json!({ "channel": general, "name": "team-chat" })).await.unwrap();
    assert_eq!(renamed["name"], "team-chat");
    let taken = rig.ada("_rename_channel", json!({ "channel": general, "name": "Design-2026" })).await;
    assert!(refusal(taken).contains("Another channel is called #Design-2026."));
    let listed = rig.grace("_channels", json!({})).await.unwrap();
    let names: Vec<&str> =
        listed["channels"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["design-2026", "team-chat"], "every member sees every channel, by name");

    // Grace by her whole name, Linus by reference: both are mentions; only Grace is active, so only she joins and is told
    let posted = rig.send(general, "Hello @Grace Hopper and <@c3c3c3c3c3c3c3c3>, and @nobody").await;
    assert_eq!(posted["text"], "Hello <@b2b2b2b2b2b2b2b2> and <@c3c3c3c3c3c3c3c3>, and @nobody");
    assert_eq!(posted["mentions"], json!([GRACE, LINUS]));
    assert_eq!((posted["by"].clone(), posted["kind"].clone()), (json!("user"), json!("text")));
    let view = rig.grace("_channels", json!({})).await.unwrap();
    let chat = view["channels"].as_array().unwrap().iter().find(|c| c["id"] == general).unwrap().clone();
    assert_eq!(chat["people"], json!([ADA, GRACE]));
    assert_eq!((chat["unread"].clone(), chat["mentions"].clone()), (json!(1), json!(1)));
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while rig.told(GRACE).is_empty() {
        assert!(tokio::time::Instant::now() < deadline, "Grace was never told");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        rig.told(GRACE),
        [(
            "Ada Lovelace mentioned you in #team-chat".to_owned(),
            "Hello @Grace Hopper and @Linus Torvalds, and @nobody".to_owned()
        )]
    );
    assert!(rig.told(ADA).is_empty() && rig.told(LINUS).is_empty(), "never the author, never someone gone");
    let mine = rig.ada("_channels", json!({})).await.unwrap();
    let mine = mine["channels"].as_array().unwrap().iter().find(|c| c["id"] == general).unwrap().clone();
    assert_eq!(mine["unread"], 0, "what you said yourself is read");

    // opening a channel reads it
    let opened = rig.grace("_open", json!({ "channel": general })).await.unwrap();
    assert_eq!(opened["channel"]["unread"], 0);
    assert_eq!(messages(&opened).len(), 1);
    assert_eq!(opened["more"], false);
    let read = rig.grace("_channels", json!({})).await.unwrap();
    assert!(read["channels"].as_array().unwrap().iter().all(|c| c["unread"] == 0));

    // an agent's tools: the channels with who is in them, a channel's messages with names, and a message of its own
    let claude = CallContext { actor: Actor::agent("claude", "Claude"), now_ms: 0 };
    let tools = rig.call(claude.clone(), "list_channels", json!({})).await.unwrap();
    let team =
        tools["channels"].as_array().unwrap().iter().find(|c| c["name"] == "team-chat").unwrap().clone();
    assert_eq!(
        team["people"][1],
        json!({ "id": GRACE, "name": "Grace Hopper", "kind": "user", "state": "active" })
    );
    let messages_read =
        rig.call(claude.clone(), "read_channel", json!({ "channel": "#Team-Chat" })).await.unwrap();
    assert_eq!(messages_read["messages"][0]["text"], "Hello @Grace Hopper and @Linus Torvalds, and @nobody");
    assert_eq!(messages_read["messages"][0]["author"]["name"], "Ada Lovelace");
    assert_eq!(messages_read["messages"][0]["mentions"][1]["state"], "deactivated");
    let sent = rig.call(
        claude.clone(),
        "send_message",
        json!({ "channel": "team-chat", "text": "On it, @Ada Lovelace" }),
    );
    assert_eq!(sent.await.unwrap()["channel"], "team-chat");
    let last = rig.ada("_open", json!({ "channel": general })).await.unwrap();
    let last = last["messages"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((last["author"].clone(), last["by"].clone()), (json!("claude"), json!("agent")));
    assert_eq!(last["mentions"], json!([ADA]));
    let unknown = rig.call(claude.clone(), "read_channel", json!({ "channel": "nowhere" })).await;
    assert!(refusal(unknown).contains("There is no channel called #nowhere."));

    // who can be added
    let gone = rig.ada("_add_people", json!({ "channel": general, "people": [LINUS] })).await;
    assert!(refusal(gone).contains("Linus Torvalds is no longer active."));
    let nobody = rig.ada("_add_agent", json!({ "channel": general, "agent": GRACE })).await;
    assert!(refusal(nobody).contains("not one of the Agents app's agents"));

    // archived: it is read, and nothing is sent in it
    let archived =
        rig.ada("_archive_channel", json!({ "channel": general, "archived": true })).await.unwrap();
    assert_eq!(archived["archived"], true);
    assert!(refusal(rig.ada("_send", json!({ "channel": general, "text": "hi" })).await)
        .contains("This channel is archived."));
    let tool = rig.call(claude, "send_message", json!({ "channel": "team-chat", "text": "hi" })).await;
    assert!(refusal(tool).contains("This channel is archived."));
    assert_eq!(messages(&rig.ada("_open", json!({ "channel": general })).await.unwrap()).len(), 2);
    rig.ada("_archive_channel", json!({ "channel": general, "archived": false })).await.unwrap();
    assert!(refusal(rig.ada("_send", json!({ "channel": general, "text": "   " })).await)
        .contains("Write something first."));
    rig.send(general, "Back again").await;
}

/// A person mentions an agent of the channel: it answers there through the Agents app, its answer written as it comes
/// and finished when its turn is over, and the windows hear what it is doing. Its next run goes on in the same chat,
/// told what was said since. An agent's own message, posted with a tool, runs nothing.
#[tokio::test]
async fn a_mentioned_agent_answers_in_the_channel_in_one_chat_and_an_agent_runs_nothing() {
    let rig = Rig::open().await;
    let scout = rig.add_agent("Scout", &rig.agent.url).await;
    let general = rig.channel("general", &[&scout]).await;

    let asked = rig.send(general, "@Scout hello").await;
    assert_eq!(asked["mentions"], json!([scout]));
    let view = rig.settled(general).await;
    let said = messages(&view);
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[1], (scout.clone(), "text".into(), "done".into(), "Hi there.\n\nAll read.".into()));
    assert_eq!(view["messages"][1]["by"], "agent");
    assert!(view["messages"][1]["run"].is_i64());

    // the windows heard what it was doing, its answer start and grow, and the line go
    let heard = rig.heard();
    let activities: Vec<String> = heard
        .iter()
        .filter(|(name, _)| name == "_activity")
        .map(|(_, p)| match p["runs"].as_array().unwrap().first() {
            Some(run) => {
                format!("{} {}", run["activity"].as_str().unwrap(), run["detail"].as_str().unwrap_or(""))
            }
            None => "none".into(),
        })
        .collect();
    assert!(activities.contains(&"tool Read notes.md".to_owned()), "{activities:?}");
    assert_eq!(activities.first().unwrap(), "reading ");
    assert_eq!(activities.last().unwrap(), "none");
    let started =
        heard.iter().find(|(name, p)| name == "_posted" && p["message"]["author"] == scout.as_str()).unwrap();
    assert_eq!(started.1["message"]["state"], "writing");
    assert!(heard.iter().any(|(name, _)| name == "_piece"));

    // Grace says something, and Ada asks again: the same chat, told what was said since its last answer
    rig.grace("_send", json!({ "channel": general, "text": "I am here too" })).await.unwrap();
    rig.send(general, &format!("<@{scout}> thanks")).await;
    let view = rig.settled(general).await;
    let answer = messages(&view).last().unwrap().3.clone();
    assert!(answer.starts_with("echo: You are Scout, in #general"), "{answer}");
    assert!(
        answer.contains(
            "since you last answered there:\nGrace Hopper: I am here too\n\nAda Lovelace's message"
        ),
        "{answer}"
    );
    // the agent's answer says `@Scout`, which is a mention of the channel's agent: kept as a reference
    assert!(answer.ends_with(&format!("Ada Lovelace: <@{scout}> thanks")), "{answer}");
    let chats = rig.in_agents("_chats", json!({})).await.unwrap();
    let ours: Vec<&Value> =
        chats.as_array().unwrap().iter().filter(|c| c["title"] == "#general in Teams").collect();
    assert_eq!(ours.len(), 1, "one chat per channel and agent: {chats:#}");

    // the agent posts with a tool, mentioning itself and Grace: Grace is told, and nothing runs
    let before = messages(&view).len();
    let as_scout = CallContext { actor: Actor::agent(&scout, "Scout"), now_ms: 0 };
    let text = "@Scout and @Grace Hopper, look";
    rig.call(as_scout, "send_message", json!({ "channel": "general", "text": text })).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = rig.settled(general).await;
    assert_eq!(
        messages(&view).len(),
        before + 1,
        "an agent's message starts no agent: {:#}",
        view["messages"]
    );
    assert_eq!(view["messages"].as_array().unwrap().last().unwrap()["mentions"], json!([scout, GRACE]));
    assert!(
        rig.told(GRACE).iter().any(|(title, _)| title == "Scout mentioned you in #general"),
        "{:?}",
        rig.told(GRACE)
    );
}

/// A run that fails leaves an error row with why; Try again asks the same agent the same message, and once the agent
/// can answer, the error row is gone and the answer is there. Only a failed run can be tried again.
#[tokio::test]
async fn a_failed_run_leaves_an_error_row_that_can_be_tried_again() {
    let rig = Rig::open().await;
    // nothing listens at port 1
    let nobody = rig.add_agent("Nobody", "ws://127.0.0.1:1/acp").await;
    let general = rig.channel("general", &[&nobody]).await;
    rig.send(general, "@Nobody hello").await;
    let view = rig.settled(general).await;
    let said = messages(&view);
    assert_eq!(said.len(), 2, "{said:?}");
    let (author, kind, _, why) = &said[1];
    assert_eq!((author.as_str(), kind.as_str()), (nobody.as_str(), "failure"));
    assert!(why.starts_with("The agent could not be reached"), "{why}");
    let run = view["messages"][1]["run"].as_i64().unwrap();

    // the agent can be reached now: Try again answers the same message
    let agents = rig.in_agents("_agents", json!({})).await.unwrap();
    let it = agents.as_array().unwrap().iter().find(|a| a["name"] == "Nobody").unwrap()["id"].clone();
    rig.in_agents("_update_agent", json!({ "agent": it, "name": "Nobody", "url": rig.agent.url }))
        .await
        .unwrap();
    let again = rig.grace("_retry", json!({ "run": run })).await.unwrap();
    assert_ne!(again["run"], run);
    let view =
        rig.until(general, |view| messages(view).iter().any(|m| m.3 == "Hi there.\n\nAll read.")).await;
    let said = messages(&view);
    assert_eq!(said.len(), 2, "the error row went: {said:?}");
    assert!(
        refusal(rig.ada("_retry", json!({ "run": run })).await).contains("There is nothing to try again.")
    );

    // an agent that fails its turn says why
    rig.send(general, "@Nobody fail").await;
    let view = rig.until(general, |view| messages(view).iter().any(|m| m.1 == "failure")).await;
    let failure = messages(&view).into_iter().find(|m| m.1 == "failure").unwrap();
    assert!(failure.3.contains("The model is overloaded."), "{failure:?}");
}

/// Only the person who started a run may stop it, and what the agent said so far stays, marked stopped. A second
/// mention while the agent still answers fails as the Agents app would refuse it. Archiving stops what is still going.
#[tokio::test]
async fn the_starter_stops_a_run_a_busy_agent_is_refused_and_archiving_stops_the_rest() {
    let rig = Rig::open().await;
    let scout = rig.add_agent("Scout", &rig.agent.url).await;
    let general = rig.channel("general", &[&scout]).await;

    rig.send(general, "@Scout slow").await;
    let view = rig.until(general, |view| messages(view).len() == 2 && !messages(view)[1].3.is_empty()).await;
    let run = view["runs"][0]["id"].as_i64().unwrap();
    assert_eq!(view["runs"][0]["started_by"], ADA);
    let theirs = rig.grace("_stop", json!({ "run": run })).await;
    assert!(refusal(theirs).contains("Only the person who started it can stop it."));
    assert_eq!(rig.ada("_stop", json!({ "run": run })).await.unwrap(), json!({ "stopped": true }));
    let view = rig.settled(general).await;
    let (_, _, state, said) = messages(&view)[1].clone();
    assert_eq!(state, "stopped");
    assert!(said.starts_with("1 "), "what it said before it stopped: {said}");
    assert_eq!(rig.ada("_stop", json!({ "run": run })).await.unwrap(), json!({ "stopped": false }));

    // a second mention while it answers fails, and archiving stops the first
    rig.send(general, "@Scout slow").await;
    rig.until(general, |view| !view["runs"].as_array().unwrap().is_empty()).await;
    rig.send(general, "@Scout hello").await;
    let view = rig.until(general, |view| messages(view).iter().any(|m| m.1 == "failure")).await;
    let failure =
        view["messages"].as_array().unwrap().iter().find(|m| m["kind"] == "failure").unwrap().clone();
    assert_eq!(failure["text"], "The agent is still answering.");
    rig.ada("_archive_channel", json!({ "channel": general, "archived": true })).await.unwrap();
    let view = rig.settled(general).await;
    assert_eq!(view["channel"]["archived"], true);
    let stopped = view["messages"].as_array().unwrap().iter().filter(|m| m["state"] == "stopped").count();
    assert_eq!(stopped, 2, "{:#}", view["messages"]);
    let retry = rig.ada("_retry", json!({ "run": failure["run"] })).await;
    assert!(refusal(retry).contains("This channel is archived."));
}

/// A run stopped before its agent was asked (its prompt waits on the host's directory) ends stopped with nothing said,
/// and the agent is never asked: not by the person who started it, and not by archiving the channel. Its channel keeps
/// a chat with the agent from an earlier run, which the stop must not take for one already asked in.
#[tokio::test]
async fn a_run_stopped_before_its_agent_is_asked_never_asks_it() {
    let rig = Rig::open().await;
    let scout = rig.add_agent("Scout", &rig.agent.url).await;
    let general = rig.channel("general", &[&scout]).await;
    rig.send(general, "@Scout hello").await;
    rig.settled(general).await;
    let stopped_unsaid = (scout.clone(), "text".to_owned(), "stopped".to_owned(), String::new());

    // `_send` reads the directory, then the run's prompt does: that one waits
    rig.directory.hold_after(1);
    rig.send(general, "@Scout hello").await;
    rig.directory.until_held().await;
    let view = rig.ada("_open", json!({ "channel": general })).await.unwrap();
    let run = view["runs"][0]["id"].as_i64().unwrap();
    assert_eq!(rig.ada("_stop", json!({ "run": run })).await.unwrap(), json!({ "stopped": true }));
    rig.directory.release();
    let view = rig.settled(general).await;
    assert_eq!(messages(&view).last().unwrap(), &stopped_unsaid, "{:#}", view["messages"]);

    // archiving stops it the same way: nothing is answered in the archived channel
    rig.directory.hold_after(1);
    rig.send(general, "@Scout hello").await;
    rig.directory.until_held().await;
    rig.ada("_archive_channel", json!({ "channel": general, "archived": true })).await.unwrap();
    rig.directory.release();
    let view = rig.settled(general).await;
    assert_eq!(messages(&view).last().unwrap(), &stopped_unsaid, "{:#}", view["messages"]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = rig.settled(general).await;
    let answers = messages(&view).iter().filter(|m| m.3 == "Hi there.\n\nAll read.").count();
    assert_eq!(answers, 1, "only the first run asked the agent: {:#}", view["messages"]);
}
