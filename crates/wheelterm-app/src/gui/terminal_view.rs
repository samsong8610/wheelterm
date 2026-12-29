//! Terminal grid rendering + IME (`EntityInputHandler`).

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, rgb, App, Bounds, Context, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    Keystroke, Pixels, Point, UTF16Selection, Window,
};
use parking_lot::Mutex;
use wheelterm_terminal::{AlacrittyTerminalEngine, TerminalEngine};

use crate::gui::bridge::SessionBridge;

pub struct TerminalPanel {
    name: &'static str,
    slot: usize,
    focus: FocusHandle,
    bridge: Arc<SessionBridge>,
    engine: Mutex<AlacrittyTerminalEngine>,
    preedit: Mutex<String>,
}

impl TerminalPanel {
    pub fn new(
        name: &'static str,
        bridge: Arc<SessionBridge>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let slot = if name.contains('a') { 0 } else { 1 };
        Self {
            name,
            slot,
            focus: cx.focus_handle(),
            bridge,
            engine: Mutex::new(AlacrittyTerminalEngine::new(80, 24)),
            preedit: Mutex::new(String::new()),
        }
    }

    fn handle_keystroke(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        if keystroke.key == "enter" {
            let commit = self.preedit.lock().clone();
            if !commit.is_empty() {
                self.bridge.write(self.slot, commit.as_bytes());
                self.preedit.lock().clear();
                cx.notify();
                return;
            }
        }
        if let Some(ch) = &keystroke.key_char {
            self.bridge.write(self.slot, ch.as_bytes());
        }
    }
}

impl BasePanel for TerminalPanel {
    fn panel_name(&self) -> &'static str {
        self.name
    }
}

impl Panel for TerminalPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.name
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        Some(PanelControl::Toolbar)
    }
}

impl EventEmitter<PanelEvent> for TerminalPanel {}
impl Focusable for TerminalPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EntityInputHandler for TerminalPanel {
    fn text_for_range(
        &mut self,
        _range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        None
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let pre = self.preedit.lock();
        if pre.is_empty() {
            None
        } else {
            Some(0..pre.len())
        }
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.preedit.lock().clear();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if text.is_empty() {
            self.preedit.lock().clear();
        } else {
            *self.preedit.lock() = text.to_string();
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
        if let Some(text) = text.strip_prefix('\n').or_else(|| text.get(..text.len())) {
            if !text.is_empty() && new_selected_range.is_none() {
                self.bridge.write(self.slot, text.as_bytes());
                self.preedit.lock().clear();
            }
        }
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.engine.lock().snapshot();
        let mut lines = Vec::new();
        let cols = snapshot.cols as usize;
        for row in 0..snapshot.rows as usize {
            let start = row * cols;
            let text: String = snapshot.cells[start..start + cols]
                .iter()
                .map(|c| c.ch)
                .collect();
            lines.push(text.trim_end().to_string());
        }
        let pre = self.preedit.lock().clone();
        div()
            .id(self.name)
            .text_size(px(13.))
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(0xcccccc))
            .size_full()
            .p_2()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, _, cx| {
                this.handle_keystroke(&event.keystroke, cx);
            }))
            .children(lines.into_iter().map(|line| div().child(line)))
            .when(!pre.is_empty(), |el| {
                el.child(div().text_color(rgb(0x88ccff)).child(pre))
            })
    }
}
