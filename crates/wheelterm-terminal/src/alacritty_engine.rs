use std::sync::Arc;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::RegexSearch;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::{self, Config, Term};
use alacritty_terminal::vte::ansi::{self, Color, CursorStyle, NamedColor};
use parking_lot::Mutex as ParkingMutex;
use regex::Regex;

use crate::{
    CellAttributes, CellSnapshot, ClipboardPolicy, CursorInfo, CursorShape, DamageRegion, RgbColor,
    ScrollAction, TerminalEngine, TerminalError, TerminalEvent, TerminalResult, TerminalSize,
    TerminalSnapshot, TextMatch,
};

#[derive(Clone, Default)]
struct EventProxy {
    pending: Arc<ParkingMutex<Vec<Event>>>,
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        self.pending.lock().push(event);
    }
}

struct TermSize {
    cols: u16,
    rows: u16,
}

impl alacritty_terminal::grid::Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows as usize
    }

    fn screen_lines(&self) -> usize {
        self.rows as usize
    }

    fn columns(&self) -> usize {
        self.cols as usize
    }
}

fn color_to_rgb(color: &Color) -> RgbColor {
    match color {
        Color::Named(n) => match n {
            NamedColor::Black => RgbColor::new(0, 0, 0),
            NamedColor::Red => RgbColor::new(0xcc, 0x00, 0x00),
            NamedColor::Green => RgbColor::new(0x00, 0xcc, 0x00),
            NamedColor::Yellow => RgbColor::new(0xcc, 0xcc, 0x00),
            NamedColor::Blue => RgbColor::new(0x00, 0x00, 0xcc),
            NamedColor::Magenta => RgbColor::new(0xcc, 0x00, 0xcc),
            NamedColor::Cyan => RgbColor::new(0x00, 0xcc, 0xcc),
            NamedColor::White => RgbColor::new(0xcc, 0xcc, 0xcc),
            NamedColor::BrightBlack => RgbColor::new(0x55, 0x55, 0x55),
            NamedColor::BrightRed => RgbColor::new(0xff, 0x55, 0x55),
            NamedColor::BrightGreen => RgbColor::new(0x55, 0xff, 0x55),
            NamedColor::BrightYellow => RgbColor::new(0xff, 0xff, 0x55),
            NamedColor::BrightBlue => RgbColor::new(0x55, 0x55, 0xff),
            NamedColor::BrightMagenta => RgbColor::new(0xff, 0x55, 0xff),
            NamedColor::BrightCyan => RgbColor::new(0x55, 0xff, 0xff),
            NamedColor::BrightWhite => RgbColor::new(0xff, 0xff, 0xff),
            NamedColor::Foreground => RgbColor::new(0xcc, 0xcc, 0xcc),
            NamedColor::Background => RgbColor::new(0x1e, 0x1e, 0x1e),
            _ => RgbColor::new(0xcc, 0xcc, 0xcc),
        },
        Color::Spec(rgb) => RgbColor::new(rgb.r, rgb.g, rgb.b),
        Color::Indexed(i) => indexed_color(*i),
    }
}

fn indexed_color(index: u8) -> RgbColor {
    let i = index as usize;
    if i < 16 {
        return color_to_rgb(&Color::Named(match i {
            0 => NamedColor::Black,
            1 => NamedColor::Red,
            2 => NamedColor::Green,
            3 => NamedColor::Yellow,
            4 => NamedColor::Blue,
            5 => NamedColor::Magenta,
            6 => NamedColor::Cyan,
            7 => NamedColor::White,
            8 => NamedColor::BrightBlack,
            9 => NamedColor::BrightRed,
            10 => NamedColor::BrightGreen,
            11 => NamedColor::BrightYellow,
            12 => NamedColor::BrightBlue,
            13 => NamedColor::BrightMagenta,
            14 => NamedColor::BrightCyan,
            _ => NamedColor::BrightWhite,
        }));
    }
    if i < 232 {
        let j = i - 16;
        let r = (j / 36) % 6;
        let g = (j / 6) % 6;
        let b = j % 6;
        let level = |c: usize| -> u8 {
            if c == 0 {
                0
            } else {
                (40 + c * 40).min(255) as u8
            }
        };
        return RgbColor::new(level(r), level(g), level(b));
    }
    let gray = (8 + (i - 232) * 10).min(255) as u8;
    RgbColor::new(gray, gray, gray)
}

fn cursor_shape(style: CursorStyle) -> CursorShape {
    match style.shape {
        alacritty_terminal::vte::ansi::CursorShape::Block => CursorShape::Block,
        alacritty_terminal::vte::ansi::CursorShape::Underline => CursorShape::Underline,
        alacritty_terminal::vte::ansi::CursorShape::Beam => CursorShape::Beam,
        _ => CursorShape::Block,
    }
}

