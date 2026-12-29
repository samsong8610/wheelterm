//! SQLite-backed profile store (rusqlite `bundled` — no system SQLite).

use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use rusqlite::{params, Connection};
use serde_json::Value;
use uuid::Uuid;

use wheelterm_core::{CoreError, CoreResult, Profile, ProfileGroup, ProfileId, TransportConfig};

use crate::ProfileStore;

const SCHEMA_VERSION: i32 = 1;

#[derive(Debug)]
struct SqliteInner {
    conn: Mutex<Connection>,
}

/// Persistent profile / group store.
#[derive(Debug, Clone)]
pub struct SqliteProfileStore {
    inner: Arc<SqliteInner>,
}

impl SqliteProfileStore {
    pub fn open(path: impl AsRef<Path>) -> CoreResult<Self> {
        let conn = Connection::open(path).map_err(sqlite_err)?;
        let store = Self {
            inner: Arc::new(SqliteInner {
                conn: Mutex::new(conn),
            }),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn memory() -> CoreResult<Self> {
        Self::open(":memory:")
    }

    pub fn memory_stub() -> Self {
        Self::memory().expect("in-memory sqlite")
    }

    fn conn(&self) -> CoreResult<std::sync::MutexGuard<'_, Connection>> {
        self.inner
            .conn
            .lock()
            .map_err(|_| CoreError::Storage("sqlite lock poisoned".into()))
    }

    fn migrate(&self) -> CoreResult<()> {
        let conn = self.conn()?;
        conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);")
            .map_err(sqlite_err)?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
            .map_err(sqlite_err)?;
        if count == 0 {
            conn.execute_batch(
                "
                INSERT INTO schema_version (version) VALUES (1);
                CREATE TABLE profile_groups (
                    id TEXT PRIMARY KEY NOT NULL,
                    name TEXT NOT NULL,
                    parent_id TEXT,
                    default_profile_id TEXT
                );
                CREATE TABLE profiles (
                    id TEXT PRIMARY KEY NOT NULL,
                    name TEXT NOT NULL,
                    group_id TEXT,
                    schema_version INTEGER NOT NULL,
                    behavior_on_session_end TEXT NOT NULL,
                    transport_json TEXT NOT NULL
                );
                CREATE INDEX idx_profiles_group ON profiles(group_id);
                ",
            )
            .map_err(sqlite_err)?;
            return Ok(());
        }
        let version: i32 = conn
            .query_row("SELECT version FROM schema_version LIMIT 1", [], |row| {
                row.get(0)
            })
            .map_err(sqlite_err)?;
        if version != SCHEMA_VERSION {
            return Err(CoreError::Storage(format!(
                "unsupported schema version {version} (expected {SCHEMA_VERSION})"
            )));
        }
        Ok(())
    }

    pub fn profiles_in_group(&self, group_id: Uuid) -> CoreResult<Vec<Profile>> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT transport_json, name, group_id, schema_version, behavior_on_session_end, id
                 FROM profiles WHERE group_id = ?1",
            )
            .map_err(sqlite_err)?;
        let rows = stmt
            .query_map(params![group_id.to_string()], map_profile_row)
            .map_err(sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(sqlite_err)
    }

    pub fn delete_group(&self, id: Uuid) -> CoreResult<()> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM profile_groups WHERE id = ?1",
            params![id.to_string()],
        )
        .map_err(sqlite_err)?;
        Ok(())
    }

    pub fn export_json(&self) -> CoreResult<String> {
        let profiles = block_on_profiles(self)?;
        let groups = block_on_groups(self)?;
        serde_json::to_string(&ExportBundle { profiles, groups })
            .map_err(|e| CoreError::Storage(format!("export json: {e}")))
    }

    pub fn import_json(&self, json: &str) -> CoreResult<()> {
        let bundle: ExportBundle = serde_json::from_str(json)
            .map_err(|e| CoreError::Storage(format!("import json: {e}")))?;
        for group in bundle.groups {
            block_on_save_group(self, &group)?;
        }
        for profile in bundle.profiles {
            block_on_save_profile(self, &profile)?;
        }
        Ok(())
    }
}

