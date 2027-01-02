//! Terminal grid rendering, scrollback, search bar, selection copy, paste guard.

use std::ops::Range;
use std::sync::Arc;

use crate::vm::TabRenderMode;
use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, rgb, App, Bounds, Context, Entity, EntityInputHandler, EventEmitter, FocusHandle,
    Focusable, Keystroke, MouseButton, Pixels, Point, UTF16Selection, Window,
};
use parking_lot::Mutex;
use wheelterm_core::MultilinePasteGuard;
use wheelterm_terminal::{
    should_retain_snapshot, AlacrittyTerminalEngine, ScrollAction, ScrollbackMemoryBudget,
    TerminalEngine, TerminalSnapshot,
};

use crate::gui::bridge::SessionBridge;
use crate::vm::{
    encode_terminal_keystroke, GpuiModifiers, KeymapRegistry, PasteConfirmController, SearchMode,
    TabId, TerminalInteractionState, TerminalKeystroke,
};
use parking_lot::RwLock;

#[derive(Debug, Clone, Copy)]
pub enum TerminalContextRequest {
    TabHeader { origin: (f32, f32) },
    Canvas { origin: (f32, f32) },
}

pub struct TerminalPanel {
    name: String,
    pub tab_id: TabId,
    pub slot: usize,
    focus: FocusHandle,
    bridge: Arc<SessionBridge>,
    keymap: Arc<RwLock<KeymapRegistry>>,
    engine: Mutex<AlacrittyTerminalEngine>,
    interaction: Mutex<TerminalInteractionState>,
    paste: Mutex<PasteConfirmController>,
    paste_guard: MultilinePasteGuard,
    write_hook: Mutex<Option<std::sync::Arc<dyn Fn(usize, &[u8]) + Send + Sync>>>,
    preedit: Mutex<String>,
    pub sync_indicator_active: bool,
    render_mode: TabRenderMode,
    render_budget: ScrollbackMemoryBudget,
    grid_snapshot_cache: Mutex<Option<TerminalSnapshot>>,
    search_input: Entity<InputState>,
    pub close_requested: bool,
    pub pending_context: Option<TerminalContextRequest>,
}

