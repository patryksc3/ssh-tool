//! Embedded terminal tab backed by `vt100::Parser`.

use std::num::NonZeroU16;

use eframe::egui;

use crate::app::{App, TabKind};
use crate::backend::Command;

pub const DEFAULT_COLS: u16 = 100;
pub const DEFAULT_ROWS: u16 = 30;

pub struct TerminalView {
    pub title: String,
    pub is_editor: bool,
    parser: vt100::Parser,
    cols: u16,
    rows: u16,
    last_resize: (u16, u16),
}

impl TerminalView {
    pub fn new(title: String, is_editor: bool) -> Self {
        let cols = NonZeroU16::new(DEFAULT_COLS).unwrap();
        let rows = NonZeroU16::new(DEFAULT_ROWS).unwrap();
        Self {
            title,
            is_editor,
            parser: vt100::Parser::new(rows, cols, 0),
            cols: DEFAULT_COLS,
            rows: DEFAULT_ROWS,
            last_resize: (DEFAULT_COLS, DEFAULT_ROWS),
        }
    }

    pub fn process(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    /// Renders the terminal inline inside `ui` and returns `(input_bytes, resize)`.
    fn show_inline(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        capture_input: bool,
    ) -> (Vec<u8>, Option<(u16, u16)>) {
        let mut input = Vec::new();
        let mut resize = None;

        let font = egui::FontId::monospace(14.0);
        let char_w = ui.fonts_mut(|f| f.glyph_width(&font, 'M')).max(6.0);
        let row_h = ui.fonts_mut(|f| f.row_height(&font)).max(12.0);

        let avail = ui.available_size();
        let new_cols = (avail.x / char_w).floor().clamp(20.0, 400.0) as u16;
        let new_rows = (avail.y / row_h).floor().clamp(5.0, 200.0) as u16;

        if (new_cols, new_rows) != (self.cols, self.rows) {
            self.cols = new_cols;
            self.rows = new_rows;
            if let (Some(c), Some(r)) = (NonZeroU16::new(new_cols), NonZeroU16::new(new_rows)) {
                self.parser.set_size(r, c);
            }
            if self.last_resize != (new_cols, new_rows) {
                self.last_resize = (new_cols, new_rows);
                resize = Some((new_cols, new_rows));
            }
        }

        let desired = egui::vec2(self.cols as f32 * char_w, self.rows as f32 * row_h);
        let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
        if resp.clicked() {
            resp.request_focus();
        }

        let painter = ui.painter_at(rect);
        let default_bg = egui::Color32::from_rgb(24, 24, 28);
        let default_fg = egui::Color32::from_rgb(220, 220, 224);
        painter.rect_filled(rect, 0.0, default_bg);

        let screen = self.parser.screen();
        let (cur_r, cur_c) = screen.cursor_position();
        let hide_cursor = screen.hide_cursor();

        for r in 0..self.rows {
            let y = rect.min.y + r as f32 * row_h;
            for c in 0..self.cols {
                let Some(cell) = screen.cell(r, c) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let x = rect.min.x + c as f32 * char_w;
                let w = if cell.is_wide() { char_w * 2.0 } else { char_w };
                let cell_rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, row_h));

                let mut fg = to_color(cell.fgcolor(), default_fg);
                let mut bg = to_color(cell.bgcolor(), default_bg);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if !hide_cursor && r == cur_r && c == cur_c {
                    std::mem::swap(&mut fg, &mut bg);
                }

                if bg != default_bg {
                    painter.rect_filled(cell_rect, 0.0, bg);
                }

                let text = cell.contents();
                if !text.is_empty() && text != " " {
                    painter.text(
                        egui::pos2(x, y),
                        egui::Align2::LEFT_TOP,
                        text,
                        font.clone(),
                        fg,
                    );
                }

                if cell.underline() {
                    let uy = y + row_h - 1.0;
                    painter.line_segment(
                        [egui::pos2(x, uy), egui::pos2(x + w, uy)],
                        egui::Stroke::new(1.0, fg),
                    );
                }
            }
        }

