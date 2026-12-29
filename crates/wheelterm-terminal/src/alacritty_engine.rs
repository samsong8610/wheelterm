use std::sync::Arc;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::{self, Config, Term};
use alacritty_terminal::vte::ansi::{self, Color, CursorStyle, NamedColor};
use parking_lot::Mutex as ParkingMutex;

use crate::{
    CellAttributes, CellSnapshot, ClipboardPolicy, CursorInfo, CursorShape, DamageRegion, RgbColor,
    TerminalEngine, TerminalError, TerminalEvent, TerminalResult, TerminalSize, TerminalSnapshot,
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
}

impl AlacrittyTerminalEngine {
    pub fn new(cols: u16, rows: u16) -> Self {
        let config = Config {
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
        }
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
                Event::ClipboardLoad(_, _) if !self.policy.allow_osc52_read => {
                    out.push(TerminalEvent::ClipboardReadRequest);
                }
                Event::ClipboardLoad(_, _) => out.push(TerminalEvent::ClipboardReadRequest),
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
