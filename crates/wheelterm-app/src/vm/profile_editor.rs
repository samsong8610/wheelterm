//! Profile CRUD with secrets strictly in [`SecretStore`].

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use uuid::Uuid;
use wheelterm_core::{
    CoreError, CoreResult, Profile, ProfileGroup, ProfileId, SshProxyHop, SshTransportConfig,
    TransportConfig,
};
use wheelterm_storage::{sanitize_transport_for_storage, ProfileStore, SecretStore};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SshAuthMethod {
    #[default]
    Password,
    PrivateKey,
    SshAgent,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SshProfileDraft {
    pub name: String,
    pub group_id: Option<Uuid>,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_method: SshAuthMethod,
    pub password: Option<String>,
    pub private_key_path: Option<String>,
    pub key_passphrase: Option<String>,
    pub agent_forwarding: bool,
    pub use_ssh_agent: bool,
    pub proxy_jump: Vec<SshProxyHop>,
}

impl SshProfileDraft {
    pub fn validate(&self) -> CoreResult<()> {
        if self.name.trim().is_empty() {
            return Err(CoreError::InvalidProfile("name required".into()));
        }
        if self.host.trim().is_empty() {
            return Err(CoreError::InvalidProfile("host required".into()));
        }
        if self.username.trim().is_empty() {
            return Err(CoreError::InvalidProfile("username required".into()));
        }
        if self.port == 0 {
            return Err(CoreError::InvalidProfile("invalid port".into()));
        }
        Ok(())
    }
}

/// In-memory secret store for tests and offline dev.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    inner: Mutex<HashMap<String, Vec<u8>>>,
}

#[async_trait]
impl SecretStore for MemorySecretStore {
    async fn set_secret(&self, key: &str, value: &[u8]) -> CoreResult<()> {
        self.inner
            .lock()
            .expect("lock")
            .insert(key.to_string(), value.to_vec());
        Ok(())
    }

    async fn get_secret(&self, key: &str) -> CoreResult<Option<Vec<u8>>> {
        Ok(self.inner.lock().expect("lock").get(key).cloned())
    }

    async fn delete_secret(&self, key: &str) -> CoreResult<()> {
        self.inner.lock().expect("lock").remove(key);
        Ok(())
    }
}

pub struct ProfileEditorService<P: ProfileStore, S: SecretStore> {
    pub profiles: P,
    pub secrets: S,
}

impl<P: ProfileStore, S: SecretStore> ProfileEditorService<P, S> {
    pub fn new(profiles: P, secrets: S) -> Self {
        Self { profiles, secrets }
    }

    pub async fn load_tree_source(&self) -> CoreResult<(Vec<ProfileGroup>, Vec<Profile>)> {
        let groups = self.profiles.load_groups().await?;
        let profiles = self.profiles.load_profiles().await?;
        Ok((groups, profiles))
    }

    pub async fn save_ssh_profile(
        &self,
        existing_id: Option<ProfileId>,
        draft: &SshProfileDraft,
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
            None => Profile::new(draft.name.clone(), TransportConfig::Ssh(Default::default())),
        };
        profile.name = draft.name.clone();
        profile.group_id = draft.group_id;

        let mut ssh = SshTransportConfig {
            host: draft.host.clone(),
            port: draft.port,
            username: draft.username.clone(),
            agent_forwarding: draft.agent_forwarding,
            use_ssh_agent: draft.use_ssh_agent,
            proxy_jump: draft.proxy_jump.clone(),
            password: None,
            private_key_passphrase: None,
            ..Default::default()
        };

        match draft.auth_method {
            SshAuthMethod::Password => {
                if let Some(pw) = &draft.password {
                    let ref_id = format!("profile:{}:password", profile.id);
                    self.secrets.set_secret(&ref_id, pw.as_bytes()).await?;
                    ssh.password_secret_ref = Some(ref_id);
                }
                ssh.private_key_path = None;
                ssh.private_key_passphrase_secret_ref = None;
                ssh.use_ssh_agent = false;
            }
            SshAuthMethod::PrivateKey => {
                ssh.private_key_path = draft.private_key_path.clone();
                ssh.password_secret_ref = None;
                ssh.use_ssh_agent = false;
                if let Some(pass) = &draft.key_passphrase {
                    let ref_id = format!("profile:{}:key_passphrase", profile.id);
                    self.secrets.set_secret(&ref_id, pass.as_bytes()).await?;
                    ssh.private_key_passphrase_secret_ref = Some(ref_id);
                }
            }
            SshAuthMethod::SshAgent => {
                ssh.use_ssh_agent = true;
                ssh.password_secret_ref = None;
                ssh.private_key_path = None;
                ssh.private_key_passphrase_secret_ref = None;
            }
        }

