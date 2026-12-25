//! Dialogs: properties, delete confirmation, editor picker, and settings.

use eframe::egui;

use crate::app::App;
use crate::backend::terminal::EDITORS;
use crate::backend::Command;
use crate::storage::save_editor;
use crate::util::{human, join};

pub fn show(app: &mut App, ctx: &egui::Context) {
    properties(app, ctx);
    confirm_delete(app, ctx);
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
    if !app.connected {
        return ("(połącz, aby sprawdzić)", egui::Color32::GRAY);
    }
    match &app.available_editors {
        None => ("(sprawdzanie...)", egui::Color32::GRAY),
        Some(list) => match list.iter().find(|(n, _)| n == name) {
            Some((_, true)) => ("dostępny", egui::Color32::LIGHT_GREEN),
            _ => ("niedostępny", egui::Color32::LIGHT_RED),
        },
    }
}

fn editor_picker(app: &mut App, ctx: &egui::Context) {
    if !app.show_editor_picker {
        return;
    }
    let mut chosen: Option<String> = None;
    let mut close = false;

    egui::Window::new("Wybierz edytor tekstu")
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label("Wybierz edytor uruchamiany na serwerze. Wybór zostanie zapisany (zmiana: ikona ⚙).");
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
            if ui.button("Anuluj").clicked() {
                close = true;
            }
        });

    if let Some(ed) = chosen {
        app.editor = Some(ed.clone());
        save_editor(Some(&ed));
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
    let mut open = true;
    let mut selected = app.editor.clone();
    let mut changed = false;

    egui::Window::new("Ustawienia")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.heading("Edytor tekstu na serwerze");
            ui.add_space(4.0);
            for &name in EDITORS {
                let (status, color) = availability_text(app, name);
                ui.horizontal(|ui| {
                    let label = editor_label(name);
                    let display = if label.is_empty() { name } else { label };
                    if ui.radio_value(&mut selected, Some(name.to_string()), display).changed() {
                        changed = true;
                    }
                    ui.colored_label(color, status);
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Pytaj przy następnej edycji").clicked() {
                    selected = None;
                    changed = true;
                }
                if app.connected && ui.button("Sprawdź ponownie").clicked() {
                    app.available_editors = None;
                    app.send(Command::DetectEditors);
                }
            });
        });

    if changed {
        app.editor = selected.clone();
        save_editor(selected.as_deref());
    }
    if !open {
        app.show_settings = false;
    }
}

fn properties(app: &mut App, ctx: &egui::Context) {
    let Some(p) = &app.props else { return };
    let mut close = false;
    egui::Window::new("Właściwości").collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label(format!("Nazwa: {}", p.name));
        ui.label(format!("Typ: {}", if p.is_dir { "folder" } else { "plik" }));
        ui.label(format!("Ścieżka: {}", p.path));
        match &p.size {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Obliczanie rozmiaru...");
                });
            }
            Some(Ok(n)) => {
                ui.label(format!("Rozmiar: {} ({} B)", human(*n), n));
            }
            Some(Err(e)) => {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Rozmiar: błąd ({e})"));
            }
        }
        if ui.button("Zamknij").clicked() {
            close = true;
        }
    });
    if close {
        app.props = None;
    }
}

fn confirm_delete(app: &mut App, ctx: &egui::Context) {
    let Some(e) = app.confirm_del.clone() else { return };
    let mut decision = None;
    egui::Window::new("Potwierdź usunięcie").collapsible(false).resizable(false).show(ctx, |ui| {
        if e.is_dir {
            ui.label(format!("Usunąć folder \"{}\" wraz z całą zawartością?", e.name));
        } else {
            ui.label(format!("Usunąć plik \"{}\"?", e.name));
        }
        ui.horizontal(|ui| {
            if ui.button("Usuń").clicked() {
                decision = Some(true);
            }
            if ui.button("Anuluj").clicked() {
                decision = Some(false);
            }
        });
    });
    if let Some(yes) = decision {
        if yes {
            let dir = app.active_browser_path().unwrap_or_else(|| app.home.clone());
            app.send(Command::Delete { path: join(&dir, &e.name), is_dir: e.is_dir });
        }
        app.confirm_del = None;
    }
}
