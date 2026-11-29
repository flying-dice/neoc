//! The `/rpc` application protocol: maps JSON-RPC methods onto `AppService` use cases (driving side)
//! and fans `ServerEvent`s / notifications out to every connected client (driven side: it is the
//! `EventSink` and `Notifier` adapter).

use crate::rpc::{PreparedNotification, RpcHandler, RpcPeer};
use async_trait::async_trait;
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, OnceLock,
    },
    time::Duration,
};
use tokio::sync::oneshot;
use vos_application::{
    ports::{EventSink, Notifier, PageHandlers, PortResult, ServerEvent, Shell},
    AgentError, AgentPatch, AgentService, AppError, AppInfo, AppService, AppStatus, DeviceService,
    FilesService, Listed, MemberError, MemberPatch, MemberService, NewAgent, Place, PortError,
};
use vos_domain::{
    api::{
        AgentList, AgentRow, AppEvent, AppList, AppState, AppSummary, AppWindow, DeviceList, DeviceRow,
        FileEntry, FileEntryKind, FileList, FileLocations, MemberCode, MemberInvite, MemberList, MemberRow,
    },
    limits,
    protocol::{
        self, codes, AppNotification, HostNotification, RpcError, SessionHello, SessionWelcome, WindowOpen,
    },
    source_label, AgentId, AppId, DeviceId, FileError, FileErrorKind, FileKind, Grants, Member, MemberId,
    Notification, KIT_VERSION, PROTO_VERSION,
};

/// A client that revokes its own device gets its answer before the socket is closed.
const SELF_REVOKE_GRACE: Duration = Duration::from_millis(250);

/// An app's event is not queued for a client that already has more than this many bytes waiting (1 MiB, 1/32 of the bound that
/// closes a connection): an app that notifies faster than a client's link can take it costs that client its events, not its connection.
pub const EVENT_QUEUE_BYTES: usize = 1 << 20;

#[derive(Default)]
pub struct RpcHub {
    app: OnceLock<Arc<AppService>>, // set once after construction (hub <-> service reference cycle)
    devices: OnceLock<Arc<DeviceService>>,
    agents: OnceLock<Arc<AgentService>>,
    members: OnceLock<Arc<MemberService>>,
    files: OnceLock<Arc<FilesService>>,
    peers: Mutex<Vec<RpcPeer>>,
    /// The handlers the pages registered on the RPC bus (`RPC.on_request`), by connection: `(app, method)`.
    handlers: Mutex<HashMap<u64, PageHandlerMap>>,
    /// Requests on the bus waiting for a page's answer, by call id.
    calls: Mutex<HashMap<u64, PendingCall>>,
    next_call: AtomicU64,
}

/// One connection's handlers on the bus: `(app, method)`.
type PageHandlerMap = std::collections::HashSet<(String, String)>;

/// A request the bus put to the pages that serve its method: the first answer settles it.
struct PendingCall {
    reply: oneshot::Sender<Result<Value, RpcError>>,
    /// The connections asked and not yet answered or gone: when none is left, nothing will answer.
    asked: HashSet<u64>,
}

/// Ends a page request however it ends (answered, or the caller gone): it no longer waits, and the pages that were
/// asked are told, so they drop what they show for it (`app.requestSettled`).
struct Settle<'a> {
    hub: &'a RpcHub,
    call: u64,
    asked: Vec<u64>,
}

impl Drop for Settle<'_> {
    fn drop(&mut self) {
        self.hub.calls.lock().remove(&self.call);
        let note = json!({ "call": self.call });
        for peer in self.hub.peers.lock().iter().filter(|p| self.asked.contains(&p.connection_id())) {
            let _ = peer.notify("app.requestSettled", note.clone());
        }
    }
}

impl RpcHub {
    pub fn bind(&self, app: Arc<AppService>, devices: Arc<DeviceService>) {
        let _ = self.app.set(app);
        let _ = self.devices.set(devices);
    }

    /// The agent roster behind `agents.*`.
    pub fn bind_agents(&self, agents: Arc<AgentService>) {
        let _ = self.agents.set(agents);
    }

    /// The directory behind `host.members.*`, and who each page call is made by.
    pub fn bind_members(&self, members: Arc<MemberService>) {
        let _ = self.members.set(members);
    }

    /// The places behind `host.files.*`.
    pub fn bind_files(&self, files: Arc<FilesService>) {
        let _ = self.files.set(files);
    }

    /// `host.files.*`: the person browsing files from the Files page. One family of methods for both kinds of place.
    ///
    /// - With `app`, the place is the Documents of that installed app (never its cache or scratch files). A path is
    ///   relative to it and keeps the rules of an app's own `app.files` calls: no `..`, no absolute path, no symbolic
    ///   link followed, and an error never names a host path.
    /// - Without `app`, the place is This Computer: the host's whole file system. A path is absolute (`/Users/me`;
    ///   `/` or nothing is the top, on Windows the drives), links are followed, and the operating system alone says
    ///   no; what it says (no permission, not there) is the answer for that entry.
    ///
    /// A file's bytes do not travel here: `GET` and `PUT /files/...` download and upload one. A listing carries at
    /// most `MAX_LIST_ENTRIES` entries and says when there were more.
    ///
    /// Security: This Computer is unrestricted on purpose. The host is the person's own machine, and a paired device
    /// can already install apps (arbitrary code as the user running the host) and run containers on it, so reading
    /// and writing any file the host's process can gives it nothing it did not have. What holds is the door: an
    /// unpaired client cannot reach `/rpc` at all (the session guard answers before the socket is upgraded). An
    /// operator who wants none of it sets `host_files = false`.
    async fn files_request(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        let Some(files) = self.files.get() else { return Err(not_ready()) };
        let open = |app: Option<AppId>| {
            files.open(&app.map_or(Place::Computer, Place::App)).map_err(|e| file_err(&e))
        };
        match method {
            "host.files.locations" => {
                no_params(params)?;
                encode(&FileLocations {
                    computer: files.shares_computer(),
                    home: files.home().map(|home| home.to_string()),
                    max_upload_bytes: limits::MAX_UPLOAD_BYTES as u64,
                })
            }
            "host.files.list" => {
                let p: FileListParams = parse(params)?;
                let listing = open(p.app)?.list(&p.path).await.map_err(|e| file_err(&e))?;
                encode(&FileList {
                    entries: listing.entries.iter().map(file_entry).collect(),
                    truncated: listing.truncated,
                })
            }
            "host.files.remove" => {
                let p: FileRemoveParams = parse(params)?;
                open(p.app)?.remove(&p.path, p.recursive).await.map_err(|e| file_err(&e))?;
                Ok(Value::Null)
            }
            "host.files.createDir" => {
                let p: FilePathParams = parse(params)?;
                open(p.app)?.create_dir(&p.path).await.map_err(|e| file_err(&e))?;
                Ok(Value::Null)
            }
            "host.files.rename" => {
                let p: FileRenameParams = parse(params)?;
                open(p.app)?.rename(&p.from, &p.to).await.map_err(|e| file_err(&e))?;
                Ok(Value::Null)
            }
            _ => Err(method_not_found(method)),
        }
    }

    /// The person signed in on the connection, active: who a page's call and a `host.members.*` request are
    /// made by.
    fn caller(&self, peer: &RpcPeer) -> Result<(Arc<MemberService>, Member), RpcError> {
        let Some(members) = self.members.get() else { return Err(not_ready()) };
        let member = peer.device().and_then(|d| members.user(&d.member)).filter(Member::is_active);
        match member {
            Some(member) => Ok((members.clone(), member)),
            None => Err(RpcError {
                code: -32003,
                message: "this connection is not signed in as anyone: pair the device again".into(),
                data: None,
            }),
        }
    }

