#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration tests
//! Agents (`apps/agents`) under the real runtime, asked by another app: `ask_agent` runs the agent's turn, the app
//! hears it as `agent_activity`, `agent_text` and `agent_turn`, `agent_answer` reads the answer, and `stop_agent`
//! stops it. The agent is a fake ACP agent at a WebSocket address (as `acpd` serves one), started here: what it is
//! told picks what it does. Each request is held to the app's contract (`openrpc.json`), and so is each notification
//! heard.

use crate::common;

use common::{db, id, package, user_ctx, Served};
use futures_util::{SinkExt as _, StreamExt as _};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;
use vos_application::{
    ports::{AppData, AppRuntime as _, CallContext, Notifier, PortResult},
    testing::RecordingShell,
    PortError,
};
use vos_domain::{Actor, Notification};
use vos_lua::LuaRuntime;

const APP: &str = "agents";

/// A text far larger than the 64 KiB the host takes in one notification, with characters JSON writes long (quotes,
/// line ends) and characters of two and four bytes, so a piece cut by bytes would cut one in half.
fn big() -> String {
    "Ça va? \"oui\" 😀\n".repeat(6000)
}

// ---- the fake agent ----------------------------------------------------------------------------------------------

/// One socket's side of the agent: what it sends, whether its turn was cancelled, and the answers it waits for.
#[derive(Clone)]
struct Wire {
    out: mpsc::UnboundedSender<String>,
    cancelled: Arc<AtomicBool>,
    asked: Arc<Mutex<HashMap<String, oneshot::Sender<Value>>>>,
}

impl Wire {
    fn send(&self, message: &Value) {
        let _ = self.out.send(message.to_string());
    }

    fn update(&self, session: &str, update: Value) {
        let mut message =
            json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": session } });
        message["params"]["update"] = update;
        self.send(&message);
    }

    fn say(&self, session: &str, text: &str) {
        self.update(
            session,
            json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text } }),
        );
    }

    /// Ask for a permission, and wait for the outcome the client chose.
    async fn ask(&self, session: &str, tool_call: &Value) -> Value {
        let (tx, rx) = oneshot::channel();
        self.asked.lock().insert("permission-1".into(), tx);
        self.send(&json!({ "jsonrpc": "2.0", "id": "permission-1", "method": "session/request_permission",
            "params": { "sessionId": session, "toolCall": tool_call, "options": [
                { "optionId": "yes", "name": "Allow", "kind": "allow_once" },
                { "optionId": "no", "name": "Reject", "kind": "reject_once" } ] } }));
        rx.await.map_or(Value::Null, |answer| answer["outcome"].clone())
    }
}

/// What the agent does with a prompt: its stop reason, or the message of the error it answers with. What it is asked
/// is the end of the prompt (`hello`, or another app's preface and then `Ada: @Scout hello`).
async fn script(wire: &Wire, session: &str, text: &str) -> Result<&'static str, String> {
    let asked = ["hello", "slow", "big", "delete old.md", "fail"]
        .into_iter()
        .find(|ask| text == *ask || text.ends_with(&format!(" {ask}")))
        .unwrap_or(text);
    match asked {
        // it thinks, says two things with a tool call between them
        "hello" => {
            wire.update(session, json!({ "sessionUpdate": "agent_thought_chunk", "content": { "type": "text", "text": "Notes first." } }));
            wire.say(session, "Hi ");
            wire.say(session, "there.");
            wire.update(session, json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read notes.md", "kind": "read", "status": "in_progress" }));
            wire.update(
                session,
                json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed" }),
            );
            wire.say(session, "All read.");
            Ok("end_turn")
        }
        // a long answer, a piece at a time, until it is stopped
        "slow" => {
            for i in 1..=400 {
                if wire.cancelled.load(Ordering::SeqCst) {
                    break;
                }
                wire.say(session, &format!("{i} "));
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            Ok("end_turn")
        }
        "big" => {
            wire.say(session, &big());
            Ok("end_turn")
        }
        // it asks before it acts
        "delete old.md" => {
            let call = json!({ "toolCallId": "d1", "title": "Delete old.md", "kind": "delete" });
            wire.update(session, json!({ "sessionUpdate": "tool_call", "toolCallId": "d1", "title": "Delete old.md", "kind": "delete", "status": "pending" }));
            let outcome = wire.ask(session, &call).await;
            let allowed = outcome["optionId"] == "yes";
            wire.update(
                session,
                json!({ "sessionUpdate": "tool_call_update", "toolCallId": "d1",
                "status": if allowed { "completed" } else { "failed" } }),
            );
            wire.say(session, if allowed { "Deleted." } else { "I left it." });
            Ok("end_turn")
        }
        "fail" => Err("The model is overloaded.".into()),
        other => {
            wire.say(session, &format!("echo: {other}"));
            Ok("end_turn")
        }
    }
}

/// The agent, listening on a loopback port: every socket is an agent process of its own, with the sessions it starts.
/// The Teams journeys (`teams_app.rs`) mention it in a channel.
pub(crate) struct FakeAgent {
    pub(crate) url: String,
    server: tokio::task::JoinHandle<()>,
}

impl FakeAgent {
    pub(crate) async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/acp", listener.local_addr().unwrap());
        let sessions = Arc::new(AtomicU64::new(0));
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(connection(stream, sessions.clone()));
            }
        });
        Self { url, server }
    }
}

