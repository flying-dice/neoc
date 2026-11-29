//! The member directory: the people of this host and its agents, as one list.
//!
//! - **People** sign in with pairing codes. The first person is the **owner** (made at start when there is no
//!   person yet, and given every device paired before members existed). The owner invites people (a new
//!   person and a code for their first device), gets a new code for one whose code expired, deactivates and
//!   activates them, and signs out anyone's device; anyone signed in gets a code for another device of their
//!   own, signs out their own devices, and edits their own profile. The workspace is open: nothing else is
//!   the owner's alone.
//! - **Agents** are the host's agent contacts (their member id is their agent id), and the agents apps
//!   provide (`<app>:<id>`; an app replaces its whole set at once).
//!
//! A member is never removed. A deactivated person keeps their place, so what they did keeps its name, but
//! has no session and cannot pair; an agent contact the host removes, and an agent an app stops providing, is
//! kept deactivated for the same reason.
//!
//! The people are mirrored in memory, so resolving the person behind a call ([`MemberService::user`]) is
//! synchronous.

use crate::{
    devices::{DeviceService, PairingCode},
    error::PortError,
    ports::{AgentStore, AppMembers, Clock, EventSink, MemberStore, PortResult, RandomSource, ServerEvent},
    tokens::random_hex,
};
use parking_lot::RwLock;
use std::sync::Arc;
use vos_domain::{
    member::profile_problem, AppId, Device, DeviceId, DomainError, Member, MemberId, MemberKind, MemberState,
};

/// The name the owner gets when the operating system gives none.
pub const DEFAULT_OWNER_NAME: &str = "Owner";

/// The longest id an app gives an agent of its own (the same bound `app.tools` puts on it).
const MAX_PROVIDED_ID_BYTES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MemberError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Port(#[from] PortError),
    #[error("no member `{0}`")]
    NotFound(String),
    /// The caller may not do this; the message says why, for the person.
    #[error("{0}")]
    NotAllowed(String),
}

/// What `host.members.update` may change (`None` leaves a field alone).
#[derive(Clone, Debug, Default)]
pub struct MemberPatch {
    pub name: Option<String>,
    /// `Some(None)` clears the avatar.
    pub avatar: Option<Option<String>>,
    pub role: Option<String>,
}

/// An agent an app provides, as the app describes it: `id` is the app's own, and its member id is
/// `<app>:<id>`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProvidedAgent {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub role: String,
}

/// The owner's name from the operating system's account name: cleaned, cut to what a name may be, and
/// [`DEFAULT_OWNER_NAME`] when there is nothing left.
#[must_use]
pub fn owner_name(account: Option<&str>) -> String {
    let cleaned: String = account.unwrap_or_default().chars().filter(|c| !c.is_control()).collect();
    let name: String = cleaned.trim().chars().take(vos_domain::member::MAX_NAME_CHARS).collect();
    let name = name.trim();
    if name.is_empty() {
        DEFAULT_OWNER_NAME.to_owned()
    } else {
        name.to_owned()
    }
}

/// Make sure the host has an owner: when there is no person yet, one called `name` is made, and every device
/// paired before (and every code still outstanding) becomes theirs. Returns the owner. The CLI (`vos pair`)
/// runs it too, so a code it prints is the owner's even before the host has started once.
pub async fn ensure_owner(
    store: &dyn MemberStore,
    clock: &dyn Clock,
    random: &dyn RandomSource,
    name: &str,
) -> Result<Member, PortError> {
    let mut owner =
        Member::user(MemberId(random_hex(random, 8)), &owner_name(Some(name)), clock.now_unix_ms());
    owner.owner = true;
    store.ensure_owner(&owner).await
}

pub struct MemberService {
    store: Arc<dyn MemberStore>,
    /// The host's agent contacts: members too.
    contacts: Arc<dyn AgentStore>,
    devices: Arc<DeviceService>,
    events: Arc<dyn EventSink>,
    clock: Arc<dyn Clock>,
    random: Arc<dyn RandomSource>,
    /// The people, oldest first.
    users: RwLock<Vec<Member>>,
}

