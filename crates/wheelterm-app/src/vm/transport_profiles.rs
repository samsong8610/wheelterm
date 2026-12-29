//! Serial and Local Shell profile drafts + CRUD on [`ProfileEditorService`].

use async_trait::async_trait;
use uuid::Uuid;
use wheelterm_core::{
    CoreError, CoreResult, FlowControl, LocalShellTransportConfig, NewlineConversion, Parity,
    Profile, ProfileGroup, ProfileId, SerialTransportConfig, StopBits, TransportConfig,
};
use wheelterm_storage::{sanitize_transport_for_storage, ProfileStore, SecretStore};

use super::profile_editor::ProfileEditorService;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialProfileDraft {
    pub name: String,
    pub group_id: Option<Uuid>,
    pub port_name: String,
    pub baud_rate: u32,
    pub data_bits: u8,
    pub stop_bits: StopBits,
    pub parity: Parity,
    pub flow_control: FlowControl,
    pub encoding: String,
    pub hex_mode: bool,
    pub newline_conversion: NewlineConversion,
    pub dtr: Option<bool>,
    pub rts: Option<bool>,
}

impl Default for SerialProfileDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            group_id: None,
            port_name: String::new(),
            baud_rate: 115_200,
            data_bits: 8,
            stop_bits: StopBits::One,
            parity: Parity::None,
            flow_control: FlowControl::None,
            encoding: "utf-8".into(),
            hex_mode: false,
            newline_conversion: NewlineConversion::None,
            dtr: None,
            rts: None,
        }
    }
}

