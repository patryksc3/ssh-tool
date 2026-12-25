//! Dialogs: properties, delete confirmation, editor picker, and settings.

use eframe::egui;

use crate::app::App;
use crate::backend::terminal::EDITORS;
use crate::backend::Command;
use crate::i18n::Lang;
use crate::util::{human, join};

pub fn show(app: &mut App, ctx: &egui::Context) {
    properties(app, ctx);
    confirm_delete(app, ctx);
    new_file(app, ctx);
    new_folder(app, ctx);
    editor_picker(app, ctx);
    settings(app, ctx);
}

fn editor_label(name: &str) -> &'static str {
    match name {
        "nvim" => "Neovim (nvim)",
        "vim" => "Vim (vim)",
        "vi" => "Vi (vi)",
        "nano" => "Nano (nano)",
        "micro" => "Micro (micro)",
        "hx" => "Helix (hx)",
        "emacs" => "Emacs (emacs)",
        _ => "",
    }
}

fn availability_text(app: &App, name: &str) -> (&'static str, egui::Color32) {
    let t = app.t();
    if !app.connected {
        return (t.connect_to_check, egui::Color32::GRAY);
    }
    match &app.available_editors {
        None => (t.checking, egui::Color32::GRAY),
        Some(list) => match list.iter().find(|(n, _)| n == name) {
            Some((_, true)) => (t.available, egui::Color32::LIGHT_GREEN),
            _ => (t.unavailable, egui::Color32::LIGHT_RED),
        },
    }
}

fn editor_picker(app: &mut App, ctx: &egui::Context) {
    if !app.show_editor_picker {
        return;
    }
    let t = app.t();
    let mut chosen: Option<String> = None;
    let mut close = false;

    egui::Window::new(t.choose_editor)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(t.choose_editor_desc);
            ui.add_space(6.0);
            for &name in EDITORS {
                let (status, color) = availability_text(app, name);
                ui.horizontal(|ui| {
                    let label = editor_label(name);
                    let display = if label.is_empty() { name } else { label };
                    if ui.button(display).clicked() {
                        chosen = Some(name.to_string());
                    }
                    ui.colored_label(color, status);
                });
            }
            ui.add_space(6.0);
            if ui.button(t.cancel).clicked() {
                close = true;
            }
        });

    if let Some(ed) = chosen {
        app.editor = Some(ed.clone());
        app.persist_settings();
        app.show_editor_picker = false;
        if let Some(path) = app.pending_edit.take() {
            app.open_editor_tab(path, ed);
        }
    } else if close {
        app.show_editor_picker = false;
        app.pending_edit = None;
    }
}

fn settings(app: &mut App, ctx: &egui::Context) {
    if !app.show_settings {
        return;
    }
    let t = app.t();
    let mut open = true;
    let mut selected_editor = app.editor.clone();
    let mut selected_lang = app.lang;
    let mut editor_changed = false;
    let mut lang_changed = false;

    egui::Window::new(t.settings)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.heading(t.settings_language);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.radio_value(&mut selected_lang, Lang::En, "English").changed() {
                    lang_changed = true;
                }
                if ui.radio_value(&mut selected_lang, Lang::Pl, "Polski").changed() {
                    lang_changed = true;
                }
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            ui.heading(t.settings_editor);
            ui.add_space(4.0);
            for &name in EDITORS {
                let (status, color) = availability_text(app, name);
                ui.horizontal(|ui| {
                    let label = editor_label(name);
                    let display = if label.is_empty() { name } else { label };
                    if ui
                        .radio_value(&mut selected_editor, Some(name.to_string()), display)
                        .changed()
                    {
                        editor_changed = true;
                    }
                    ui.colored_label(color, status);
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(t.ask_next_edit).clicked() {
                    selected_editor = None;
                    editor_changed = true;
                }
                if app.connected && ui.button(t.recheck).clicked() {
                    app.available_editors = None;
                    app.send(Command::DetectEditors);
                }
            });
        });

    if lang_changed {
        app.lang = selected_lang;
        app.send(Command::SetLang(selected_lang));
        if app.status == crate::i18n::tr(Lang::En).disconnected
            || app.status == crate::i18n::tr(Lang::Pl).disconnected
        {
            app.status = app.t().disconnected.into();
        } else if app.status == crate::i18n::tr(Lang::En).connected
            || app.status == crate::i18n::tr(Lang::Pl).connected
        {
            app.status = app.t().connected.into();
        }
        app.persist_settings();
    }
    if editor_changed {
        app.editor = selected_editor;
        app.persist_settings();
    }
    if !open {
        app.show_settings = false;
    }
}