    /// `host.members.*`: the directory of people and agents, for the shell. Anyone signed in reads it, gets a
    /// code for another device of their own and edits their own profile; the owner invites, deactivates and
    /// activates people, gets a code for any active person (`host.members.code { id }`) and edits anyone's
    /// profile. A change is told to every client (`host.members.changed`, from the
    /// service).
    async fn members_request(&self, peer: &RpcPeer, method: &str, params: Value) -> Result<Value, RpcError> {
        let (members, me) = self.caller(peer)?;
        match method {
            "host.members.list" => {
                no_params(params)?;
                let all = members.list().await.map_err(|e| member_err(&e))?;
                encode(&MemberList { members: all.iter().map(MemberRow::from).collect() })
            }
            "host.members.me" => {
                no_params(params)?;
                Ok(json!({ "member": MemberRow::from(&me) }))
            }
            "host.members.update" => {
                let p: UpdateMemberParams = parse(params)?;
                let patch = MemberPatch { name: p.name, avatar: p.avatar, role: p.role };
                let member = members.update(&me.id, &p.id, patch).await.map_err(|e| member_err(&e))?;
                Ok(json!({ "member": MemberRow::from(&member) }))
            }
            "host.members.invite" => {
                let p: InviteParams = parse(params)?;
                let (member, code) = members.invite(&me.id, &p.name).await.map_err(|e| member_err(&e))?;
                encode(&MemberInvite {
                    member: MemberRow::from(&member),
                    code: code.code,
                    expires_at: code.expires_at_ms,
                })
            }
            "host.members.code" => {
                let p = parse::<Option<CodeParams>>(params)?.unwrap_or_default();
                let code = members.code_for(&me.id, p.id.as_ref()).await.map_err(|e| member_err(&e))?;
                encode(&MemberCode { code: code.code, expires_at: code.expires_at_ms })
            }
            "host.members.activate" => {
                let p: MemberIdParams = parse(params)?;
                let member = members.activate(&me.id, &p.id).await.map_err(|e| member_err(&e))?;
                Ok(json!({ "member": MemberRow::from(&member) }))
            }
            "host.members.deactivate" => {
                let p: MemberIdParams = parse(params)?;
                let (member, signed_out) =
                    members.deactivate(&me.id, &p.id).await.map_err(|e| member_err(&e))?;
                for device in &signed_out {
                    self.disconnect_device(device, peer);
                }
                Ok(json!({ "member": MemberRow::from(&member) }))
            }
            _ => Err(method_not_found(method)),
        }
    }

    async fn agents_request(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        let Some(agents) = self.agents.get() else { return Err(not_ready()) };
        // an agent contact is a member of the directory too
        let changed = |id: &AgentId| {
            self.broadcast("agents.changed", &json!({ "id": id }));
            self.broadcast("host.members.changed", &json!({ "id": id }));
        };
        match method {
            "agents.list" => {
                no_params(params)?;
                encode(&AgentList { agents: agents.list().iter().map(AgentRow::from).collect() })
            }
            "agents.create" => {
                let p: CreateAgentParams = parse(params)?;
                let agent = agents
                    .create(NewAgent {
                        id: p.id,
                        name: p.name,
                        avatar: p.avatar,
                        role: p.role,
                        grants: p.grants,
                    })
                    .await
                    .map_err(|e| agent_err(&e))?;
                // the token is shown once, here
                let token = agents.rotate_token(&agent.id).await.map_err(|e| agent_err(&e))?;
                changed(&agent.id);
                Ok(json!({ "agent": AgentRow::from(&agent), "token": token }))
            }
            "agents.update" => {
                let p: UpdateAgentParams = parse(params)?;
                let id = p.id.clone();
                let agent = agents.update(&id, p.into_patch()).await.map_err(|e| agent_err(&e))?;
                changed(&id);
                Ok(json!({ "agent": AgentRow::from(&agent) }))
            }
            "agents.delete" => {
                let id = parse::<AgentIdParams>(params)?.id;
                agents.delete(&id).await.map_err(|e| agent_err(&e))?;
                changed(&id);
                Ok(Value::Null)
            }
            "agents.grants.set" => {
                let p: GrantsParams = parse(params)?;
                let agent = agents.set_grants(&p.id, p.grants).await.map_err(|e| agent_err(&e))?;
                changed(&p.id);
                Ok(json!({ "agent": AgentRow::from(&agent) }))
            }
            "agents.token.rotate" => {
                let id = parse::<AgentIdParams>(params)?.id;
                let token = agents.rotate_token(&id).await.map_err(|e| agent_err(&e))?;
                Ok(json!({ "token": token }))
            }
            _ => Err(method_not_found(method)),
        }
    }

    /// `session.hello`: the shell's handshake. The host answers with the protocol it will speak (the lower of the
    /// two) and a name for this connection; it keeps nothing of a session, so a welcome is never `resumed`.
    fn hello(peer: &RpcPeer, params: Value) -> Result<Value, RpcError> {
        let hello: SessionHello = protocol::parse("session.hello", params).map_err(|e| e.to_rpc_error())?;
        if hello.proto == 0 {
            return Err(RpcError {
                code: codes::UNSUPPORTED_PROTO,
                message: format!("protocol {} is not served: this host speaks {PROTO_VERSION}", hello.proto),
                data: None,
            });
        }
        encode(&SessionWelcome {
            proto: hello.proto.min(PROTO_VERSION),
            kit: KIT_VERSION.to_string(),
            host_version: env!("CARGO_PKG_VERSION").to_owned(),
            session_id: format!("c{:x}", peer.connection_id()),
            resumed: false,
        })
    }

    /// Hang up every socket of a device (it was revoked); the caller's own socket gets a short grace
    /// period so the revoke reply still arrives.
    fn disconnect_device(&self, device: &DeviceId, caller: &RpcPeer) {
        let doomed: Vec<RpcPeer> = self
            .peers
            .lock()
            .iter()
            .filter(|p| p.device().is_some_and(|d| d.id == *device))
            .cloned()
            .collect();
        for peer in doomed {
            if peer.is_same_connection(caller) {
                tokio::spawn(async move {
                    tokio::time::sleep(SELF_REVOKE_GRACE).await;
                    peer.close();
                });
            } else {
                peer.close();
            }
        }
    }

    async fn host_request(&self, peer: &RpcPeer, method: &str, params: Value) -> Result<Value, RpcError> {
        if method.starts_with("host.files.") {
            return self.files_request(method, params).await;
        }
        if method.starts_with("host.telemetry.") {
            return telemetry_request(method, params);
        }
        if method.starts_with("host.members.") {
            return self.members_request(peer, method, params).await;
        }
        let Some(devices) = self.devices.get() else { return Err(not_ready()) };
        match method {
            "host.devices.list" => {
                no_params(params)?;
                let current = peer.device().map(|d| d.id.clone());
                let devices = devices.list().await.map_err(|e| rpc_err(&AppError::Port(e)))?;
                encode(&DeviceList {
                    devices: devices
                        .into_iter()
                        .map(|d| DeviceRow {
                            current: current.as_ref() == Some(&d.id),
                            id: d.id.0,
                            name: d.name,
                            created_at: d.created_at,
                            last_seen_at: d.last_seen_at,
                            member: d.member.0,
                        })
                        .collect(),
                })
            }
            "host.devices.revoke" => {
                let p: RevokeParams = parse(params)?;
                // anyone signs out their own devices, the owner anyone's
                let (members, me) = self.caller(peer)?;
                members.revoke_device(&me.id, &p.id).await.map_err(|e| member_err(&e))?;
                self.disconnect_device(&p.id, peer);
                Ok(Value::Null)
            }
            _ => Err(method_not_found(method)),
        }
    }