impl MemberService {
    pub fn new(
        store: Arc<dyn MemberStore>,
        contacts: Arc<dyn AgentStore>,
        devices: Arc<DeviceService>,
        events: Arc<dyn EventSink>,
        clock: Arc<dyn Clock>,
        random: Arc<dyn RandomSource>,
    ) -> Self {
        Self { store, contacts, devices, events, clock, random, users: RwLock::default() }
    }

    /// At start: make sure there is an owner (called `owner_name` when it is made now, see [`ensure_owner`]),
    /// then read the people. Returns the owner.
    pub async fn load(&self, owner_name: &str) -> Result<Member, MemberError> {
        let owner = ensure_owner(&*self.store, &*self.clock, &*self.random, owner_name).await?;
        *self.users.write() = self.store.users().await?;
        Ok(owner)
    }

    /// The person `id`, from memory (`None` for an agent or an unknown id).
    #[must_use]
    pub fn user(&self, id: &MemberId) -> Option<Member> {
        self.users.read().iter().find(|m| m.id == *id).cloned()
    }

    /// The owner.
    #[must_use]
    pub fn owner(&self) -> Option<Member> {
        self.users.read().iter().find(|m| m.owner).cloned()
    }

    /// Who is signed in on `device`.
    pub fn current(&self, device: &Device) -> Result<Member, MemberError> {
        self.user(&device.member).ok_or_else(|| MemberError::NotFound(device.member.0.clone()))
    }

    /// Every member: the people (oldest first), the host's agent contacts (the removed ones deactivated), then
    /// the agents apps provide.
    pub async fn list(&self) -> Result<Vec<Member>, MemberError> {
        let mut all = self.users.read().clone();
        all.extend(self.contacts.members().await?);
        all.extend(self.store.provided_agents().await?);
        Ok(all)
    }

    /// One member, whoever it is.
    pub async fn get(&self, id: &MemberId) -> Result<Member, MemberError> {
        if let Some(user) = self.user(id) {
            return Ok(user);
        }
        self.list()
            .await?
            .into_iter()
            .find(|m| m.id == *id)
            .ok_or_else(|| MemberError::NotFound(id.0.clone()))
    }

    /// The owner adds a person called `name`, and gets the pairing code their first device signs in with. The code
    /// is stored first and the person only once it is: an invite that fails adds no one, so trying it again makes
    /// no second person.
    pub async fn invite(&self, by: &MemberId, name: &str) -> Result<(Member, PairingCode), MemberError> {
        self.require_owner(by, "invite people")?;
        let (member, code) = loop {
            let candidate =
                Member::user(MemberId(random_hex(&*self.random, 8)), name, self.clock.now_unix_ms());
            candidate.validate()?;
            // an id is random, so a clash is all but impossible; one with an agent contact is refused all the
            // same
            if self.get(&candidate.id).await.is_ok() {
                continue;
            }
            let code = self.devices.issue_code(&candidate.id).await?;
            match self.store.insert_user(&candidate).await {
                Ok(true) => break (candidate, code),
                // the code never signs anyone in: not someone who took the id meanwhile, not a person never stored
                Ok(false) => self.devices.withdraw_code(&code).await?,
                Err(e) => {
                    if let Err(withdrawn) = self.devices.withdraw_code(&code).await {
                        tracing::warn!(error = %withdrawn, "an invite's code could not be taken back");
                    }
                    return Err(e.into());
                }
            }
        };
        self.users.write().push(member.clone());
        self.changed(&member.id).await;
        Ok((member, code))
    }

    /// A pairing code that signs a device in as the person `id`: anyone gets one for themself (`id` is `None`
    /// or their own), the owner for any active person too (one whose invite code expired before they used it).
    pub async fn code_for(&self, by: &MemberId, id: Option<&MemberId>) -> Result<PairingCode, MemberError> {
        let caller = self.require_active(by)?;
        let id = id.unwrap_or(by);
        if *id != caller.id {
            self.require_owner(by, "get a code for someone else")?;
            let member = self.person(id, "only a person signs in with a code").await?;
            if !member.is_active() {
                return Err(MemberError::NotAllowed(format!(
                    "{} is deactivated: activate them before giving them a code",
                    member.name
                )));
            }
        }
        Ok(self.devices.issue_code_for(id).await?)
    }

