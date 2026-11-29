//! The system database's people (`members`) and the agents apps provide (`provided_agents`), behind the
//! `MemberStore` port. The host's agent contacts are members too; they stay in `agents`.
//!
//! The file is shared between the running host and the `vos pair` CLI: making the owner is one transaction,
//! so two processes starting at once make one owner.

use crate::devices::{sql_ms, SqliteSystemDb};
use async_trait::async_trait;
use serde_json::{json, Value};
use vos_application::{
    ports::{MemberStore, PortResult},
    PortError,
};
use vos_domain::{AppId, Member, MemberId, MemberKind, MemberState};

/// The people (`members`, one row per user member: the owner is the one with `owner = 1`), the agents apps
/// provide (`provided_agents`, `id` is the member id `<app>:<id>`), and the member each session and each
/// pairing code signs in as. A session or code from before members has `''`: the owner takes them
/// (`ensure_owner`).
pub(crate) const MEMBERS: &str = "
CREATE TABLE members(
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    avatar     TEXT,
    role       TEXT NOT NULL DEFAULT '',
    state      TEXT NOT NULL DEFAULT 'active',
    owner      INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE TABLE provided_agents(
    id         TEXT PRIMARY KEY,
    app        TEXT NOT NULL,
    name       TEXT NOT NULL,
    avatar     TEXT,
    role       TEXT NOT NULL DEFAULT '',
    state      TEXT NOT NULL DEFAULT 'active',
    created_at INTEGER NOT NULL
);
CREATE INDEX provided_agents_app ON provided_agents(app);
ALTER TABLE sessions ADD COLUMN member_id TEXT NOT NULL DEFAULT '';
ALTER TABLE pairing_codes ADD COLUMN member_id TEXT NOT NULL DEFAULT '';";

const USER_COLUMNS: &str = "id, name, avatar, role, state, owner, created_at";
const AGENT_COLUMNS: &str = "id, app, name, avatar, role, state, created_at";

fn state_word(state: MemberState) -> &'static str {
    match state {
        MemberState::Active => "active",
        MemberState::Deactivated => "deactivated",
    }
}

fn to_member(row: &Value, kind: MemberKind) -> Option<Member> {
    Some(Member {
        id: MemberId(row["id"].as_str()?.to_owned()),
        kind,
        name: row["name"].as_str()?.to_owned(),
        avatar: row["avatar"].as_str().map(str::to_owned),
        role: row["role"].as_str()?.to_owned(),
        state: match row["state"].as_str()? {
            "deactivated" => MemberState::Deactivated,
            _ => MemberState::Active,
        },
        owner: kind == MemberKind::User && row["owner"].as_i64() == Some(1),
        created_at: row["created_at"].as_u64()?,
        // an agent's row names the app that provides it
        provider: match kind {
            MemberKind::User => None,
            MemberKind::Agent => Some(AppId::parse(row["app"].as_str()?).ok()?),
        },
    })
}

fn optional(text: Option<&String>) -> Value {
    text.map_or(Value::Null, |t| json!(t))
}

#[async_trait]
impl MemberStore for SqliteSystemDb {
    async fn users(&self) -> PortResult<Vec<Member>> {
        let rows = self
            .db
            .query(format!("SELECT {USER_COLUMNS} FROM members ORDER BY created_at, rowid"), vec![])
            .await?;
        rows.iter()
            .map(|r| {
                to_member(r, MemberKind::User)
                    .ok_or_else(|| PortError::Internal("malformed member row".into()))
            })
            .collect()
    }

    async fn insert_user(&self, m: &Member) -> PortResult<bool> {
        let done = self
            .db
            .exec(
                format!("INSERT OR IGNORE INTO members({USER_COLUMNS}) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)"),
                vec![
                    json!(m.id.0),
                    json!(m.name),
                    optional(m.avatar.as_ref()),
                    json!(m.role),
                    json!(state_word(m.state)),
                    json!(i64::from(m.owner)),
                    sql_ms(m.created_at),
                ],
            )
            .await?;
        Ok(done.changes == 1)
    }

    async fn update_user(&self, m: &Member) -> PortResult<bool> {
        let done = self
            .db
            .exec(
                "UPDATE members SET name = ?2, avatar = ?3, role = ?4, state = ?5 WHERE id = ?1".into(),
                vec![
                    json!(m.id.0),
                    json!(m.name),
                    optional(m.avatar.as_ref()),
                    json!(m.role),
                    json!(state_word(m.state)),
                ],
            )
            .await?;
        Ok(done.changes == 1)
    }

    async fn ensure_owner(&self, owner: &Member) -> PortResult<Member> {
        // one transaction: the owner is made only on a host with no person, and the devices and codes from
        // before members (member `''`) become the owner's
        let the_owner = "COALESCE((SELECT id FROM members WHERE owner = 1), member_id)";
        self.db
            .transaction(vec![
                (
                    "INSERT INTO members(id, name, avatar, role, state, owner, created_at) \
                     SELECT ?1, ?2, ?3, ?4, 'active', 1, ?5 WHERE NOT EXISTS (SELECT 1 FROM members)"
                        .into(),
                    vec![
                        json!(owner.id.0),
                        json!(owner.name),
                        optional(owner.avatar.as_ref()),
                        json!(owner.role),
                        sql_ms(owner.created_at),
                    ],
                ),
                (format!("UPDATE sessions SET member_id = {the_owner} WHERE member_id = ''"), vec![]),
                (format!("UPDATE pairing_codes SET member_id = {the_owner} WHERE member_id = ''"), vec![]),
            ])
            .await?;
        self.users()
            .await?
            .into_iter()
            .find(|m| m.owner)
            .ok_or_else(|| PortError::Internal("the system database has people but no owner".into()))
    }

    async fn provided_agents(&self) -> PortResult<Vec<Member>> {
        let rows = self
            .db
            .query(
                format!("SELECT {AGENT_COLUMNS} FROM provided_agents ORDER BY app, created_at, id"),
                vec![],
            )
            .await?;
        // a row that no longer parses is skipped, not fatal
        Ok(rows.iter().filter_map(|r| to_member(r, MemberKind::Agent)).collect())
    }

    async fn provide_agents(&self, app: &AppId, agents: &[Member]) -> PortResult<()> {
        // a merge, never a delete: what another call stored meanwhile stays, deactivated when not given here
        let mut statements = vec![(
            "UPDATE provided_agents SET state = 'deactivated' WHERE app = ?1".to_owned(),
            vec![json!(app.as_str())],
        )];
        for m in agents {
            statements.push((
                format!(
                    "INSERT INTO provided_agents({AGENT_COLUMNS}) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                     ON CONFLICT(id) DO UPDATE SET name = excluded.name, avatar = excluded.avatar, \
                     role = excluded.role, state = excluded.state"
                ),
                vec![
                    json!(m.id.0),
                    json!(app.as_str()),
                    json!(m.name),
                    optional(m.avatar.as_ref()),
                    json!(m.role),
                    json!(state_word(m.state)),
                    sql_ms(m.created_at),
                ],
            ));
        }
        self.db.transaction(statements).await?;
        Ok(())
    }
}