    /// A page serves (or stops serving) one of its app's methods on the bus; the app's agent tools follow.
    async fn handle(&self, peer: &RpcPeer, serves: bool, p: HandleParams, app: &AppService) {
        let key = (p.app.to_string(), p.method.clone());
        {
            let mut handlers = self.handlers.lock();
            let mine = handlers.entry(peer.connection_id()).or_default();
            if serves {
                mine.insert(key);
            } else {
                mine.remove(&key);
            }
        }
        app.handlers_changed(&p.app).await;
    }

    /// A page's answer to a request the bus put to it. The first answer settles the request; an answer to one that no
    /// longer waits (another handler answered first, or the caller went away) is refused as expired. A page whose
    /// handler is gone answers method-not-found: that is no answer, and when no page is left to answer, the request
    /// ends as method not found.
    fn answer(&self, conn: u64, p: AnswerParams) -> Result<Value, RpcError> {
        let expired = || {
            RpcError {
            code: codes::EXPIRED,
            message: "That request no longer waits for an answer: another handler answered first, or it was cancelled"
                .to_owned(),
            data: None,
        }
        };
        let mut calls = self.calls.lock();
        let Some(pending) = calls.get_mut(&p.call) else { return Err(expired()) };
        if !pending.asked.contains(&conn) {
            return Err(expired());
        }
        if p.error.as_ref().is_some_and(|e| e.code == codes::METHOD_NOT_FOUND) {
            pending.asked.remove(&conn);
            if pending.asked.is_empty() {
                if let Some(pending) = calls.remove(&p.call) {
                    let _ = pending.reply.send(Err(no_page_handler()));
                }
            }
            return Ok(Value::Null);
        }
        if let Some(pending) = calls.remove(&p.call) {
            let _ = pending.reply.send(p.error.map_or(Ok(p.result), Err));
        }
        Ok(Value::Null)
    }

    /// A connection that went away answers nothing it was asked.
    fn decline_all(&self, conn: u64) {
        let mut calls = self.calls.lock();
        let done: Vec<u64> = calls
            .iter_mut()
            .filter_map(|(call, pending)| {
                (pending.asked.remove(&conn) && pending.asked.is_empty()).then_some(*call)
            })
            .collect();
        for call in done {
            if let Some(pending) = calls.remove(&call) {
                let _ = pending.reply.send(Err(no_page_handler()));
            }
        }
    }

    fn broadcast(&self, method: &str, params: &Value) {
        self.deliver(method, params, None);
    }

    /// Send one notification to every connected client: serialised once, outside the peers lock (a slow serialisation or a
    /// crowd of clients never holds up a connect or a disconnect). A client that has more than `skip_above` bytes waiting is
    /// passed over for this one (see [`EVENT_QUEUE_BYTES`]); peers whose socket is gone are forgotten.
    fn deliver(&self, method: &str, params: &Value, skip_above: Option<usize>) {
        self.deliver_if(method, params, |peer| {
            let behind = skip_above.is_some_and(|limit| peer.queued_bytes() > limit);
            if behind {
                tracing::debug!(
                    connection = peer.connection_id(),
                    method,
                    "not sent: this client is behind on what it has"
                );
            }
            !behind
        });
    }

    /// Send one notification to the clients on `member`'s paired devices, while that member is an active person.
    /// Anyone else (an agent, someone deactivated, an id that is no member) has no client that gets it.
    fn deliver_to(&self, member: &MemberId, method: &str, params: &Value) {
        let active =
            self.members.get().and_then(|members| members.user(member)).is_some_and(|m| m.is_active());
        if !active {
            tracing::debug!(%member, method, "not sent: it is for no active person");
            return;
        }
        self.deliver_if(method, params, |peer| peer.device().is_some_and(|device| device.member == *member));
    }

    /// Send one notification, serialised once, to the connected clients `to` picks; peers whose socket is gone are
    /// forgotten.
    fn deliver_if(&self, method: &str, params: &Value, to: impl Fn(&RpcPeer) -> bool) {
        let Ok(message) = PreparedNotification::new(method, params.clone()) else { return };
        let peers: Vec<RpcPeer> = self.peers.lock().clone();
        let gone: Vec<u64> = peers
            .iter()
            .filter(|peer| to(peer) && peer.send_prepared(&message).is_err())
            .map(RpcPeer::connection_id)
            .collect();
        if !gone.is_empty() {
            self.peers.lock().retain(|p| !gone.contains(&p.connection_id()));
        }
    }
}

/// One installed app as clients see it.
fn summary(a: &AppInfo) -> AppSummary {
    let (state, message) = match &a.status {
        AppStatus::Running => (AppState::Running, None),
        AppStatus::Disabled => (AppState::Disabled, None),
        AppStatus::Failed(m) => (AppState::Failed, Some(m.clone())),
    };
    AppSummary {
        id: a.id.to_string(),
        name: a.name.clone(),
        version: a.version.clone(),
        state,
        message,
        icon: a.display.icon.clone(),
        tint: a.display.tint.clone(),
        description: a.display.description.clone(),
        window: a.display.window.as_ref().map(|w| AppWindow {
            w: w.w,
            h: w.h,
            min_w: w.min_w,
            min_h: w.min_h,
        }),
        source: source_label(&a.source_url),
        permissions: a.display.permissions.iter().map(|p| (*p).to_owned()).collect(),
    }
}

/// One entry of a folder as clients see it.
fn file_entry(listed: &Listed) -> FileEntry {
    let info = &listed.info;
    FileEntry {
        link: listed.link,
        problem: listed.problem.clone(),
        name: info.name.clone(),
        kind: match info.kind {
            FileKind::File => FileEntryKind::File,
            FileKind::Dir => FileEntryKind::Dir,
            FileKind::Symlink => FileEntryKind::Link,
            FileKind::Other => FileEntryKind::Other,
        },
        size: info.size,
        // seconds with a fraction, to whole milliseconds: a time before 1970 or one that is not a number is "not recorded"
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        modified_at: info.modified.filter(|s| s.is_finite() && *s >= 0.0).map(|s| (s * 1000.0) as u64),
    }
}

/// A failed file call: the use case's message (which names no host path) and its stable kind as `data.kind`.
fn file_err(e: &FileError) -> RpcError {
    let code = match e.kind {
        FileErrorKind::NotFound => -32002,
        FileErrorKind::InvalidInput => codes::INVALID_PARAMS,
        FileErrorKind::AlreadyExists => -32004,
        _ => -32003,
    };
    RpcError { code, message: e.message.clone(), data: Some(json!({ "kind": e.kind.as_str() })) }
}

fn agent_err(e: &AgentError) -> RpcError {
    let code = match e {
        AgentError::Domain(_) => -32001,
        AgentError::NotFound(_) => -32002,
        AgentError::Port(_) => -32003,
        AgentError::Exists(_) => -32004,
    };
    RpcError { code, message: e.to_string(), data: None }
}

fn member_err(e: &MemberError) -> RpcError {
    let code = match e {
        MemberError::Domain(_) => -32001,
        MemberError::NotFound(_) | MemberError::Port(PortError::NotFound(_)) => -32002,
        // the host could not do it (its database failed, say): not a refusal of the caller
        MemberError::Port(PortError::Internal(_) | PortError::Rpc { .. }) => -32603,
        MemberError::Port(PortError::Rejected(_)) | MemberError::NotAllowed(_) => -32003,
    };
    RpcError { code, message: e.to_string(), data: None }
}

