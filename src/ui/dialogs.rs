//! Dialogs: properties and delete confirmation.

use eframe::egui;

use crate::app::App;
use crate::backend::Command;
use crate::util::{human, join};

pub fn show(app: &mut App, ctx: &egui::Context) {
    properties(app, ctx);
    confirm_delete(app, ctx);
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
            app.send(Command::Delete { path: join(&app.path, &e.name), is_dir: e.is_dir });
        }
        app.confirm_del = None;
    }
}
