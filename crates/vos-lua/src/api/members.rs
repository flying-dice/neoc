//! `app.members`: the people and agents of the host, as one directory, and the agents an app provides to it.

use super::{app::members, shared};
use neoc_vm::mlua;
use neoc_vm::mlua::Lua;
use serde::{Deserialize, Serialize};
use vos_application::{PortError, ProvidedAgent};
use vos_domain::{Member as DomainMember, MemberId, MemberKind as DomainKind, MemberState as DomainState};

/// Whether a member is a person or an agent: the same words as `ctx.actor.kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, mlua_ir::Shape)]
#[serde(rename_all = "snake_case")]
#[shape(module = "vos:app")]
pub enum MemberKind {
    /// A person, who signs in with a pairing code.
    User,
    /// An agent: one of the host's agent contacts, or one an app provides.
    Agent,
}

/// Whether a member may act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, mlua_ir::Shape)]
#[serde(rename_all = "snake_case")]
#[shape(module = "vos:app")]
pub enum MemberState {
    /// A person who may sign in, an agent contact on the host's roster, or an agent its app provides.
    Active,
    /// A person who may no longer sign in, an agent contact the host removed, or an agent its app no longer
    /// provides. They stay in the directory, so what they did keeps its name.
    Deactivated,
}

/// One member of the directory: a person or an agent.
#[derive(Clone, Debug, Serialize, mlua_ir::Shape)]
#[shape(module = "vos:app")]
pub struct Member {
    /// Never changes: store it (as an author or an assignee, say), never a copy of the name, and look the member
    /// up when you show it. It is `ctx.actor.id` when the member calls: a person from a page, an agent through a
    /// tool.
    pub id: String,
    pub kind: MemberKind,
    /// The name to show.
    pub name: String,
    /// An icon name or a colour, or a picture: a PNG, JPEG or WebP image as a `data:image/...;base64,` URL.
    pub avatar: Option<String>,
    /// What they do here, in their own words; empty when they said nothing.
    pub role: String,
    pub state: MemberState,
    /// The person who set the host up, who invites and deactivates people. Never an agent.
    pub owner: bool,
    /// When they joined, in milliseconds since the Unix epoch.
    pub created_at: u64,
    /// The id of the app that provides this agent; `nil` for a person and for the host's own agent contacts.
    pub provider: Option<String>,
}

impl From<DomainMember> for Member {
    fn from(m: DomainMember) -> Self {
        Self {
            id: m.id.0,
            kind: match m.kind {
                DomainKind::User => MemberKind::User,
                DomainKind::Agent => MemberKind::Agent,
            },
            name: m.name,
            avatar: m.avatar,
            role: m.role,
            state: match m.state {
                DomainState::Active => MemberState::Active,
                DomainState::Deactivated => MemberState::Deactivated,
            },
            owner: m.owner,
            created_at: m.created_at,
            provider: m.provider.map(|app| app.to_string()),
        }
    }
}

/// An agent of the app's own, as it provides it to the directory (`app.members.provide`).
#[derive(Clone, Debug, Deserialize, mlua_ir::Shape)]
#[serde(deny_unknown_fields)]
#[shape(module = "vos:app")]
pub struct AgentProfile {
    /// The app's own id for its agent, 1 to 200 bytes: the agent is the member `<appId>:<id>`, the same id
    /// `app.tools.call` and `app.tools.lease` give it as `ctx.actor.id`.
    pub id: String,
    /// 1 to 60 characters, not blank.
    pub name: String,
    /// An icon name or a colour (at most 64 characters), or a picture: a PNG, JPEG or WebP image as a
    /// `data:image/...;base64,` URL of at most 200 000 characters.
    pub avatar: Option<String>,
    /// What it does, at most 200 characters.
    pub role: Option<String>,
}

/// What the directory said, as a sentence (no `rejected:` in front).
fn sentence(e: PortError) -> String {
    match e {
        PortError::NotFound(m) | PortError::Rejected(m) | PortError::Internal(m) => m,
        PortError::Rpc { message, .. } => message,
    }
}

#[mlua_ir::object(module = "vos:app")]
impl members {
    /// Every member: the people (oldest first), the host's agent contacts, then the agents apps provide.
    /// Deactivated members are listed too (`state`), so an id stored long ago still has a name. It waits without
    /// the app's turn.
    #[host("Wait")]
    pub async fn list(lua: Lua) -> mlua::Result<Vec<Member>> {
        let sh = shared(&lua)?;
        let all = sh
            .members
            .list()
            .await
            .map_err(|e| mlua::Error::runtime(format!("app.members.list: {}", sentence(e))))?;
        Ok(all.into_iter().map(Member::from).collect())
    }

    /// The member `id`, or `nil` when there is none (an id from a backup of another host, say). It waits without
    /// the app's turn.
    #[host("Wait")]
    pub async fn get(lua: Lua, id: String) -> mlua::Result<Option<Member>> {
        let sh = shared(&lua)?;
        let found = sh.members.get(&MemberId(id)).await;
        Ok(found
            .map_err(|e| mlua::Error::runtime(format!("app.members.get: {}", sentence(e))))?
            .map(Member::from))
    }

    /// Put this app's agents in the directory, replacing the ones it provided before: call it with every agent
    /// whenever they change. Each is the member `<appId>:<id>`. One left out stays in the directory,
    /// deactivated, so what it did keeps its name; given again, it is active again. The open pages hear that the
    /// directory changed. Raises for an agent with no `id`, an `id` given twice, a name, role or avatar the
    /// directory refuses (see `AgentProfile`), and inside a read-only call. It waits without the app's turn.
    #[host("Wait")]
    pub async fn provide(lua: Lua, agents: Vec<AgentProfile>) -> mlua::Result<()> {
        let sh = shared(&lua)?;
        sh.writable("app.members.provide")?;
        let agents = agents
            .into_iter()
            .map(|a| ProvidedAgent {
                id: a.id,
                name: a.name,
                avatar: a.avatar,
                role: a.role.unwrap_or_default(),
            })
            .collect();
        sh.members
            .provide(&sh.app, agents)
            .await
            .map_err(|e| mlua::Error::runtime(format!("app.members.provide: {}", sentence(e))))
    }
}
