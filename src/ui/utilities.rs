//! Utilities tab: launcher menu for server helpers and Docker containers view.

use eframe::egui;
use egui_phosphor::regular as icons;

use crate::app::{App, TabKind, UtilityTool};
use crate::backend::Command;

impl App {
    pub fn utilities_ui(&mut self, ui: &mut egui::Ui, tab_idx: usize) {
        let t = self.t();
        let tab_id = self.tabs[tab_idx].id;
        let mut fetch_docker = false;

        if let TabKind::Utilities(u) = &mut self.tabs[tab_idx].kind {
            match u.tool {
                UtilityTool::Menu => {
                    ui.heading(t.utilities_heading);
                    ui.add_space(8.0);

                    let btn_job = crate::ui::icon_label_job(
                        ui,
                        icons::CUBE,
                        egui::Color32::from_rgb(75, 165, 240),
                        t.docker_containers,
                    );
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            if ui.add(egui::Button::new(btn_job).frame(false)).clicked() {
                                u.tool = UtilityTool::Docker;
                                u.docker = None;
                                fetch_docker = true;
                            }
                            ui.weak(t.docker_desc);
                        });
                }
                UtilityTool::Docker => {
                    ui.horizontal(|ui| {
                        if ui.button(icons::ARROW_LEFT).on_hover_text(t.back).clicked() {
                            u.tool = UtilityTool::Menu;
                        }
                        if ui
                            .button(icons::ARROW_CLOCKWISE)
                            .on_hover_text(t.refresh)
                            .clicked()
                        {
                            u.docker = None;
                            fetch_docker = true;
                        }
                        ui.heading(t.docker_containers);
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.checkbox(&mut u.docker_show_stopped, t.docker_show_stopped);
                            },
                        );
                    });
                    ui.separator();

                    match &u.docker {
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(t.docker_loading);
                            });
                        }
                        Some(Err(err)) => {
                            ui.colored_label(egui::Color32::LIGHT_RED, err);
                        }
                        Some(Ok(list)) => {
                            let visible: Vec<_> = list
                                .iter()
                                .filter(|c| u.docker_show_stopped || c.state == "running")
                                .collect();

                            if visible.is_empty() {
                                ui.weak(t.docker_empty);
                            } else {
                                egui::ScrollArea::both()
                                    .id_salt(("docker_table", tab_id))
                                    .show(ui, |ui| {
                                        egui::Grid::new(("docker_grid", tab_id))
                                            .num_columns(5)
                                            .striped(true)
                                            .spacing([16.0, 6.0])
                                            .show(ui, |ui| {
                                                ui.strong(t.docker_col_name);
                                                ui.strong(t.docker_col_status);
                                                ui.strong(t.docker_col_ports);
                                                ui.strong(t.docker_col_image);
                                                ui.strong(t.docker_col_id);
                                                ui.end_row();

                                                for c in visible {
                                                    let status_color = if c.state == "running" {
                                                        egui::Color32::LIGHT_GREEN
                                                    } else {
                                                        egui::Color32::GRAY
                                                    };
                                                    ui.label(&c.name);
                                                    ui.colored_label(status_color, &c.status);
                                                    ui.label(if c.ports.is_empty() {
                                                        "—"
                                                    } else {
                                                        &c.ports
                                                    });
                                                    ui.weak(&c.image);
                                                    ui.weak(&c.id);
                                                    ui.end_row();
                                                }
                                            });
                                    });
                            }
                        }
                    }
                }
            }
        }

        if fetch_docker {
            self.send(Command::ListDocker { tab_id });
        }
    }
}
