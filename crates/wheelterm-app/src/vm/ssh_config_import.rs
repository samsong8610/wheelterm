//! `~/.ssh/config` import preview and batch acceptance (M2.4).

use wheelterm_core::{CoreResult, Profile, TransportConfig};
use wheelterm_storage::{sanitize_transport_for_storage, ProfileStore};
use wheelterm_transport_ssh::{ImportWarningSeverity, SshConfigImportEntry, SshConfigImporter};

#[derive(Debug, Clone, Default)]
pub struct SshConfigImportModel {
    pub entries: Vec<SshConfigImportEntry>,
    pub selected: Vec<bool>,
}

impl SshConfigImportModel {
    pub fn load_from_path(path: &std::path::Path) -> CoreResult<Self> {
        let entries = SshConfigImporter::new().load_from_path(path)?;
        let selected = entries.iter().map(|e| e.import_allowed).collect();
        Ok(Self { entries, selected })
    }

    pub fn toggle(&mut self, index: usize) {
        if let Some(flag) = self.selected.get_mut(index) {
            *flag = !*flag;
        }
    }

    pub fn risk_count(&self) -> usize {
        self.entries
            .iter()
            .flat_map(|e| e.warnings.iter())
            .filter(|w| w.severity == ImportWarningSeverity::Risk)
            .count()
    }

    pub async fn accept_selected<P: ProfileStore>(&self, store: &P) -> CoreResult<Vec<Profile>> {
        let mut out = Vec::new();
        for (entry, accept) in self.entries.iter().zip(self.selected.iter()) {
            if !*accept {
                continue;
            }
            if !entry.import_allowed {
                return Err(wheelterm_core::CoreError::InvalidProfile(format!(
                    "entry `{}` has blocking security warnings",
                    entry.label
                )));
            }
            let profile = Profile::new(
                entry.profile_name.clone(),
                TransportConfig::Ssh(entry.draft.clone()),
            );
            sanitize_transport_for_storage(&profile.transport)?;
            store.save_profile(&profile).await?;
            out.push(profile);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;
    use wheelterm_storage::InMemoryStores;

    struct Mem(std::sync::Mutex<InMemoryStores>);

    #[async_trait::async_trait]
    impl wheelterm_storage::ProfileStore for Mem {
        async fn load_profiles(&self) -> CoreResult<Vec<Profile>> {
            Ok(self.0.lock().unwrap().profiles.clone())
        }
        async fn save_profile(&self, profile: &Profile) -> CoreResult<()> {
            self.0.lock().unwrap().profiles.push(profile.clone());
            Ok(())
        }
        async fn delete_profile(&self, id: wheelterm_core::ProfileId) -> CoreResult<()> {
            self.0.lock().unwrap().profiles.retain(|p| p.id != id);
            Ok(())
        }
        async fn load_groups(&self) -> CoreResult<Vec<wheelterm_core::ProfileGroup>> {
            Ok(vec![])
        }
        async fn save_group(&self, group: &wheelterm_core::ProfileGroup) -> CoreResult<()> {
            self.0.lock().unwrap().groups.push(group.clone());
            Ok(())
        }
    }

    #[tokio::test]
    async fn import_selected_profiles() {
        let mut file = NamedTempFile::new().unwrap();
        write!(
            file,
            "Host demo\n  HostName example.com\n  User alice\n  Port 2222\n"
        )
        .unwrap();
        let model = SshConfigImportModel::load_from_path(file.path()).unwrap();
        assert_eq!(model.entries.len(), 1);
        let store = Mem(std::sync::Mutex::new(InMemoryStores::default()));
        let saved = model.accept_selected(&store).await.unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "demo");
    }
}
