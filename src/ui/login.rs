//! Login screen: account list and form.

use eframe::egui;

use crate::app::App;
use crate::backend::{Auth, Command};
use crate::storage::{load_password, save_password, save_profiles, Profile};
use egui_phosphor::regular as icons;

impl App {
    pub fn login_ui(&mut self, ui: &mut egui::Ui) {
        if self.show_form {
            self.form_ui(ui);
        } else {
            self.accounts_ui(ui);
        }
    }

    fn connect_profile(&mut self, i: usize) {
        let p = &self.profiles[i];
        match load_password(&p.host, &p.port, &p.user) {
            Some(pw) => {
                self.error = None;
                self.send(Command::Connect {
                    host: p.host.clone(),
                    port: p.port.parse().unwrap_or(22),
                    user: p.user.clone(),
                    auth: Auth::Password(pw),
                });
            }
            None => {
                // no saved password - ask the user to enter it
                self.open_form(Some(i));
                self.error = Some(self.t().no_saved_password.into());
            }
        }
    }

    fn open_form(&mut self, idx: Option<usize>) {
        self.edit_idx = idx;
        self.password.clear();
        self.remember = true;
        match idx {
            Some(i) => {
                let p = &self.profiles[i];
                self.name = p.name.clone();
                self.host = p.host.clone();
                self.port = p.port.clone();
                self.user = p.user.clone();
                self.password = load_password(&p.host, &p.port, &p.user).unwrap_or_default();
            }
            None => {
                self.name.clear();
                self.host.clear();
                self.port = "22".into();
                self.user.clear();
            }
        }
        self.error = None;
        self.show_form = true;
    }

    fn accounts_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        ui.heading(t.saved_accounts);
        ui.add_space(8.0);
        let mut connect = None;
        let mut edit = None;
        let mut delete = None;
        egui::ScrollArea::vertical().max_height(ui.available_height() - 40.0).show(ui, |ui| {
            for (i, p) in self.profiles.iter().enumerate() {
                let text = egui::RichText::new(format!("{}\n{}@{}:{}", p.name, p.user, p.host, p.port));
                let r = ui.add_sized([ui.available_width(), 44.0], egui::Button::new(text));
                if r.clicked() {
                    connect = Some(i);
                }
                r.context_menu(|ui| {
                    if ui.button(t.edit).clicked() {
                        edit = Some(i);
                        ui.close();
                    }
                    if ui.button(t.delete).clicked() {
                        delete = Some(i);
                        ui.close();
                    }
                });
            }
            if self.profiles.is_empty() {
                ui.weak(t.no_saved_accounts);
            }
        });
        ui.add_space(8.0);
        if ui.button(format!("{} {}", icons::PLUS, t.new_credentials)).clicked() {
            self.open_form(None);
        }
        if let Some(i) = connect {
            self.connect_profile(i);
        }
        if let Some(i) = edit {
            self.open_form(Some(i));
        }
        if let Some(i) = delete {
            let p = self.profiles.remove(i);
            save_password(&p.host, &p.port, &p.user, None);
            save_profiles(&self.profiles);
        }
    }

    fn form_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        ui.heading(if self.edit_idx.is_some() { t.edit_account } else { t.new_credentials });
        ui.add_space(8.0);
        egui::Grid::new("login").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
            ui.label(t.name);
            ui.text_edit_singleline(&mut self.name);
            ui.end_row();
            ui.label(t.host);
            ui.text_edit_singleline(&mut self.host);
            ui.end_row();
            ui.label(t.port);
            ui.text_edit_singleline(&mut self.port);
            ui.end_row();
            ui.label(t.user);
            ui.text_edit_singleline(&mut self.user);
            ui.end_row();
            ui.label(t.password);
            ui.add(egui::TextEdit::singleline(&mut self.password).password(true));
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut self.remember, t.save_account);
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(t.back).clicked() {
                self.show_form = false;
                self.error = None;
            }
            if ui.button(t.connect).clicked() {
                self.submit_form();
            }
        });
    }

    fn submit_form(&mut self) {
        self.error = None;
        let (h, p, u) = (self.host.trim().to_string(), self.port.trim().to_string(), self.user.trim().to_string());
        let name = if self.name.trim().is_empty() { h.clone() } else { self.name.trim().to_string() };
        if let Some(i) = self.edit_idx {
            let old = &self.profiles[i];
            if (&old.host, &old.port, &old.user) != (&h, &p, &u) {
                save_password(&old.host, &old.port, &old.user, None);
            }
        }
        if self.remember {
            let prof = Profile { name, host: h.clone(), port: p.clone(), user: u.clone() };
            match self.edit_idx {
                Some(i) => self.profiles[i] = prof,
                None => self.profiles.push(prof),
            }
            save_profiles(&self.profiles);
            save_password(&h, &p, &u, Some(&self.password));
        }
        self.send(Command::Connect {
            host: h,
            port: p.parse().unwrap_or(22),
            user: u,
            auth: Auth::Password(self.password.clone()),
        });
    }
}
