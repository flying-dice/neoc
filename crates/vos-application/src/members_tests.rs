use crate::{
    devices::{DeviceService, PairError, PairingPolicy},
    members::{owner_name, MemberError, MemberPatch, MemberService, ProvidedAgent},
    ports::{AgentStore, MemberStore, PortResult, ServerEvent},
    testing::{ManualClock, MemAgentStore, MemDevices, MemMembers, RecordingSink, SeededRandom},
    PortError,
};
use std::sync::Arc;
use vos_domain::{Agent, AgentId, AppId, Grants, Member, MemberId, MemberKind, MemberState};

struct Rig {
    members: MemberService,
    devices: Arc<DeviceService>,
    registry: Arc<MemDevices>,
    contacts: Arc<MemAgentStore>,
    events: Arc<RecordingSink>,
    clock: Arc<ManualClock>,
}

async fn rig() -> (Rig, Member) {
    let clock = Arc::new(ManualClock::new(1_000));
    let random = Arc::new(SeededRandom::default());
    let store = Arc::new(MemMembers::default());
    let registry = Arc::new(MemDevices::default());
    let devices = Arc::new(DeviceService::new(
        registry.clone(),
        store.clone(),
        clock.clone(),
        random.clone(),
        PairingPolicy::default(),
    ));
    let contacts = Arc::new(MemAgentStore::default());
    let events = Arc::new(RecordingSink::default());
    let members =
        MemberService::new(store, contacts.clone(), devices.clone(), events.clone(), clock.clone(), random);
    let owner = members.load("Ada").await.unwrap();
    (Rig { members, devices, registry, contacts, events, clock }, owner)
}

