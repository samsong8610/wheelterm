//! Fuzzy command palette for common application actions.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PaletteAction {
    NewSession,
    SwitchSession,
    SplitHorizontal,
    SplitVertical,
    ToggleSyncInput,
    DisableSyncInput,
    OpenTunnels,
    OpenSftp,
    ImportSshConfig,
    StartSessionLog,
    StopSessionLog,
    LockScreen,
    ChangeVaultPassword,
    OpenLogsFolder,
    ExportDiagnosticsBundle,
    ShowRuntimeHealth,
    SetLogLevelError,
    SetLogLevelWarn,
    SetLogLevelInfo,
    SetLogLevelDebug,
    SetLogLevelTrace,
    ThemeWheelTermDark,
    ThemeWheelTermLight,
    ImportCustomTheme,
    OpenThemesFolder,
    KeymapPresetWheelTermDefault,
    KeymapPresetVsCode,
    KeymapPresetZed,
    KeymapPresetVisualStudio,
    KeymapPresetEclipse,
    ExportKeymapJson,
    ImportKeymapJson,
    OpenSettings,
}

#[derive(Debug, Clone)]
pub struct CommandEntry {
    pub action: PaletteAction,
    pub label: &'static str,
    pub keywords: &'static str,
}

impl CommandEntry {
    pub fn haystack(&self) -> String {
        format!("{} {}", self.label, self.keywords)
    }
}

#[derive(Debug, Default)]
pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    pub entries: Vec<CommandEntry>,
    pub selected: usize,
}

impl CommandPalette {
    pub fn with_defaults() -> Self {
        let entries = vec![
            CommandEntry {
                action: PaletteAction::NewSession,
                label: "New Session",
                keywords: "profile connect open tab",
            },
            CommandEntry {
                action: PaletteAction::SwitchSession,
                label: "Switch Session",
                keywords: "tab focus profile",
            },
            CommandEntry {
                action: PaletteAction::SplitHorizontal,
                label: "Split Horizontal",
                keywords: "dock layout pane",
            },
            CommandEntry {
                action: PaletteAction::SplitVertical,
                label: "Split Vertical",
                keywords: "dock layout pane",
            },
            CommandEntry {
                action: PaletteAction::ToggleSyncInput,
                label: "Toggle Sync Input",
                keywords: "broadcast mirror input sync",
            },
            CommandEntry {
                action: PaletteAction::DisableSyncInput,
                label: "Disable Sync Input",
                keywords: "broadcast off mirror",
            },
            CommandEntry {
                action: PaletteAction::OpenTunnels,
                label: "Open Tunnels Panel",
                keywords: "ssh forward proxy",
            },
            CommandEntry {
                action: PaletteAction::OpenSftp,
                label: "Open SFTP Panel",
                keywords: "file transfer",
            },
            CommandEntry {
                action: PaletteAction::ImportSshConfig,
                label: "Import SSH Config",
                keywords: "ssh_config import",
            },
            CommandEntry {
                action: PaletteAction::StartSessionLog,
                label: "Start Session Log",
                keywords: "record transcript",
            },
            CommandEntry {
                action: PaletteAction::StopSessionLog,
                label: "Stop Session Log",
                keywords: "record transcript",
            },
            CommandEntry {
                action: PaletteAction::LockScreen,
                label: "Lock Screen",
                keywords: "privacy vault idle",
            },
            CommandEntry {
                action: PaletteAction::ChangeVaultPassword,
                label: "Change Vault Master Password",
                keywords: "vault master password security reencrypt",
            },
            CommandEntry {
                action: PaletteAction::OpenLogsFolder,
                label: "Open Logs Folder",
                keywords: "logs directory folder explorer files",
            },
            CommandEntry {
                action: PaletteAction::ExportDiagnosticsBundle,
                label: "Export Diagnostics Bundle",
                keywords: "support zip diagnostics bundle export",
            },
            CommandEntry {
                action: PaletteAction::ShowRuntimeHealth,
                label: "Show Runtime Health",
                keywords: "health status metrics runtime diagnostics",
            },
            CommandEntry {
                action: PaletteAction::SetLogLevelError,
                label: "Log Level: Error",
                keywords: "logging tracing level error",
            },
            CommandEntry {
                action: PaletteAction::SetLogLevelWarn,
                label: "Log Level: Warn",
                keywords: "logging tracing level warn warning",
            },
            CommandEntry {
                action: PaletteAction::SetLogLevelInfo,
                label: "Log Level: Info",
                keywords: "logging tracing level info default",
            },
            CommandEntry {
                action: PaletteAction::SetLogLevelDebug,
                label: "Log Level: Debug",
                keywords: "logging tracing level debug verbose",
            },
            CommandEntry {
                action: PaletteAction::SetLogLevelTrace,
                label: "Log Level: Trace",
                keywords: "logging tracing level trace",
            },
            CommandEntry {
                action: PaletteAction::ThemeWheelTermDark,
                label: "Theme: WheelTerm Dark",
                keywords: "appearance color dark theme",
            },
            CommandEntry {
                action: PaletteAction::ThemeWheelTermLight,
                label: "Theme: WheelTerm Light",
                keywords: "appearance color light theme",
            },
            CommandEntry {
                action: PaletteAction::ImportCustomTheme,
                label: "Import Custom Theme",
                keywords: "theme json toml import",
            },
            CommandEntry {
                action: PaletteAction::OpenThemesFolder,
                label: "Open Themes Folder",
                keywords: "theme directory folder",
            },
            CommandEntry {
                action: PaletteAction::KeymapPresetWheelTermDefault,
                label: "Keymap: WheelTerm Default",
                keywords: "shortcuts keyboard preset",
            },
            CommandEntry {
                action: PaletteAction::KeymapPresetVsCode,
                label: "Keymap: VS Code",
                keywords: "shortcuts keyboard preset vscode",
            },
            CommandEntry {
                action: PaletteAction::KeymapPresetZed,
                label: "Keymap: Zed",
                keywords: "shortcuts keyboard preset zed",
            },
            CommandEntry {
                action: PaletteAction::KeymapPresetVisualStudio,
                label: "Keymap: Visual Studio",
                keywords: "shortcuts keyboard preset visualstudio",
            },
            CommandEntry {
                action: PaletteAction::KeymapPresetEclipse,
                label: "Keymap: Eclipse",
                keywords: "shortcuts keyboard preset eclipse",
            },
            CommandEntry {
                action: PaletteAction::ExportKeymapJson,
                label: "Export Keymap JSON",
                keywords: "shortcuts keyboard export json",
            },
            CommandEntry {
                action: PaletteAction::ImportKeymapJson,
                label: "Import Keymap JSON",
                keywords: "shortcuts keyboard import json",
            },
            CommandEntry {
                action: PaletteAction::OpenSettings,
                label: "Settings",
                keywords: "preferences theme keymap zoom configuration",
            },
        ];
        Self {
            open: false,
            query: String::new(),
            entries,
            selected: 0,
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.query.clear();
            self.selected = 0;
        }
    }

