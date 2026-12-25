//! UI layer. Each submodule adds methods to `App` or helper functions.

pub mod browser;
pub mod dialogs;
pub mod login;
pub mod tabs;
pub mod terminal;
pub mod utilities;

use eframe::egui;

use crate::app::App;
use crate::backend::Command;
use egui_phosphor::regular as icons;

pub const FOLDER_COLOR: egui::Color32 = egui::Color32::from_rgb(235, 195, 65);

pub fn item_text_color(ui: &egui::Ui) -> egui::Color32 {
    // Same color egui uses for inactive buttons/labels (brighter than `text_color()`, softer than `strong_text_color()`).
    ui.visuals().widgets.inactive.text_color()
}

fn make_icon_label_job(
    ui: &egui::Ui,
    icon: &str,
    icon_font: egui::FontId,
    icon_color: egui::Color32,
    text: &str,
) -> egui::text::LayoutJob {
    let text_font = egui::TextStyle::Body.resolve(ui.style());
    let text_color = item_text_color(ui);
    let mut job = egui::text::LayoutJob::default();
    job.append(
        icon,
        0.0,
        egui::TextFormat {
            font_id: icon_font,
            color: icon_color,
            ..Default::default()
        },
    );
    job.append(
        &format!(" {text}"),
        0.0,
        egui::TextFormat {
            font_id: text_font,
            color: text_color,
            ..Default::default()
        },
    );
    job
}

pub fn icon_label_job(
    ui: &egui::Ui,
    icon: &str,
    icon_color: egui::Color32,
    text: &str,
) -> egui::text::LayoutJob {
    let font = egui::TextStyle::Body.resolve(ui.style());
    make_icon_label_job(ui, icon, font, icon_color, text)
}

pub fn filled_icon_label_job(
    ui: &egui::Ui,
    icon: &str,
    icon_color: egui::Color32,
    text: &str,
) -> egui::text::LayoutJob {
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    let font = egui::FontId::new(size, egui::FontFamily::Name("phosphor-fill".into()));
    make_icon_label_job(ui, icon, font, icon_color, text)
}

pub fn status_bar(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if app.busy {
            ui.spinner();
        }
        ui.label(&app.status);
        if let Some(e) = app.error.clone() {
            ui.colored_label(egui::Color32::LIGHT_RED, e);
            if ui.small_button(icons::X).clicked() {
                app.error = None;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let t = app.t();
            if ui.small_button(icons::GEAR).on_hover_text(t.settings).clicked() {
                app.show_settings = !app.show_settings;
                if app.show_settings && app.connected {
                    app.send(Command::DetectEditors);
                }
            }
            if app.connected && ui.small_button(format!("{} {}", icons::SIGN_OUT, t.disconnect)).clicked() {
                app.send(Command::Disconnect);
            }
        });
    });
}