fn changed(events: &RecordingSink) -> Vec<String> {
    events
        .take()
        .into_iter()
        .filter_map(|e| match e {
            ServerEvent::MemberChanged(id) => Some(id.0),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn the_first_start_makes_the_owner_and_later_starts_keep_them() {
    let (r, owner) = rig().await;
    assert_eq!((owner.name.as_str(), owner.owner, owner.kind), ("Ada", true, MemberKind::User));
    assert_eq!(owner.created_at, 1_000);
    assert_eq!(owner.id.0.len(), 16, "a random, opaque id");
    let again = r.members.load("Someone Else").await.unwrap();
    assert_eq!(again, owner, "an owner is made once");
    assert_eq!(r.members.owner(), Some(owner.clone()));
    assert_eq!(r.members.list().await.unwrap(), [owner]);
}

#[test]
fn the_owners_name_comes_from_the_account_or_is_owner() {
    assert_eq!(owner_name(Some("  jonat ")), "jonat");
    assert_eq!(owner_name(Some("\t")), "Owner");
    assert_eq!(owner_name(None), "Owner");
    assert_eq!(owner_name(Some(&"x".repeat(100))).chars().count(), 60);
}

#[tokio::test]
async fn the_owner_invites_a_person_whose_code_signs_their_device_in_as_them() {
    let (r, owner) = rig().await;
    let (grace, code) = r.members.invite(&owner.id, " Grace ").await.unwrap();
    assert_eq!((grace.name.as_str(), grace.owner, grace.state), ("Grace", false, MemberState::Active));
    assert_ne!(grace.id, owner.id);
    assert_eq!(changed(&r.events), std::slice::from_ref(&grace.id.0));
    let paired = r.devices.pair(None, &code.code, "Phone").await.unwrap();
    assert_eq!(paired.device.member, grace.id);
    assert_eq!(r.members.current(&paired.device).unwrap(), grace);

    // someone who is not the owner cannot invite
    let refused = r.members.invite(&grace.id, "Mallory").await;
    assert!(matches!(refused, Err(MemberError::NotAllowed(m)) if m.contains("owner")));
    assert!(matches!(r.members.invite(&owner.id, " ").await, Err(MemberError::Domain(_))));
}

#[tokio::test]
async fn an_invite_whose_code_cannot_be_made_adds_no_one_and_can_be_tried_again() {
    let (r, owner) = rig().await;
    r.registry.fail_codes(true);
    let failed = r.members.invite(&owner.id, "Grace").await;
    assert!(matches!(failed, Err(MemberError::Port(PortError::Internal(_)))), "{failed:?}");
    assert_eq!(r.members.list().await.unwrap(), std::slice::from_ref(&owner), "no one was added");
    assert!(changed(&r.events).is_empty());

    r.registry.fail_codes(false);
    let (grace, code) = r.members.invite(&owner.id, "Grace").await.unwrap();
    assert_eq!(r.members.list().await.unwrap(), [owner, grace.clone()], "one Grace");
    assert_eq!(r.devices.pair(None, &code.code, "Phone").await.unwrap().device.member, grace.id);
}

#[tokio::test]
async fn anyone_signed_in_gets_a_code_for_another_device_of_their_own() {
    let (r, owner) = rig().await;
    let (grace, _) = r.members.invite(&owner.id, "Grace").await.unwrap();
    let code = r.members.code_for(&grace.id, None).await.unwrap();
    assert_eq!(r.devices.pair(None, &code.code, "Laptop").await.unwrap().device.member, grace.id);
    let mine = r.members.code_for(&owner.id, None).await.unwrap();
    assert_eq!(r.devices.pair(None, &mine.code, "Mac").await.unwrap().device.member, owner.id);
    assert!(matches!(
        r.members.code_for(&MemberId("nobody".into()), None).await,
        Err(MemberError::NotFound(_))
    ));
}

#[tokio::test]
async fn the_owner_gets_a_new_code_for_a_person_and_no_one_else_does() {
    let (r, owner) = rig().await;
    let (grace, _expired) = r.members.invite(&owner.id, "Grace").await.unwrap();
    let (alan, _) = r.members.invite(&owner.id, "Alan").await.unwrap();
    let again = r.members.code_for(&owner.id, Some(&grace.id)).await.unwrap();
    assert_eq!(r.devices.pair(None, &again.code, "Phone").await.unwrap().device.member, grace.id);
    let own = r.members.code_for(&grace.id, Some(&grace.id)).await.unwrap();
    assert_eq!(r.devices.pair(None, &own.code, "Laptop").await.unwrap().device.member, grace.id);

    let refused = r.members.code_for(&grace.id, Some(&alan.id)).await;
    assert!(matches!(refused, Err(MemberError::NotAllowed(m)) if m.contains("owner")));
    let claude = Agent {
        id: AgentId("claude".into()),
        name: "Claude".into(),
        avatar: None,
        role: String::new(),
        grants: Grants::default(),
    };
    r.contacts.insert(&claude, None).await.unwrap();
    let agent = r.members.code_for(&owner.id, Some(&MemberId("claude".into()))).await;
    assert!(matches!(agent, Err(MemberError::NotAllowed(m)) if m.contains("person")));
    let ghost = r.members.code_for(&owner.id, Some(&MemberId("ghost".into()))).await;
    assert!(matches!(ghost, Err(MemberError::NotFound(_))));
    r.members.deactivate(&owner.id, &alan.id).await.unwrap();
    let off = r.members.code_for(&owner.id, Some(&alan.id)).await;
    assert!(matches!(off, Err(MemberError::NotAllowed(m)) if m.contains("activate them")));
}

#[tokio::test]
async fn the_owner_activates_a_person_again_who_signs_in_with_a_new_code() {
    let (r, owner) = rig().await;
    let (grace, code) = r.members.invite(&owner.id, "Grace").await.unwrap();
    let phone = r.devices.pair(None, &code.code, "Phone").await.unwrap();
    r.members.deactivate(&owner.id, &grace.id).await.unwrap();

    assert!(matches!(r.members.activate(&grace.id, &grace.id).await, Err(MemberError::NotAllowed(_))));
    r.events.take();
    let back = r.members.activate(&owner.id, &grace.id).await.unwrap();
    assert_eq!(back.state, MemberState::Active);
    assert_eq!(r.members.user(&grace.id), Some(back));
    assert_eq!(changed(&r.events), std::slice::from_ref(&grace.id.0));
    assert_eq!(r.devices.authenticate(&phone.token).await, None, "her old devices stay signed out");
    let code = r.members.code_for(&owner.id, Some(&grace.id)).await.unwrap();
    assert_eq!(r.devices.pair(None, &code.code, "Phone").await.unwrap().device.member, grace.id);

    // activating someone active changes nothing; an agent or nobody cannot be activated
    r.members.activate(&owner.id, &grace.id).await.unwrap();
    assert!(changed(&r.events).is_empty());
    let crm = AppId::parse("crm").unwrap();
    let scout = ProvidedAgent { id: "scout".into(), name: "Scout".into(), ..Default::default() };
    r.members.set_provided_agents(&crm, vec![scout]).await.unwrap();
    let agent = r.members.activate(&owner.id, &MemberId("crm:scout".into())).await;
    assert!(matches!(agent, Err(MemberError::NotAllowed(m)) if m.contains("person")));
    let ghost = r.members.activate(&owner.id, &MemberId("ghost".into())).await;
    assert!(matches!(ghost, Err(MemberError::NotFound(_))));
}

#[tokio::test]
async fn a_person_signs_out_their_own_devices_and_only_the_owner_signs_out_someone_elses() {
    let (r, owner) = rig().await;
    let (grace, code) = r.members.invite(&owner.id, "Grace").await.unwrap();
    let phone = r.devices.pair(None, &code.code, "Phone").await.unwrap().device;
    let laptop = r.members.code_for(&grace.id, None).await.unwrap();
    let laptop = r.devices.pair(None, &laptop.code, "Laptop").await.unwrap().device;
    let mac = r.members.code_for(&owner.id, None).await.unwrap();
    let mac = r.devices.pair(None, &mac.code, "Mac").await.unwrap().device;

    let not_hers = r.members.revoke_device(&grace.id, &mac.id).await;
    assert!(matches!(not_hers, Err(MemberError::NotAllowed(m)) if m.contains("owner")));
    r.members.revoke_device(&grace.id, &phone.id).await.unwrap();
    r.members.revoke_device(&owner.id, &laptop.id).await.unwrap();
    let left: Vec<_> = r.devices.list().await.unwrap().into_iter().map(|d| d.id).collect();
    assert_eq!(left, std::slice::from_ref(&mac.id));
    let gone = r.members.revoke_device(&owner.id, &phone.id).await;
    assert!(matches!(gone, Err(MemberError::Port(crate::PortError::NotFound(_)))));
    r.members.revoke_device(&owner.id, &mac.id).await.unwrap();
}

#[tokio::test]
async fn a_person_edits_their_own_profile_and_only_the_owner_edits_someone_elses() {
    let (r, owner) = rig().await;
    let (grace, _) = r.members.invite(&owner.id, "Grace").await.unwrap();
    r.events.take();
    let patch = MemberPatch {
        name: Some(" Grace H ".into()),
        avatar: Some(Some("rocket".into())),
        role: Some("Ops".into()),
    };
    let edited = r.members.update(&grace.id, &grace.id, patch).await.unwrap();
    assert_eq!(
        (edited.name.as_str(), edited.avatar.as_deref(), edited.role.as_str()),
        ("Grace H", Some("rocket"), "Ops")
    );
    assert_eq!(edited.id, grace.id, "the id never changes");
    assert_eq!(r.members.user(&grace.id), Some(edited.clone()));
    assert_eq!(changed(&r.events), std::slice::from_ref(&grace.id.0));

    let not_hers =
        r.members.update(&grace.id, &owner.id, MemberPatch { name: Some("X".into()), ..Default::default() });
    assert!(matches!(not_hers.await, Err(MemberError::NotAllowed(_))));
    let cleared =
        r.members.update(&owner.id, &grace.id, MemberPatch { avatar: Some(None), ..Default::default() });
    assert_eq!(cleared.await.unwrap().avatar, None, "the owner edits anyone's");
    let too_long = MemberPatch { role: Some("r".repeat(201)), ..Default::default() };
    assert!(matches!(r.members.update(&grace.id, &grace.id, too_long).await, Err(MemberError::Domain(_))));
}

#[tokio::test]
async fn an_agent_is_not_edited_through_the_directory() {
    let (r, owner) = rig().await;
    let claude = Agent {
        id: AgentId("claude".into()),
        name: "Claude".into(),
        avatar: None,
        role: String::new(),
        grants: Grants::default(),
    };
    r.contacts.insert(&claude, None).await.unwrap();
    let edit = r.members.update(&owner.id, &MemberId("claude".into()), MemberPatch::default()).await;
    assert!(matches!(edit, Err(MemberError::NotAllowed(m)) if m.contains("agent")));
    let ghost = r.members.update(&owner.id, &MemberId("ghost".into()), MemberPatch::default()).await;
    assert!(matches!(ghost, Err(MemberError::NotFound(_))));
}

#[tokio::test]
async fn deactivating_a_person_signs_them_out_refuses_their_codes_and_keeps_them_listed() {
    let (r, owner) = rig().await;
    let (grace, code) = r.members.invite(&owner.id, "Grace").await.unwrap();
    let phone = r.devices.pair(None, &code.code, "Phone").await.unwrap();
    let pending = r.members.code_for(&grace.id, None).await.unwrap();

    assert!(matches!(r.members.deactivate(&grace.id, &owner.id).await, Err(MemberError::NotAllowed(_))));
    let self_off = r.members.deactivate(&owner.id, &owner.id).await;
    assert!(matches!(self_off, Err(MemberError::NotAllowed(m)) if m.contains("themself")));

    r.events.take();
    let (gone, signed_out) = r.members.deactivate(&owner.id, &grace.id).await.unwrap();
    assert_eq!(gone.state, MemberState::Deactivated);
    assert_eq!(signed_out, std::slice::from_ref(&phone.device.id));
    assert_eq!(changed(&r.events), std::slice::from_ref(&grace.id.0));
    assert_eq!(r.devices.authenticate(&phone.token).await, None);
    assert_eq!(r.devices.pair(None, &pending.code, "Laptop").await, Err(PairError::InvalidCode));
    assert!(matches!(r.members.code_for(&grace.id, None).await, Err(MemberError::NotAllowed(_))));
    let listed = r.members.list().await.unwrap();
    assert_eq!(listed.iter().find(|m| m.id == grace.id).map(|m| m.state), Some(MemberState::Deactivated));
}

#[tokio::test]
async fn the_directory_is_the_people_then_the_hosts_agents_then_the_apps_agents() {
    let (r, owner) = rig().await;
    let (grace, _) = r.members.invite(&owner.id, "Grace").await.unwrap();
    let claude = Agent {
        id: AgentId("claude".into()),
        name: "Claude".into(),
        avatar: Some("sparkles".into()),
        role: "Pair".into(),
        grants: Grants::allow_all(),
    };
    r.contacts.insert(&claude, None).await.unwrap();
    let crm = AppId::parse("crm").unwrap();
    let scout =
        ProvidedAgent { id: "scout".into(), name: "Scout".into(), avatar: None, role: "Leads".into() };
    r.members.set_provided_agents(&crm, vec![scout]).await.unwrap();

    let ids: Vec<String> = r.members.list().await.unwrap().into_iter().map(|m| m.id.0).collect();
    assert_eq!(ids, [owner.id.0.as_str(), grace.id.0.as_str(), "claude", "crm:scout"]);
    let contact = r.members.get(&MemberId("claude".into())).await.unwrap();
    assert_eq!(
        (contact.kind, contact.name.as_str(), contact.avatar.as_deref(), contact.state, contact.created_at),
        (MemberKind::Agent, "Claude", Some("sparkles"), MemberState::Active, 1)
    );
    assert_eq!(contact.actor().id, "claude", "an agent's member id is the id it already acts under");
    let providers: Vec<Option<AppId>> =
        r.members.list().await.unwrap().into_iter().map(|m| m.provider).collect();
    assert_eq!(providers, [None, None, None, Some(crm)], "only an app's agent has a provider");
}

#[tokio::test]
async fn a_removed_agent_contact_stays_in_the_directory_deactivated_with_its_name() {
    let (r, owner) = rig().await;
    let claude = Agent {
        id: AgentId("claude".into()),
        name: "Claude".into(),
        avatar: Some("sparkles".into()),
        role: "Pair".into(),
        grants: Grants::allow_all(),
    };
    r.contacts.insert(&claude, Some("hash")).await.unwrap();
    assert!(r.contacts.delete(&claude.id).await.unwrap());

    let id = MemberId("claude".into());
    let kept = r.members.get(&id).await.unwrap();
    assert_eq!(
        (kept.kind, kept.name.as_str(), kept.avatar.as_deref(), kept.state, kept.created_at),
        (MemberKind::Agent, "Claude", Some("sparkles"), MemberState::Deactivated, 1)
    );
    let ids: Vec<String> = r.members.list().await.unwrap().into_iter().map(|m| m.id.0).collect();
    assert_eq!(ids, [owner.id.0.as_str(), "claude"], "listed where it was");
    let found = crate::ports::AppMembers::get(&r.members, &id).await.unwrap();
    assert_eq!(found.map(|m| m.state), Some(MemberState::Deactivated), "what `app.members.get` answers");
    let edit = r.members.update(&owner.id, &id, MemberPatch::default()).await;
    assert!(matches!(edit, Err(MemberError::NotAllowed(m)) if m.contains("agent")));
}

#[tokio::test]
async fn an_app_replaces_its_agents_and_one_it_drops_stays_deactivated() {
    let (r, _) = rig().await;
    let crm = AppId::parse("crm").unwrap();
    let agent =
        |id: &str, name: &str| ProvidedAgent { id: id.into(), name: name.into(), ..Default::default() };
    let first =
        r.members.set_provided_agents(&crm, vec![agent("scout", "Scout"), agent("closer", "Closer")]).await;
    assert_eq!(first.unwrap().len(), 2);
    assert_eq!(changed(&r.events), ["crm:scout", "crm:closer"]);

    r.clock.advance(500);
    let second = r.members.set_provided_agents(&crm, vec![agent("scout", "Scout 2")]).await.unwrap();
    let state =
        |id: &str| second.iter().find(|m| m.id.0 == id).map(|m| (m.state, m.created_at, m.name.clone()));
    assert_eq!(
        state("crm:scout"),
        Some((MemberState::Active, 1_000, "Scout 2".into())),
        "kept its creation time"
    );
    assert_eq!(state("crm:closer"), Some((MemberState::Deactivated, 1_000, "Closer".into())));
    assert_eq!(changed(&r.events), ["crm:scout", "crm:closer"]);

    let back = r.members.set_provided_agents(&crm, vec![agent("closer", "Closer")]).await.unwrap();
    assert!(back.iter().any(|m| m.id.0 == "crm:closer" && m.is_active()), "provided again, active again");

    // another app's agents are its own business
    let other = AppId::parse("notes").unwrap();
    r.members.set_provided_agents(&other, vec![]).await.unwrap();
    assert_eq!(r.members.list().await.unwrap().iter().filter(|m| m.id.0.starts_with("crm:")).count(), 2);

    for bad in [vec![agent("", "x")], vec![agent("a", " ")], vec![agent("a", "A"), agent("a", "B")]] {
        assert!(matches!(r.members.set_provided_agents(&crm, bad).await, Err(MemberError::Domain(_))));
    }
}

/// The store, with another `provide` of the same app landing between this one's read and its write (two handlers of
/// the app at once): `meanwhile` is what that one stores.
struct ProvidedMeanwhile {
    inner: MemMembers,
    meanwhile: std::sync::Mutex<Option<(AppId, Vec<Member>)>>,
}

#[async_trait::async_trait]
impl MemberStore for ProvidedMeanwhile {
    async fn users(&self) -> PortResult<Vec<Member>> {
        self.inner.users().await
    }
    async fn insert_user(&self, member: &Member) -> PortResult<bool> {
        self.inner.insert_user(member).await
    }
    async fn update_user(&self, member: &Member) -> PortResult<bool> {
        self.inner.update_user(member).await
    }
    async fn ensure_owner(&self, owner: &Member) -> PortResult<Member> {
        self.inner.ensure_owner(owner).await
    }
    async fn provided_agents(&self) -> PortResult<Vec<Member>> {
        let read = self.inner.provided_agents().await;
        let meanwhile = self.meanwhile.lock().unwrap().take();
        if let Some((app, agents)) = meanwhile {
            self.inner.provide_agents(&app, &agents).await?;
        }
        read
    }
    async fn provide_agents(&self, app: &AppId, agents: &[Member]) -> PortResult<()> {
        self.inner.provide_agents(app, agents).await
    }
}

#[tokio::test]
async fn two_provides_of_an_app_at_once_never_remove_an_agent() {
    let clock = Arc::new(ManualClock::new(1_000));
    let random = Arc::new(SeededRandom::default());
    let store =
        Arc::new(ProvidedMeanwhile { inner: MemMembers::default(), meanwhile: std::sync::Mutex::default() });
    let devices = Arc::new(DeviceService::new(
        Arc::new(MemDevices::default()),
        store.clone(),
        clock.clone(),
        random.clone(),
        PairingPolicy::default(),
    ));
    let members = MemberService::new(
        store.clone(),
        Arc::new(MemAgentStore::default()),
        devices,
        Arc::new(RecordingSink::default()),
        clock,
        random,
    );
    members.load("Ada").await.unwrap();
    let crm = AppId::parse("crm").unwrap();
    let agent =
        |id: &str, name: &str| ProvidedAgent { id: id.into(), name: name.into(), ..Default::default() };
    members.set_provided_agents(&crm, vec![agent("scout", "Scout")]).await.unwrap();

    // one handler adds Zed; the other, which read before it wrote, adds Closer
    let zed = |state| Member {
        id: MemberId("crm:zed".into()),
        kind: MemberKind::Agent,
        name: "Zed".into(),
        avatar: None,
        role: String::new(),
        state,
        owner: false,
        created_at: 1_000,
        provider: Some(crm.clone()),
    };
    let scout = members.list().await.unwrap().into_iter().find(|m| m.id.0 == "crm:scout").unwrap();
    *store.meanwhile.lock().unwrap() = Some((crm.clone(), vec![scout, zed(MemberState::Active)]));
    members
        .set_provided_agents(&crm, vec![agent("scout", "Scout"), agent("closer", "Closer")])
        .await
        .unwrap();

    let all = members.list().await.unwrap();
    let state = |id: &str| all.iter().find(|m| m.id.0 == id).map(|m| (m.state, m.name.clone()));
    assert_eq!(state("crm:zed"), Some((MemberState::Deactivated, "Zed".into())), "kept, with its name");
    assert_eq!(state("crm:scout"), Some((MemberState::Active, "Scout".into())));
    assert_eq!(state("crm:closer"), Some((MemberState::Active, "Closer".into())));
}
