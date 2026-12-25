//! Application state, tabs, backend event handling and the main GUI loop.

use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

use eframe::egui;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::backend::utilities::{DockerContainer, SystemStats};
use crate::backend::{self, Command, Entry, Event};
use crate::i18n::{tr, Lang, Texts};
use crate::storage::{load_profiles, load_settings, save_settings, Profile, Settings};
use crate::ui;
use crate::ui::terminal::{TerminalView, DEFAULT_COLS, DEFAULT_ROWS};

/// State of the "Properties" window.
pub struct Props {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<Result<u64, String>>,
}

/// State of a single file browser tab.
pub struct BrowserState {
    pub path: String,
    pub path_input: String,
    pub entries: Vec<Entry>,
}

impl BrowserState {
    pub fn new(path: String) -> Self {
        Self {
            path_input: path.clone(),
            path,
            entries: vec![],
        }
    }
}

pub enum UtilityTool {
    Menu,
    Docker,
    SystemMonitor,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcSort {
    Cpu,
    Mem,
}

pub struct UtilitiesState {
    pub tool: UtilityTool,
    pub docker: Option<Result<Vec<DockerContainer>, String>>,
    pub docker_show_stopped: bool,
    pub stats: Option<Result<SystemStats, String>>,
    pub stats_loading: bool,
    pub stats_auto_refresh: bool,
    pub stats_last_refresh: Option<Instant>,
    pub proc_sort: ProcSort,
}

impl UtilitiesState {
    pub fn new() -> Self {
        Self {
            tool: UtilityTool::Menu,
            docker: None,
            docker_show_stopped: false,
            stats: None,
            stats_loading: false,
            stats_auto_refresh: true,
            stats_last_refresh: None,
            proc_sort: ProcSort::Cpu,
        }
    }
}

pub enum TabKind {
    Browser(BrowserState),
    Terminal(TerminalView),
    Utilities(UtilitiesState),
}

pub struct Tab {
    pub id: usize,
    pub kind: TabKind,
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

    // connection & tabs
    pub connected: bool,
    pub home: String,
    pub tabs: Vec<Tab>,
    pub active_tab: usize,
    next_tab_id: usize,

    // settings & editors
    pub lang: Lang,
    pub editor: Option<String>,
    pub available_editors: Option<Vec<(String, bool)>>,
    pub pending_edit: Option<String>,
    pub show_editor_picker: bool,
    pub show_settings: bool,

    // dialogs
    pub props: Option<Props>,
    pub confirm_del: Option<Entry>,
    pub new_folder_dir: Option<String>,
    pub new_folder_name: String,
    pub new_file_dir: Option<String>,
    pub new_file_name: String,

