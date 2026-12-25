//! UI layer. Each submodule adds methods to `App` or helper functions.

pub mod browser;
pub mod dialogs;
pub mod login;
pub mod tabs;
pub mod terminal;

use eframe::egui;

use crate::app::App;
use crate::backend::Command;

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
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let t = app.t();
            if ui.small_button("⚙").on_hover_text(t.settings).clicked() {
                app.show_settings = !app.show_settings;
                if app.show_settings && app.connected {
                    app.send(Command::DetectEditors);
                }
            }
            if app.connected && ui.small_button(t.disconnect).clicked() {
                app.send(Command::Disconnect);
            }
        });
    });
}
