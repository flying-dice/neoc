use crate::SqliteSystemDb;
use serde_json::json;
use vos_application::ports::AgentStore;
use vos_domain::{hash_token, Agent, AgentId, AppId, Grants, MemberState};

fn agent(id: &str) -> Agent {
    Agent {
        id: AgentId(id.into()),
        name: id.to_uppercase(),
        avatar: Some("sparkles".into()),
        role: "Pair programmer".into(),
        grants: Grants::apps([AppId::parse("notes").unwrap()]),
    }
}

#[tokio::test]
async fn agents_round_trip_in_insertion_order_and_ids_are_unique() {
    let db = SqliteSystemDb::open(None).unwrap();
    assert!(AgentStore::insert(&db, &agent("b"), None).await.unwrap());
    assert!(AgentStore::insert(&db, &agent("a"), Some(&hash_token("t"))).await.unwrap());
    assert!(!AgentStore::insert(&db, &agent("a"), None).await.unwrap(), "a taken id is refused");
    let all = AgentStore::list(&db).await.unwrap();
    assert_eq!(all, [agent("b"), agent("a")]);
    assert_eq!(
        db.token_hashes().await.unwrap(),
        [(AgentId("a".into()), hash_token("t"))],
        "only agents with a token appear, and only as hashes"
    );
}

