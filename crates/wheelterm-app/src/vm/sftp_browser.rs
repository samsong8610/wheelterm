//! SFTP directory browser state (disconnected vs connected).

use wheelterm_core::RemoteDirEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SftpPanelPhase {
    #[default]
    Disconnected,
    Connected,
}

#[derive(Debug, Clone, Default)]
pub struct SftpBrowserState {
    pub phase: SftpPanelPhase,
    pub cwd: String,
    pub entries: Vec<RemoteDirEntry>,
    pub status: String,
}

impl SftpBrowserState {
    pub fn disconnected_hint() -> &'static str {
        "Connect an SSH session first. Double-click a profile in Sessions or use + New SSH Profile."
    }

    pub fn set_disconnected(&mut self) {
        self.phase = SftpPanelPhase::Disconnected;
        self.cwd = "/".into();
        self.entries.clear();
        self.status.clear();
    }

    pub fn set_listing(&mut self, cwd: impl Into<String>, entries: Vec<RemoteDirEntry>) {
        self.phase = SftpPanelPhase::Connected;
        self.cwd = cwd.into();
        self.entries = entries;
    }

    pub fn enter_dir(&mut self, path: &str) -> bool {
        if !path.ends_with('/') && !path.is_empty() {
            return false;
        }
        self.cwd = path.trim_end_matches('/').into();
        if self.cwd.is_empty() {
            self.cwd = "/".into();
        }
        true
    }

    pub fn parent_path(&self) -> Option<String> {
        if self.cwd == "/" || self.cwd.is_empty() {
            return None;
        }
        let mut parts: Vec<&str> = self.cwd.split('/').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            return Some("/".into());
        }
        parts.pop();
        if parts.is_empty() {
            Some("/".into())
        } else {
            Some(format!("/{}", parts.join("/")))
        }
    }

    pub fn navigate_up(&mut self) -> bool {
        if let Some(parent) = self.parent_path() {
            self.cwd = parent;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_then_connected() {
        let mut s = SftpBrowserState::default();
        s.set_disconnected();
        assert_eq!(s.phase, SftpPanelPhase::Disconnected);
        s.set_listing("/home", vec![]);
        assert_eq!(s.phase, SftpPanelPhase::Connected);
        assert_eq!(s.cwd, "/home");
    }

    #[test]
    fn parent_from_nested() {
        let mut s = SftpBrowserState {
            cwd: "/var/log".into(),
            ..Default::default()
        };
        assert_eq!(s.parent_path().as_deref(), Some("/var"));
        s.navigate_up();
        assert_eq!(s.cwd, "/var");
    }

    #[test]
    fn parent_at_root_is_none_for_navigate() {
        let mut s = SftpBrowserState {
            cwd: "/".into(),
            ..Default::default()
        };
        assert!(!s.navigate_up());
    }
}