fn rpc_err(e: &AppError) -> RpcError {
    let code = match e {
        AppError::Domain(_) => -32001,
        AppError::Port(PortError::NotFound(_)) | AppError::NotInstalled(_) => -32002,
        AppError::Port(_) => -32003,
        AppError::AlreadyInstalled(_) => -32004,
        AppError::NotRunning { .. } => -32005,
    };
    RpcError { code, message: e.to_string(), data: None }
}

/// What an app page's `rpc` gets back when its handler fails: the handler's own message, as the app wrote it (an
/// error it raised, `ctx:fail`, or a result it could not return), under the app-error code. Anything else (the app
/// is not running, it is not installed) is an ordinary host error.
fn handler_err(e: &AppError) -> RpcError {
    match e {
        AppError::Port(PortError::Rejected(message)) => {
            RpcError { code: codes::APP_ERROR, message: message.clone(), data: None }
        }
        AppError::Port(PortError::Rpc { code, message, data }) => {
            RpcError { code: *code, message: message.clone(), data: data.clone() }
        }
        other => rpc_err(other),
    }
}

/// A result as JSON, or an internal error.
fn encode<T: serde::Serialize>(value: &T) -> Result<Value, RpcError> {
    serde_json::to_value(value).map_err(|e| RpcError {
        code: -32603,
        message: format!("could not encode the result: {e}"),
        data: None,
    })
}

fn not_ready() -> RpcError {
    RpcError { code: -32603, message: "host not ready".into(), data: None }
}

fn method_not_found(method: &str) -> RpcError {
    RpcError { code: -32601, message: format!("method `{method}` not found"), data: None }
}

fn bad_params(e: &serde_json::Error) -> RpcError {
    RpcError { code: -32602, message: format!("invalid params: {e}"), data: None }
}

/// Params of a method as its typed struct: a by-name object with exactly the declared fields. Anything else
/// (a missing or unknown field, a wrong type, an array) is a `-32602`, never a silent default.
fn parse<T: serde::de::DeserializeOwned>(params: Value) -> Result<T, RpcError> {
    serde_json::from_value(params).map_err(|e| bad_params(&e))
}

/// A method that takes nothing: absent, `null` and `{}` are all fine, any field is not.
fn no_params(params: Value) -> Result<(), RpcError> {
    parse::<Option<NoParams>>(params).map(|_| ())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoParams {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UrlParams {
    url: String,
}
/// `app.install`: `sha256` (from `app.preview`) pins the install to exactly the ref the person reviewed. It is
/// required: an install over the wire is always of something that was previewed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InstallParams {
    url: String,
    sha256: String,
}
/// `app.update`: the installed `app` to the app ref at `url`, pinned to the `sha256` its preview showed (the catalog's
/// or `app.preview`'s), as an install is: a new version may ask for more than the one the person approved.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateParams {
    app: AppId,
    url: String,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevokeParams {
    id: DeviceId,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppParams {
    app: AppId,
}
/// `host.files.list`: `path` is a directory of the place; absent or `""` is its top. `app` absent is This Computer,
/// where a path is absolute.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileListParams {
    #[serde(default)]
    app: Option<AppId>,
    #[serde(default)]
    path: String,
}
/// `host.files.remove`: a file, or a folder. A folder that is not empty goes only with `recursive: true` (the page
/// asks the person first, and says how much is in it); without it the answer is `not_empty`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRemoveParams {
    #[serde(default)]
    app: Option<AppId>,
    path: String,
    #[serde(default)]
    recursive: bool,
}
/// `host.files.createDir`: the new folder, by its path.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePathParams {
    #[serde(default)]
    app: Option<AppId>,
    path: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRenameParams {
    #[serde(default)]
    app: Option<AppId>,
    from: String,
    to: String,
}
/// `host.telemetry.*` (NEOC-521 POC): what was recorded, read by a paired client; `ingest` is the shell passing on what
/// a frame of `app` recorded (the shell names the app, never the frame).
fn telemetry_request(method: &str, params: Value) -> Result<Value, RpcError> {
    use crate::telemetry;
    match method {
        "host.telemetry.query" => encode(&telemetry::query(&parse(params)?)),
        "host.telemetry.traces" => {
            let p: TracesParams = parse(params)?;
            encode(&telemetry::traces(p.app.as_deref(), p.limit))
        }
        "host.telemetry.ingest" => {
            let p: IngestParams = parse(params)?;
            Ok(json!({ "kept": telemetry::ingest(p.app.as_str(), p.batch) }))
        }
        _ => Err(method_not_found(method)),
    }
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct TracesParams {
    app: Option<String>,
    limit: Option<usize>,
}
#[derive(Deserialize)]
struct IngestParams {
    app: AppId,
    #[serde(flatten)]
    batch: crate::telemetry::Batch,
}
/// `app.call`: the shell forwards an app page's `rpc(method, args)`. `app` is the app of the frame the message
/// came from (the shell decides it, never the page); `args` is whatever JSON the page sent.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CallParams {
    app: AppId,
    method: String,
    #[serde(default)]
    args: Value,
    /// The W3C trace context of the page's call (NEOC-521 POC): the handler's span joins the page's trace.
    #[serde(default)]
    traceparent: Option<String>,
}
#[derive(Deserialize)]
struct NotifyParams {
    app: AppId,
    name: String,
    #[serde(default)]
    params: Value,
}
#[derive(Deserialize)]
struct HandleParams {
    app: AppId,
    method: String,
}
#[derive(Deserialize)]
struct AnswerParams {
    call: u64,
    #[serde(default)]
    result: Value,
    #[serde(default)]
    error: Option<RpcError>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UninstallParams {
    app: AppId,
    #[serde(default)]
    purge: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentIdParams {
    id: AgentId,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemberIdParams {
    id: MemberId,
}
/// `host.members.code`: whose code it is; the caller's own when absent.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct CodeParams {
    #[serde(default)]
    id: Option<MemberId>,
}
/// `host.members.invite`: the new person's name.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InviteParams {
    name: String,
}
/// The fields `host.members.update` may carry; `avatar: null` clears the avatar, an absent field is left
/// alone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateMemberParams {
    id: MemberId,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, deserialize_with = "present")]
    #[allow(clippy::option_option)]
    // "absent" and "null" mean different things (MemberPatch says the same)
    avatar: Option<Option<String>>,
    #[serde(default)]
    role: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantsParams {
    id: AgentId,
    grants: Grants,
}

#[async_trait]
impl RpcHandler for RpcHub {
    async fn connected(&self, peer: RpcPeer) {
        self.peers.lock().push(peer);
    }

    async fn disconnected(&self, peer: &RpcPeer) {
        self.peers.lock().retain(|p| !p.is_same_connection(peer));
        let conn = peer.connection_id();
        let gone = self.handlers.lock().remove(&conn);
        self.decline_all(conn);
        // the apps whose handlers went with the connection: their agent tools follow
        if let (Some(gone), Some(app)) = (gone, self.app.get()) {
            let apps: HashSet<String> = gone.into_iter().map(|(app, _)| app).collect();
            for id in apps.iter().filter_map(|id| AppId::parse(id).ok()) {
                app.handlers_changed(&id).await;
            }
        }
    }

    /// `session.bye` (the client is going away) needs nothing done: the socket closing is what ends a connection.
    async fn notification(&self, _peer: &RpcPeer, method: &str, _params: Value) {
        if method != "session.bye" {
            tracing::debug!(%method, "ignored an unknown notification");
        }
    }

