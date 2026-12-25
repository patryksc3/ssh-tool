//! Browser-style tab bar displayed at the top when connected.

use eframe::egui;

use crate::app::App;

pub fn tab_bar(app: &mut App, ui: &mut egui::Ui) {
    let t = app.t();
    let mut switch_to = None;
    let mut close_idx = None;
    let mut new_shell = false;
    let mut new_browser = false;

    ui.horizontal(|ui| {
        egui::ScrollArea::horizontal()
            .id_salt("tab_bar_scroll")
            .auto_shrink([true, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, tab) in app.tabs.iter().enumerate() {
                        let is_active = i == app.active_tab;
                        let bg = if is_active {
                            ui.visuals().selection.bg_fill
                        } else {
                            ui.visuals().widgets.inactive.bg_fill
                        };
                        egui::Frame::NONE
                            .fill(bg)
                            .corner_radius(egui::CornerRadius {
                                nw: 4,
                                ne: 4,
                                sw: 0,
                                se: 0,
                            })
                            .inner_margin(egui::Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let label = tab.label();
                                    if ui
                                        .add(egui::Button::new(label).frame(false))
                                        .clicked()
                                    {
                                        switch_to = Some(i);
                                    }
                                    if ui
                                        .add(egui::Button::new("×").frame(false))
                                        .on_hover_text(t.close_tab)
                                        .clicked()
                                    {
                                        close_idx = Some(i);
                                    }
                                });
                            });
                    }
                });
            });

        ui.menu_button("+", |ui| {
            if ui.button(format!(">_ {}", t.tab_terminal)).clicked() {
                new_shell = true;
                ui.close();
            }
            if ui.button(format!("📁 {}", t.tab_browser)).clicked() {
                new_browser = true;
                ui.close();
            }
        });
    });

    if let Some(i) = switch_to {
        app.active_tab = i;
    }
    if let Some(i) = close_idx {
        app.close_tab(i);
    }
    if new_shell {
        app.open_shell_tab(None);
    }
    if new_browser {
        let start = app.active_browser_path().unwrap_or_else(|| app.home.clone());
        app.open_browser_tab(start);
    }
}
