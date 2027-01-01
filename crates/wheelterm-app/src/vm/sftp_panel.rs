//! SFTP browser and transfer queue (headless VM).

use std::path::PathBuf;

use wheelterm_core::{RemoteDirEntry, TransferCancellation, TransferProgress};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferDirection {
    Download,
    Upload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferTaskState {
    Queued,
    Running,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone)]
pub struct TransferTask {
    pub id: uuid::Uuid,
    pub direction: TransferDirection,
    pub remote_path: String,
    pub local_path: PathBuf,
    pub state: TransferTaskState,
    pub progress: TransferProgress,
    pub cancel: TransferCancellation,
}

#[derive(Debug, Default)]
pub struct SftpPanelModel {
    pub cwd: String,
    pub entries: Vec<RemoteDirEntry>,
    pub tasks: Vec<TransferTask>,
}

impl SftpPanelModel {
    pub fn new() -> Self {
        Self {
            cwd: "/".into(),
            ..Default::default()
        }
    }

    pub fn set_listing(&mut self, cwd: impl Into<String>, entries: Vec<RemoteDirEntry>) {
        self.cwd = cwd.into();
        self.entries = entries;
    }

    pub fn queue_download(&mut self, remote: impl Into<String>, local: PathBuf) -> uuid::Uuid {
        let id = uuid::Uuid::new_v4();
        self.tasks.push(TransferTask {
            id,
            direction: TransferDirection::Download,
            remote_path: remote.into(),
            local_path: local,
            state: TransferTaskState::Queued,
            progress: TransferProgress::default(),
            cancel: TransferCancellation::new(),
        });
        id
    }

    pub fn queue_upload(&mut self, local: PathBuf, remote: impl Into<String>) -> uuid::Uuid {
        let id = uuid::Uuid::new_v4();
        self.tasks.push(TransferTask {
            id,
            direction: TransferDirection::Upload,
            remote_path: remote.into(),
            local_path: local,
            state: TransferTaskState::Queued,
            progress: TransferProgress::default(),
            cancel: TransferCancellation::new(),
        });
        id
    }

    pub fn update_progress(&mut self, task_id: uuid::Uuid, progress: TransferProgress) {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            task.progress = progress;
            if task.state == TransferTaskState::Queued {
                task.state = TransferTaskState::Running;
            }
        }
    }

    pub fn cancel_task(&mut self, task_id: uuid::Uuid) {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            task.cancel.cancel();
            task.state = TransferTaskState::Cancelled;
        }
    }

    pub fn mark_completed(&mut self, task_id: uuid::Uuid) {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            task.state = TransferTaskState::Completed;
        }
    }

    pub fn mark_failed(&mut self, task_id: uuid::Uuid) {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            task.state = TransferTaskState::Failed;
        }
    }

    pub fn running_task_id(&self) -> Option<uuid::Uuid> {
        self.tasks
            .iter()
            .find(|t| {
                matches!(
                    t.state,
                    TransferTaskState::Queued | TransferTaskState::Running
                )
            })
            .map(|t| t.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_and_cancel_download() {
        let mut panel = SftpPanelModel::new();
        let id = panel.queue_download("/etc/motd", PathBuf::from("/tmp/motd"));
        panel.cancel_task(id);
        assert_eq!(panel.tasks[0].state, TransferTaskState::Cancelled);
        assert!(panel.tasks[0].cancel.is_cancelled());
    }

    #[test]
    fn listing_updates_cwd() {
        let mut panel = SftpPanelModel::new();
        panel.set_listing(
            "/var",
            vec![RemoteDirEntry {
                name: "log".into(),
                path: "/var/log".into(),
                size: 0,
                is_dir: true,
                is_symlink: false,
                permissions_display: "drwxr-xr-x".into(),
                modified_unix: None,
            }],
        );
        assert_eq!(panel.cwd, "/var");
        assert_eq!(panel.entries.len(), 1);
    }
}
