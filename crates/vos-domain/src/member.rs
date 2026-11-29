//! Members: the people and agents of this host, in one directory.
//!
//! A member is a user (a person who signs in with a pairing code) or an agent (one of the host's agent
//! contacts, or an agent an app provides). Its `id` never changes: an app stores an author or an assignee as
//! this id, never as a copied name, so a name can change and history still says who. A member is never
//! removed: one who leaves is deactivated, and stays in the directory so that what they did keeps its name.

use crate::{Actor, ActorKind, AppId, DomainError};
use serde::{Deserialize, Serialize};

/// The stable, opaque id of a member: a user's is random, a host agent contact's is its agent id, an agent an
/// app provides is `<app>:<id>`. Not a secret.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MemberId(pub String);

impl std::fmt::Display for MemberId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether a member is a person or an agent: the same words as [`ActorKind`] (`ctx.actor.kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    User,
    Agent,
}

/// Whether a member may act. A deactivated user cannot pair a device and has no session; a deactivated agent is
/// a contact the host removed (its token and grants are gone) or one its app no longer provides. They stay in the
/// directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum MemberState {
    Active,
    Deactivated,
}

/// One member of the directory. Times are unix milliseconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: MemberId,
    pub kind: MemberKind,
    pub name: String,
    /// An icon name or a colour, as an agent contact's, or a picture: a PNG, JPEG or WebP image as a
    /// `data:image/...;base64,` URL.
    pub avatar: Option<String>,
    /// What they do here, in their own words.
    pub role: String,
    pub state: MemberState,
    /// The person who set the host up: the one who may invite and deactivate people. Always `false` for an
    /// agent.
    pub owner: bool,
    pub created_at: u64,
    /// The app that provides this agent; `None` for a person and for the host's agent contacts.
    pub provider: Option<AppId>,
}

/// The longest name a member or an agent contact may have, in characters.
pub const MAX_NAME_CHARS: usize = 60;
/// The longest role, in characters.
pub const MAX_ROLE_CHARS: usize = 200;
/// The longest avatar that is an icon name or a colour, in characters.
pub const MAX_AVATAR_CHARS: usize = 64;
/// The longest avatar that is a picture (a `data:` URL), in characters: the Agents app's limit for its agents'
/// pictures. A 256-pixel square is a few tens of thousands.
pub const MAX_PICTURE_CHARS: usize = 200_000;
/// The pictures an avatar may be: what a browser shows in an `img`, and never SVG (a picture that can hold a
/// script).
const PICTURE_PREFIXES: [&str; 3] =
    ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,"];

/// What is wrong with an avatar, in words a person reads; `None` when nothing is. It is an icon name or a colour
/// of at most [`MAX_AVATAR_CHARS`], or a picture: a PNG, JPEG or WebP `data:` URL in base64 of at most
/// [`MAX_PICTURE_CHARS`].
#[must_use]
pub fn avatar_problem(avatar: &str) -> Option<String> {
    if !avatar.starts_with("data:") {
        return (avatar.chars().count() > MAX_AVATAR_CHARS).then(|| {
            format!("avatar must be at most {MAX_AVATAR_CHARS} characters (an icon name or a colour), or a picture")
        });
    }
    if avatar.len() > MAX_PICTURE_CHARS {
        return Some(format!(
            "the picture must be at most {MAX_PICTURE_CHARS} characters: choose a smaller one"
        ));
    }
    let base64 = PICTURE_PREFIXES.iter().find_map(|prefix| avatar.strip_prefix(prefix));
    let valid = base64.is_some_and(|data| {
        let body = data.trim_end_matches('=');
        !body.is_empty()
            && data.len() - body.len() <= 2
            && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
    });
    (!valid).then(|| "the picture must be a PNG, JPEG or WebP image, as a base64 `data:` URL".to_owned())
}

/// What is wrong with a profile (a name, a role and an avatar), in words a person reads; `None` when nothing
/// is. Members and agent contacts share these limits.
#[must_use]
pub fn profile_problem(name: &str, role: &str, avatar: Option<&str>) -> Option<String> {
    if name.trim().is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Some(format!("name must be 1-{MAX_NAME_CHARS} characters"));
    }
    if role.chars().count() > MAX_ROLE_CHARS {
        return Some(format!("role must be at most {MAX_ROLE_CHARS} characters"));
    }
    avatar.and_then(avatar_problem)
}

impl Member {
    /// A new, active user who is not the owner.
    #[must_use]
    pub fn user(id: MemberId, name: &str, created_at: u64) -> Self {
        Self {
            id,
            kind: MemberKind::User,
            name: name.trim().to_owned(),
            avatar: None,
            role: String::new(),
            state: MemberState::Active,
            owner: false,
            created_at,
            provider: None,
        }
    }

    /// What the host checks before storing a member.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.0.is_empty() {
            return Err(DomainError::InvalidMember("id must not be empty".into()));
        }
        if self.owner && self.kind != MemberKind::User {
            return Err(DomainError::InvalidMember("only a person can be the owner".into()));
        }
        match profile_problem(&self.name, &self.role, self.avatar.as_deref()) {
            Some(why) => Err(DomainError::InvalidMember(why)),
            None => Ok(()),
        }
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.state == MemberState::Active
    }

    /// Who this member is when they act: `ctx.actor` of the calls they make.
    #[must_use]
    pub fn actor(&self) -> Actor {
        let kind = match self.kind {
            MemberKind::User => ActorKind::User,
            MemberKind::Agent => ActorKind::Agent,
        };
        Actor { kind, id: self.id.0.clone(), name: self.name.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ada() -> Member {
        Member::user(MemberId("7f3a".into()), "  Ada ", 5)
    }

    #[test]
    fn a_new_user_is_active_and_not_the_owner() {
        let m = ada();
        assert_eq!(
            (m.name.as_str(), m.kind, m.state, m.owner),
            ("Ada", MemberKind::User, MemberState::Active, false)
        );
        assert!(m.is_active());
        assert!(m.validate().is_ok());
    }

    #[test]
    fn a_member_acts_under_its_id_and_name() {
        let actor = ada().actor();
        assert_eq!((actor.kind, actor.id.as_str(), actor.name.as_str()), (ActorKind::User, "7f3a", "Ada"));
        let mut agent = ada();
        agent.kind = MemberKind::Agent;
        assert_eq!(agent.actor().kind, ActorKind::Agent);
    }

    #[test]
    fn profiles_have_the_agent_contacts_limits() {
        let mut m = ada();
        m.name = " ".into();
        assert!(m.validate().is_err());
        m.name = "x".repeat(MAX_NAME_CHARS);
        assert!(m.validate().is_ok());
        m.name = "x".repeat(MAX_NAME_CHARS + 1);
        assert!(m.validate().is_err());
        let mut m = ada();
        m.role = "r".repeat(MAX_ROLE_CHARS + 1);
        assert!(matches!(m.validate(), Err(DomainError::InvalidMember(why)) if why.contains("role")));
        let mut m = ada();
        m.avatar = Some("a".repeat(MAX_AVATAR_CHARS + 1));
        assert!(m.validate().is_err());
    }

    #[test]
    fn an_avatar_is_an_icon_a_colour_or_a_picture() {
        let with = |avatar: String| Member { avatar: Some(avatar), ..ada() };
        assert!(with("rocket".into()).validate().is_ok());
        assert!(with("#ff8800".into()).validate().is_ok());
        for prefix in PICTURE_PREFIXES {
            assert!(with(format!("{prefix}iVBORw0KGgo=")).validate().is_ok(), "{prefix}");
        }
        let longest = "data:image/png;base64,".len();
        assert!(with(format!("data:image/png;base64,{}", "A".repeat(MAX_PICTURE_CHARS - longest)))
            .validate()
            .is_ok());
        let too_big = with(format!("data:image/png;base64,{}", "A".repeat(MAX_PICTURE_CHARS)));
        assert!(
            matches!(too_big.validate(), Err(DomainError::InvalidMember(why)) if why.contains("smaller"))
        );
        for refused in [
            "data:image/svg+xml;base64,PHN2Zz4=",
            "data:image/png;base64,",
            "data:image/png;base64,not base64!",
            "data:image/png;base64,AAAA===",
            "data:text/html,<script>",
        ] {
            assert!(
                matches!(with(refused.into()).validate(), Err(DomainError::InvalidMember(why)) if why.contains("PNG")),
                "{refused}"
            );
        }
    }

    #[test]
    fn only_a_person_can_be_the_owner_and_an_id_is_required() {
        let mut m = ada();
        m.owner = true;
        assert!(m.validate().is_ok());
        m.kind = MemberKind::Agent;
        assert!(m.validate().is_err());
        let mut m = ada();
        m.id = MemberId(String::new());
        assert!(m.validate().is_err());
    }

    #[test]
    fn kind_and_state_have_the_actor_words_on_the_wire() {
        assert_eq!(serde_json::to_value(MemberKind::User).unwrap(), "user");
        assert_eq!(serde_json::to_value(MemberKind::Agent).unwrap(), ActorKind::Agent.as_str());
        assert_eq!(serde_json::to_value(MemberState::Deactivated).unwrap(), "deactivated");
        assert_eq!(serde_json::to_value(MemberId("x".into())).unwrap(), "x");
    }
}