impl SerialProfileDraft {
    pub fn validate(&self) -> CoreResult<()> {
        if self.name.trim().is_empty() {
            return Err(CoreError::InvalidProfile("name required".into()));
        }
        if self.port_name.trim().is_empty() {
            return Err(CoreError::InvalidProfile("port_name required".into()));
        }
        if self.baud_rate == 0 {
            return Err(CoreError::InvalidProfile("baud_rate must be > 0".into()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalShellProfileDraft {
    pub name: String,
    pub group_id: Option<Uuid>,
    pub shell: Option<String>,
    pub args: Vec<String>,
    pub cwd: Option<String>,
}

impl LocalShellProfileDraft {
    pub fn validate(&self) -> CoreResult<()> {
        if self.name.trim().is_empty() {
            return Err(CoreError::InvalidProfile("name required".into()));
        }
        Ok(())
    }
}

impl<P: ProfileStore, S: SecretStore> ProfileEditorService<P, S> {
    pub async fn save_serial_profile(
        &self,
        existing_id: Option<ProfileId>,
        draft: &SerialProfileDraft,
    ) -> CoreResult<Profile> {
        draft.validate()?;
        let mut profile = match existing_id {
            Some(id) => self
                .profiles
                .load_profiles()
                .await?
                .into_iter()
                .find(|p| p.id == id)
                .ok_or_else(|| CoreError::InvalidProfile("profile not found".into()))?,
            None => Profile::new(
                draft.name.clone(),
                TransportConfig::Serial(SerialTransportConfig::default()),
            ),
        };
        profile.name = draft.name.clone();
        profile.group_id = draft.group_id;
        profile.transport = TransportConfig::Serial(SerialTransportConfig {
            port_name: draft.port_name.clone(),
            baud_rate: draft.baud_rate,
            data_bits: draft.data_bits,
            stop_bits: draft.stop_bits,
            parity: draft.parity,
            flow_control: draft.flow_control,
            encoding: draft.encoding.clone(),
            hex_mode: draft.hex_mode,
            newline_conversion: draft.newline_conversion,
            dtr: draft.dtr,
            rts: draft.rts,
        });
        sanitize_transport_for_storage(&profile.transport)?;
        self.profiles.save_profile(&profile).await?;
        Ok(profile)
    }

    pub async fn save_local_shell_profile(
        &self,
        existing_id: Option<ProfileId>,
        draft: &LocalShellProfileDraft,
    ) -> CoreResult<Profile> {
        draft.validate()?;
        let mut profile = match existing_id {
            Some(id) => self
                .profiles
                .load_profiles()
                .await?
                .into_iter()
                .find(|p| p.id == id)
                .ok_or_else(|| CoreError::InvalidProfile("profile not found".into()))?,
            None => Profile::new(
                draft.name.clone(),
                TransportConfig::LocalShell(LocalShellTransportConfig::default()),
            ),
        };
        profile.name = draft.name.clone();
        profile.group_id = draft.group_id;
        profile.transport = TransportConfig::LocalShell(LocalShellTransportConfig {
            shell: draft.shell.clone(),
            args: draft.args.clone(),
            cwd: draft.cwd.clone(),
            env: Default::default(),
        });
        sanitize_transport_for_storage(&profile.transport)?;
        self.profiles.save_profile(&profile).await?;
        Ok(profile)
    }
}

pub fn serial_draft_from_profile(profile: &Profile) -> CoreResult<SerialProfileDraft> {
    let TransportConfig::Serial(serial) = &profile.transport else {
        return Err(CoreError::InvalidProfile("not a serial profile".into()));
    };
    Ok(SerialProfileDraft {
        name: profile.name.clone(),
        group_id: profile.group_id,
        port_name: serial.port_name.clone(),
        baud_rate: serial.baud_rate,
        data_bits: serial.data_bits,
        stop_bits: serial.stop_bits,
        parity: serial.parity,
        flow_control: serial.flow_control,
        encoding: serial.encoding.clone(),
        hex_mode: serial.hex_mode,
        newline_conversion: serial.newline_conversion,
        dtr: serial.dtr,
        rts: serial.rts,
    })
}

pub fn local_shell_draft_from_profile(profile: &Profile) -> CoreResult<LocalShellProfileDraft> {
    let TransportConfig::LocalShell(cfg) = &profile.transport else {
        return Err(CoreError::InvalidProfile(
            "not a local shell profile".into(),
        ));
    };
    Ok(LocalShellProfileDraft {
        name: profile.name.clone(),
        group_id: profile.group_id,
        shell: cfg.shell.clone(),
        args: cfg.args.clone(),
        cwd: cfg.cwd.clone(),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::vm::profile_editor::MemorySecretStore;
    use wheelterm_storage::InMemoryStores;

    struct WritableMemory {
        inner: Mutex<InMemoryStores>,
    }

    impl Default for WritableMemory {
        fn default() -> Self {
            Self {
                inner: Mutex::new(InMemoryStores::default()),
            }
        }
    }

    #[async_trait]
    impl ProfileStore for WritableMemory {
        async fn load_profiles(&self) -> CoreResult<Vec<Profile>> {
            Ok(self.inner.lock().unwrap().profiles.clone())
        }

        async fn save_profile(&self, profile: &Profile) -> CoreResult<()> {
            let mut guard = self.inner.lock().unwrap();
            if let Some(pos) = guard.profiles.iter().position(|p| p.id == profile.id) {
                guard.profiles[pos] = profile.clone();
            } else {
                guard.profiles.push(profile.clone());
            }
            Ok(())
        }

        async fn delete_profile(&self, id: ProfileId) -> CoreResult<()> {
            self.inner.lock().unwrap().profiles.retain(|p| p.id != id);
            Ok(())
        }

        async fn load_groups(&self) -> CoreResult<Vec<ProfileGroup>> {
            Ok(self.inner.lock().unwrap().groups.clone())
        }

        async fn save_group(&self, group: &ProfileGroup) -> CoreResult<()> {
            self.inner.lock().unwrap().groups.push(group.clone());
            Ok(())
        }
    }

    #[tokio::test]
    async fn serial_profile_crud_roundtrip() {
        let svc =
            ProfileEditorService::new(WritableMemory::default(), MemorySecretStore::default());
        let draft = SerialProfileDraft {
            name: "usb".into(),
            port_name: "/dev/ttyUSB0".into(),
            baud_rate: 115_200,
            data_bits: 8,
            stop_bits: StopBits::One,
            encoding: "utf-8".into(),
            ..Default::default()
        };
        let profile = svc.save_serial_profile(None, &draft).await.unwrap();
        let loaded = serial_draft_from_profile(&profile).unwrap();
        assert_eq!(loaded.port_name, "/dev/ttyUSB0");
    }

    #[tokio::test]
    async fn local_shell_profile_crud_roundtrip() {
        let svc =
            ProfileEditorService::new(WritableMemory::default(), MemorySecretStore::default());
        let draft = LocalShellProfileDraft {
            name: "local".into(),
            shell: Some("/bin/sh".into()),
            ..Default::default()
        };
        let profile = svc.save_local_shell_profile(None, &draft).await.unwrap();
        let loaded = local_shell_draft_from_profile(&profile).unwrap();
        assert_eq!(loaded.shell.as_deref(), Some("/bin/sh"));
    }
}
