//! Unified settings modal (`Ctrl+,` / `Cmd+,`).

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, Context, Entity, FocusHandle, Focusable, Window};

use crate::vm::{
    KeymapPresetId, PtyKeyDisposition, PtyShortcutSpec, SettingsModalState, WHEELTERM_DARK_ID,
    WHEELTERM_LIGHT_ID,
};

use super::ui_theme::{
    modal_card_surface, primary_button_surface, secondary_button_surface, unified_modal_root,
};

#[derive(Debug, Clone, Copy)]
pub enum SettingsUiAction {
    PickTheme(String),
    PickKeymap(KeymapPresetId),
    TogglePty(PtyShortcutSpec),
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ImportTheme,
    OpenThemesFolder,
    ExportKeymap,
    ImportKeymap,
}

pub struct SettingsModalUi {
    focus: FocusHandle,
    pub modal: Option<SettingsModalState>,
    pub apply_pending: bool,
    pub cancel_pending: bool,
    pub pending: Option<SettingsUiAction>,
}

impl SettingsModalUi {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            modal: None,
            apply_pending: false,
            cancel_pending: false,
            pending: None,
        }
    }

    pub fn open(&mut self, state: SettingsModalState, cx: &mut Context<Self>) {
        self.modal = Some(state);
        self.apply_pending = false;
        self.cancel_pending = false;
        self.pending = None;
        cx.notify();
    }

    pub fn take_pending(&mut self) -> Option<SettingsUiAction> {
        self.pending.take()
    }

    pub fn render_overlay(
        settings: &Entity<SettingsModalUi>,
        custom_themes: &[String],
        cx: &mut Context<crate::gui::AppState>,
    ) -> Option<impl IntoElement> {
        let ui = settings.read(cx);
        let modal = ui.modal.clone().filter(|m| m.open)?;
        let (card_bg, card_border, card_fg) = modal_card_surface(cx);
        let (primary_bg, primary_fg) = primary_button_surface(cx);
        let (secondary_bg, secondary_fg) = secondary_button_surface(cx);
        let catalog: Vec<PtyShortcutSpec> = modal.catalog().to_vec();
        let active_theme = modal.theme_selection.active_id.clone();
        let preset = modal.keymap_preset;
        let zoom_pct = (modal.zoom.scale * 100.0).round() as i32;
        let focus = ui.focus.clone();

        Some(unified_modal_root(
            div()
                .id("settings-modal")
                .occlude()
                .w(px(520.))
                .max_h(px(560.))
                .overflow_y_scroll()
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .bg(card_bg)
                .border_1()
                .border_color(card_border)
                .text_color(card_fg)
                .text_size(px(13.))
                .track_focus(&focus)
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child("Settings"),
                )
                .child(div().text_color(cx.theme().muted_foreground).child("Theme"))
                .child(theme_pick_row(
                    settings,
                    "WheelTerm Dark",
                    WHEELTERM_DARK_ID,
                    &active_theme,
                    cx,
                ))
                .child(theme_pick_row(
                    settings,
                    "WheelTerm Light",
                    WHEELTERM_LIGHT_ID,
                    &active_theme,
                    cx,
                ))
                .children(custom_themes.iter().cloned().map(|id| {
                    theme_pick_row(settings, id.as_str(), id.as_str(), &active_theme, cx)
                }))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(action_btn(
                            settings,
                            "import-theme",
                            "Import theme…",
                            secondary_bg,
                            secondary_fg,
                            SettingsUiAction::ImportTheme,
                            cx,
                        ))
                        .child(action_btn(
                            settings,
                            "open-themes-dir",
                            "Open themes/ folder",
                            secondary_bg,
                            secondary_fg,
                            SettingsUiAction::OpenThemesFolder,
                            cx,
                        )),
                )
                .child(
                    div()
                        .mt_1()
                        .text_color(cx.theme().muted_foreground)
                        .child("Keymap preset"),
                )
                .child(keymap_pick_row(
                    settings,
                    KeymapPresetId::WheelTermDefault,
                    "WheelTerm Default",
                    preset,
                    cx,
                ))
                .child(keymap_pick_row(
                    settings,
                    KeymapPresetId::VsCode,
                    "VS Code",
                    preset,
                    cx,
                ))
                .child(keymap_pick_row(
                    settings,
                    KeymapPresetId::Zed,
                    "Zed",
                    preset,
                    cx,
                ))
                .child(keymap_pick_row(
                    settings,
                    KeymapPresetId::VisualStudio,
                    "Visual Studio",
                    preset,
                    cx,
                ))
                .child(keymap_pick_row(
                    settings,
                    KeymapPresetId::Eclipse,
                    "Eclipse",
                    preset,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(action_btn(
                            settings,
                            "export-keymap",
                            "Export keymap JSON",
                            secondary_bg,
                            secondary_fg,
                            SettingsUiAction::ExportKeymap,
                            cx,
                        ))
                        .child(action_btn(
                            settings,
                            "import-keymap",
                            "Import keymap JSON",
                            secondary_bg,
                            secondary_fg,
                            SettingsUiAction::ImportKeymap,
                            cx,
                        )),
                )
                .child(
                    div()
                        .mt_1()
                        .text_color(cx.theme().muted_foreground)
                        .child("Terminal PTY shortcuts"),
                )
                .children(catalog.iter().cloned().map(|spec| {
                    let intercept = matches!(
                        modal.pty_disposition_for(&spec),
                        PtyKeyDisposition::InterceptApp
                    );
                    let label = format!(
                        "{} — {}",
                        spec.label,
                        if intercept {
                            "Intercept (app)"
                        } else {
                            "Pass through to PTY"
                        }
                    );
                    div()
                        .id(format!("pty-rule-{}", spec.key))
                        .cursor_pointer()
                        .py(px(2.))
                        .on_click({
                            let settings = settings.clone();
                            cx.listener(move |_, _, _, cx| {
                                settings.update(cx, |ui, cx| {
                                    if let Some(m) = ui.modal.as_mut() {
                                        m.toggle_pty_rule(&spec);
                                    }
                                    cx.notify();
                                });
                            })
                        })
                        .child(label)
                }))
                .child(
                    div()
                        .mt_1()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("UI zoom: {zoom_pct}%")),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(action_btn(
                            settings,
                            "zoom-out",
                            "Zoom −",
                            secondary_bg,
                            secondary_fg,
                            SettingsUiAction::ZoomOut,
                            cx,
                        ))
                        .child(action_btn(
                            settings,
                            "zoom-reset",
                            "Reset zoom",
                            secondary_bg,
                            secondary_fg,
                            SettingsUiAction::ZoomReset,
                            cx,
                        ))
                        .child(action_btn(
                            settings,
                            "zoom-in",
                            "Zoom +",
                            secondary_bg,
                            secondary_fg,
                            SettingsUiAction::ZoomIn,
                            cx,
                        )),
                )
                .child(
                    div()
                        .mt_2()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            div()
                                .id("settings-cancel")
                                .cursor_pointer()
                                .px_3()
                                .py_1()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(card_border)
                                .on_click({
                                    let settings = settings.clone();
                                    cx.listener(move |_, _, _, cx| {
                                        settings.update(cx, |ui, cx| {
                                            ui.cancel_pending = true;
                                            cx.notify();
                                        });
                                    })
                                })
                                .child("Cancel"),
                        )
                        .child(
                            div()
                                .id("settings-apply")
                                .cursor_pointer()
                                .px_3()
                                .py_1()
                                .rounded(px(4.))
                                .bg(primary_bg)
                                .text_color(primary_fg)
                                .on_click({
                                    let settings = settings.clone();
                                    cx.listener(move |_, _, _, cx| {
                                        settings.update(cx, |ui, cx| {
                                            ui.apply_pending = true;
                                            cx.notify();
                                        });
                                    })
                                })
                                .child("Apply"),
                        ),
                ),
            cx,
        ))
    }
}

