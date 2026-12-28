use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::transport::TransportConfig;

pub type ProfileId = Uuid;

/// Connection profile — protocol-specific options live in [`TransportConfig`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub schema_version: u32,
    pub id: ProfileId,
    pub name: String,
    pub group_id: Option<Uuid>,
    pub transport: TransportConfig,
    #[serde(default)]
    pub behavior_on_session_end: BehaviorOnSessionEnd,
}

impl Profile {
    pub fn new(name: impl Into<String>, transport: TransportConfig) -> Self {
        Self {
            schema_version: 1,
            id: Uuid::new_v4(),
            name: name.into(),
            group_id: None,
            transport,
            behavior_on_session_end: BehaviorOnSessionEnd::Keep,
        }
    }

    pub fn transport_kind(&self) -> TransportKind {
        self.transport.kind()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BehaviorOnSessionEnd {
    Auto,
    #[default]
    Keep,
    Reconnect,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileGroup {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<Uuid>,
    #[serde(default)]
    pub default_profile_id: Option<ProfileId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportKind {
    Ssh,
    Serial,
    LocalShell,
}