    // status bar
    pub status: String,
    pub error: Option<String>,
    pub busy: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        egui_phosphor::add_font_bytes_as_family(
            &mut fonts,
            "phosphor-fill",
            egui_phosphor::Variant::Fill.font_bytes(),
        );
        cc.egui_ctx.set_fonts(fonts);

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
        let settings = load_settings();
        let initial_status = tr(settings.lang).disconnected.to_string();
        let _ = tx.send(Command::SetLang(settings.lang));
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
            home: "/".into(),
            tabs: vec![],
            active_tab: 0,
            next_tab_id: 1,
            lang: settings.lang,
            editor: settings.editor,
            available_editors: None,
            pending_edit: None,
            show_editor_picker: false,
            show_settings: false,
            props: None,
            confirm_del: None,
            new_folder_dir: None,
            new_folder_name: String::new(),
            new_file_dir: None,
            new_file_name: String::new(),
            status: initial_status,
            error: None,
            busy: false,
        }
    }

    pub fn t(&self) -> &'static Texts {
        tr(self.lang)
    }

    pub fn persist_settings(&self) {
        save_settings(&Settings {
            editor: self.editor.clone(),
            lang: self.lang,
        });
    }

    pub fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }

    fn alloc_tab_id(&mut self) -> usize {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        id
    }

    pub fn open_browser_tab(&mut self, path: String) {
        let id = self.alloc_tab_id();
        self.tabs.push(Tab {
            id,
            kind: TabKind::Browser(BrowserState::new(path.clone())),
        });
        self.active_tab = self.tabs.len() - 1;
        self.send(Command::List { tab_id: id, path });
    }

    pub fn open_editor_tab(&mut self, path: String, editor: String) {
        let id = self.alloc_tab_id();
        let file_name = path
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&path)
            .to_string();
        self.tabs.push(Tab {
            id,
            kind: TabKind::Terminal(TerminalView::new(file_name, true)),
        });
        self.active_tab = self.tabs.len() - 1;
        self.send(Command::OpenEditor {
            tab_id: id,
            path,
            editor,
            cols: DEFAULT_COLS,
            rows: DEFAULT_ROWS,
        });
    }

    pub fn open_shell_tab(&mut self, cwd: Option<String>) {
        let id = self.alloc_tab_id();
        self.tabs.push(Tab {
            id,
            kind: TabKind::Terminal(TerminalView::new("Terminal".into(), false)),
        });
        self.active_tab = self.tabs.len() - 1;
        self.send(Command::OpenShell {
            tab_id: id,
            cols: DEFAULT_COLS,
            rows: DEFAULT_ROWS,
            cwd,
        });
    }

    pub fn open_utilities_tab(&mut self) {
        let id = self.alloc_tab_id();
        self.tabs.push(Tab {
            id,
            kind: TabKind::Utilities(UtilitiesState::new()),
        });
        self.active_tab = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(idx);
        if matches!(tab.kind, TabKind::Terminal(_)) {
            self.send(Command::TermClose { tab_id: tab.id });
        }
        if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
            self.active_tab = self.tabs.len() - 1;
        }
    }

    pub fn refresh_all_browsers(&self) {
        for tab in &self.tabs {
            if let TabKind::Browser(b) = &tab.kind {
                self.send(Command::List {
                    tab_id: tab.id,
                    path: b.path.clone(),
                });
            }
        }
    }

    pub fn has_modal(&self) -> bool {
        self.show_settings
            || self.show_editor_picker
            || self.props.is_some()
            || self.confirm_del.is_some()
            || self.new_folder_dir.is_some()
            || self.new_file_dir.is_some()
    }

    pub fn active_browser_path(&self) -> Option<String> {
        let tab = self.tabs.get(self.active_tab)?;
        match &tab.kind {
            TabKind::Browser(b) => Some(b.path.clone()),
            TabKind::Terminal(_) | TabKind::Utilities(_) => None,
        }
    }

    fn poll(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Connected { home } => {
                    self.connected = true;
                    self.show_form = false;
                    self.error = None;
                    self.available_editors = None;
                    self.home = home.clone();
                    self.tabs.clear();
                    self.active_tab = 0;
                    self.status = self.t().connected.into();
                    self.open_browser_tab(home);
                }
                Event::Listing { tab_id, path, entries } => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if let TabKind::Browser(b) = &mut tab.kind {
                            b.path_input = path.clone();
                            b.path = path;
                            b.entries = entries;
                        }
                    }
                }
                Event::Status(s) => self.status = s,
                Event::Error(e) => self.error = Some(e),
                Event::Busy(b) => self.busy = b,
                Event::Properties { path, size } => {
                    if let Some(p) = self.props.as_mut().filter(|p| p.path == path) {
                        p.size = Some(size);
                    }
                }
                Event::EditorsDetected(list) => {
                    self.available_editors = Some(list);
                }
                Event::DockerContainers { tab_id, result } => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if let TabKind::Utilities(u) = &mut tab.kind {
                            u.docker = Some(result);
                        }
                    }
                }
                Event::SystemStats { tab_id, result } => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if let TabKind::Utilities(u) = &mut tab.kind {
                            u.stats = Some(result);
                            u.stats_loading = false;
                            u.stats_last_refresh = Some(Instant::now());
                        }
                    }
                }
                Event::TermOutput { tab_id, data } => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if let TabKind::Terminal(t) = &mut tab.kind {
                            t.process(&data);
                        }
                    }
                }
                Event::TermClosed { tab_id } => {
                    if let Some(idx) = self.tabs.iter().position(|t| t.id == tab_id) {
                        let is_editor = matches!(
                            &self.tabs[idx].kind,
                            TabKind::Terminal(t) if t.is_editor
                        );
                        self.tabs.remove(idx);
                        if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                            self.active_tab = self.tabs.len() - 1;
                        } else if idx < self.active_tab {
                            self.active_tab -= 1;
                        }
                        if is_editor && self.connected {
                            self.refresh_all_browsers();
                        }
                    }
                }
                Event::Refresh => self.refresh_all_browsers(),
                Event::Disconnected => {
                    self.connected = false;
                    self.show_form = false;
                    self.available_editors = None;
                    self.tabs.clear();
                    self.active_tab = 0;
                    self.status = self.t().disconnected.into();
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

        if self.connected {
            egui::Panel::top("tabs").show(ui, |ui| ui::tabs::tab_bar(self, ui));
        }
        egui::Panel::bottom("status").show(ui, |ui| ui::status_bar(self, ui));
        egui::CentralPanel::default().show(ui, |ui| {
            if !self.connected {
                self.login_ui(ui);
                return;
            }
            if self.tabs.is_empty() {
                let msg = self.t().no_tabs_hint;
                ui.centered_and_justified(|ui| {
                    ui.weak(msg);
                });
                return;
            }
            let active = self.active_tab.min(self.tabs.len() - 1);
            match &self.tabs[active].kind {
                TabKind::Browser(_) => self.browser_ui(ui, active),
                TabKind::Terminal(_) => ui::terminal::show_active(self, ui, &ctx, active),
                TabKind::Utilities(_) => self.utilities_ui(ui, active),
            }
        });

        ui::dialogs::show(self, &ctx);
        ui::browser::drop_overlay(self, &ctx);
    }
}