        profile.transport = TransportConfig::Ssh(ssh);
        sanitize_transport_for_storage(&profile.transport)?;
        self.profiles.save_profile(&profile).await?;
        Ok(profile)
    }

    pub async fn delete_profile(&self, id: ProfileId) -> CoreResult<()> {
        if let Some(profile) = self
            .profiles
            .load_profiles()
            .await?
            .into_iter()
            .find(|p| p.id == id)
        {
            if let TransportConfig::Ssh(ssh) = &profile.transport {
                if let Some(ref key) = ssh.password_secret_ref {
                    let _ = self.secrets.delete_secret(key).await;
                }
                if let Some(ref key) = ssh.private_key_passphrase_secret_ref {
                    let _ = self.secrets.delete_secret(key).await;
                }
            }
        }
        self.profiles.delete_profile(id).await
    }

    pub async fn resolve_for_connect(&self, profile: &Profile) -> CoreResult<Profile> {
        let mut resolved = profile.clone();
        let TransportConfig::Ssh(ssh) = &mut resolved.transport else {
            return Ok(resolved);
        };
        if let Some(ref key) = ssh.password_secret_ref {
            let bytes = self
                .secrets
                .get_secret(key)
                .await?
                .ok_or_else(|| CoreError::InvalidProfile("missing password secret".into()))?;
            ssh.password = Some(String::from_utf8_lossy(&bytes).into_owned());
        }
        if let Some(ref key) = ssh.private_key_passphrase_secret_ref {
            if let Some(bytes) = self.secrets.get_secret(key).await? {
                ssh.private_key_passphrase = Some(String::from_utf8_lossy(&bytes).into_owned());
            }
        }
        Ok(resolved)
    }
}

pub fn default_ssh_draft() -> SshProfileDraft {
    SshProfileDraft {
        port: 22,
        agent_forwarding: false,
        use_ssh_agent: false,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    async fn password_stored_as_secret_ref_only() {
        let store = WritableMemory::default();
        let secrets = MemorySecretStore::default();
        let svc = ProfileEditorService::new(store, secrets);
        let draft = SshProfileDraft {
            name: "test".into(),
            host: "127.0.0.1".into(),
            port: 22,
            username: "u".into(),
            auth_method: SshAuthMethod::Password,
            password: Some("secret".into()),
            ..default_ssh_draft()
        };
        let profile = svc.save_ssh_profile(None, &draft).await.unwrap();
        let TransportConfig::Ssh(ssh) = &profile.transport else {
            panic!("ssh");
        };
        assert!(ssh.password.is_none());
        assert!(ssh.password_secret_ref.is_some());
        assert!(!ssh.agent_forwarding);
        let resolved = svc.resolve_for_connect(&profile).await.unwrap();
        let TransportConfig::Ssh(ssh2) = &resolved.transport else {
            panic!("ssh");
        };
        assert_eq!(ssh2.password.as_deref(), Some("secret"));
    }

    #[tokio::test]
    async fn proxy_jump_round_trips_in_draft() {
        let store = WritableMemory::default();
        let secrets = MemorySecretStore::default();
        let svc = ProfileEditorService::new(store, secrets);
        let draft = SshProfileDraft {
            name: "jump".into(),
            host: "target".into(),
            username: "u".into(),
            proxy_jump: vec![SshProxyHop {
                host: "bastion".into(),
                port: 2222,
                username: Some("jumpuser".into()),
            }],
            ..default_ssh_draft()
        };
        let profile = svc.save_ssh_profile(None, &draft).await.unwrap();
        let TransportConfig::Ssh(ssh) = &profile.transport else {
            panic!("ssh");
        };
        assert_eq!(ssh.proxy_jump.len(), 1);
        assert_eq!(ssh.proxy_jump[0].port, 2222);
    }

    #[tokio::test]
    async fn agent_auth_default_off_forwarding() {
        let store = WritableMemory::default();
        let secrets = MemorySecretStore::default();
        let svc = ProfileEditorService::new(store, secrets);
        let draft = SshProfileDraft {
            name: "agent".into(),
            host: "h".into(),
            username: "u".into(),
            auth_method: SshAuthMethod::SshAgent,
            ..default_ssh_draft()
        };
        let profile = svc.save_ssh_profile(None, &draft).await.unwrap();
        let TransportConfig::Ssh(ssh) = &profile.transport else {
            panic!("ssh");
        };
        assert!(ssh.use_ssh_agent);
        assert!(!ssh.agent_forwarding);
    }
}
