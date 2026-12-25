//! File browser view: navigation bar, file list, empty-space context menu, drag & drop.

use eframe::egui;

use crate::app::{App, Props, TabKind};
use crate::backend::Command;
use crate::util::{human, join, parent};
use egui_phosphor::regular as icons;

impl App {
    pub fn browser_ui(&mut self, ui: &mut egui::Ui, tab_idx: usize) {
        let t = self.t();
        let tab_id = self.tabs[tab_idx].id;
        let mut go_path = None;
        let mut upload_files = None;
        let mut open_new_folder = None;
        let mut open_new_file = None;
        let mut open_term_cwd = None;
        let mut edit_file = None;
        let mut dl = None;
        let mut del = None;
        let mut prop = None;

        if let TabKind::Browser(b) = &mut self.tabs[tab_idx].kind {
            // Navigation toolbar
            ui.horizontal(|ui| {
                if ui.button(icons::ARROW_UP).on_hover_text(t.folder_up).clicked() {
                    go_path = Some(parent(&b.path));
                }
                if ui.button(icons::ARROW_CLOCKWISE).on_hover_text(t.refresh).clicked() {
                    go_path = Some(b.path.clone());
                }
                let w = ui.available_width() - 8.0;
                let r = ui.add(egui::TextEdit::singleline(&mut b.path_input).desired_width(w));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go_path = Some(b.path_input.clone());
                }
            });
            ui.separator();

            // File list + clickable empty space for context menu
            egui::ScrollArea::vertical()
                .id_salt(("browser_scroll", tab_id))
                .show(ui, |ui| {
                    for e in &b.entries {
                        ui.horizontal(|ui| {
                            let r = if e.is_dir {
                                let job = crate::ui::filled_icon_label_job(
                                    ui,
                                    egui_phosphor::fill::FOLDER,
                                    crate::ui::FOLDER_COLOR,
                                    &e.name,
                                );
                                ui.selectable_label(false, job)
                            } else {
                                let job = crate::ui::filled_icon_label_job(
                                    ui,
                                    egui_phosphor::fill::FILE,
                                    crate::ui::item_text_color(ui),
                                    &e.name,
                                );
                                ui.selectable_label(false, job)
                            };
                            if r.double_clicked() {
                                if e.is_dir {
                                    go_path = Some(join(&b.path, &e.name));
                                } else {
                                    edit_file = Some(join(&b.path, &e.name));
                                }
                            }
                            if !e.is_dir {
                                ui.weak(human(e.size));
                            }
                            r.context_menu(|ui| {
                                if !e.is_dir && ui.button(format!("{} {}", icons::PENCIL_SIMPLE, t.edit)).clicked() {
                                    edit_file = Some(join(&b.path, &e.name));
                                    ui.close();
                                }
                                if ui.button(format!("{} {}", icons::DOWNLOAD_SIMPLE, t.download)).clicked() {
                                    dl = Some((e.clone(), join(&b.path, &e.name)));
                                    ui.close();
                                }
                                if ui.button(format!("{} {}", icons::TRASH, t.delete)).clicked() {
                                    del = Some(e.clone());
                                    ui.close();
                                }
                                if ui.button(format!("{} {}", icons::INFO, t.properties)).clicked() {
                                    prop = Some((e.clone(), join(&b.path, &e.name)));
                                    ui.close();
                                }
                            });
                        });
                    }
                    if b.entries.is_empty() {
                        ui.weak(t.empty_drop_hint);
                    }

                    // Remaining space below the entries acts as the empty-folder area for right-click
                    let avail = ui.available_size();
                    let min_h = avail.y.max(120.0);
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(avail.x.max(100.0), min_h),
                        egui::Sense::hover(),
                    );
                    let empty_resp = ui.interact(
                        rect,
                        egui::Id::unique(("browser_empty", tab_id)),
                        egui::Sense::click(),
                    );
                    empty_resp.context_menu(|ui| {
                        if ui.button(crate::ui::filled_icon_label_job(
                            ui,
                            egui_phosphor::fill::FILE_PLUS,
                            crate::ui::item_text_color(ui),
                            t.new_file,
                        )).clicked() {
                            open_new_file = Some(b.path.clone());
                            ui.close();
                        }
                        let new_folder_job = crate::ui::filled_icon_label_job(
                            ui,
                            egui_phosphor::fill::FOLDER_PLUS,
                            crate::ui::FOLDER_COLOR,
                            t.new_folder,
                        );
                        if ui.button(new_folder_job).clicked() {
                            open_new_folder = Some(b.path.clone());
                            ui.close();
                        }
                        if ui.button(format!("{} {}", icons::UPLOAD_SIMPLE, t.upload_files)).clicked() {
                            if let Some(files) = rfd::FileDialog::new().pick_files() {
                                upload_files = Some((files, b.path.clone()));
                            }
                            ui.close();
                        }
                        if ui.button(format!("{} {}", icons::TERMINAL_WINDOW, t.open_terminal_here)).clicked() {
                            open_term_cwd = Some(b.path.clone());
                            ui.close();
                        }
                    });
                });
        }

        if let Some(path) = go_path {
            self.send(Command::List { tab_id, path });
        }
        if let Some(dir) = open_new_file {
            self.new_file_name.clear();
            self.new_file_dir = Some(dir);
        }
        if let Some(dir) = open_new_folder {
            self.new_folder_name.clear();
            self.new_folder_dir = Some(dir);
        }
        if let Some((files, remote_dir)) = upload_files {
            self.send(Command::Upload { files, remote_dir });
        }
        if let Some(cwd) = open_term_cwd {
            self.open_shell_tab(Some(cwd));
        }
        if let Some(path) = edit_file {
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
        if let Some(e) = del {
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