impl Drop for FakeAgent {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn connection(stream: tokio::net::TcpStream, sessions: Arc<AtomicU64>) {
    let Ok(socket) = tokio_tungstenite::accept_async(stream).await else { return };
    let (mut sink, mut source) = socket.split();
    let (out, mut outgoing) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(text) = outgoing.recv().await {
            if sink.send(Message::text(text)).await.is_err() {
                break;
            }
        }
    });
    let wire = Wire { out, cancelled: Arc::default(), asked: Arc::default() };
    while let Some(Ok(frame)) = source.next().await {
        let Message::Text(text) = frame else { continue };
        let message: Value = serde_json::from_str(&text).unwrap();
        let id = message["id"].clone();
        match message["method"].as_str() {
            // the client's answer to a question of ours
            None => {
                let waiting = wire.asked.lock().remove(id.as_str().unwrap_or_default());
                if let Some(waiting) = waiting {
                    let _ = waiting.send(message["result"].clone());
                }
            }
            Some("initialize") => wire.send(&json!({ "jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": 1,
                "agentCapabilities": { "loadSession": false, "promptCapabilities": {},
                    "mcpCapabilities": { "http": false, "sse": false } },
                "agentInfo": { "name": "fake-agent", "version": "1.0.0" },
                "authMethods": [] } })),
            Some("session/new") => {
                let session = format!("session-{}", sessions.fetch_add(1, Ordering::SeqCst) + 1);
                wire.send(&json!({ "jsonrpc": "2.0", "id": id, "result": { "sessionId": session } }));
            }
            Some("session/cancel") => wire.cancelled.store(true, Ordering::SeqCst),
            Some("session/prompt") => {
                wire.cancelled.store(false, Ordering::SeqCst);
                let session = message["params"]["sessionId"].as_str().unwrap_or_default().to_owned();
                let text: String = message["params"]["prompt"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|block| block["text"].as_str())
                    .collect();
                let wire = wire.clone();
                tokio::spawn(async move {
                    let answer = match script(&wire, &session, &text).await {
                        Ok(stop) => {
                            let stop = if wire.cancelled.load(Ordering::SeqCst) { "cancelled" } else { stop };
                            json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": stop } })
                        }
                        Err(message) => {
                            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32603, "message": message } })
                        }
                    };
                    wire.send(&answer);
                });
            }
            Some(_) if !id.is_null() => wire.send(&json!({ "jsonrpc": "2.0", "id": id,
                "error": { "code": -32601, "message": "Method not found" } })),
            Some(_) => {}
        }
    }
    writer.abort();
}

// ---- the apps ----------------------------------------------------------------------------------------------------

struct Quiet;
#[async_trait::async_trait]
impl Notifier for Quiet {
    async fn notify(&self, _: Notification) -> PortResult<()> {
        Ok(())
    }
}

/// Another app, which hears what Agents tells every app of a chat: the three public notifications, in order.
const LISTENER: &str = r#"
local heard = {}
for _, name in { "agent_activity", "agent_text", "agent_turn" } do
  RPC.on_notification("agents", name, function(params)
    table.insert(heard, { name = name, params = params })
  end)
end
RPC.on_request("heard", function() return heard end)
"#;