/// [`alacritty_terminal`]-backed engine for Phase 0+.
pub struct AlacrittyTerminalEngine {
    term: Term<EventProxy>,
    parser: ansi::Processor,
    proxy: EventProxy,
    policy: ClipboardPolicy,
    size: TerminalSize,
    scrollback_limit: usize,
}

impl AlacrittyTerminalEngine {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self::with_scrollback(cols, rows, 10_000)
    }

    pub fn with_scrollback(cols: u16, rows: u16, scrollback_lines: usize) -> Self {
        let config = Config {
            scrolling_history: scrollback_lines,
            osc52: term::Osc52::OnlyCopy,
            ..Default::default()
        };
        let size = TerminalSize { cols, rows };
        let proxy = EventProxy::default();
        let term = Term::new(config, &TermSize { cols, rows }, proxy.clone());
        Self {
            term,
            parser: ansi::Processor::new(),
            proxy,
            policy: ClipboardPolicy::default(),
            size,
            scrollback_limit: scrollback_lines,
        }
    }

    pub fn scrollback_limit(&self) -> usize {
        self.scrollback_limit
    }

    /// Drop scrollback lines when history exceeds `max_lines` (used for inactive tabs).
    pub fn enforce_scrollback_cap(&mut self, max_lines: usize) {
        if self.history_line_count() > max_lines {
            self.term.grid_mut().clear_history();
        }
    }

    pub fn history_line_count(&self) -> usize {
        self.term.history_size()
    }

    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    pub fn scroll_display(&mut self, action: ScrollAction) {
        let scroll = match action {
            ScrollAction::Lines(n) => Scroll::Delta(n),
            ScrollAction::PageUp => Scroll::PageUp,
            ScrollAction::PageDown => Scroll::PageDown,
        };
        self.term.scroll_display(scroll);
    }

    /// History lines oldest-first (only the scrollback region, not including the live screen).
    pub fn scrollback_lines(&self) -> Vec<String> {
        let screen = self.term.screen_lines();
        let history = self.term.total_lines().saturating_sub(screen);
        let mut lines = Vec::with_capacity(history);
        for offset in 0..history {
            let line = Line(-(history as i32) + offset as i32);
            lines.push(self.line_text(line));
        }
        lines
    }

    /// Read a visible/history row by index from the top of the viewport (accounts for `display_offset`).
    pub fn viewport_line(&self, row: usize) -> Option<String> {
        if row >= self.term.screen_lines() {
            return None;
        }
        let line = Line(-(self.display_offset() as i32) + row as i32);
        Some(self.line_text(line))
    }

    pub fn bracketed_paste_enabled(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    pub fn selection_text(&self) -> Option<String> {
        self.term.selection_to_string()
    }

    pub fn set_selection_simple(
        &mut self,
        start_row: i32,
        start_col: u16,
        end_row: i32,
        end_col: u16,
    ) {
        let start = Point::new(
            Line(start_row - self.display_offset() as i32),
            Column(start_col as usize),
        );
        let end = Point::new(
            Line(end_row - self.display_offset() as i32),
            Column(end_col as usize),
        );
        let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
        selection.update(end, Side::Right);
        self.term.selection = Some(selection);
    }

    pub fn search_literal(&self, needle: &str) -> Vec<TextMatch> {
        let mut matches = Vec::new();
        if needle.is_empty() {
            return matches;
        }
        let cols = self.term.columns();
        let mut line = self.term.topmost_line();
        let bottom = self.term.bottommost_line();
        while line <= bottom {
            let text = self.line_text(line);
            for (byte_idx, _) in text.match_indices(needle) {
                let col = text[..byte_idx].chars().count();
                if col < cols {
                    matches.push(TextMatch {
                        line: self.line_to_viewport_row(line),
                        column: col,
                    });
                }
            }
            line += 1;
        }
        matches
    }

    pub fn search_regex(&self, pattern: &str) -> TerminalResult<Vec<TextMatch>> {
        Regex::new(pattern).map_err(|e| TerminalError::Engine(format!("invalid regex: {e}")))?;
        let mut regex = RegexSearch::new(pattern)
            .map_err(|e| TerminalError::Engine(format!("regex dfa: {e:?}")))?;
        let mut matches = Vec::new();
        let mut search_from = Point::new(self.term.topmost_line(), Column(0));
        let bottom = self.term.bottommost_line();
        for _ in 0..4096 {
            let Some(range) =
                self.term
                    .search_next(&mut regex, search_from, Direction::Right, Side::Left, None)
            else {
                break;
            };
            let start = *range.start();
            matches.push(TextMatch {
                line: self.point_to_viewport_row(start),
                column: start.column.0,
            });
            if start.line >= bottom && start.column >= self.term.last_column() {
                break;
            }
            search_from = if start.column < self.term.last_column() {
                Point::new(start.line, Column(start.column.0 + 1))
            } else {
                Point::new(start.line + 1, Column(0))
            };
        }
        Ok(matches)
    }

    fn line_text(&self, line: Line) -> String {
        let cols = self.term.columns();
        let mut out = String::new();
        let row = &self.term.grid()[line];
        for col in 0..cols {
            let cell = &row[Column(col)];
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            out.push(cell.c);
        }
        out.trim_end().to_string()
    }

    fn line_to_viewport_row(&self, line: Line) -> usize {
        let viewport_top = -(self.display_offset() as i32);
        (line.0 - viewport_top).max(0) as usize
    }

    fn point_to_viewport_row(&self, point: Point) -> usize {
        self.line_to_viewport_row(point.line)
    }

    fn drain_proxy_events(&self) -> Vec<TerminalEvent> {
        let events = std::mem::take(&mut *self.proxy.pending.lock());
        let mut out = Vec::new();
        for event in events {
            match event {
                Event::Title(title) => out.push(TerminalEvent::TitleChanged { title }),
                Event::ClipboardStore(_, text) => {
                    if self.policy.allow_osc52_write {
                        out.push(TerminalEvent::ClipboardWrite { text });
                    }
                }
                Event::ClipboardLoad(_, _) => {
                    out.push(TerminalEvent::ClipboardReadRequest);
                }
                Event::PtyWrite(data) => out.push(TerminalEvent::PtyWrite {
                    data: data.into_bytes(),
                }),
                Event::Bell => out.push(TerminalEvent::Bell),
                Event::Wakeup | Event::CursorBlinkingChange | Event::MouseCursorDirty => {}
                Event::ResetTitle => out.push(TerminalEvent::TitleChanged {
                    title: String::new(),
                }),
                Event::ColorRequest(_, _)
                | Event::TextAreaSizeRequest(_)
                | Event::Exit
                | Event::ChildExit(_) => {}
            }
        }
        out
    }

    fn collect_damage(&mut self) -> Vec<DamageRegion> {
        let damage = self.term.damage();
        match damage {
            term::TermDamage::Full => (0..self.size.rows as usize)
                .map(|line| DamageRegion {
                    line_start: line,
                    line_end: line,
                })
                .collect(),
            term::TermDamage::Partial(iter) => iter
                .map(|bounds| DamageRegion {
                    line_start: bounds.line,
                    line_end: bounds.line,
                })
                .collect(),
        }
    }
}