#[tokio::test]
async fn update_delete_and_token_changes_report_whether_anything_matched() {
    let db = SqliteSystemDb::open(None).unwrap();
    AgentStore::insert(&db, &agent("a"), None).await.unwrap();
    let mut changed = agent("a");
    changed.grants = Grants::allow_all();
    changed.avatar = None;
    assert!(AgentStore::update(&db, &changed).await.unwrap());
    assert_eq!(AgentStore::list(&db).await.unwrap(), [changed]);
    assert!(!AgentStore::update(&db, &agent("ghost")).await.unwrap());
    assert!(db.set_token_hash(&AgentId("a".into()), "h1").await.unwrap());
    assert!(db.set_token_hash(&AgentId("a".into()), "h2").await.unwrap());
    assert_eq!(db.token_hashes().await.unwrap()[0].1, "h2");
    assert!(!db.set_token_hash(&AgentId("ghost".into()), "h").await.unwrap());
    assert!(AgentStore::delete(&db, &AgentId("a".into())).await.unwrap());
    assert!(!AgentStore::delete(&db, &AgentId("a".into())).await.unwrap());
    assert!(db.token_hashes().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_deleted_contact_keeps_its_row_deactivated_with_its_name_and_no_token_or_grants() {
    let db = SqliteSystemDb::open(None).unwrap();
    let a = AgentId("a".into());
    AgentStore::insert(&db, &agent("a"), Some(&hash_token("t"))).await.unwrap();
    AgentStore::insert(&db, &agent("b"), None).await.unwrap();
    let added = db.members().await.unwrap()[0].created_at;
    assert!(AgentStore::delete(&db, &a).await.unwrap());

    assert_eq!(AgentStore::list(&db).await.unwrap(), [agent("b")], "no longer on the roster");
    assert!(db.token_hashes().await.unwrap().is_empty());
    let members = db.members().await.unwrap();
    assert_eq!(members.len(), 2, "still a member");
    assert_eq!(
        (members[0].id.0.as_str(), members[0].name.as_str(), members[0].avatar.as_deref()),
        ("a", "A", Some("sparkles"))
    );
    assert_eq!((members[0].state, members[0].created_at), (MemberState::Deactivated, added));
    assert_eq!(members[1].state, MemberState::Active);
    let row =
        db.db.query("SELECT grants, token_hash FROM agents WHERE id = 'a'".into(), vec![]).await.unwrap();
    assert_eq!(row[0], json!({"grants": "{\"all\":false,\"apps\":[]}", "token_hash": null}));

    // a removed contact takes no token and no edit
    assert!(!db.set_token_hash(&a, "h").await.unwrap());
    assert!(!AgentStore::update(&db, &agent("a")).await.unwrap());
    assert!(db.token_hashes().await.unwrap().is_empty() && AgentStore::list(&db).await.unwrap().len() == 1);
}

#[tokio::test]
async fn inserting_a_removed_contacts_id_brings_it_back_and_an_active_ones_is_refused() {
    let db = SqliteSystemDb::open(None).unwrap();
    let a = AgentId("a".into());
    AgentStore::insert(&db, &agent("a"), None).await.unwrap();
    let added = db.members().await.unwrap()[0].created_at;
    AgentStore::delete(&db, &a).await.unwrap();

    let again = Agent { name: "Again".into(), avatar: None, ..agent("a") };
    assert!(AgentStore::insert(&db, &again, Some(&hash_token("t2"))).await.unwrap());
    assert_eq!(AgentStore::list(&db).await.unwrap(), std::slice::from_ref(&again));
    assert_eq!(db.token_hashes().await.unwrap(), [(a.clone(), hash_token("t2"))]);
    let member = db.members().await.unwrap().remove(0);
    assert_eq!(
        (member.name.as_str(), member.state, member.created_at),
        ("Again", MemberState::Active, added)
    );
    assert!(!AgentStore::insert(&db, &agent("a"), None).await.unwrap(), "an active contact's id is taken");
    assert_eq!(AgentStore::list(&db).await.unwrap(), [again]);
}

/// A database from before a removed contact was kept: its contacts are on the roster.
#[tokio::test]
async fn a_contact_from_before_removed_ones_were_kept_is_active() {
    let dir = std::env::temp_dir().join(format!("system-agents-state-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("system.db");
    let old = crate::AppDb::open_system(
        Some(&path),
        &[
            crate::Migration::new(1, "devices", crate::devices::SCHEMA),
            crate::Migration::new(2, "installed_apps", crate::devices::INSTALLED_APPS),
            crate::Migration::new(3, "agents", crate::agents::AGENTS),
            crate::Migration::new(4, "threads", crate::agents::THREADS),
            crate::Migration::new(5, "installed_apps_approvals", crate::devices::INSTALLED_APPS_APPROVALS),
            crate::Migration::new(6, "members", crate::members::MEMBERS),
        ],
    )
    .unwrap();
    old.exec(
        "INSERT INTO agents(id, name, role, grants, token_hash) VALUES('old', 'Old', '',          '{\"all\":true,\"apps\":[]}', 'h')"
            .into(),
        vec![],
    )
    .await
    .unwrap();
    drop(old);
    let db = SqliteSystemDb::open(Some(&path)).unwrap();
    assert_eq!(AgentStore::list(&db).await.unwrap()[0].id.0, "old");
    assert_eq!(db.token_hashes().await.unwrap(), [(AgentId("old".into()), "h".to_owned())]);
    assert_eq!(db.members().await.unwrap()[0].state, MemberState::Active);
    drop(db);
    let _ = std::fs::remove_dir_all(dir);
}

/// A database written when the host launched agents itself: the launch columns hold values and the `threads`
/// table has rows. It still opens, the contact reads back, and an update leaves the old columns as they were.
#[tokio::test]
async fn a_row_from_when_the_host_launched_agents_still_reads_and_keeps_its_old_columns() {
    let db = SqliteSystemDb::open(None).unwrap();
    db.db
        .exec(
            "INSERT INTO agents(id, name, role, command, args, env, grants, approval) VALUES('old', 'Old', 'r', \
             'claude-agent-acp', '[\"--flag\"]', '{\"KEY\":\"v\"}', '{\"all\":true,\"apps\":[]}', 'allow_all')"
                .into(),
            vec![],
        )
        .await
        .unwrap();
    db.db
        .exec(
            "INSERT INTO threads(id, agent_id, messages, updated_at) VALUES('t', 'old', '[]', 1)".into(),
            vec![],
        )
        .await
        .unwrap();
    let mut old = AgentStore::list(&db).await.unwrap().remove(0);
    assert_eq!((old.id.0.as_str(), old.name.as_str(), old.grants.all), ("old", "Old", true));
    old.role = "new role".into();
    assert!(AgentStore::update(&db, &old).await.unwrap());
    let kept =
        db.db.query("SELECT role, command, args, env, approval FROM agents".into(), vec![]).await.unwrap();
    assert_eq!(
        kept[0],
        serde_json::json!({"role": "new role", "command": "claude-agent-acp", "args": "[\"--flag\"]",
            "env": "{\"KEY\":\"v\"}", "approval": "allow_all"})
    );
}
