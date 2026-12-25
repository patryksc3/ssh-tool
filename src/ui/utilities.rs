//! Utilities tab: launcher menu, Docker containers view, and system monitor.

use std::time::{Duration, Instant};

use eframe::egui;
use egui_phosphor::regular as icons;

use crate::app::{App, ProcSort, TabKind, UtilityTool};
use crate::backend::Command;
use crate::util::human;

fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

fn bar_color(ratio: f32) -> egui::Color32 {
    if ratio >= 0.85 {
        egui::Color32::from_rgb(220, 75, 75)
    } else if ratio >= 0.65 {
        egui::Color32::from_rgb(230, 175, 65)
    } else {
        egui::Color32::from_rgb(75, 185, 120)
    }
}

impl App {
    pub fn utilities_ui(&mut self, ui: &mut egui::Ui, tab_idx: usize) {
        let t = self.t();
        let tab_id = self.tabs[tab_idx].id;
        let mut fetch_docker = false;
        let mut fetch_stats = false;

        if let TabKind::Utilities(u) = &mut self.tabs[tab_idx].kind {
            match u.tool {
                UtilityTool::Menu => {
                    ui.heading(t.utilities_heading);
                    ui.add_space(8.0);

                    let docker_job = crate::ui::icon_label_job(
                        ui,
                        icons::CUBE,
                        egui::Color32::from_rgb(75, 165, 240),
                        t.docker_containers,
                    );
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            if ui.add(egui::Button::new(docker_job).frame(false)).clicked() {
                                u.tool = UtilityTool::Docker;
                                u.docker = None;
                                fetch_docker = true;
                            }
                            ui.weak(t.docker_desc);
                        });

                    ui.add_space(8.0);

                    let monitor_job = crate::ui::icon_label_job(
                        ui,
                        icons::GAUGE,
                        egui::Color32::from_rgb(90, 200, 130),
                        t.monitor_title,
                    );
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            if ui.add(egui::Button::new(monitor_job).frame(false)).clicked() {
                                u.tool = UtilityTool::SystemMonitor;
                                u.stats = None;
                                u.stats_loading = true;
                                u.stats_last_refresh = None;
                                fetch_stats = true;
                            }
                            ui.weak(t.monitor_desc);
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
                UtilityTool::SystemMonitor => {
                    if u.stats_auto_refresh && !u.stats_loading {
                        let due = match u.stats_last_refresh {
                            Some(last) => last.elapsed() >= Duration::from_secs(2),
                            None => true,
                        };
                        if due {
                            u.stats_loading = true;
                            u.stats_last_refresh = Some(Instant::now());
                            fetch_stats = true;
                        } else if let Some(last) = u.stats_last_refresh {
                            let wait = Duration::from_secs(2).saturating_sub(last.elapsed());
                            ui.ctx().request_repaint_after(wait);
                        }
                    }

                    ui.horizontal(|ui| {
                        if ui.button(icons::ARROW_LEFT).on_hover_text(t.back).clicked() {
                            u.tool = UtilityTool::Menu;
                        }
                        if ui
                            .button(icons::ARROW_CLOCKWISE)
                            .on_hover_text(t.refresh)
                            .clicked()
                            && !u.stats_loading
                        {
                            u.stats_loading = true;
                            fetch_stats = true;
                        }
                        ui.heading(t.monitor_title);
                        if u.stats_loading && u.stats.is_some() {
                            ui.spinner();
                        }
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.checkbox(&mut u.stats_auto_refresh, t.monitor_auto_refresh);
                            },
                        );
                    });
                    ui.separator();

                    match &u.stats {
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(t.monitor_loading);
                            });
                        }
                        Some(Err(err)) => {
                            ui.colored_label(egui::Color32::LIGHT_RED, err);
                        }
                        Some(Ok(s)) => {
                            egui::ScrollArea::vertical()
                                .id_salt(("monitor_scroll", tab_id))
                                .show(ui, |ui| {
                                    egui::Grid::new(("monitor_bars", tab_id))
                                        .num_columns(2)
                                        .spacing([12.0, 8.0])
                                        .show(ui, |ui| {
                                            let cpu_r = (s.cpu_percent / 100.0).clamp(0.0, 1.0);
                                            ui.strong("CPU");
                                            ui.add(
                                                egui::ProgressBar::new(cpu_r)
                                                    .fill(bar_color(cpu_r))
                                                    .text(format!(
                                                        "{:.1}% ({} {})",
                                                        s.cpu_percent, s.cores, t.monitor_cores
                                                    )),
                                            );
                                            ui.end_row();

                                            let mem_r = if s.mem_total > 0 {
                                                (s.mem_used as f32 / s.mem_total as f32)
                                                    .clamp(0.0, 1.0)
                                            } else {
                                                0.0
                                            };
                                            ui.strong("RAM");
                                            ui.add(
                                                egui::ProgressBar::new(mem_r)
                                                    .fill(bar_color(mem_r))
                                                    .text(format!(
                                                        "{} / {} ({:.1}%)",
                                                        human(s.mem_used),
                                                        human(s.mem_total),
                                                        mem_r * 100.0
                                                    )),
                                            );
                                            ui.end_row();

                                            if s.swap_total > 0 {
                                                let swap_r = (s.swap_used as f32
                                                    / s.swap_total as f32)
                                                    .clamp(0.0, 1.0);
                                                ui.strong("Swap");
                                                ui.add(
                                                    egui::ProgressBar::new(swap_r)
                                                        .fill(bar_color(swap_r))
                                                        .text(format!(
                                                            "{} / {} ({:.1}%)",
                                                            human(s.swap_used),
                                                            human(s.swap_total),
                                                            swap_r * 100.0
                                                        )),
                                                );
                                                ui.end_row();
                                            }

                                            if s.disk_total > 0 {
                                                let disk_r = (s.disk_used as f32
                                                    / s.disk_total as f32)
                                                    .clamp(0.0, 1.0);
                                                ui.strong(t.monitor_disk);
                                                ui.add(
                                                    egui::ProgressBar::new(disk_r)
                                                        .fill(bar_color(disk_r))
                                                        .text(format!(
                                                            "{} / {} ({:.1}%)",
                                                            human(s.disk_used),
                                                            human(s.disk_total),
                                                            disk_r * 100.0
                                                        )),
                                                );
                                                ui.end_row();
                                            }
                                        });

                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        ui.weak(format!("{}: {}", t.monitor_load, s.load_avg));
                                        ui.separator();
                                        ui.weak(format!(
                                            "{}: {}",
                                            t.monitor_uptime,
                                            format_uptime(s.uptime_secs)
                                        ));
                                    });

                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        ui.strong(t.monitor_top_procs);
                                        ui.selectable_value(
                                            &mut u.proc_sort,
                                            ProcSort::Cpu,
                                            t.monitor_sort_cpu,
                                        );
                                        ui.selectable_value(
                                            &mut u.proc_sort,
                                            ProcSort::Mem,
                                            t.monitor_sort_ram,
                                        );
                                    });
                                    ui.separator();

                                    let procs = match u.proc_sort {
                                        ProcSort::Cpu => &s.top_cpu,
                                        ProcSort::Mem => &s.top_mem,
                                    };

                                    egui::Grid::new(("monitor_procs", tab_id))
                                        .num_columns(5)
                                        .striped(true)
                                        .spacing([16.0, 4.0])
                                        .show(ui, |ui| {
                                            ui.strong("PID");
                                            ui.strong(t.monitor_col_user);
                                            ui.strong("CPU %");
                                            ui.strong("RAM %");
                                            ui.strong(t.monitor_col_cmd);
                                            ui.end_row();

                                            for p in procs {
                                                ui.weak(&p.pid);
                                                ui.label(&p.user);
                                                ui.label(format!("{:.1}%", p.cpu));
                                                ui.label(format!("{:.1}%", p.mem));
                                                ui.label(&p.command);
                                                ui.end_row();
                                            }
                                        });
                                });
                        }
                    }
                }
            }
        }

        if fetch_docker {
            self.send(Command::ListDocker { tab_id });
        }
        if fetch_stats {
            self.send(Command::FetchSystemStats { tab_id });
        }
    }
}