fn properties(app: &mut App, ctx: &egui::Context) {
    let Some(p) = &app.props else { return };
    let t = app.t();
    let mut close = false;
    egui::Window::new(t.properties)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(format!("{}: {}", t.prop_name, p.name));
            ui.label(format!(
                "{}: {}",
                t.prop_type,
                if p.is_dir { t.prop_folder } else { t.prop_file }
            ));
            ui.label(format!("{}: {}", t.prop_path, p.path));
            match &p.size {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t.prop_calculating);
                    });
                }
                Some(Ok(n)) => {
                    ui.label(format!("{}: {} ({} B)", t.prop_size, human(*n), n));
                }
                Some(Err(e)) => {
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        format!("{} ({e})", t.prop_size_err),
                    );
                }
            }
            if ui.button(t.close).clicked() {
                close = true;
            }
        });
    if close {
        app.props = None;
    }
}

fn new_file(app: &mut App, ctx: &egui::Context) {
    let Some(dir) = app.new_file_dir.clone() else { return };
    let t = app.t();
    let mut create = false;
    let mut cancel = false;

    egui::Window::new(t.new_file)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(t.file_name);
            let r = ui.text_edit_singleline(&mut app.new_file_name);
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                create = true;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(t.create).clicked() {
                    create = true;
                }
                if ui.button(t.cancel).clicked() {
                    cancel = true;
                }
            });
        });

    if create && !app.new_file_name.trim().is_empty() {
        let path = join(&dir, app.new_file_name.trim());
        app.send(Command::CreateFile { path });
        app.new_file_name.clear();
        app.new_file_dir = None;
    } else if cancel {
        app.new_file_name.clear();
        app.new_file_dir = None;
    }
}

fn new_folder(app: &mut App, ctx: &egui::Context) {
    let Some(dir) = app.new_folder_dir.clone() else { return };
    let t = app.t();
    let mut create = false;
    let mut cancel = false;

    egui::Window::new(t.new_folder)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(t.folder_name);
            let r = ui.text_edit_singleline(&mut app.new_folder_name);
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                create = true;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(t.create).clicked() {
                    create = true;
                }
                if ui.button(t.cancel).clicked() {
                    cancel = true;
                }
            });
        });

    if create && !app.new_folder_name.trim().is_empty() {
        let path = join(&dir, app.new_folder_name.trim());
        app.send(Command::Mkdir { path });
        app.new_folder_name.clear();
        app.new_folder_dir = None;
    } else if cancel {
        app.new_folder_name.clear();
        app.new_folder_dir = None;
    }
}

fn confirm_delete(app: &mut App, ctx: &egui::Context) {
    let Some(e) = app.confirm_del.clone() else { return };
    let t = app.t();
    let mut decision = None;
    egui::Window::new(t.confirm_delete)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            let msg = if e.is_dir {
                t.delete_folder_q.replace("{name}", &e.name)
            } else {
                t.delete_file_q.replace("{name}", &e.name)
            };
            ui.label(msg);
            ui.horizontal(|ui| {
                if ui.button(t.delete).clicked() {
                    decision = Some(true);
                }
                if ui.button(t.cancel).clicked() {
                    decision = Some(false);
                }
            });
        });
    if let Some(yes) = decision {
        if yes {
            let dir = app.active_browser_path().unwrap_or_else(|| app.home.clone());
            app.send(Command::Delete {
                path: join(&dir, &e.name),
                is_dir: e.is_dir,
            });
        }
        app.confirm_del = None;
    }
}