    async fn request(&self, peer: &RpcPeer, method: &str, params: Value) -> Result<Value, RpcError> {
        if method.starts_with("host.") {
            return self.host_request(peer, method, params).await;
        }
        if method.starts_with("agents.") {
            return self.agents_request(method, params).await;
        }
        if method == "session.hello" {
            return Self::hello(peer, params);
        }
        let Some(app) = self.app.get() else { return Err(not_ready()) };
        match method {
            "app.install" => {
                let p: InstallParams = parse(params)?;
                let id = app.install_previewed(&p.url, &p.sha256).await.map_err(|e| rpc_err(&e))?;
                Ok(json!({ "app": id }))
            }
            "app.update" => {
                let p: UpdateParams = parse(params)?;
                app.update_previewed(&p.app, &p.url, &p.sha256).await.map_err(|e| rpc_err(&e))?;
                Ok(Value::Null)
            }
            "app.uninstall" => {
                let p: UninstallParams = parse(params)?;
                app.uninstall(&p.app, p.purge).await.map_err(|e| rpc_err(&e))?;
                Ok(Value::Null)
            }
            "app.list" => {
                no_params(params)?;
                encode(&AppList { apps: app.apps().iter().map(summary).collect() })
            }
            "app.available" => {
                no_params(params)?;
                encode(&app.catalog().await)
            }
            "app.preview" => {
                let p: UrlParams = parse(params)?;
                encode(&app.preview(&p.url).await.map_err(|e| rpc_err(&e))?)
            }
            "app.call" => {
                let p: CallParams = parse(params)?;
                // the call is made by the person signed in on this device: `ctx.actor` of the handler. Its span
                // (which says who) is the bus's, as every other request's: it joins the page's trace
                let actor = self.caller(peer)?.1.actor();
                let trace = p.traceparent.as_deref().and_then(crate::telemetry::parse_traceparent);
                let out = app.call_handler(actor, &p.app, &p.method, p.args, trace).await;
                out.map_err(|e| handler_err(&e))
            }
            // the page's side of the RPC bus: its app's notification, its handlers, and its answers
            "app.notify" => {
                let p: NotifyParams = parse(params)?;
                app.publish(&p.app, &p.name, p.params).await.map_err(|e| handler_err(&e))?;
                Ok(Value::Null)
            }
            "app.handle" | "app.unhandle" => {
                self.handle(peer, method == "app.handle", parse(params)?, app).await;
                Ok(Value::Null)
            }
            "app.answer" => {
                let p: AnswerParams = parse(params)?;
                self.answer(peer.connection_id(), p)
            }
            "app.enable" | "app.disable" | "app.deleteData" | "app.reload" => {
                let p: AppParams = parse(params)?;
                match method {
                    "app.enable" => app.enable(&p.app).await,
                    "app.disable" => app.disable(&p.app).await,
                    "app.deleteData" => app.delete_data(&p.app).await,
                    _ => app.reload(&p.app).await,
                }
                .map_err(|e| rpc_err(&e))?;
                Ok(Value::Null)
            }
            _ => Err(method_not_found(method)),
        }
    }
}

#[async_trait]
impl EventSink for RpcHub {
    async fn emit(&self, event: ServerEvent) {
        match event {
            ServerEvent::AppInstalled(app) => self.broadcast("app.installed", &json!({ "app": app })),
            ServerEvent::AppUninstalled(app) => self.broadcast("app.uninstalled", &json!({ "app": app })),
            ServerEvent::AppEnabled(app) => self.broadcast("app.enabled", &json!({ "app": app })),
            ServerEvent::AppDisabled(app) => self.broadcast("app.disabled", &json!({ "app": app })),
            ServerEvent::AppUpdated(app) => self.broadcast("app.updated", &json!({ "app": app })),
            ServerEvent::AppFailed { app, message } => {
                self.broadcast("app.failed", &json!({ "app": app, "message": message }));
            }
            ServerEvent::Notification(n) => {
                let note = HostNotification::Notify(AppNotification {
                    app: n.app.to_string(),
                    title: n.title,
                    body: n.body,
                });
                let (method, params) = note.to_rpc();
                match n.to {
                    None => self.broadcast(method, &params),
                    Some(member) => self.deliver_to(&member, method, &params),
                }
            }
            ServerEvent::MemberChanged(id) => self.broadcast("host.members.changed", &json!({ "id": id })),
        }
    }
}

/// What apps ask of the shell: opening a window goes to every connected client.
#[async_trait]
impl Shell for RpcHub {
    async fn open_window(&self, app: &AppId, window: &str, params: Map<String, Value>) {
        let note = HostNotification::WindowOpen(WindowOpen {
            app: app.to_string(),
            window: window.to_owned(),
            params: (!params.is_empty()).then_some(params),
        });
        let (method, params) = note.to_rpc();
        self.broadcast(method, &params);
    }
    /// An app's notification: every connected shell hears it and hands it to the frames of that app (and, unless it is
    /// a `_name`, to the frames that subscribed to the app). The shell routes by the app named here.
    async fn emit_event(&self, app: &AppId, name: &str, data: Value) {
        if let Ok(event) =
            serde_json::to_value(AppEvent { app: app.to_string(), name: name.to_owned(), data })
        {
            // an event is a signal ("something changed, fetch again"), not a log: a client that is behind does not get it queued
            // behind everything else until the byte bound closes its connection
            self.deliver("app.event", &event, Some(EVENT_QUEUE_BYTES));
        }
    }
}

/// The handlers the open pages registered on the RPC bus.
#[async_trait]
impl PageHandlers for RpcHub {
    fn handles(&self, app: &AppId, method: &str) -> bool {
        let key = (app.to_string(), method.to_owned());
        self.handlers.lock().values().any(|mine| mine.contains(&key))
    }

    fn handlers(&self, app: &AppId) -> Vec<String> {
        let mut methods: Vec<String> = Vec::new();
        for mine in self.handlers.lock().values() {
            for (of, method) in mine {
                if of == app.as_str() && !methods.contains(method) {
                    methods.push(method.clone());
                }
            }
        }
        methods.sort();
        methods
    }

    async fn request(&self, app: &AppId, method: &str, params: Value) -> PortResult<Value> {
        let key = (app.to_string(), method.to_owned());
        let asked: Vec<u64> = self
            .handlers
            .lock()
            .iter()
            .filter(|(_, mine)| mine.contains(&key))
            .map(|(conn, _)| *conn)
            .collect();
        if asked.is_empty() {
            return Err(PortError::Rpc {
                code: codes::METHOD_NOT_FOUND,
                message: no_page_handler().message,
                data: None,
            });
        }
        let call = self.next_call.fetch_add(1, Ordering::Relaxed) + 1;
        let (reply, answered) = oneshot::channel();
        self.calls.lock().insert(call, PendingCall { reply, asked: asked.iter().copied().collect() });
        // however this ends, the request stops waiting and the pages asked are told
        let _settle = Settle { hub: self, call, asked: asked.clone() };
        let note = json!({ "call": call, "app": app, "method": method, "params": params });
        let peers: Vec<RpcPeer> =
            self.peers.lock().iter().filter(|p| asked.contains(&p.connection_id())).cloned().collect();
        for peer in &peers {
            if peer.notify("app.request", note.clone()).is_err() {
                self.decline_all(peer.connection_id());
            }
        }
        match answered.await {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(e)) => Err(PortError::Rpc { code: e.code, message: e.message, data: e.data }),
            Err(_) => Err(PortError::Rejected("the request ended before a page answered".to_owned())),
        }
    }
}

fn no_page_handler() -> RpcError {
    RpcError {
        code: codes::METHOD_NOT_FOUND,
        message: "No open page serves that method any more".to_owned(),
        data: None,
    }
}

