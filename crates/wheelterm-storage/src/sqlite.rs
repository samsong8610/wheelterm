//! SQLite-backed profile store (rusqlite — Phase 1).

use async_trait::async_trait;

use wheelterm_core::{CoreResult, Profile, ProfileGroup, ProfileId};

use crate::ProfileStore;

#[derive(Debug)]
pub struct SqliteProfileStore {
    path: String,
}

impl SqliteProfileStore {
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }

    pub fn memory_stub() -> Self {
        Self::new(":memory:")
    }
}

#[async_trait]
impl ProfileStore for SqliteProfileStore {
    async fn load_profiles(&self) -> CoreResult<Vec<Profile>> {
        let _ = &self.path;
        Ok(Vec::new())
    }

    async fn save_profile(&self, _profile: &Profile) -> CoreResult<()> {
        Ok(())
    }

    async fn delete_profile(&self, _id: ProfileId) -> CoreResult<()> {
        Ok(())
    }

    async fn load_groups(&self) -> CoreResult<Vec<ProfileGroup>> {
        Ok(Vec::new())
    }

    async fn save_group(&self, _group: &ProfileGroup) -> CoreResult<()> {
        Ok(())
    }
}