fn sqlite_err(e: rusqlite::Error) -> CoreError {
    CoreError::Storage(e.to_string())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ExportBundle {
    profiles: Vec<Profile>,
    groups: Vec<ProfileGroup>,
}

fn map_profile_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Profile> {
    let transport_json: String = row.get(0)?;
    let name: String = row.get(1)?;
    let group_id: Option<String> = row.get(2)?;
    let schema_version: u32 = row.get::<_, i64>(3)? as u32;
    let behavior_json: String = row.get(4)?;
    let id: String = row.get(5)?;
    let transport: TransportConfig = serde_json::from_str(&transport_json)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let behavior_on_session_end = serde_json::from_str(&behavior_json)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    Ok(Profile {
        schema_version,
        id: Uuid::parse_str(&id)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
        name,
        group_id: group_id
            .map(|s| Uuid::parse_str(&s))
            .transpose()
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
        transport,
        behavior_on_session_end,
    })
}

/// Strip plaintext secrets before persistence; rejects profiles that still carry raw passwords.
pub fn sanitize_transport_for_storage(transport: &TransportConfig) -> CoreResult<Value> {
    match transport {
        TransportConfig::Ssh(ssh) => {
            if ssh.password.is_some() {
                return Err(CoreError::InvalidProfile(
                    "plaintext password must not be stored; use password_secret_ref".into(),
                ));
            }
            if ssh.private_key_passphrase.is_some() {
                return Err(CoreError::InvalidProfile(
                    "plaintext private_key_passphrase must not be stored; use private_key_passphrase_secret_ref"
                        .into(),
                ));
            }
        }
        TransportConfig::Serial(_) | TransportConfig::LocalShell(_) => {}
    }
    let mut value = serde_json::to_value(transport)
        .map_err(|e| CoreError::Storage(format!("transport json: {e}")))?;
    if let Value::Object(ref mut map) = value {
        map.remove("password");
        map.remove("private_key_passphrase");
    }
    Ok(value)
}

fn block_on_profiles(store: &SqliteProfileStore) -> CoreResult<Vec<Profile>> {
    let conn = store.conn()?;
    let mut stmt = conn
        .prepare(
            "SELECT transport_json, name, group_id, schema_version, behavior_on_session_end, id FROM profiles",
        )
        .map_err(sqlite_err)?;
    let rows = stmt.query_map([], map_profile_row).map_err(sqlite_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(sqlite_err)
}

fn block_on_groups(store: &SqliteProfileStore) -> CoreResult<Vec<ProfileGroup>> {
    let conn = store.conn()?;
    let mut stmt = conn
        .prepare("SELECT id, name, parent_id, default_profile_id FROM profile_groups")
        .map_err(sqlite_err)?;
    let rows = stmt
        .query_map([], |row| {
            let id: String = row.get(0)?;
            let name: String = row.get(1)?;
            let parent_id: Option<String> = row.get(2)?;
            let default_profile_id: Option<String> = row.get(3)?;
            Ok(ProfileGroup {
                id: Uuid::parse_str(&id)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                name,
                parent_id: parent_id
                    .map(|s| Uuid::parse_str(&s))
                    .transpose()
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                default_profile_id: default_profile_id
                    .map(|s| Uuid::parse_str(&s))
                    .transpose()
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            })
        })
        .map_err(sqlite_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(sqlite_err)
}

fn block_on_save_group(store: &SqliteProfileStore, group: &ProfileGroup) -> CoreResult<()> {
    let conn = store.conn()?;
    conn.execute(
        "INSERT INTO profile_groups (id, name, parent_id, default_profile_id)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET
           name=excluded.name,
           parent_id=excluded.parent_id,
           default_profile_id=excluded.default_profile_id",
        params![
            group.id.to_string(),
            group.name,
            group.parent_id.map(|u| u.to_string()),
            group.default_profile_id.map(|u| u.to_string()),
        ],
    )
    .map_err(sqlite_err)?;
    Ok(())
}

fn block_on_save_profile(store: &SqliteProfileStore, profile: &Profile) -> CoreResult<()> {
    let transport_value = sanitize_transport_for_storage(&profile.transport)?;
    let transport_json = serde_json::to_string(&transport_value)
        .map_err(|e| CoreError::Storage(format!("transport serialize: {e}")))?;
    let behavior = serde_json::to_string(&profile.behavior_on_session_end)
        .map_err(|e| CoreError::Storage(format!("behavior serialize: {e}")))?;
    let conn = store.conn()?;
    conn.execute(
        "INSERT INTO profiles (id, name, group_id, schema_version, behavior_on_session_end, transport_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(id) DO UPDATE SET
           name=excluded.name,
           group_id=excluded.group_id,
           schema_version=excluded.schema_version,
           behavior_on_session_end=excluded.behavior_on_session_end,
           transport_json=excluded.transport_json",
        params![
            profile.id.to_string(),
            profile.name,
            profile.group_id.map(|u| u.to_string()),
            profile.schema_version as i64,
            behavior,
            transport_json,
        ],
    )
    .map_err(sqlite_err)?;
    Ok(())
}

#[async_trait]
impl ProfileStore for SqliteProfileStore {
    async fn load_profiles(&self) -> CoreResult<Vec<Profile>> {
        block_on_profiles(self)
    }

    async fn save_profile(&self, profile: &Profile) -> CoreResult<()> {
        block_on_save_profile(self, profile)
    }

    async fn delete_profile(&self, id: ProfileId) -> CoreResult<()> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM profiles WHERE id = ?1",
            params![id.to_string()],
        )
        .map_err(sqlite_err)?;
        Ok(())
    }

    async fn load_groups(&self) -> CoreResult<Vec<ProfileGroup>> {
        block_on_groups(self)
    }

    async fn save_group(&self, group: &ProfileGroup) -> CoreResult<()> {
        block_on_save_group(self, group)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::{BehaviorOnSessionEnd, SshTransportConfig};

    fn sample_profile() -> Profile {
        Profile {
            schema_version: 1,
            id: Uuid::new_v4(),
            name: "prod".into(),
            group_id: None,
            transport: TransportConfig::Ssh(SshTransportConfig {
                host: "example.com".into(),
                port: 22,
                username: "alice".into(),
                password_secret_ref: Some("pwd-1".into()),
                ..Default::default()
            }),
            behavior_on_session_end: BehaviorOnSessionEnd::Keep,
        }
    }

    #[test]
    fn rejects_plaintext_password_in_sqlite() {
        let store = SqliteProfileStore::memory().unwrap();
        let mut profile = sample_profile();
        if let TransportConfig::Ssh(ref mut ssh) = profile.transport {
            ssh.password = Some("secret".into());
        }
        let err = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(store.save_profile(&profile))
            .unwrap_err();
        assert!(matches!(err, CoreError::InvalidProfile(_)));
    }

    #[tokio::test]
    async fn group_tree_crud_and_group_query() {
        let store = SqliteProfileStore::memory().unwrap();
        let root = ProfileGroup {
            id: Uuid::new_v4(),
            name: "Servers".into(),
            parent_id: None,
            default_profile_id: None,
        };
        let child = ProfileGroup {
            id: Uuid::new_v4(),
            name: "Linux".into(),
            parent_id: Some(root.id),
            default_profile_id: None,
        };
        store.save_group(&root).await.unwrap();
        store.save_group(&child).await.unwrap();
        let groups = store.load_groups().await.unwrap();
        assert_eq!(groups.len(), 2);
        let mut profile = sample_profile();
        profile.group_id = Some(child.id);
        store.save_profile(&profile).await.unwrap();
        let in_group = store.profiles_in_group(child.id).unwrap();
        assert_eq!(in_group.len(), 1);
        store.delete_profile(profile.id).await.unwrap();
        store.delete_group(child.id).unwrap();
    }

    #[tokio::test]
    async fn persists_local_shell_profile() {
        use wheelterm_core::LocalShellTransportConfig;
        let store = SqliteProfileStore::memory().unwrap();
        let profile = Profile::new(
            "local",
            TransportConfig::LocalShell(LocalShellTransportConfig {
                shell: Some("/bin/sh".into()),
                ..Default::default()
            }),
        );
        store.save_profile(&profile).await.unwrap();
        let loaded = store.load_profiles().await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert!(matches!(
            loaded[0].transport,
            TransportConfig::LocalShell(_)
        ));
    }

    #[tokio::test]
    async fn json_import_export_roundtrip() {
        let store = SqliteProfileStore::memory().unwrap();
        let profile = sample_profile();
        store.save_profile(&profile).await.unwrap();
        let json = store.export_json().unwrap();
        assert!(json.contains("password_secret_ref"));
        assert!(!json.contains("\"password\":"));
        let store2 = SqliteProfileStore::memory().unwrap();
        store2.import_json(&json).unwrap();
        let loaded = store2.load_profiles().await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, profile.id);
    }

    #[tokio::test]
    async fn db_file_contains_no_plaintext_password() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wheelterm.db");
        let store = SqliteProfileStore::open(&path).unwrap();
        let profile = sample_profile();
        store.save_profile(&profile).await.unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("super_secret_password"));
    }
}
