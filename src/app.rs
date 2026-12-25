//! Application state, backend event handling and the main GUI loop.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::backend::{self, Command, Entry, Event};
use crate::storage::{load_profiles, Profile};
use crate::ui;

/// State of the "Properties" window.
pub struct Props {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<Result<u64, String>>,
}

pub struct App {
    tx: UnboundedSender<Command>,
    rx: Receiver<Event>,

    // account list and login form
    pub profiles: Vec<Profile>,
    pub show_form: bool,
    pub edit_idx: Option<usize>,
    pub name: String,
    pub host: String,
    pub port: String,
    pub user: String,
    pub password: String,
    pub remember: bool,

    // file browser
    pub connected: bool,
    pub path: String,
    pub path_input: String,
    pub entries: Vec<Entry>,
    pub new_dir: String,

    // dialogs
    pub props: Option<Props>,
    pub confirm_del: Option<Entry>,

    // status bar
    pub status: String,
    pub error: Option<String>,
    pub busy: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
        Self {
            tx,
            rx,
            profiles: load_profiles(),
            show_form: false,
            edit_idx: None,
            name: String::new(),
            host: String::new(),
            port: "22".into(),
            user: String::new(),
            password: String::new(),
            remember: true,
            connected: false,
            path: "/".into(),
            path_input: "/".into(),
            entries: vec![],
            new_dir: String::new(),
            props: None,
            confirm_del: None,
            status: "Rozłączono".into(),
            error: None,
            busy: false,
        }
    }

    pub fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }

    pub fn go(&self, p: String) {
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
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        let ctx = ui.ctx().clone();

        ui::browser::handle_drop(self, &ctx);

        egui::Panel::bottom("status").show(ui, |ui| ui::status_bar(self, ui));
        egui::CentralPanel::default().show(ui, |ui| {
            if self.connected {
                self.browser_ui(ui);
            } else {
                self.login_ui(ui);
            }
        });

        ui::dialogs::show(self, &ctx);
        ui::browser::drop_overlay(self, &ctx);
    }
}