fn theme_pick_row(
    settings: &Entity<SettingsModalUi>,
    label: &str,
    id: &str,
    active: &str,
    cx: &mut Context<crate::gui::AppState>,
) -> impl IntoElement {
    let selected = active == id;
    let id_owned = id.to_string();
    let settings = settings.clone();
    let label = label.to_string();
    div()
        .id(format!("theme-pick-{id}"))
        .cursor_pointer()
        .py(px(2.))
        .text_color(if selected {
            cx.theme().primary
        } else {
            cx.theme().foreground
        })
        .on_click(cx.listener(move |_, _, _, cx| {
            settings.update(cx, |ui, cx| {
                if let Some(m) = ui.modal.as_mut() {
                    m.theme_selection.active_id = id_owned.clone();
                }
                cx.notify();
            });
        }))
        .child(if selected {
            format!("● {label}")
        } else {
            format!("○ {label}")
        })
}

fn keymap_pick_row(
    settings: &Entity<SettingsModalUi>,
    preset: KeymapPresetId,
    label: &'static str,
    active: KeymapPresetId,
    cx: &mut Context<crate::gui::AppState>,
) -> impl IntoElement {
    let selected = preset == active;
    let settings = settings.clone();
    div()
        .id(format!("keymap-preset-{label}"))
        .cursor_pointer()
        .py(px(2.))
        .text_color(if selected {
            cx.theme().primary
        } else {
            cx.theme().foreground
        })
        .on_click(cx.listener(move |_, _, _, cx| {
            settings.update(cx, |ui, cx| {
                if let Some(m) = ui.modal.as_mut() {
                    m.set_preset(preset);
                }
                cx.notify();
            });
        }))
        .child(if selected {
            format!("● {label}")
        } else {
            format!("○ {label}")
        })
}

fn action_btn(
    settings: &Entity<SettingsModalUi>,
    elem_id: &str,
    label: &'static str,
    bg: gpui_kit::Hsla,
    fg: gpui_kit::Hsla,
    action: SettingsUiAction,
    cx: &mut Context<crate::gui::AppState>,
) -> impl IntoElement {
    let settings = settings.clone();
    div()
        .id(elem_id)
        .cursor_pointer()
        .px_2()
        .py_1()
        .rounded(px(4.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(12.))
        .on_click(cx.listener(move |_, _, _, cx| {
            settings.update(cx, |ui, cx| {
                ui.pending = Some(action);
                cx.notify();
            });
        }))
        .child(label)
}