        if capture_input {
            let app_cursor = screen.application_cursor();
            ctx.input(|i| {
                for ev in &i.events {
                    match ev {
                        egui::Event::Text(t) => input.extend_from_slice(t.as_bytes()),
                        egui::Event::Paste(t) => input.extend_from_slice(t.as_bytes()),
                        egui::Event::Key { key, pressed: true, modifiers, .. } => {
                            if modifiers.ctrl && !modifiers.alt {
                                if let Some(b) = ctrl_key_byte(*key) {
                                    input.push(b);
                                    continue;
                                }
                            }
                            if let Some(seq) = special_key_bytes(*key, app_cursor) {
                                input.extend_from_slice(seq);
                            }
                        }
                        _ => {}
                    }
                }
            });
        }

        (input, resize)
    }
}

pub fn show_active(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context, tab_idx: usize) {
    let tab_id = app.tabs[tab_idx].id;
    let capture_input = !app.has_modal();
    let (input, resize) = match &mut app.tabs[tab_idx].kind {
        TabKind::Terminal(term) => term.show_inline(ui, ctx, capture_input),
        TabKind::Browser(_) | TabKind::Utilities(_) => return,
    };
    if let Some((cols, rows)) = resize {
        app.send(Command::TermResize { tab_id, cols, rows });
    }
    if !input.is_empty() {
        app.send(Command::TermInput { tab_id, data: input });
    }
}

fn ctrl_key_byte(key: egui::Key) -> Option<u8> {
    use egui::Key::*;
    let b = match key {
        A => 1, B => 2, C => 3, D => 4, E => 5, F => 6, G => 7, H => 8,
        I => 9, J => 10, K => 11, L => 12, M => 13, N => 14, O => 15, P => 16,
        Q => 17, R => 18, S => 19, T => 20, U => 21, V => 22, W => 23, X => 24,
        Y => 25, Z => 26,
        OpenBracket => 27, Backslash => 28, CloseBracket => 29,
        _ => return None,
    };
    Some(b)
}

fn special_key_bytes(key: egui::Key, app_cursor: bool) -> Option<&'static [u8]> {
    use egui::Key::*;
    Some(match key {
        Enter => b"\r",
        Backspace => b"\x7f",
        Tab => b"\t",
        Escape => b"\x1b",
        ArrowUp => if app_cursor { b"\x1bOA" } else { b"\x1b[A" },
        ArrowDown => if app_cursor { b"\x1bOB" } else { b"\x1b[B" },
        ArrowRight => if app_cursor { b"\x1bOC" } else { b"\x1b[C" },
        ArrowLeft => if app_cursor { b"\x1bOD" } else { b"\x1b[D" },
        Home => if app_cursor { b"\x1bOH" } else { b"\x1b[H" },
        End => if app_cursor { b"\x1bOF" } else { b"\x1b[F" },
        Insert => b"\x1b[2~",
        Delete => b"\x1b[3~",
        PageUp => b"\x1b[5~",
        PageDown => b"\x1b[6~",
        F1 => b"\x1bOP",
        F2 => b"\x1bOQ",
        F3 => b"\x1bOR",
        F4 => b"\x1bOS",
        F5 => b"\x1b[15~",
        F6 => b"\x1b[17~",
        F7 => b"\x1b[18~",
        F8 => b"\x1b[19~",
        F9 => b"\x1b[20~",
        F10 => b"\x1b[21~",
        F11 => b"\x1b[23~",
        F12 => b"\x1b[24~",
        _ => return None,
    })
}

fn to_color(c: vt100::Color, default: egui::Color32) -> egui::Color32 {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => egui::Color32::from_rgb(r, g, b),
        vt100::Color::Idx(i) => idx_color(i),
    }
}

fn idx_color(i: u8) -> egui::Color32 {
    const ANSI16: [(u8, u8, u8); 16] = [
        (0, 0, 0),       (205, 49, 49),   (13, 188, 121),  (229, 229, 16),
        (36, 114, 200),  (188, 63, 188),  (17, 168, 205),  (229, 229, 229),
        (102, 102, 102), (241, 76, 76),   (35, 209, 139),  (245, 245, 67),
        (59, 142, 234),  (214, 112, 214), (41, 184, 219),  (255, 255, 255),
    ];
    match i {
        0..=15 => {
            let (r, g, b) = ANSI16[i as usize];
            egui::Color32::from_rgb(r, g, b)
        }
        16..=231 => {
            let v = i - 16;
            let level = |x: u8| if x == 0 { 0 } else { 55 + x * 40 };
            egui::Color32::from_rgb(level(v / 36), level((v / 6) % 6), level(v % 6))
        }
        232..=255 => {
            let g = 8 + (i - 232) * 10;
            egui::Color32::from_rgb(g, g, g)
        }
    }
}
