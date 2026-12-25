//! File browser view: toolbar, file list, drag & drop.

use eframe::egui;

use crate::app::{App, Props, TabKind};
use crate::backend::Command;
use crate::util::{human, join, parent};

impl App {
    pub fn browser_ui(&mut self, ui: &mut egui::Ui, tab_idx: usize) {
        let t = self.t();
        let tab_id = self.tabs[tab_idx].id;
        let mut go_path = None;
        let mut mkdir_path = None;
        let mut upload_files = None;
        let mut edit_file = None;
        let mut dl = None;
        let mut del = None;
        let mut prop = None;

        if let TabKind::Browser(b) = &mut self.tabs[tab_idx].kind {
            // Toolbar
            ui.horizontal(|ui| {
                if ui.button("⬆").on_hover_text(t.folder_up).clicked() {
                    go_path = Some(parent(&b.path));
                }
                if ui.button("⟳").on_hover_text(t.refresh).clicked() {
                    go_path = Some(b.path.clone());
                }
                let w = ui.available_width() - 8.0;
                let r = ui.add(egui::TextEdit::singleline(&mut b.path_input).desired_width(w));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go_path = Some(b.path_input.clone());
                }
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut b.new_dir)
                        .hint_text(t.new_folder_hint)
                        .desired_width(150.0),
                );
                if ui.button(t.create).clicked() && !b.new_dir.trim().is_empty() {
                    mkdir_path = Some(join(&b.path, b.new_dir.trim()));
                    b.new_dir.clear();
                }
                if ui.button(t.upload_files).clicked() {
                    if let Some(files) = rfd::FileDialog::new().pick_files() {
                        upload_files = Some((files, b.path.clone()));
                    }
                }
            });
            ui.separator();

            // File list
            egui::ScrollArea::vertical()
                .id_salt(("browser_scroll", tab_id))
                .show(ui, |ui| {
                    for e in &b.entries {
                        ui.horizontal(|ui| {
                            let icon = if e.is_dir { "📁" } else { "📄" };
                            let r = ui.selectable_label(false, format!("{icon} {}", e.name));
                            if r.double_clicked() {
                                if e.is_dir {
                                    go_path = Some(join(&b.path, &e.name));
                                } else {
                                    edit_file = Some((e.clone(), join(&b.path, &e.name)));
                                }
                            }
                            if !e.is_dir {
                                ui.weak(human(e.size));
                            }
                            r.context_menu(|ui| {
                                if !e.is_dir && ui.button(t.edit).clicked() {
                                    edit_file = Some((e.clone(), join(&b.path, &e.name)));
                                    ui.close();
                                }
                                if ui.button(t.download).clicked() {
                                    dl = Some((e.clone(), join(&b.path, &e.name)));
                                    ui.close();
                                }
                                if ui.button(t.delete).clicked() {
                                    del = Some((e.clone(), b.path.clone()));
                                    ui.close();
                                }
                                if ui.button(t.properties).clicked() {
                                    prop = Some((e.clone(), join(&b.path, &e.name)));
                                    ui.close();
                                }
                            });
                        });
                    }
                    if b.entries.is_empty() {
                        ui.weak(t.empty_drop_hint);
                    }
                });
        }

        if let Some(path) = go_path {
            self.send(Command::List { tab_id, path });
        }
        if let Some(path) = mkdir_path {
            self.send(Command::Mkdir { path });
        }
        if let Some((files, remote_dir)) = upload_files {
            self.send(Command::Upload { files, remote_dir });
        }
        if let Some((_e, path)) = edit_file {
            match self.editor.clone() {
                Some(editor) => self.open_editor_tab(path, editor),
                None => {
                    self.pending_edit = Some(path);
                    self.show_editor_picker = true;
                    if self.available_editors.is_none() {
                        self.send(Command::DetectEditors);
                    }
                }
            }
        }
        if let Some((e, remote)) = dl {
            if e.is_dir {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title(t.choose_dest_folder)
                    .pick_folder()
                {
                    self.send(Command::Download {
                        remote,
                        local: dir.join(&e.name),
                        is_dir: true,
                    });
                }
            } else if let Some(local) = rfd::FileDialog::new().set_file_name(&e.name).save_file() {
                self.send(Command::Download {
                    remote,
                    local,
                    is_dir: false,
                });
            }
        }
        if let Some((e, _dir)) = del {
            self.confirm_del = Some(e);
        }
        if let Some((e, path)) = prop {
            let size = if e.is_dir {
                self.send(Command::Properties { path: path.clone() });
                None
            } else {
                Some(Ok(e.size))
            };
            self.props = Some(Props {
                name: e.name,
                path,
                is_dir: e.is_dir,
                size,
            });
        }
    }
}

/// Files dropped on the window are uploaded to the active browser tab's folder.
pub fn handle_drop(app: &mut App, ctx: &egui::Context) {
    let Some(remote_dir) = app.active_browser_path() else { return };
    let dropped: Vec<_> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .filter(|p| !p.as_os_str().is_empty())
            .collect()
    });
    if app.connected && !dropped.is_empty() {
        app.send(Command::Upload { files: dropped, remote_dir });
    }
}

/// Semi-transparent overlay shown while dragging files over an active browser tab.
pub fn drop_overlay(app: &App, ctx: &egui::Context) {
    let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let Some(path) = app.active_browser_path() else { return };
    if !(hovering && app.connected) {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("drop"),
    ));
    let rect = ctx.content_rect();
    painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(160));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{} {path}", app.t().drop_to_upload_prefix),
        egui::FontId::proportional(24.0),
        egui::Color32::WHITE,
    );
}
