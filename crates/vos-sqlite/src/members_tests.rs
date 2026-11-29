use crate::{devices::SqliteSystemDb, AppDb, Migration};
use vos_application::ports::{AgentStore, DeviceRegistry, MemberStore};
use vos_domain::{Agent, AgentId, AppId, DeviceId, Grants, Member, MemberId, MemberKind, MemberState};

fn person(id: &str, name: &str, created_at: u64) -> Member {
    Member::user(MemberId(id.into()), name, created_at)
}

fn owner(id: &str) -> Member {
    Member { owner: true, ..person(id, "Ada", 1) }
}

#[tokio::test]
async fn people_round_trip_oldest_first_and_an_id_is_taken_once() {
    let db = SqliteSystemDb::open(None).unwrap();
    let grace = Member { avatar: Some("rocket".into()), role: "Ops".into(), ..person("grace", "Grace", 5) };
    assert!(db.insert_user(&grace).await.unwrap());
    assert!(db.insert_user(&owner("ada")).await.unwrap());
    assert!(!db.insert_user(&person("ada", "Other", 9)).await.unwrap(), "a taken id is refused");
    assert_eq!(db.users().await.unwrap(), [owner("ada"), grace.clone()]);

    let changed = Member { name: "Grace H".into(), avatar: None, state: MemberState::Deactivated, ..grace };
    assert!(db.update_user(&changed).await.unwrap());
    assert_eq!(db.users().await.unwrap()[1], changed);
    assert!(!db.update_user(&person("ghost", "Ghost", 1)).await.unwrap());
}

#[tokio::test]
async fn the_owner_is_made_once_and_a_second_candidate_gets_the_first() {
    let db = SqliteSystemDb::open(None).unwrap();
    assert_eq!(db.ensure_owner(&owner("first")).await.unwrap(), owner("first"));
    assert_eq!(db.ensure_owner(&owner("second")).await.unwrap(), owner("first"));
    assert_eq!(db.users().await.unwrap().len(), 1);
}

/// A host from before members: devices paired and a code outstanding. After the upgrade the owner has them
/// all.
#[tokio::test]
async fn on_upgrade_every_paired_device_and_outstanding_code_becomes_the_owners() {
    let dir = std::env::temp_dir().join(format!("system-members-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("system.db");
    let old = AppDb::open_system(
        Some(&path),
        &[
            Migration::new(1, "devices", crate::devices::SCHEMA),
            Migration::new(2, "installed_apps", crate::devices::INSTALLED_APPS),
            Migration::new(3, "agents", crate::agents::AGENTS),
            Migration::new(4, "threads", crate::agents::THREADS),
            Migration::new(5, "installed_apps_approvals", crate::devices::INSTALLED_APPS_APPROVALS),
        ],
    )
    .unwrap();
    for (id, token) in [("ipad", "tok-ipad"), ("mac", "tok-mac")] {
        old.exec(
            "INSERT INTO sessions(id, token_hash, name, created_at, last_seen) VALUES(?1, ?2, ?1, 1, 1)"
                .into(),
            vec![serde_json::json!(id), serde_json::json!(token)],
        )
        .await
        .unwrap();
    }
    old.exec("INSERT INTO pairing_codes(code_hash, expires_at) VALUES('code', 9999999999999)".into(), vec![])
        .await
        .unwrap();
    drop(old);

    let db = SqliteSystemDb::open(Some(&path)).unwrap();
    let ada = db.ensure_owner(&owner("ada")).await.unwrap();
    let devices = db.list_devices().await.unwrap();
    assert_eq!(devices.len(), 2);
    assert!(devices.iter().all(|d| d.member == ada.id), "{devices:?}");
    assert_eq!(db.find_session("tok-mac").await.unwrap().unwrap().member, ada.id);
    assert_eq!(db.take_pairing_code("code", 1).await.unwrap(), Some(ada.id.clone()));
    // a later start finds the owner and changes nothing
    assert_eq!(db.ensure_owner(&owner("someone-else")).await.unwrap(), ada);
    assert_eq!(db.revoke_member(&ada.id).await.unwrap().len(), 2);
    assert!(db.list_devices().await.unwrap().iter().all(|d| d.id != DeviceId("ipad".into())));
    drop(db);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_app_provides_its_own_agents_and_none_is_ever_removed() {
    let db = SqliteSystemDb::open(None).unwrap();
    let agent = |id: &str, state: MemberState| Member {
        id: MemberId(id.into()),
        kind: MemberKind::Agent,
        name: id.to_uppercase(),
        avatar: Some("bot".into()),
        role: "helps".into(),
        state,
        owner: false,
        created_at: 3,
        provider: id.split_once(':').and_then(|(app, _)| AppId::parse(app).ok()),
    };
    let (crm, notes) = (AppId::parse("crm").unwrap(), AppId::parse("notes").unwrap());
    db.provide_agents(
        &crm,
        &[agent("crm:scout", MemberState::Active), agent("crm:closer", MemberState::Active)],
    )
    .await
    .unwrap();
    db.provide_agents(&notes, &[agent("notes:scribe", MemberState::Active)]).await.unwrap();
    // given again: its profile changes and its creation time stays; the one not given stays, deactivated
    let renamed = Member { name: "Scout 2".into(), created_at: 9, ..agent("crm:scout", MemberState::Active) };
    db.provide_agents(&crm, std::slice::from_ref(&renamed)).await.unwrap();
    assert_eq!(
        db.provided_agents().await.unwrap(),
        [
            agent("crm:closer", MemberState::Deactivated),
            Member { created_at: 3, ..renamed },
            agent("notes:scribe", MemberState::Active)
        ]
    );
    db.provide_agents(&crm, &[]).await.unwrap();
    let all = db.provided_agents().await.unwrap();
    let states: Vec<(&str, MemberState)> = all.iter().map(|m| (m.id.0.as_str(), m.state)).collect();
    assert_eq!(
        states,
        [
            ("crm:closer", MemberState::Deactivated),
            ("crm:scout", MemberState::Deactivated),
            ("notes:scribe", MemberState::Active)
        ],
        "nothing is removed, and another app's agents are its own"
    );
}

#[tokio::test]
async fn an_agent_contact_says_when_it_was_added() {
    let db = SqliteSystemDb::open(None).unwrap();
    let claude = Agent {
        id: AgentId("claude".into()),
        name: "Claude".into(),
        avatar: None,
        role: String::new(),
        grants: Grants::default(),
    };
    AgentStore::insert(&db, &claude, None).await.unwrap();
    let added = db.members().await.unwrap();
    assert_eq!(added.len(), 1);
    assert_eq!(
        (added[0].id.0.as_str(), added[0].kind, added[0].state, added[0].provider.as_ref()),
        ("claude", MemberKind::Agent, MemberState::Active, None)
    );
    assert!(added[0].created_at > 1_600_000_000_000, "unix milliseconds: {}", added[0].created_at);
}
