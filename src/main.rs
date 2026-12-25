mod backend;

use backend::{Auth, Command, Entry, Event};
use eframe::egui;
use std::sync::mpsc::{channel, Receiver};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

struct Props {
    name: String,
    path: String,
    is_dir: bool,
    size: Option<Result<u64, String>>,
}

struct Profile {
    name: String,
    host: String,
    port: String,
    user: String,
}

struct App {
    profiles: Vec<Profile>,
    show_form: bool,
    edit_idx: Option<usize>,
    name: String,
    props: Option<Props>,
    confirm_del: Option<Entry>,
    tx: UnboundedSender<Command>,
    rx: Receiver<Event>,
    host: String,
    port: String,
    user: String,
    password: String,
    remember: bool,
    connected: bool,
    path: String,
    path_input: String,
    entries: Vec<Entry>,
    status: String,
    error: Option<String>,
    busy: bool,
    new_dir: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, cmd_rx) = unbounded_channel();
        let (ev_tx, rx) = channel();
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(backend::run(cmd_rx, ev_tx, ctx));
        });
        let profiles = load_profiles();
        Self {
            show_form: false,
            edit_idx: None,
            name: String::new(),
            profiles,
            host: String::new(),
            port: "22".into(),
            user: String::new(),
            password: String::new(),
            remember: true,
            props: None,
            confirm_del: None,
            tx,
            rx,
            connected: false,
            path: "/".into(),
            path_input: "/".into(),
            entries: vec![],
            status: "Rozłączono".into(),
            error: None,
            busy: false,
            new_dir: String::new(),
        }
    }

    fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }

    fn go(&self, p: String) {
        self.send(Command::List(p));
    }

    fn poll(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Connected { home } => {
                    self.connected = true;
                    self.show_form = false;
                    self.error = None;
                    self.status = "Połączono".into();
                    self.go(home);
                }
                Event::Listing { path, entries } => {
                    self.path_input = path.clone();
                    self.path = path;
                    self.entries = entries;
                }
                Event::Status(s) => self.status = s,
                Event::Error(e) => self.error = Some(e),
                Event::Busy(b) => self.busy = b,
                Event::Properties { path, size } => {
                    if let Some(p) = self.props.as_mut().filter(|p| p.path == path) {
                        p.size = Some(size);
                    }
                }
                Event::Refresh => self.go(self.path.clone()),
                Event::Disconnected => {
                    self.connected = false;
                    self.show_form = false;
                    self.entries.clear();
                    self.status = "Rozłączono".into();
                }
            }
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
                // brak zapisanego hasła – poproś o wpisanie
                self.open_form(Some(i));
                self.error = Some("Brak zapisanego hasła – wpisz je i połącz".into());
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

    fn login_ui(&mut self, ui: &mut egui::Ui) {
        if !self.show_form {
            self.accounts_ui(ui);
        } else {
            self.form_ui(ui);
        }
    }

    fn accounts_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Zapisane konta");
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
                    if ui.button("Edytuj").clicked() {
                        edit = Some(i);
                        ui.close();
                    }
                    if ui.button("Usuń").clicked() {
                        delete = Some(i);
                        ui.close();
                    }
                });
            }
            if self.profiles.is_empty() {
                ui.weak("Brak zapisanych kont.");
            }
        });
        ui.add_space(8.0);
        if ui.button("➕ Nowe dane logowania").clicked() {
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
        ui.heading(if self.edit_idx.is_some() { "Edytuj konto" } else { "Nowe dane logowania" });
        ui.add_space(8.0);
        egui::Grid::new("login").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
            ui.label("Nazwa:");
            ui.text_edit_singleline(&mut self.name);
            ui.end_row();
            ui.label("Host:");
            ui.text_edit_singleline(&mut self.host);
            ui.end_row();
            ui.label("Port:");
            ui.text_edit_singleline(&mut self.port);
            ui.end_row();
            ui.label("Użytkownik:");
            ui.text_edit_singleline(&mut self.user);
            ui.end_row();
            ui.label("Hasło:");
            ui.add(egui::TextEdit::singleline(&mut self.password).password(true));
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut self.remember, "Zapisz konto");
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Wstecz").clicked() {
                self.show_form = false;
                self.error = None;
            }
            if ui.button("Połącz").clicked() {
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
        });
    }

    fn browser_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("⬆").on_hover_text("Folder wyżej").clicked() {
                self.go(parent(&self.path));
            }
            if ui.button("⟳").on_hover_text("Odśwież").clicked() {
                self.go(self.path.clone());
            }
            let w = ui.available_width() - 90.0;
            let r = ui.add(egui::TextEdit::singleline(&mut self.path_input).desired_width(w));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.go(self.path_input.clone());
            }
            if ui.button("Rozłącz").clicked() {
                self.send(Command::Disconnect);
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_dir).hint_text("nowy folder").desired_width(150.0));
            if ui.button("Utwórz").clicked() && !self.new_dir.trim().is_empty() {
                let p = backend::join(&self.path, self.new_dir.trim());
                self.new_dir.clear();
                self.send(Command::Mkdir { path: p });
            }
            if ui.button("Wyślij pliki…").clicked() {
                if let Some(files) = rfd::FileDialog::new().pick_files() {
                    self.send(Command::Upload { files, remote_dir: self.path.clone() });
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut nav = None;
            let mut dl = None;
            let mut del = None;
            let mut prop = None;
            for e in &self.entries {
                ui.horizontal(|ui| {
                    let icon = if e.is_dir { "📁" } else { "📄" };
                    let r = ui.selectable_label(false, format!("{icon} {}", e.name));
                    if e.is_dir && r.double_clicked() {
                        nav = Some(backend::join(&self.path, &e.name));
                    }
                    if !e.is_dir {
                        ui.weak(human(e.size));
                    }
                    r.context_menu(|ui| {
                        if ui.button("Pobierz").clicked() {
                            dl = Some(e.clone());
                            ui.close();
                        }
                        if ui.button("Usuń").clicked() {
                            del = Some(e.clone());
                            ui.close();
                        }
                        if ui.button("Właściwości").clicked() {
                            prop = Some(e.clone());
                            ui.close();
                        }
                    });
                });
            }
            if let Some(p) = nav {
                self.go(p);
            }
            if let Some(e) = dl {
                let remote = backend::join(&self.path, &e.name);
                if e.is_dir {
                    if let Some(dir) = rfd::FileDialog::new().set_title("Wybierz folder docelowy").pick_folder() {
                        self.send(Command::Download { remote, local: dir.join(&e.name), is_dir: true });
                    }
                } else if let Some(local) = rfd::FileDialog::new().set_file_name(&e.name).save_file() {
                    self.send(Command::Download { remote, local, is_dir: false });
                }
            }
            if let Some(e) = del {
                self.confirm_del = Some(e);
            }
            if let Some(e) = prop {
                let path = backend::join(&self.path, &e.name);
                let size = if e.is_dir {
                    self.send(Command::Properties { path: path.clone() });
                    None
                } else {
                    Some(Ok(e.size))
                };
                self.props = Some(Props { name: e.name, path, is_dir: e.is_dir, size });
            }
            if self.entries.is_empty() {
                ui.weak("(pusto) – przeciągnij tutaj pliki, aby je wysłać");
            }
        });
    }
}

