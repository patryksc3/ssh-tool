//! UI layer. Each submodule adds methods to `App` or helper functions.

pub mod browser;
pub mod dialogs;
pub mod login;

use eframe::egui;

use crate::app::App;

pub fn status_bar(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if app.busy {
            ui.spinner();
        }
        ui.label(&app.status);
        if let Some(e) = app.error.clone() {
            ui.colored_label(egui::Color32::LIGHT_RED, e);
            if ui.small_button("x").clicked() {
                app.error = None;
            }
        }
    });
}