/// Agents, the app that asks it (`teams`, which hears it), and the fake agent.
struct Rig {
    agents: Served,
    agent: FakeAgent,
}

/// The call of the app that asks.
fn teams() -> CallContext {
    CallContext { actor: Actor::app("teams"), now_ms: 0 }
}

impl Rig {
    async fn open() -> Self {
        let shell = Arc::new(RecordingShell::default());
        let rt = LuaRuntime::new(Arc::new(Quiet), shell);
        let data: Arc<dyn AppData> = db();
        let agents = Served::load(rt, APP, "apps/agents", data).await.unwrap();
        let listener: Arc<dyn AppData> = db();
        agents.rt.load(&id("teams"), package(LISTENER, &[]), listener).await.unwrap();
        Self { agents, agent: FakeAgent::start().await }
    }

    /// Add a remote agent at `url` from the page, and answer with its member id (`agents:<id>`).
    async fn add_agent(&self, name: &str, url: &str) -> String {
        let all =
            self.page("_add_agent", json!({ "kind": "remote", "name": name, "url": url })).await.unwrap();
        let added = all.as_array().unwrap().iter().find(|a| a["name"] == name).unwrap();
        format!("{APP}:{}", added["id"].as_str().unwrap())
    }

    async fn page(&self, method: &str, args: Value) -> PortResult<Value> {
        self.agents.page(method, args).await
    }

    /// The app's request.
    async fn ask(&self, method: &str, args: Value) -> PortResult<Value> {
        self.agents.request(teams(), method, args).await
    }

    /// What the listening app heard so far, each held to the contract: `(name, params)`.
    async fn heard(&self) -> Vec<(String, Value)> {
        let heard = self.agents.rt.call_handler(&id("teams"), "heard", json!({}), user_ctx(0)).await.unwrap();
        let heard: Vec<(String, Value)> = heard
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|entry| (entry["name"].as_str().unwrap().to_owned(), entry["params"].clone()))
            .collect();
        for (name, params) in &heard {
            self.agents.contract.check_notification(name, params).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        heard
    }

    /// What was heard of `chat`, once its turn is over (an `agent_turn` was heard).
    async fn turn_of(&self, chat: &str) -> Vec<(String, Value)> {
        self.until(|heard| heard.iter().any(|(name, p)| name == "agent_turn" && p["chat"] == chat)).await;
        self.heard().await.into_iter().filter(|(_, p)| p["chat"] == chat).collect()
    }