    /// Edit a person's profile: anyone their own, the owner anyone's. An agent is edited where it is kept
    /// (the host's contacts on the Agents page, an app's agents by the app).
    pub async fn update(
        &self,
        by: &MemberId,
        id: &MemberId,
        patch: MemberPatch,
    ) -> Result<Member, MemberError> {
        let caller = self.require_active(by)?;
        let Some(mut member) = self.user(id) else {
            return Err(match self.get(id).await {
                Ok(_) => MemberError::NotAllowed(
                    "an agent is edited where it is kept: the host's on the Agents page, an app's by that app".into(),
                ),
                Err(e) => e,
            });
        };
        if caller.id != member.id && !caller.owner {
            return Err(MemberError::NotAllowed("only the owner can edit someone else's profile".into()));
        }
        if let Some(name) = patch.name {
            name.trim().clone_into(&mut member.name);
        }
        if let Some(avatar) = patch.avatar {
            member.avatar = avatar;
        }
        if let Some(role) = patch.role {
            member.role = role;
        }
        member.validate()?;
        self.store_update(&member).await?;
        Ok(member)
    }

    /// The owner deactivates a person: they can no longer pair, their sessions end and their outstanding
    /// codes are burned. They stay in the directory. Returns them, and the devices that were signed out.
    pub async fn deactivate(
        &self,
        by: &MemberId,
        id: &MemberId,
    ) -> Result<(Member, Vec<DeviceId>), MemberError> {
        let caller = self.require_owner(by, "deactivate people")?;
        if caller.id == *id {
            return Err(MemberError::NotAllowed("the owner cannot deactivate themself".into()));
        }
        let mut member = self.person(id, "only a person can be deactivated").await?;
        if member.is_active() {
            member.state = MemberState::Deactivated;
            self.store_update(&member).await?;
        }
        // after the state, so that a code taken in between pairs nothing, and a device that pairs in between ends
        // its own session once it sees the state (`DeviceService::pair`)
        let signed_out = self.devices.revoke_member(id).await?;
        Ok((member, signed_out))
    }

    /// The owner activates a person again: the reverse of [`MemberService::deactivate`]. They sign in with a new
    /// code ([`MemberService::code_for`]): their old devices and codes stay signed out. Returns them.
    pub async fn activate(&self, by: &MemberId, id: &MemberId) -> Result<Member, MemberError> {
        self.require_owner(by, "activate people")?;
        let mut member = self.person(id, "only a person can be activated").await?;
        if !member.is_active() {
            member.state = MemberState::Active;
            self.store_update(&member).await?;
        }
        Ok(member)
    }

    /// Sign a device out: anyone their own devices, the owner anyone's.
    pub async fn revoke_device(&self, by: &MemberId, device: &DeviceId) -> Result<(), MemberError> {
        let caller = self.require_active(by)?;
        let devices = self.devices.list().await?;
        let Some(found) = devices.iter().find(|d| d.id == *device) else {
            return Err(PortError::NotFound(format!("device {}", device.0)).into());
        };
        if found.member != caller.id && !caller.owner {
            return Err(MemberError::NotAllowed("only the owner can sign out someone else's device".into()));
        }
        Ok(self.devices.revoke(device).await?)
    }

