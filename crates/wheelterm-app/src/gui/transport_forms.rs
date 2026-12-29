//! Serial and Local Shell profile forms.

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Window};
use wheelterm_core::ProfileId;

use crate::vm::{LocalShellProfileDraft, SerialProfileDraft};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportFormKind {
    Serial,
    LocalShell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportFormMode {
    Create(TransportFormKind),
    Edit(ProfileId, TransportFormKind),
}

pub struct TransportProfileFormPanel {
    focus: FocusHandle,
    pub mode: TransportFormMode,
    pub serial_draft: SerialProfileDraft,
    pub local_draft: LocalShellProfileDraft,
    name: Entity<InputState>,
    port: Entity<InputState>,
    baud: Entity<InputState>,
    shell: Entity<InputState>,
    pub save_requested: bool,
    pub cancel_requested: bool,
    message: String,
}

impl TransportProfileFormPanel {
    pub fn new(mode: TransportFormMode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            mode,
            serial_draft: SerialProfileDraft {
                baud_rate: 115_200,
                data_bits: 8,
                encoding: "utf-8".into(),
                ..Default::default()
            },
            local_draft: LocalShellProfileDraft::default(),
            name: cx.new(|cx| InputState::new(window, cx)),
            port: cx.new(|cx| InputState::new(window, cx)),
            baud: cx.new(|cx| InputState::new(window, cx)),
            shell: cx.new(|cx| InputState::new(window, cx)),
            save_requested: false,
            cancel_requested: false,
            message: String::new(),
        }
    }

    pub fn sync_from_inputs(&mut self, cx: &App) {
        match self.form_kind() {
            TransportFormKind::Serial => {
                self.serial_draft.name = self.name.read(cx).value().to_string();
                self.serial_draft.port_name = self.port.read(cx).value().to_string();
                self.serial_draft.baud_rate = self.baud.read(cx).value().parse().unwrap_or(115_200);
            }
            TransportFormKind::LocalShell => {
                self.local_draft.name = self.name.read(cx).value().to_string();
                let shell = self.shell.read(cx).value().to_string();
                self.local_draft.shell = if shell.is_empty() { None } else { Some(shell) };
            }
        }
    }

    pub fn form_kind(&self) -> TransportFormKind {
        match self.mode {
            TransportFormMode::Create(kind) | TransportFormMode::Edit(_, kind) => kind,
        }
    }

    pub fn set_message(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.message = msg.into();
        cx.notify();
    }
}

impl BasePanel for TransportProfileFormPanel {
    fn panel_name(&self) -> &'static str {
        "transport-profile-form"
    }
}

impl Panel for TransportProfileFormPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match self.form_kind() {
            TransportFormKind::Serial => "Serial Profile",
            TransportFormKind::LocalShell => "Local Shell Profile",
        }
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl EventEmitter<PanelEvent> for TransportProfileFormPanel {}
impl Focusable for TransportProfileFormPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TransportProfileFormPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = self.form_kind();
        div()
            .id("transport-profile-form")
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(px(13.))
            .track_focus(&self.focus)
            .child("Name")
            .child(Input::new(&self.name))
            .when(kind == TransportFormKind::Serial, |el| {
                el.child("Port")
                    .child(Input::new(&self.port))
                    .child("Baud rate")
                    .child(Input::new(&self.baud))
            })
            .when(kind == TransportFormKind::LocalShell, |el| {
                el.child("Shell (empty = default)")
                    .child(Input::new(&self.shell))
            })
            .when(!self.message.is_empty(), |el| {
                el.child(div().text_color(rgb(0xff8888)).child(self.message.clone()))
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("save-transport-profile")
                            .cursor_pointer()
                            .px_2()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sync_from_inputs(cx);
                                this.save_requested = true;
                                cx.notify();
                            }))
                            .child("Save"),
                    )
                    .child(
                        div()
                            .id("cancel-transport-profile")
                            .cursor_pointer()
                            .px_2()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cancel_requested = true;
                                cx.notify();
                            }))
                            .child("Cancel"),
                    ),
            )
    }
}