fn profiles_path() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("ssh-tool");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("profiles.txt"))
}

// Format: nazwa<TAB>host<TAB>port<TAB>user, jedna linia na konto.
fn load_profiles() -> Vec<Profile> {
    let Some(s) = profiles_path().and_then(|p| std::fs::read_to_string(p).ok()) else {
        return vec![];
    };
    s.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some(Profile {
                name: f.next()?.into(),
                host: f.next()?.into(),
                port: f.next()?.into(),
                user: f.next()?.into(),
            })
        })
        .collect()
}

fn save_profiles(list: &[Profile]) {
    if let Some(p) = profiles_path() {
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let out: String = list
            .iter()
            .map(|x| format!("{}\t{}\t{}\t{}\n", clean(&x.name), clean(&x.host), clean(&x.port), clean(&x.user)))
            .collect();
        let _ = std::fs::write(p, out);
    }
}

// Hasło trafia do Menedżera poświadczeń Windows, nie do pliku.
fn entry(host: &str, port: &str, user: &str) -> Option<keyring::Entry> {
    keyring::Entry::new("ssh-tool", &format!("{user}@{host}:{port}")).ok()
}

fn load_password(host: &str, port: &str, user: &str) -> Option<String> {
    entry(host, port, user)?.get_password().ok()
}

fn save_password(host: &str, port: &str, user: &str, pw: Option<&str>) {
    if let Some(e) = entry(host, port, user) {
        match pw {
            Some(p) => {
                let _ = e.set_password(p);
            }
            None => {
                let _ = e.delete_credential();
            }
        }
    }
}

fn parent(p: &str) -> String {
    let t = p.trim_end_matches('/');
    match t.rfind('/') {
        Some(0) | None => "/".into(),
        Some(i) => t[..i].into(),
    }
}

fn human(n: u64) -> String {
    let mut v = n as f64;
    for u in ["B", "KB", "MB", "GB", "TB"] {
        if v < 1024.0 {
            return format!("{v:.1} {u}");
        }
        v /= 1024.0;
    }
    format!("{v:.1} PB")
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        let ctx = ui.ctx().clone();

        // Drag & drop plików z systemu
        let dropped: Vec<_> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if self.connected && !dropped.is_empty() {
            self.send(Command::Upload { files: dropped, remote_dir: self.path.clone() });
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.busy {
                    ui.spinner();
                }
                ui.label(&self.status);
                if let Some(e) = self.error.clone() {
                    ui.colored_label(egui::Color32::LIGHT_RED, e);
                    if ui.small_button("x").clicked() {
                        self.error = None;
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            if self.connected {
                self.browser_ui(ui);
            } else {
                self.login_ui(ui);
            }
        });

        let mut close_props = false;
        if let Some(p) = &self.props {
            egui::Window::new("Właściwości").collapsible(false).resizable(false).show(&ctx, |ui| {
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
                    close_props = true;
                }
            });
        }
        if close_props {
            self.props = None;
        }

        if let Some(e) = self.confirm_del.clone() {
            let mut decision = None;
            egui::Window::new("Potwierdź usunięcie").collapsible(false).resizable(false).show(&ctx, |ui| {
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
                    self.send(Command::Delete { path: backend::join(&self.path, &e.name), is_dir: e.is_dir });
                }
                self.confirm_del = None;
            }
        }

        if hovering && self.connected {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
            let rect = ctx.content_rect();
            painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(160));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("Upuść, aby wysłać do {}", self.path),
                egui::FontId::proportional(24.0),
                egui::Color32::WHITE,
            );
        }
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 560.0]).with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("SSH Tool", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
