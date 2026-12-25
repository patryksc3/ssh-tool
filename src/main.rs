#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod i18n;
mod storage;
mod ui;
mod util;

use eframe::egui;

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 560.0]).with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("SSH Tool", opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