    /// Replace the agents `app` provides with `agents`. One it no longer provides stays in the directory,
    /// deactivated, so that what it did keeps its name; one it provides again is active again. Returns the
    /// app's agents as they now are.
    pub async fn set_provided_agents(
        &self,
        app: &AppId,
        agents: Vec<ProvidedAgent>,
    ) -> Result<Vec<Member>, MemberError> {
        let prefix = format!("{app}:");
        let mine = |all: Vec<Member>| -> Vec<Member> {
            all.into_iter().filter(|m| m.id.0.starts_with(&prefix)).collect()
        };
        let before = mine(self.store.provided_agents().await?);
        let now = self.clock.now_unix_ms();
        let mut after: Vec<Member> = Vec::with_capacity(agents.len());
        for agent in agents {
            if agent.id.trim().is_empty() || agent.id.len() > MAX_PROVIDED_ID_BYTES {
                return Err(DomainError::InvalidMember(format!(
                    "an app's agent needs an id of 1 to {MAX_PROVIDED_ID_BYTES} bytes"
                ))
                .into());
            }
            if let Some(why) = profile_problem(&agent.name, &agent.role, agent.avatar.as_deref()) {
                return Err(DomainError::InvalidMember(format!("agent `{}`: {why}", agent.id)).into());
            }
            let id = MemberId(format!("{prefix}{}", agent.id));
            if after.iter().any(|m| m.id == id) {
                return Err(
                    DomainError::InvalidMember(format!("agent `{}` is listed twice", agent.id)).into()
                );
            }
            after.push(Member {
                id,
                kind: MemberKind::Agent,
                name: agent.name.trim().to_owned(),
                avatar: agent.avatar,
                role: agent.role,
                state: MemberState::Active,
                owner: false,
                created_at: now,
                provider: Some(app.clone()),
            });
        }
        // the store deactivates the ones not given, and removes none: a call of the app that stored others
        // meanwhile (the app's handlers do not wait on each other here) loses nothing
        self.store.provide_agents(app, &after).await?;
        let after = mine(self.store.provided_agents().await?);
        for member in &after {
            if !before.contains(member) {
                self.changed(&member.id).await;
            }
        }
        Ok(after)
    }

    /// The person `id`, whatever their state; an agent is refused with `not_a_person`.
    async fn person(&self, id: &MemberId, not_a_person: &str) -> Result<Member, MemberError> {
        if let Some(member) = self.user(id) {
            return Ok(member);
        }
        Err(match self.get(id).await {
            Ok(_) => MemberError::NotAllowed(not_a_person.to_owned()),
            Err(e) => e,
        })
    }

    /// The active person `id`.
    fn require_active(&self, id: &MemberId) -> Result<Member, MemberError> {
        match self.user(id) {
            Some(m) if m.is_active() => Ok(m),
            Some(_) => Err(MemberError::NotAllowed("a deactivated person can do nothing here".into())),
            None => Err(MemberError::NotFound(id.0.clone())),
        }
    }

    /// The active owner `id`; anyone else may not `what`.
    fn require_owner(&self, id: &MemberId, what: &str) -> Result<Member, MemberError> {
        let caller = self.require_active(id)?;
        if caller.owner {
            Ok(caller)
        } else {
            Err(MemberError::NotAllowed(format!("only the owner can {what}")))
        }
    }

    async fn store_update(&self, member: &Member) -> Result<(), MemberError> {
        if !self.store.update_user(member).await? {
            return Err(MemberError::NotFound(member.id.0.clone()));
        }
        if let Some(slot) = self.users.write().iter_mut().find(|m| m.id == member.id) {
            *slot = member.clone();
        }
        self.changed(&member.id).await;
        Ok(())
    }

    async fn changed(&self, id: &MemberId) {
        self.events.emit(ServerEvent::MemberChanged(id.clone())).await;
    }
}

/// The directory as apps see it (`app.members`): what is wrong with what an app gives is a refusal with its
/// message.
#[async_trait::async_trait]
impl AppMembers for MemberService {
    async fn list(&self) -> PortResult<Vec<Member>> {
        MemberService::list(self).await.map_err(port_error)
    }

    async fn get(&self, id: &MemberId) -> PortResult<Option<Member>> {
        match MemberService::get(self, id).await {
            Ok(member) => Ok(Some(member)),
            Err(MemberError::NotFound(_)) => Ok(None),
            Err(e) => Err(port_error(e)),
        }
    }

    async fn provide(&self, app: &AppId, agents: Vec<ProvidedAgent>) -> PortResult<()> {
        self.set_provided_agents(app, agents).await.map(|_| ()).map_err(port_error)
    }
}

fn port_error(e: MemberError) -> PortError {
    match e {
        MemberError::Port(e) => e,
        MemberError::NotFound(_) => PortError::NotFound(e.to_string()),
        MemberError::Domain(_) | MemberError::NotAllowed(_) => PortError::Rejected(e.to_string()),
    }
}
