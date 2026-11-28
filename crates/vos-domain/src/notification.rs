use crate::{AppId, MemberId};
use serde::{Deserialize, Serialize};

/// What an app tells the person (`app.notify`): every connected client gets it, or with `to` only the clients
/// on that member's paired devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    pub app: AppId,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    /// The member it is for, `None` for everyone. An agent, a deactivated person, or an id that is no member
    /// has no client that gets it.
    #[serde(default)]
    pub to: Option<MemberId>,
}