#[async_trait]
impl Notifier for RpcHub {
    async fn notify(&self, n: Notification) -> PortResult<()> {
        self.emit(ServerEvent::Notification(n)).await;
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateAgentParams {
    #[serde(default)]
    id: Option<String>,
    name: String,
    #[serde(default)]
    avatar: Option<String>,
    #[serde(default)]
    role: String,
    #[serde(default)]
    grants: Grants,
}

/// The fields `agents.update` may carry; `avatar: null` clears the avatar, an absent field is left alone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateAgentParams {
    id: AgentId,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, deserialize_with = "present")]
    #[allow(clippy::option_option)]
    // "absent" and "null" mean different things (AgentPatch says the same)
    avatar: Option<Option<String>>,
    #[serde(default)]
    role: Option<String>,
}

impl UpdateAgentParams {
    fn into_patch(self) -> AgentPatch {
        AgentPatch { name: self.name, avatar: self.avatar, role: self.role }
    }
}

/// A field that is present, null or not: `Some(None)` for `null`, so "absent" and "null" stay apart.
#[allow(clippy::option_option)] // see the field it serves
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::{test_peer, test_peer_on};
    use vos_application::{
        testing::{ManualClock, MemAgentStore, MemDevices, MemMembers, SeededRandom},
        PairingPolicy,
    };
    use vos_domain::Device;

    /// A hub with a directory whose owner is Ada, and the device service behind it.
    async fn hub_with_members() -> (Arc<RpcHub>, Arc<DeviceService>, Member) {
        let hub = Arc::new(RpcHub::default());
        let (clock, random) = (Arc::new(ManualClock::new(1_000)), Arc::new(SeededRandom::default()));
        let store = Arc::new(MemMembers::default());
        let devices = Arc::new(DeviceService::new(
            Arc::new(MemDevices::default()),
            store.clone(),
            clock.clone(),
            random.clone(),
            PairingPolicy::default(),
        ));
        let members = Arc::new(MemberService::new(
            store,
            Arc::new(MemAgentStore::default()),
            devices.clone(),
            hub.clone(),
            clock,
            random,
        ));
        let owner = members.load("Ada").await.unwrap();
        hub.bind_members(members);
        let _ = hub.devices.set(devices.clone());
        (hub, devices, owner)
    }

    /// A connection from a device paired with `code`, registered with the hub.
    async fn signed_in(
        hub: &RpcHub,
        devices: &DeviceService,
        code: &str,
        connection: u64,
    ) -> (RpcPeer, tokio::sync::mpsc::UnboundedReceiver<String>, Device) {
        let device = devices.pair(None, code, "test").await.unwrap().device;
        let (peer, rx) = test_peer_on(connection, Some(device.clone()));
        hub.connected(peer.clone()).await;
        (peer, rx, device)
    }

    /// A request on the socket, as the hub answers it.
    async fn ask(hub: &RpcHub, peer: &RpcPeer, method: &str, params: Value) -> Result<Value, RpcError> {
        RpcHandler::request(hub, peer, method, params).await
    }

    fn drain(rx: &mut tokio::sync::mpsc::UnboundedReceiver<String>) -> Vec<Value> {
        std::iter::from_fn(|| rx.try_recv().ok()).map(|t| serde_json::from_str(&t).unwrap()).collect()
    }

    #[test]
    fn a_member_call_the_host_could_not_do_is_an_internal_error_not_a_refusal() {
        let failed = member_err(&MemberError::Port(PortError::Internal("the database is locked".into())));
        assert_eq!(failed.code, -32603, "{}", failed.message);
        let refused = [
            MemberError::NotAllowed("only the owner can invite people".into()),
            MemberError::Port(PortError::Rejected("no code for someone deactivated".into())),
        ];
        for e in refused {
            assert_eq!(member_err(&e).code, -32003, "{e}");
        }
    }

    #[tokio::test]
    async fn the_owner_invites_a_person_and_everyone_hears_the_directory_changed() {
        let (hub, devices, owner) = hub_with_members().await;
        let code = devices.issue_pairing_code().await.unwrap();
        let (ada, mut ada_rx, _) = signed_in(&hub, &devices, &code.code, 1).await;

        let me = ask(&hub, &ada, "host.members.me", json!({})).await.unwrap();
        assert_eq!(me["member"]["id"], owner.id.0.as_str());
        assert_eq!(me["member"]["owner"], true);

        let invited = ask(&hub, &ada, "host.members.invite", json!({ "name": "Grace" })).await.unwrap();
        assert_eq!(invited["member"]["name"], "Grace");
        assert_eq!(invited["member"]["kind"], "user");
        assert!(invited["expiresAt"].as_u64().is_some());
        let grace_id = invited["member"]["id"].as_str().unwrap().to_owned();
        let changed = drain(&mut ada_rx);
        assert!(
            changed
                .iter()
                .any(|m| m["method"] == "host.members.changed" && m["params"]["id"] == grace_id.as_str()),
            "{changed:?}"
        );

        // Grace signs in with the code, and is herself
        let code = invited["code"].as_str().unwrap();
        let (grace, _grace_rx, _) = signed_in(&hub, &devices, code, 2).await;
        let me = ask(&hub, &grace, "host.members.me", json!(null)).await.unwrap();
        assert_eq!(me["member"]["id"], grace_id.as_str());
        let listed = ask(&hub, &grace, "host.members.list", json!({})).await.unwrap();
        assert_eq!(listed["members"].as_array().unwrap().len(), 2);

        // she may not invite, nor edit Ada, but edits herself and gets a code for another device
        let refused =
            ask(&hub, &grace, "host.members.invite", json!({ "name": "Mallory" })).await.unwrap_err();
        assert_eq!(refused.code, -32003, "{}", refused.message);
        let not_hers = json!({ "id": owner.id.0, "name": "X" });
        assert!(ask(&hub, &grace, "host.members.update", not_hers).await.is_err());
        let edit = json!({ "id": grace_id, "role": "Ops", "avatar": "rocket" });
        let edited = ask(&hub, &grace, "host.members.update", edit).await.unwrap();
        assert_eq!(
            (&edited["member"]["role"], &edited["member"]["avatar"]),
            (&json!("Ops"), &json!("rocket"))
        );
        let code = ask(&hub, &grace, "host.members.code", json!({})).await.unwrap();
        assert_eq!(code["code"].as_str().map(str::len), Some(9));
    }

    #[tokio::test]
    async fn the_owner_gets_a_code_for_someone_else_and_activates_a_person_again() {
        let (hub, devices, owner) = hub_with_members().await;
        let code = devices.issue_pairing_code().await.unwrap();
        let (ada, _ada_rx, _) = signed_in(&hub, &devices, &code.code, 1).await;
        let invited = ask(&hub, &ada, "host.members.invite", json!({ "name": "Grace" })).await.unwrap();
        let grace_id = invited["member"]["id"].as_str().unwrap().to_owned();

        // her invite's code expired: Ada gets her a new one, and she signs in with it
        let fresh = ask(&hub, &ada, "host.members.code", json!({ "id": grace_id })).await.unwrap();
        let (grace, _grace_rx, _) = signed_in(&hub, &devices, fresh["code"].as_str().unwrap(), 2).await;
        let own = ask(&hub, &grace, "host.members.code", json!({ "id": grace_id })).await;
        assert!(own.is_ok(), "anyone gets a code for themself");
        let refused = ask(&hub, &grace, "host.members.code", json!({ "id": owner.id.0 })).await.unwrap_err();
        assert_eq!(refused.code, -32003, "{}", refused.message);
        let bad = ask(&hub, &grace, "host.members.code", json!({ "who": "x" })).await.unwrap_err();
        assert_eq!(bad.code, -32602);

        ask(&hub, &ada, "host.members.deactivate", json!({ "id": grace_id })).await.unwrap();
        let refused = ask(&hub, &ada, "host.members.code", json!({ "id": grace_id })).await.unwrap_err();
        assert_eq!(refused.code, -32003, "no code for someone deactivated: {}", refused.message);
        let back = ask(&hub, &ada, "host.members.activate", json!({ "id": grace_id })).await.unwrap();
        assert_eq!(back["member"]["state"], "active");
        let code = ask(&hub, &ada, "host.members.code", json!({ "id": grace_id })).await.unwrap();
        let (grace, _rx, _) = signed_in(&hub, &devices, code["code"].as_str().unwrap(), 3).await;
        let me = ask(&hub, &grace, "host.members.me", json!({})).await.unwrap();
        assert_eq!(me["member"]["id"], grace_id.as_str());
        let not_owner =
            ask(&hub, &grace, "host.members.activate", json!({ "id": owner.id.0 })).await.unwrap_err();
        assert_eq!(not_owner.code, -32003);
    }

    #[tokio::test]
    async fn a_person_revokes_their_own_devices_and_the_owner_anyones() {
        let (hub, devices, _) = hub_with_members().await;
        let code = devices.issue_pairing_code().await.unwrap();
        let (ada, _ada_rx, ada_device) = signed_in(&hub, &devices, &code.code, 1).await;
        let invited = ask(&hub, &ada, "host.members.invite", json!({ "name": "Grace" })).await.unwrap();
        let (grace, _grace_rx, phone) = signed_in(&hub, &devices, invited["code"].as_str().unwrap(), 2).await;
        let laptop = ask(&hub, &grace, "host.members.code", json!({})).await.unwrap();
        let (laptop, _laptop_rx, laptop_device) =
            signed_in(&hub, &devices, laptop["code"].as_str().unwrap(), 3).await;

        let refused =
            ask(&hub, &grace, "host.devices.revoke", json!({ "id": ada_device.id.0 })).await.unwrap_err();
        assert_eq!(refused.code, -32003, "{}", refused.message);
        ask(&hub, &grace, "host.devices.revoke", json!({ "id": laptop_device.id.0 })).await.unwrap();
        assert!(laptop.is_closed(), "the revoked device is hung up");
        ask(&hub, &ada, "host.devices.revoke", json!({ "id": phone.id.0 })).await.unwrap();
        assert!(grace.is_closed());
        let gone = ask(&hub, &ada, "host.devices.revoke", json!({ "id": phone.id.0 })).await.unwrap_err();
        assert_eq!(gone.code, -32002, "{}", gone.message);
    }

    #[tokio::test]
    async fn deactivating_a_person_hangs_up_their_connections_and_they_stay_listed() {
        let (hub, devices, _) = hub_with_members().await;
        let code = devices.issue_pairing_code().await.unwrap();
        let (ada, _ada_rx, _) = signed_in(&hub, &devices, &code.code, 1).await;
        let invited = ask(&hub, &ada, "host.members.invite", json!({ "name": "Grace" })).await.unwrap();
        let grace_id = invited["member"]["id"].as_str().unwrap().to_owned();
        let (grace, _grace_rx, device) =
            signed_in(&hub, &devices, invited["code"].as_str().unwrap(), 2).await;

        let self_off = ask(&hub, &grace, "host.members.deactivate", json!({ "id": grace_id })).await;
        assert!(self_off.is_err(), "only the owner deactivates");
        let gone = ask(&hub, &ada, "host.members.deactivate", json!({ "id": grace_id })).await.unwrap();
        assert_eq!(gone["member"]["state"], "deactivated");
        assert!(grace.is_closed(), "her connection was hung up");
        assert!(devices.list().await.unwrap().iter().all(|d| d.id != device.id), "her session is gone");
        let listed = ask(&hub, &ada, "host.members.list", json!({})).await.unwrap();
        assert!(listed["members"].as_array().unwrap().iter().any(|m| m["id"] == grace_id.as_str()));
        // a connection that is somehow still there acts as nobody
        let after = ask(&hub, &grace, "host.members.me", json!({})).await.unwrap_err();
        assert_eq!(after.code, -32003);
    }

    #[tokio::test]
    async fn a_connection_signed_in_as_nobody_can_neither_call_an_app_nor_read_the_directory() {
        let (hub, _devices, _) = hub_with_members().await;
        let _ = hub.app.set(Arc::new(vos_application::testing::Fakes::new().service()));
        let (nobody, _rx) = test_peer(9);
        assert_eq!(ask(&hub, &nobody, "host.members.list", json!({})).await.unwrap_err().code, -32003);
        let call = json!({ "app": "notes", "method": "list" });
        let refused = ask(&hub, &nobody, "app.call", call).await.unwrap_err();
        assert_eq!(refused.code, -32003, "refused before the app is asked: {}", refused.message);
    }

    #[tokio::test]
    async fn a_page_call_runs_as_the_person_signed_in_and_its_span_says_who() {
        use tracing_subscriber::layer::SubscriberExt as _;
        let subscriber = tracing_subscriber::registry().with(crate::telemetry::TelemetryLayer);
        let _guard = tracing::subscriber::set_default(subscriber);
        let (hub, devices, owner) = hub_with_members().await;
        let fakes = vos_application::testing::Fakes::new();
        let service = Arc::new(fakes.service());
        service.install_from_url(&fakes.add_client_app("tasks", &[], "x")).await.unwrap();
        let _ = hub.app.set(service);
        let code = devices.issue_pairing_code().await.unwrap();
        let (ada, _rx, _) = signed_in(&hub, &devices, &code.code, 1).await;

        let trace = "4bf92f3577b34da6a3ce929d0e0e4740";
        let call = json!({ "app": "tasks", "method": "add", "args": {},
            "traceparent": format!("00-{trace}-00f067aa0ba902b7-01") });
        ask(&hub, &ada, "app.call", call).await.unwrap();
        assert_eq!(fakes.runtime.last_ctx().unwrap().actor, owner.actor(), "ctx.actor is the person");

        let found = crate::telemetry::query(&crate::telemetry::Query {
            trace_id: Some(trace.into()),
            ..Default::default()
        });
        let calls: Vec<_> = found.spans.iter().filter(|s| s.name.starts_with("app.call")).collect();
        assert_eq!(calls.len(), 1, "one span for the call: {calls:?}");
        let span = calls[0];
        assert_eq!(span.name, "app.call add");
        assert_eq!(span.parent_span_id.as_deref(), Some("00f067aa0ba902b7"), "under the page's span");
        let attr = |k: &str| span.attributes.get(k).and_then(Value::as_str).map(str::to_owned);
        assert_eq!(attr("actor.kind").as_deref(), Some("user"));
        assert_eq!(attr("actor.id"), Some(owner.id.0.clone()));
        assert_eq!(attr("actor.name").as_deref(), Some("Ada"));
        assert_eq!(span.status, "ok");
    }

    /// An agent's tool call (over MCP, or one an app runs for an agent of its own) and another app's request are
    /// a span that says who made them, as a page's call is.
    #[tokio::test]
    async fn every_call_on_the_bus_says_who_made_it() {
        use tracing_subscriber::layer::SubscriberExt as _;
        use vos_application::ports::{AppBus, AppTools as _};
        use vos_domain::{Actor, AgentIdentity, QualifiedToolName, ToolGrant};
        let subscriber = tracing_subscriber::registry().with(crate::telemetry::TelemetryLayer);
        let _guard = tracing::subscriber::set_default(subscriber);
        let fakes = vos_application::testing::Fakes::new();
        let service = fakes.service();
        service.install_from_url(&fakes.add_app("ledger", &[("add", "Add a line")])).await.unwrap();
        let tool = QualifiedToolName::parse("ledger__add").unwrap();
        let claude = AgentIdentity {
            id: AgentId("claude".into()),
            name: "Claude".into(),
            grants: vec![ToolGrant::CallAnyTool],
        };

        service.call_tool(&claude, &tool, json!({})).await.unwrap();
        service.call(Actor::agent("agents:scout", "Scout"), &tool, json!({})).await.unwrap();
        let ledger = AppId::parse("ledger").unwrap();
        // what `RPC.send_request` from another app's backend calls
        AppBus::request(&service, Actor::app("crm"), &ledger, "add", json!({})).await.unwrap();

        let found = crate::telemetry::query(&crate::telemetry::Query {
            app: Some("ledger".into()),
            ..Default::default()
        });
        let who: Vec<(String, String, String)> = found
            .spans
            .iter()
            .filter(|s| s.name == "app.call add")
            .map(|s| {
                let attr =
                    |k: &str| s.attributes.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
                (attr("actor.kind"), attr("actor.id"), attr("actor.name"))
            })
            .collect();
        let expected =
            [("agent", "claude", "Claude"), ("agent", "agents:scout", "Scout"), ("app", "crm", "crm")];
        for (kind, id, name) in expected {
            assert!(who.contains(&(kind.into(), id.into(), name.into())), "a span for {id}'s call: {who:?}");
        }
        assert_eq!(who.len(), 3, "one span each: {who:?}");
    }

    /// `app.notify { to }`: only the clients on that person's paired devices get it, and while they are active;
    /// one for an agent or an id that is no member reaches nobody. Without `to`, everyone.
    #[tokio::test]
    async fn a_notification_for_one_member_reaches_only_their_devices() {
        let (hub, devices, owner) = hub_with_members().await;
        let code = devices.issue_pairing_code().await.unwrap();
        let (ada, mut ada_rx, _) = signed_in(&hub, &devices, &code.code, 1).await;
        let invited = ask(&hub, &ada, "host.members.invite", json!({ "name": "Grace" })).await.unwrap();
        let grace_id = MemberId(invited["member"]["id"].as_str().unwrap().to_owned());
        let (grace, mut phone_rx, phone) =
            signed_in(&hub, &devices, invited["code"].as_str().unwrap(), 2).await;
        let laptop = ask(&hub, &grace, "host.members.code", json!({})).await.unwrap();
        let (_laptop, mut laptop_rx, _) =
            signed_in(&hub, &devices, laptop["code"].as_str().unwrap(), 3).await;
        let (unpaired, mut unpaired_rx) = test_peer(4);
        hub.connected(unpaired).await;
        drain(&mut ada_rx);

        let note = |title: &str, to: Option<&MemberId>| Notification {
            app: AppId::parse("notes").unwrap(),
            title: title.into(),
            body: None,
            to: to.cloned(),
        };
        let titles = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<String>| -> Vec<String> {
            drain(rx)
                .iter()
                .filter(|m| m["method"] == "notification.deliver")
                .map(|m| m["params"]["title"].as_str().unwrap().to_owned())
                .collect()
        };
        hub.notify(note("for Grace", Some(&grace_id))).await.unwrap();
        hub.notify(note("for Ada", Some(&owner.id))).await.unwrap();
        hub.notify(note("for nobody", Some(&MemberId("no such member".into())))).await.unwrap();
        hub.notify(note("for an agent", Some(&MemberId("agents:scout".into())))).await.unwrap();
        hub.notify(note("for everyone", None)).await.unwrap();
        assert_eq!(titles(&mut phone_rx), ["for Grace", "for everyone"]);
        assert_eq!(titles(&mut laptop_rx), ["for Grace", "for everyone"], "every device of hers");
        assert_eq!(titles(&mut ada_rx), ["for Ada", "for everyone"]);
        assert_eq!(titles(&mut unpaired_rx), ["for everyone"], "a connection that is nobody's");

        // deactivated, she gets nothing, even on a connection of hers that is somehow still open
        ask(&hub, &ada, "host.members.deactivate", json!({ "id": grace_id.0 })).await.unwrap();
        let (still_open, mut still_open_rx) = test_peer_on(5, Some(phone));
        hub.peers.lock().push(still_open);
        hub.notify(note("for Grace again", Some(&grace_id))).await.unwrap();
        hub.notify(note("for everyone again", None)).await.unwrap();
        assert_eq!(titles(&mut still_open_rx), ["for everyone again"]);
    }

    #[tokio::test]
    async fn the_device_list_says_whose_each_device_is() {
        let (hub, devices, owner) = hub_with_members().await;
        let code = devices.issue_pairing_code().await.unwrap();
        let (ada, _rx, device) = signed_in(&hub, &devices, &code.code, 1).await;
        let listed = ask(&hub, &ada, "host.devices.list", json!({})).await.unwrap();
        assert_eq!(
            listed["devices"][0],
            json!({ "id": device.id.0, "name": "test", "createdAt": 1_000, "lastSeenAt": 1_000, "current": true,
                "member": owner.id.0 })
        );
    }

    /// What an app's event does to a client that cannot keep up with it: it is skipped for that client (which keeps its
    /// connection), and a client that is keeping up gets it; any other notification is still queued for both.
    #[tokio::test]
    async fn an_app_event_is_not_queued_for_a_client_that_is_behind_on_what_it_has() {
        let hub = RpcHub::default();
        let (fast, mut fast_rx) = test_peer(1);
        let (slow, mut slow_rx) = test_peer(2);
        // the slow client has more than the event limit waiting (a message nobody has taken off the queue yet)
        let pad = "x".repeat(EVENT_QUEUE_BYTES + 10);
        slow.notify("pad", json!({ "pad": pad })).unwrap();
        assert!(slow.queued_bytes() > EVENT_QUEUE_BYTES);
        hub.peers.lock().extend([fast.clone(), slow.clone()]);

        hub.deliver(
            "app.event",
            &json!({ "app": "a", "name": "tick", "data": null }),
            Some(EVENT_QUEUE_BYTES),
        );
        assert!(fast_rx.recv().await.unwrap().contains("app.event"));
        let first = slow_rx.recv().await.unwrap();
        assert!(first.contains("pad") && !first.contains("app.event"), "only what was already waiting");
        assert!(slow_rx.try_recv().is_err(), "the event was not queued for the slow client");
        assert_eq!(hub.peers.lock().len(), 2, "and the slow client keeps its connection");

        // everything else (an uninstall, say) is queued for both, serialised once
        hub.broadcast("app.uninstalled", &json!({ "app": "a" }));
        assert!(fast_rx.recv().await.unwrap().contains("app.uninstalled"));
        assert!(slow_rx.recv().await.unwrap().contains("app.uninstalled"));
    }

    #[tokio::test]
    async fn a_peer_whose_connection_is_over_is_forgotten_by_the_next_delivery() {
        let hub = RpcHub::default();
        let (gone, rx) = test_peer(1);
        let (alive, mut alive_rx) = test_peer(2);
        drop(rx);
        hub.peers.lock().extend([gone, alive]);
        hub.broadcast("app.installed", &json!({ "app": "a" }));
        assert!(alive_rx.recv().await.unwrap().contains("app.installed"));
        assert_eq!(hub.peers.lock().len(), 1);
    }
}
