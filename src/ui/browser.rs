//! File browser view: toolbar, file list, drag & drop.

use eframe::egui;

use crate::app::{App, Props};
use crate::backend::Command;
use crate::util::{human, join, parent};

impl App {
    pub fn browser_ui(&mut self, ui: &mut egui::Ui) {
        self.toolbar(ui);
        ui.separator();
        self.file_list(ui);
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("⬆").on_hover_text("Folder wyżej").clicked() {
                self.go(parent(&self.path));
            }
            if ui.button("⟳").on_hover_text("Odśwież").clicked() {
                self.go(self.path.clone());
            }
            let w = ui.available_width() - 90.0;
            let r = ui.add(egui::TextEdit::singleline(&mut self.path_input).desired_width(w));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.go(self.path_input.clone());
            }
            if ui.button("Rozłącz").clicked() {
                self.send(Command::Disconnect);
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_dir).hint_text("nowy folder").desired_width(150.0));
            if ui.button("Utwórz").clicked() && !self.new_dir.trim().is_empty() {
                let p = join(&self.path, self.new_dir.trim());
                self.new_dir.clear();
                self.send(Command::Mkdir { path: p });
            }
            if ui.button("Wyślij pliki…").clicked() {
                if let Some(files) = rfd::FileDialog::new().pick_files() {
                    self.send(Command::Upload { files, remote_dir: self.path.clone() });
                }
            }
        });
    }

    fn file_list(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut nav = None;
            let mut dl = None;
            let mut del = None;
            let mut prop = None;
            for e in &self.entries {
                ui.horizontal(|ui| {
                    let icon = if e.is_dir { "📁" } else { "📄" };
                    let r = ui.selectable_label(false, format!("{icon} {}", e.name));
                    if e.is_dir && r.double_clicked() {
                        nav = Some(join(&self.path, &e.name));
                    }
                    if !e.is_dir {
                        ui.weak(human(e.size));
                    }
                    r.context_menu(|ui| {
                        if ui.button("Pobierz").clicked() {
                            dl = Some(e.clone());
                            ui.close();
                        }
                        if ui.button("Usuń").clicked() {
                            del = Some(e.clone());
                            ui.close();
                        }
                        if ui.button("Właściwości").clicked() {
                            prop = Some(e.clone());
                            ui.close();
                        }
                    });
                });
            }
            if self.entries.is_empty() {
                ui.weak("(pusto) – przeciągnij tutaj pliki, aby je wysłać");
            }
            if let Some(p) = nav {
                self.go(p);
            }
            if let Some(e) = dl {
                let remote = join(&self.path, &e.name);
                if e.is_dir {
                    if let Some(dir) = rfd::FileDialog::new().set_title("Wybierz folder docelowy").pick_folder() {
                        self.send(Command::Download { remote, local: dir.join(&e.name), is_dir: true });
                    }
                } else if let Some(local) = rfd::FileDialog::new().set_file_name(&e.name).save_file() {
                    self.send(Command::Download { remote, local, is_dir: false });
                }
            }
            if let Some(e) = del {
                self.confirm_del = Some(e);
            }
            if let Some(e) = prop {
                let path = join(&self.path, &e.name);
                let size = if e.is_dir {
                    self.send(Command::Properties { path: path.clone() });
                    None
                } else {
                    Some(Ok(e.size))
                };
                self.props = Some(Props { name: e.name, path, is_dir: e.is_dir, size });
            }
        });
    }
}

/// Files dropped on the window are uploaded to the current folder.
pub fn handle_drop(app: &mut App, ctx: &egui::Context) {
    let dropped: Vec<_> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .filter(|p| !p.as_os_str().is_empty())
            .collect()
    });
    if app.connected && !dropped.is_empty() {
        app.send(Command::Upload { files: dropped, remote_dir: app.path.clone() });
    }
}

/// Semi-transparent overlay shown while dragging files over the window.
pub fn drop_overlay(app: &App, ctx: &egui::Context) {
    let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if !(hovering && app.connected) {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
    let rect = ctx.content_rect();
    painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(160));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("Upuść, aby wysłać do {}", app.path),
        egui::FontId::proportional(24.0),
        egui::Color32::WHITE,
    );
}
