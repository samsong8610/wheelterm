//! Unified Profile create/edit form state (SSH / Serial / Local Shell).

use uuid::Uuid;
use wheelterm_core::{CoreError, CoreResult, ProfileId, TransportConfig};
use wheelterm_transport_ssh::parse_proxy_jump_spec;

use super::profile_editor::{SshAuthMethod, SshProfileDraft};
use super::transport_profiles::{LocalShellProfileDraft, SerialProfileDraft};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProfileProtocol {
    #[default]
    Ssh,
    Serial,
    LocalShell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileFormIntent {
    Create { protocol: ProfileProtocol },
    Edit(ProfileId),
}

#[derive(Debug, Clone, Default)]
pub struct UnifiedProfileFormFields {
    pub name: String,
    pub group_name: String,
    pub protocol: ProfileProtocol,
    // SSH
    pub host: String,
    pub port: String,
    pub username: String,
    pub auth_method: SshAuthMethod,
    pub password: String,
    pub private_key_path: String,
    pub key_passphrase: String,
    pub proxy_jump: String,
    // Serial
    pub serial_port: String,
    pub baud_rate: String,
    // Local shell
    pub shell_path: String,
    pub working_dir: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldErrors {
    pub name: Option<String>,
    pub host: Option<String>,
    pub port: Option<String>,
    pub username: Option<String>,
    pub serial_port: Option<String>,
    pub baud_rate: Option<String>,
    pub general: Option<String>,
}

impl FieldErrors {
    pub fn has_any(&self) -> bool {
        self.name.is_some()
            || self.host.is_some()
            || self.port.is_some()
            || self.username.is_some()
            || self.serial_port.is_some()
            || self.baud_rate.is_some()
            || self.general.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct UnifiedProfileFormState {
    pub intent: ProfileFormIntent,
    pub fields: UnifiedProfileFormFields,
    pub errors: FieldErrors,
    pub visible: bool,
}

impl UnifiedProfileFormState {
    pub fn open_create(protocol: ProfileProtocol) -> Self {
        let default_name = if protocol == ProfileProtocol::LocalShell {
            "Local Shell".into()
        } else {
            String::new()
        };
        let fields = UnifiedProfileFormFields {
            protocol,
            name: default_name,
            port: "22".into(),
            baud_rate: "115200".into(),
            ..Default::default()
        };
        Self {
            intent: ProfileFormIntent::Create { protocol },
            fields,
            errors: FieldErrors::default(),
            visible: true,
        }
    }

    pub fn open_edit(protocol: ProfileProtocol, id: ProfileId) -> Self {
        let fields = UnifiedProfileFormFields {
            protocol,
            ..Default::default()
        };
        Self {
            intent: ProfileFormIntent::Edit(id),
            fields,
            errors: FieldErrors::default(),
            visible: true,
        }
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.errors = FieldErrors::default();
    }

    pub fn set_protocol(&mut self, protocol: ProfileProtocol) {
        if matches!(self.intent, ProfileFormIntent::Edit(_)) {
            return;
        }
        self.fields.protocol = protocol;
    }

    pub fn validate(&mut self) -> bool {
        self.errors = FieldErrors::default();
        if self.fields.name.trim().is_empty() {
            self.errors.name = Some("Name is required".into());
        }
        match self.fields.protocol {
            ProfileProtocol::Ssh => {
                if self.fields.host.trim().is_empty() {
                    self.errors.host = Some("Host is required".into());
                }
                if self.fields.username.trim().is_empty() {
                    self.errors.username = Some("Username is required".into());
                }
                match self.fields.port.trim().parse::<u16>() {
                    Ok(0) => self.errors.port = Some("Port must be 1–65535".into()),
                    Err(_) => self.errors.port = Some("Invalid port".into()),
                    Ok(_) => {}
                }
            }
            ProfileProtocol::Serial => {
                if self.fields.serial_port.trim().is_empty() {
                    self.errors.serial_port = Some("Serial port path is required".into());
                }
                match self.fields.baud_rate.trim().parse::<u32>() {
                    Ok(0) => self.errors.baud_rate = Some("Baud rate must be > 0".into()),
                    Err(_) => self.errors.baud_rate = Some("Invalid baud rate".into()),
                    Ok(_) => {}
                }
            }
            ProfileProtocol::LocalShell => {}
        }
        !self.errors.has_any()
    }

    pub fn to_ssh_draft(&self, group_id: Option<Uuid>) -> CoreResult<SshProfileDraft> {
        let port: u16 = self
            .fields
            .port
            .trim()
            .parse()
            .map_err(|_| CoreError::InvalidProfile("invalid port".into()))?;
        let draft = SshProfileDraft {
            name: self.fields.name.clone(),
            group_id,
            host: self.fields.host.clone(),
            port,
            username: self.fields.username.clone(),
            auth_method: self.fields.auth_method,
            password: if self.fields.password.is_empty() {
                None
            } else {
                Some(self.fields.password.clone())
            },
            private_key_path: if self.fields.private_key_path.is_empty() {
                None
            } else {
                Some(self.fields.private_key_path.clone())
            },
            key_passphrase: if self.fields.key_passphrase.is_empty() {
                None
            } else {
                Some(self.fields.key_passphrase.clone())
            },
            agent_forwarding: false,
            use_ssh_agent: self.fields.auth_method == SshAuthMethod::SshAgent,
            proxy_jump: parse_proxy_jump_spec(&self.fields.proxy_jump),
        };
        draft.validate()?;
        Ok(draft)
    }

    pub fn to_serial_draft(&self, group_id: Option<Uuid>) -> CoreResult<SerialProfileDraft> {
        let baud: u32 = self
            .fields
            .baud_rate
            .trim()
            .parse()
            .map_err(|_| CoreError::InvalidProfile("invalid baud".into()))?;
        let draft = SerialProfileDraft {
            name: self.fields.name.clone(),
            group_id,
            port_name: self.fields.serial_port.clone(),
            baud_rate: baud,
            data_bits: 8,
            encoding: "utf-8".into(),
            ..SerialProfileDraft::default()
        };
        draft.validate()?;
        Ok(draft)
    }

    pub fn to_local_shell_draft(
        &self,
        group_id: Option<Uuid>,
    ) -> CoreResult<LocalShellProfileDraft> {
        let draft = LocalShellProfileDraft {
            name: self.fields.name.clone(),
            group_id,
            shell: if self.fields.shell_path.trim().is_empty() {
                None
            } else {
                Some(self.fields.shell_path.clone())
            },
            cwd: if self.fields.working_dir.trim().is_empty() {
                None
            } else {
                Some(self.fields.working_dir.clone())
            },
            args: Vec::new(),
        };
        draft.validate()?;
        Ok(draft)
    }

    pub fn load_from_ssh(&mut self, draft: SshProfileDraft, group_label: &str) {
        self.fields.name = draft.name;
        self.fields.group_name = group_label.to_string();
        self.fields.protocol = ProfileProtocol::Ssh;
        self.fields.host = draft.host;
        self.fields.port = draft.port.to_string();
        self.fields.username = draft.username;
        self.fields.auth_method = draft.auth_method;
        self.fields.proxy_jump = draft
            .proxy_jump
            .iter()
            .map(|h| {
                if let Some(u) = &h.username {
                    format!("{u}@{}:{}", h.host, h.port)
                } else {
                    format!("{}:{}", h.host, h.port)
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        self.fields.password.clear();
        self.fields.private_key_path = draft.private_key_path.unwrap_or_default();
        self.fields.key_passphrase.clear();
    }

    pub fn load_from_serial(&mut self, draft: SerialProfileDraft, group_label: &str) {
        self.fields.name = draft.name;
        self.fields.group_name = group_label.to_string();
        self.fields.protocol = ProfileProtocol::Serial;
        self.fields.serial_port = draft.port_name;
        self.fields.baud_rate = draft.baud_rate.to_string();
    }

    pub fn load_from_local_shell(&mut self, draft: LocalShellProfileDraft, group_label: &str) {
        self.fields.name = draft.name;
        self.fields.group_name = group_label.to_string();
        self.fields.protocol = ProfileProtocol::LocalShell;
        self.fields.shell_path = draft.shell.unwrap_or_default();
        self.fields.working_dir = draft.cwd.unwrap_or_default();
    }

    pub fn protocol_from_transport(transport: &TransportConfig) -> ProfileProtocol {
        match transport {
            TransportConfig::Ssh(_) => ProfileProtocol::Ssh,
            TransportConfig::Serial(_) => ProfileProtocol::Serial,
            TransportConfig::LocalShell(_) => ProfileProtocol::LocalShell,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeleteProfileConfirm {
    pub profile_id: ProfileId,
    pub profile_name: String,
    pub visible: bool,
}

impl DeleteProfileConfirm {
    pub fn open(id: ProfileId, name: impl Into<String>) -> Self {
        Self {
            profile_id: id,
            profile_name: name.into(),
            visible: true,
        }
    }

    pub fn close(&mut self) {
        self.visible = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_validation_requires_host() {
        let mut form = UnifiedProfileFormState::open_create(ProfileProtocol::Ssh);
        form.fields.name = "x".into();
        form.fields.username = "u".into();
        form.fields.port = "22".into();
        assert!(!form.validate());
        assert!(form.errors.host.is_some());
    }

    #[test]
    fn serial_invalid_baud() {
        let mut form = UnifiedProfileFormState::open_create(ProfileProtocol::Serial);
        form.fields.name = "com".into();
        form.fields.serial_port = "COM3".into();
        form.fields.baud_rate = "abc".into();
        assert!(!form.validate());
        assert!(form.errors.baud_rate.is_some());
    }

    #[test]
    fn local_shell_create_prefills_default_name() {
        let form = UnifiedProfileFormState::open_create(ProfileProtocol::LocalShell);
        assert_eq!(form.fields.name, "Local Shell");
    }

    #[test]
    fn local_shell_minimal_valid() {
        let mut form = UnifiedProfileFormState::open_create(ProfileProtocol::LocalShell);
        assert!(form.validate());
        let draft = form.to_local_shell_draft(None).unwrap();
        assert!(draft.shell.is_none());
    }

    #[test]
    fn edit_mode_blocks_protocol_switch() {
        let mut form = UnifiedProfileFormState::open_edit(ProfileProtocol::Ssh, Uuid::new_v4());
        form.set_protocol(ProfileProtocol::Serial);
        assert_eq!(form.fields.protocol, ProfileProtocol::Ssh);
    }

    #[test]
    fn ssh_draft_keeps_password_in_memory_only() {
        let mut form = UnifiedProfileFormState::open_create(ProfileProtocol::Ssh);
        form.fields.name = "n".into();
        form.fields.host = "h".into();
        form.fields.username = "u".into();
        form.fields.port = "22".into();
        form.fields.password = "secret".into();
        assert!(form.validate());
        let draft = form.to_ssh_draft(None).unwrap();
        assert_eq!(draft.password.as_deref(), Some("secret"));
    }

    #[test]
    fn delete_confirm_starts_visible() {
        let c = DeleteProfileConfirm::open(Uuid::new_v4(), "prod");
        assert!(c.visible);
        assert_eq!(c.profile_name, "prod");
    }
}