impl TerminalPanel {
    pub fn new(
        name: impl Into<String>,
        tab_id: TabId,
        slot: usize,
        bridge: Arc<SessionBridge>,
        keymap: Arc<RwLock<KeymapRegistry>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            name: name.into(),
            tab_id,
            slot,
            focus: cx.focus_handle(),
            bridge,
            keymap,
            engine: Mutex::new(AlacrittyTerminalEngine::with_scrollback(80, 24, 5000)),
            interaction: Mutex::new(TerminalInteractionState::default()),
            paste: Mutex::new(PasteConfirmController::default()),
            paste_guard: MultilinePasteGuard::default(),
            write_hook: Mutex::new(None),
            preedit: Mutex::new(String::new()),
            sync_indicator_active: false,
            render_mode: TabRenderMode::Active,
            render_budget: ScrollbackMemoryBudget::default(),
            grid_snapshot_cache: Mutex::new(None),
            search_input: cx.new(|cx| InputState::new(window, cx)),
            close_requested: false,
            pending_context: None,
        }
    }

    pub fn take_context_request(&mut self) -> Option<TerminalContextRequest> {
        self.pending_context.take()
    }

    pub fn set_render_mode(&mut self, mode: TabRenderMode, scrollback_cap: usize) {
        let was_active = matches!(self.render_mode, TabRenderMode::Active);
        self.render_mode = mode;
        if matches!(mode, TabRenderMode::Offscreen) {
            self.grid_snapshot_cache.lock().take();
            let mut engine = self.engine.lock();
            engine.enforce_scrollback_cap(scrollback_cap);
        } else if !was_active {
            // Re-enable full scrollback window when tab becomes visible again.
            let mut engine = self.engine.lock();
            let _ = engine.enforce_scrollback_cap(self.render_budget.active_scrollback_lines);
        }
    }

    pub fn apply_output(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        {
            let mut engine = self.engine.lock();
            let events = engine.write_bytes(bytes).ok();
            let bracketed = engine.bracketed_paste_enabled();
            self.paste.lock().set_bracketed_paste(bracketed);
            if matches!(self.render_mode, TabRenderMode::Offscreen) {
                engine.enforce_scrollback_cap(self.render_budget.inactive_scrollback_lines);
            }
            let _ = events;
        }
        cx.notify();
    }

    pub fn sync_scroll_from_state(&mut self) {
        let mut engine = self.engine.lock();
        let offset = self.interaction.lock().display_scroll_lines;
        if offset > 0 {
            engine.scroll_display(ScrollAction::Lines(offset));
        }
    }

    fn handle_keystroke(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        if keystroke.key == "escape" {
            let mut interaction = self.interaction.lock();
            if interaction.search_open {
                interaction.close_search();
                cx.notify();
                return;
            }
        }
        if keystroke.key == "f" && keystroke.modifiers.control {
            self.interaction.lock().toggle_search();
            cx.notify();
            return;
        }
        let mut interaction = self.interaction.lock();
        if interaction.search_open {
            if keystroke.key == "enter" {
                if keystroke.modifiers.shift {
                    interaction.prev_match();
                    cx.notify();
                    return;
                }
                let query = self.search_input.read(cx).value().to_string();
                interaction.set_query(query);
                drop(interaction);
                self.run_search(cx);
                return;
            }
            if keystroke.key == "f3" || (keystroke.key == "g" && keystroke.modifiers.control) {
                interaction.next_match();
                cx.notify();
                return;
            }
        }
        drop(interaction);

        if keystroke.key == "enter" {
            let commit = self.preedit.lock().clone();
            if !commit.is_empty() {
                self.session_write(commit.as_bytes());
                self.preedit.lock().clear();
                cx.notify();
                return;
            }
        }
        if keystroke.modifiers.control && keystroke.key == "c" {
            if let Some(text) = self.engine.lock().selection_text() {
                // Copy to system clipboard not wired in spike — selection captured in engine.
                let _ = text;
            }
        }

        let mods = GpuiModifiers {
            control: keystroke.modifiers.control,
            alt: keystroke.modifiers.alt,
            shift: keystroke.modifiers.shift,
            platform: keystroke.modifiers.platform,
        };
        let terminal_key = TerminalKeystroke {
            key: &keystroke.key,
            modifiers: mods,
            key_char: keystroke.key_char.as_deref(),
        };
        let keymap = self.keymap.read();
        let Some(bytes) = encode_terminal_keystroke(&terminal_key, &keymap) else {
            return;
        };
        drop(keymap);
        if let Ok(text) = std::str::from_utf8(&bytes) {
            if let Some(pasted) = self.offer_paste_if_needed(text) {
                self.session_write(&pasted);
                cx.notify();
                return;
            }
        }
        if matches!(self.paste.lock().view, crate::vm::PasteConfirmView::Hidden) {
            self.session_write(&bytes);
            cx.notify();
        }
    }

    fn offer_paste_if_needed(&self, text: &str) -> Option<Vec<u8>> {
        if text.contains('\n') || text.contains('\r') {
            let intercept = self.paste.lock().offer_paste(text, &self.paste_guard);
            match intercept {
                wheelterm_core::PasteIntercept::Send(bytes) => Some(bytes),
                _ => None,
            }
        } else {
            None
        }
    }

    fn run_search(&mut self, cx: &mut Context<Self>) {
        let mut engine = self.engine.lock();
        let mut interaction = self.interaction.lock();
        let query = interaction.search_query.clone();
        if query.is_empty() {
            interaction.sync_matches(Vec::new(), None);
            cx.notify();
            return;
        }
        let (matches, err) = match interaction.search_mode {
            SearchMode::Literal => (engine.search_literal(&query), None),
            SearchMode::Regex => match engine.search_regex(&query) {
                Ok(m) => (m, None),
                Err(e) => (Vec::new(), Some(e.to_string())),
            },
        };
        interaction.sync_matches(matches, err);
        cx.notify();
    }

    pub fn paste_pending_view(&self) -> crate::vm::PasteConfirmView {
        self.paste.lock().view.clone()
    }

    pub fn set_write_hook(&mut self, hook: std::sync::Arc<dyn Fn(usize, &[u8]) + Send + Sync>) {
        *self.write_hook.lock() = Some(hook);
    }

    fn session_write(&self, data: &[u8]) {
        if let Some(hook) = self.write_hook.lock().as_ref() {
            hook(self.slot, data);
        } else {
            self.bridge.write(self.slot, data);
        }
    }

    pub fn toggle_search_panel(&mut self, cx: &mut Context<Self>) {
        self.interaction.lock().toggle_search();
        cx.notify();
    }

    pub fn has_selection(&self) -> bool {
        self.engine.lock().selection_text().is_some()
    }

    pub fn confirm_paste(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(bytes) = self.paste.lock().confirm() {
            self.session_write(&bytes);
            cx.notify();
            true
        } else {
            false
        }
    }
}