    /// Wait until what was heard says so.
    async fn until(&self, done: impl Fn(&[(String, Value)]) -> bool) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            if done(&self.heard().await) {
                return;
            }
            assert!(tokio::time::Instant::now() < deadline, "not heard in time: {:?}", self.heard().await);
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

/// What was heard, as the steps of a turn: `activity detail`, `text <text>`, `turn <outcome>`.
fn steps(heard: &[(String, Value)]) -> Vec<String> {
    heard
        .iter()
        .map(|(name, p)| match name.as_str() {
            "agent_activity" => match p["detail"].as_str() {
                Some(detail) => format!("{} {detail}", p["activity"].as_str().unwrap()),
                None => p["activity"].as_str().unwrap().to_owned(),
            },
            "agent_text" => format!("text {}", p["text"].as_str().unwrap()),
            _ => format!("turn {}", p["outcome"].as_str().unwrap()),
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

/// Another app asks an agent, hears what it does and says as it changes and the end of its turn, and reads its answer;
/// it goes on in the same chat. A person's own chat is not heard.
#[tokio::test]
async fn another_app_asks_an_agent_hears_it_answer_and_reads_the_answer() {
    let rig = Rig::open().await;
    let scout = rig.add_agent("Scout", &rig.agent.url).await;

    let asked = rig
        .ask("ask_agent", json!({ "agent": scout, "text": "hello", "title": "Morning notes" }))
        .await
        .unwrap();
    let chat = asked["chat"].as_str().unwrap().to_owned();
    let heard = rig.turn_of(&chat).await;
    assert_eq!(
        steps(&heard),
        [
            "reading",
            "thinking",
            "writing",
            "text Hi ",
            "text there.",
            "tool Read notes.md",
            "writing",
            "text \n\nAll read.",
            "turn complete"
        ]
    );
    assert!(heard.last().unwrap().1.get("error").is_none(), "no error for a complete turn");

    // the answer, as the pieces heard put together; an agent reads it too, in a read-only call
    let answer = json!({ "busy": false, "answer": "Hi there.\n\nAll read.", "outcome": "complete" });
    assert_eq!(rig.ask("agent_answer", json!({ "chat": chat })).await.unwrap(), answer);
    assert_eq!(rig.agents.agent("agent_answer", json!({ "chat": chat })).await.unwrap(), answer);

    // the chat is in the Agents app, named as the app asked, started by nobody
    let open = rig.page("_open", json!({ "chat": chat })).await.unwrap();
    assert_eq!(open["chat"]["title"], "Morning notes");
    assert!(open["chat"]["started_by"].is_null(), "an app is no member: {}", open["chat"]);
    assert!(open["items"][0]["sender"].is_null());

    // it goes on in the same chat, and the answer is the last turn's
    let again =
        rig.ask("ask_agent", json!({ "agent": scout, "chat": chat, "text": "thanks" })).await.unwrap();
    assert_eq!(again["chat"], chat.as_str());
    rig.until(|heard| {
        heard.iter().filter(|(name, p)| name == "agent_turn" && p["chat"] == chat.as_str()).count() == 2
    })
    .await;
    let read = rig.ask("agent_answer", json!({ "chat": chat })).await.unwrap();
    assert_eq!(read["answer"], "echo: thanks");

    // a person's own chat is private: nothing of it is heard
    let mine = rig
        .page("_send", json!({ "agent": scout.trim_start_matches("agents:"), "text": "hello" }))
        .await
        .unwrap();
    let mine = mine["chat"]["id"].as_str().unwrap().to_owned();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while rig.ask("agent_answer", json!({ "chat": mine })).await.unwrap()["busy"] == true {
        assert!(tokio::time::Instant::now() < deadline, "the person's turn never ended");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(rig.heard().await.iter().all(|(_, p)| p["chat"] != mine.as_str()), "{:?}", rig.heard().await);

    // what is refused, in plain words
    let other = rig.add_agent("Other", &rig.agent.url).await;
    for (args, said) in [
        (json!({ "agent": "agents:nobody", "text": "hi" }), "There is no such agent."),
        (json!({ "agent": "scout", "text": "hi" }), "There is no such agent."),
        (json!({ "agent": scout, "text": "   " }), "Write something first."),
        (json!({ "agent": scout, "chat": "nochat", "text": "hi" }), "There is no such chat."),
        (json!({ "agent": other, "chat": chat, "text": "hi" }), "That chat is with another agent."),
    ] {
        assert!(refusal(rig.ask("ask_agent", args.clone()).await).contains(said), "{args}");
    }
    assert!(refusal(rig.ask("agent_answer", json!({ "chat": "nochat" })).await)
        .contains("There is no such chat."));
}

/// A chat whose agent is answering refuses another `ask_agent`; `stop_agent` stops the turn, which is heard as stopped,
/// and what the agent said so far stays its answer.
#[tokio::test]
async fn a_busy_chat_refuses_and_stop_agent_stops_the_turn() {
    let rig = Rig::open().await;
    let scout = rig.add_agent("Scout", &rig.agent.url).await;
    let chat = rig.ask("ask_agent", json!({ "agent": scout, "text": "slow" })).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_owned();

    let busy = rig.ask("ask_agent", json!({ "agent": scout, "chat": chat, "text": "and?" })).await;
    assert!(refusal(busy).contains("The agent is still answering."));
    rig.until(|heard| heard.iter().filter(|(name, _)| name == "agent_text").count() >= 2).await;
    let reading = rig.ask("agent_answer", json!({ "chat": chat })).await.unwrap();
    assert_eq!(reading["busy"], true);
    assert!(reading.get("outcome").is_none(), "no outcome while it answers: {reading}");

    assert_eq!(rig.ask("stop_agent", json!({ "chat": chat })).await.unwrap(), json!({ "stopped": true }));
    let heard = rig.turn_of(&chat).await;
    assert_eq!(steps(&heard).last().unwrap(), "turn stopped");
    assert_eq!(steps(&heard).iter().filter(|s| s.starts_with("writing")).count(), 1, "said once: {heard:?}");
    let said: String =
        heard.iter().filter(|(n, _)| n == "agent_text").map(|(_, p)| p["text"].as_str().unwrap()).collect();
    assert!(said.starts_with("1 2 "), "{said}");

    let read = rig.ask("agent_answer", json!({ "chat": chat })).await.unwrap();
    assert_eq!((read["busy"].clone(), read["outcome"].clone()), (json!(false), json!("stopped")));
    assert_eq!(read["answer"], said.as_str(), "what it said before it stopped");
    // nothing more to stop; a chat that is none is refused
    assert_eq!(rig.ask("stop_agent", json!({ "chat": chat })).await.unwrap(), json!({ "stopped": false }));
    assert!(
        refusal(rig.ask("stop_agent", json!({ "chat": "nochat" })).await).contains("There is no such chat.")
    );
}

/// An agent that cannot be reached, and one that fails its turn: the turn is heard as failed with why, in plain words,
/// and `agent_answer` says the same.
#[tokio::test]
async fn an_unreachable_or_failing_agent_ends_the_turn_failed_with_why() {
    let rig = Rig::open().await;
    // nothing listens at port 1
    let nobody = rig.add_agent("Nobody", "ws://127.0.0.1:1/acp").await;
    let chat = rig.ask("ask_agent", json!({ "agent": nobody, "text": "hello" })).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_owned();
    let heard = rig.turn_of(&chat).await;
    assert_eq!(steps(&heard), ["reading", "turn failed"]);
    let problem = heard[1].1["error"].as_str().unwrap().to_owned();
    assert!(problem.starts_with("The agent could not be reached"), "{problem}");
    let read = rig.ask("agent_answer", json!({ "chat": chat })).await.unwrap();
    assert_eq!(read, json!({ "busy": false, "answer": "", "outcome": "failed", "error": problem }));

    let scout = rig.add_agent("Scout", &rig.agent.url).await;
    let chat = rig.ask("ask_agent", json!({ "agent": scout, "text": "fail" })).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_owned();
    let heard = rig.turn_of(&chat).await;
    assert_eq!(steps(&heard), ["reading", "turn failed"]);
    assert!(heard[1].1["error"].as_str().unwrap().contains("The model is overloaded."), "{heard:?}");
}

/// The answer in pieces that each fit in a notification, whole characters each, which put together are the answer.
#[tokio::test]
async fn a_large_answer_is_heard_in_pieces_that_each_fit_in_a_notification() {
    let rig = Rig::open().await;
    let scout = rig.add_agent("Scout", &rig.agent.url).await;
    let chat = rig.ask("ask_agent", json!({ "agent": scout, "text": "big" })).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_owned();
    let heard = rig.turn_of(&chat).await;
    let pieces: Vec<&Value> = heard.iter().filter(|(n, _)| n == "agent_text").map(|(_, p)| p).collect();
    assert!(pieces.len() > 1, "in more than one piece");
    for piece in &pieces {
        assert!(piece.to_string().len() <= 64 * 1024, "each fits in a notification");
    }
    let said: String = pieces.iter().map(|p| p["text"].as_str().unwrap()).collect();
    assert_eq!(said, big());
    assert_eq!(rig.ask("agent_answer", json!({ "chat": chat })).await.unwrap()["answer"], big().as_str());
}

/// The agent asks for a permission: the app hears it waiting, with what it asks; a person answers it in the Agents
/// app, and the turn goes on.
#[tokio::test]
async fn an_agent_that_asks_before_it_acts_is_heard_waiting() {
    let rig = Rig::open().await;
    let scout = rig.add_agent("Scout", &rig.agent.url).await;
    let chat = rig.ask("ask_agent", json!({ "agent": scout, "text": "delete old.md" })).await.unwrap()
        ["chat"]
        .as_str()
        .unwrap()
        .to_owned();
    rig.until(|heard| heard.iter().any(|(_, p)| p["activity"] == "waiting")).await;
    let open = rig.page("_open", json!({ "chat": chat })).await.unwrap();
    let question = open["items"].as_array().unwrap().iter().find(|i| i["kind"] == "permission").unwrap();
    rig.page("_answer", json!({ "chat": chat, "item": question["id"], "option": "yes" })).await.unwrap();
    let heard = rig.turn_of(&chat).await;
    assert_eq!(
        steps(&heard),
        [
            "reading",
            "tool Delete old.md",
            "waiting Delete old.md",
            "writing",
            "text Deleted.",
            "turn complete"
        ]
    );
}