    pub fn set_query(&mut self, q: String) {
        self.query = q;
        self.selected = 0;
    }

    pub fn move_selection(&mut self, delta: isize) {
        let matches = self.filtered_indices();
        if matches.is_empty() {
            self.selected = 0;
            return;
        }
        let len = matches.len();
        let next = (self.selected as isize + delta).rem_euclid(len as isize);
        self.selected = next as usize;
    }

    pub fn filtered_indices(&self) -> Vec<(usize, i32)> {
        let q = self.query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self
                .entries
                .iter()
                .enumerate()
                .map(|(i, _)| (i, 0))
                .collect();
        }
        let mut scored: Vec<(usize, i32)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, entry)| {
                let score = fuzzy_score(&q, &entry.haystack().to_ascii_lowercase());
                if score > 0 {
                    Some((i, score))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored
    }

    pub fn selected_action(&self) -> Option<PaletteAction> {
        let matches = self.filtered_indices();
        let idx = matches.get(self.selected).map(|(i, _)| *i)?;
        self.entries.get(idx).map(|e| e.action)
    }
}

fn fuzzy_score(query: &str, haystack: &str) -> i32 {
    if query.is_empty() {
        return 1;
    }
    if haystack.contains(query) {
        return 100 + (50 - haystack.len() as i32).max(0);
    }
    let mut score = 0;
    let mut qi = 0;
    let qb: Vec<char> = query.chars().collect();
    for (hi, hc) in haystack.chars().enumerate() {
        if qi < qb.len() && hc == qb[qi] {
            score += 10;
            if hi == 0 || haystack.as_bytes().get(hi.saturating_sub(1)) == Some(&b' ') {
                score += 5;
            }
            qi += 1;
        }
    }
    if qi == qb.len() {
        score
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_prefers_substring_match() {
        let mut palette = CommandPalette::with_defaults();
        palette.set_query("split hor".into());
        let matches = palette.filtered_indices();
        assert!(!matches.is_empty());
        let first = matches[0].0;
        assert_eq!(
            palette.entries[first].action,
            PaletteAction::SplitHorizontal
        );
    }

    #[test]
    fn sync_keyword_finds_toggle() {
        let mut palette = CommandPalette::with_defaults();
        palette.set_query("sync".into());
        let actions: Vec<_> = palette
            .filtered_indices()
            .into_iter()
            .map(|(i, _)| palette.entries[i].action)
            .collect();
        assert!(actions.contains(&PaletteAction::ToggleSyncInput));
    }

    #[test]
    fn operability_keywords_present() {
        let palette = CommandPalette::with_defaults();
        let labels: Vec<_> = palette.entries.iter().map(|e| e.label).collect();
        assert!(labels.iter().any(|l| l.contains("Open Logs Folder")));
        assert!(labels.iter().any(|l| l.contains("Export Diagnostics")));
        assert!(labels.iter().any(|l| l.contains("Runtime Health")));
    }

    #[test]
    fn palette_keeps_wheelterm_theme_shortcuts_for_e2e() {
        let palette = CommandPalette::with_defaults();
        let labels: Vec<_> = palette.entries.iter().map(|e| e.label).collect();
        assert!(labels.contains(&"Theme: WheelTerm Light"));
        assert!(labels.contains(&"Theme: WheelTerm Dark"));
    }

    #[test]
    fn selection_wraps() {
        let mut palette = CommandPalette::with_defaults();
        palette.set_query(String::new());
        let len = palette.filtered_indices().len();
        palette.selected = len - 1;
        palette.move_selection(1);
        assert_eq!(palette.selected, 0);
    }
}