impl BasePanel for TerminalPanel {
    fn panel_name(&self) -> &'static str {
        "terminal"
    }

    fn on_removed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.close_requested = true;
        cx.notify();
    }
}

impl Panel for TerminalPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.name.clone()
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
        } else if text.contains('\n') {
            let _ = self.paste.lock().offer_paste(text, &self.paste_guard);
            cx.notify();
        } else {
            self.session_write(text.as_bytes());
            self.preedit.lock().clear();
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
        if text.contains('\n') {
            return;
        }
        if let Some(stripped) = text.strip_prefix('\n').or_else(|| text.get(..text.len())) {
            if !stripped.is_empty() && new_selected_range.is_none() {
                self.session_write(stripped.as_bytes());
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
        let interaction = self.interaction.lock();
        let mut lines = Vec::new();
        if matches!(self.render_mode, TabRenderMode::Offscreen) {
            self.grid_snapshot_cache.lock().take();
            lines.push("[inactive tab — grid cache released, outputs still buffered]".into());
        } else {
            let snapshot = self.engine.lock().snapshot();
            let mut cache = self.grid_snapshot_cache.lock();
            if should_retain_snapshot(&snapshot, &self.render_budget) {
                *cache = Some(snapshot.clone());
            } else {
                cache.take();
            }
            let cols = snapshot.cols as usize;
            for row in 0..snapshot.rows as usize {
                let start = row * cols;
                let text: String = snapshot.cells[start..start + cols]
                    .iter()
                    .map(|c| c.ch)
                    .collect();
                lines.push(text.trim_end().to_string());
            }
        }
        let pre = self.preedit.lock().clone();
        let search_open = interaction.search_open;
        let match_label = interaction.match_label();
        drop(interaction);

        let sync_badge = self.sync_indicator_active.then(|| {
            div()
                .bg(rgb(0xb35c00))
                .text_color(rgb(0xffffff))
                .px_2()
                .py_1()
                .child("SYNC ON")
        });

        let (term_bg, term_fg) = {
            use gpui_kit::component::ActiveTheme as _;
            let theme = cx.theme();
            (theme.background, theme.foreground)
        };
        #[cfg(windows)]
        let term_font = "Cascadia Mono";
        #[cfg(not(windows))]
        let term_font = "monospace";
        div()
            .id(format!("term-{}", self.slot))
            .font_family(term_font)
            .line_height(px(18.))
            .text_size(px(13.))
            .bg(term_bg)
            .text_color(term_fg)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .when_some(sync_badge, |el, badge| el.child(badge))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, _, cx| {
                this.handle_keystroke(&event.keystroke, cx);
            }))
            .child(
                div()
                    .id(format!("tab-strip-{}", self.slot))
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .text_size(px(11.))
                    .text_color(rgb(0xaaaaaa))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.pending_context = Some(TerminalContextRequest::TabHeader {
                                origin: (f32::from(event.position.x), f32::from(event.position.y)),
                            });
                            cx.notify();
                        }),
                    )
                    .child(self.name.clone()),
            )
            .when(search_open, |el| {
                let case = self.interaction.lock().case_sensitive;
                el.child(
                    div()
                        .id("terminal-inline-search")
                        .absolute()
                        .right(px(8.))
                        .top(px(8.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .bg(rgb(0x1e1e1e))
                        .border_1()
                        .border_color(rgb(0x555555))
                        .text_color(rgb(0xf0f0f0))
                        .child(Input::new(&self.search_input))
                        .child(match_label)
                        .child(
                            div()
                                .id("search-case-toggle")
                                .cursor_pointer()
                                .text_color(if case { rgb(0xffffff) } else { rgb(0x888888) })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    {
                                        let mut interaction = this.interaction.lock();
                                        interaction.toggle_case_sensitive();
                                    }
                                    this.run_search(cx);
                                }))
                                .child("Aa"),
                        )
                        .child("Enter/Shift+Enter"),
                )
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .px_3()
                    .py_2()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _event: &gpui_kit::MouseDownEvent, window, cx| {
                            this.focus_handle(cx).focus(window, cx);
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.pending_context = Some(TerminalContextRequest::Canvas {
                                origin: (f32::from(event.position.x), f32::from(event.position.y)),
                            });
                            cx.notify();
                        }),
                    )
                    .children(lines.into_iter().map(|line| div().child(line))),
            )
            .when(!pre.is_empty(), |el| {
                el.child(div().text_color(rgb(0x88ccff)).child(pre))
            })
    }
}