impl TerminalEngine for AlacrittyTerminalEngine {
    fn size(&self) -> TerminalSize {
        self.size
    }

    fn resize(&mut self, size: TerminalSize) -> TerminalResult<()> {
        if size.cols == 0 || size.rows == 0 {
            return Err(TerminalError::InvalidSize);
        }
        self.term.resize(TermSize {
            cols: size.cols,
            rows: size.rows,
        });
        self.size = size;
        Ok(())
    }

    fn write_bytes(&mut self, data: &[u8]) -> TerminalResult<Vec<TerminalEvent>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }
        self.parser.advance(&mut self.term, data);
        let mut events = self.drain_proxy_events();
        let regions = self.collect_damage();
        if !regions.is_empty() {
            events.push(TerminalEvent::Damage { regions });
        }
        Ok(events)
    }

    fn reset_damage(&mut self) {
        self.term.reset_damage();
    }

    fn clipboard_policy(&self) -> ClipboardPolicy {
        self.policy
    }

    fn snapshot(&self) -> TerminalSnapshot {
        let cols = self.term.columns();
        let rows = self.term.screen_lines();
        let mut cells = Vec::with_capacity(rows * cols);
        for line in 0..rows {
            let row = &self.term.grid()[Line(line as i32)];
            for col in 0..cols {
                let cell = &row[Column(col)];
                if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    cells.push(CellSnapshot {
                        ch: ' ',
                        fg: RgbColor::new(0xcc, 0xcc, 0xcc),
                        bg: RgbColor::new(0x1e, 0x1e, 0x1e),
                        attrs: CellAttributes::default(),
                    });
                    continue;
                }
                let attrs = CellAttributes {
                    bold: cell.flags.contains(Flags::BOLD),
                    italic: cell.flags.contains(Flags::ITALIC),
                    underline: cell.flags.intersects(Flags::ALL_UNDERLINES),
                    inverse: cell.flags.contains(Flags::INVERSE),
                    dim: cell.flags.contains(Flags::DIM),
                    hidden: cell.flags.contains(Flags::HIDDEN),
                };
                cells.push(CellSnapshot {
                    ch: cell.c,
                    fg: color_to_rgb(&cell.fg),
                    bg: color_to_rgb(&cell.bg),
                    attrs,
                });
            }
        }
        let cursor_point = self.term.grid().cursor.point;
        let cursor = CursorInfo {
            col: cursor_point.column.0 as u16,
            row: cursor_point.line.0 as u16,
            shape: cursor_shape(self.term.cursor_style()),
            visible: self.term.mode().contains(TermMode::SHOW_CURSOR),
        };
        TerminalSnapshot {
            cols: cols as u16,
            rows: rows as u16,
            cells,
            cursor,
        }
    }
}
