//! Quick command snippets — CRUD + send via paste guard.

use uuid::Uuid;

use wheelterm_core::{MultilinePasteGuard, PasteContext, PasteIntercept};
use wheelterm_storage::{QuickCommand, QuickCommandGroup, SqliteProfileStore};

#[derive(Debug, Clone)]
pub enum SendTarget {
    CurrentSession { bracketed_paste: bool },
    SyncGroup { bracketed_paste: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreparedSend {
    SendBytes(Vec<u8>),
    RequireConfirmation { text: String },
}

#[derive(Debug, Default)]
pub struct CommandSenderService;

impl CommandSenderService {
    pub fn list_groups(
        store: &SqliteProfileStore,
    ) -> wheelterm_core::CoreResult<Vec<QuickCommandGroup>> {
        store.list_quick_command_groups()
    }

    pub fn list_commands(
        store: &SqliteProfileStore,
        group_id: Uuid,
    ) -> wheelterm_core::CoreResult<Vec<QuickCommand>> {
        store.list_quick_commands(group_id)
    }

    pub fn save_group(
        store: &SqliteProfileStore,
        group: &QuickCommandGroup,
    ) -> wheelterm_core::CoreResult<()> {
        store.save_quick_command_group(group)
    }

    pub fn save_command(
        store: &SqliteProfileStore,
        command: &QuickCommand,
    ) -> wheelterm_core::CoreResult<()> {
        store.save_quick_command(command)
    }

    pub fn delete_command(store: &SqliteProfileStore, id: Uuid) -> wheelterm_core::CoreResult<()> {
        store.delete_quick_command(id)
    }

    pub fn prepare_send(
        body: &str,
        target: SendTarget,
        guard: &MultilinePasteGuard,
    ) -> PreparedSend {
        let bracketed = match target {
            SendTarget::CurrentSession { bracketed_paste }
            | SendTarget::SyncGroup { bracketed_paste } => bracketed_paste,
        };
        if guard.require_confirmation && MultilinePasteGuard::is_multiline(body) {
            return PreparedSend::RequireConfirmation {
                text: body.to_string(),
            };
        }
        match MultilinePasteGuard::prepare_paste(
            body,
            PasteContext {
                bracketed_paste_enabled: bracketed,
            },
        ) {
            PasteIntercept::Send(bytes) => PreparedSend::SendBytes(bytes),
            PasteIntercept::RequireConfirmation { text } => {
                PreparedSend::RequireConfirmation { text }
            }
            PasteIntercept::Blocked => PreparedSend::SendBytes(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_quick_command_requires_confirmation() {
        let guard = MultilinePasteGuard::default();
        let out = CommandSenderService::prepare_send(
            "a\nb",
            SendTarget::CurrentSession {
                bracketed_paste: false,
            },
            &guard,
        );
        assert!(matches!(out, PreparedSend::RequireConfirmation { .. }));
    }

    #[test]
    fn single_line_sends_bytes() {
        let guard = MultilinePasteGuard::default();
        let out = CommandSenderService::prepare_send(
            "ls -la",
            SendTarget::SyncGroup {
                bracketed_paste: true,
            },
            &guard,
        );
        match out {
            PreparedSend::SendBytes(bytes) => assert!(bytes.starts_with(b"\x1b[200~")),
            _ => panic!("expected send"),
        }
    }

    #[tokio::test]
    async fn crud_roundtrip_in_sqlite() {
        let store = SqliteProfileStore::memory().unwrap();
        let group = QuickCommandGroup {
            id: Uuid::new_v4(),
            name: "ops".into(),
            sort_order: 0,
        };
        CommandSenderService::save_group(&store, &group).unwrap();
        let cmd = QuickCommand {
            id: Uuid::new_v4(),
            group_id: group.id,
            title: "disk".into(),
            body: "df -h\n".into(),
            sort_order: 0,
        };
        CommandSenderService::save_command(&store, &cmd).unwrap();
        let listed = CommandSenderService::list_commands(&store, group.id).unwrap();
        assert_eq!(listed.len(), 1);
        CommandSenderService::delete_command(&store, cmd.id).unwrap();
        assert!(CommandSenderService::list_commands(&store, group.id)
            .unwrap()
            .is_empty());
    }
}
