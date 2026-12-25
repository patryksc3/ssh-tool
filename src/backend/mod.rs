//! Backend: runs on its own thread with a tokio runtime and talks to the GUI
//! through channels (`Command` one way, `Event` the other).

mod connection;
mod fs;
pub mod terminal;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use russh::client;
use russh_sftp::client::SftpSession;
use tokio::sync::mpsc::UnboundedReceiver;

use connection::{connect, Handler};
use terminal::TermCmd;

#[derive(Clone, Debug)]
pub enum Auth {
    Password(String),
}

pub enum Command {
    Connect { host: String, port: u16, user: String, auth: Auth },
    List { tab_id: usize, path: String },
    Upload { files: Vec<PathBuf>, remote_dir: String },
    Download { remote: String, local: PathBuf, is_dir: bool },
    Properties { path: String },
    Mkdir { path: String },
    Delete { path: String, is_dir: bool },
    DetectEditors,
    OpenEditor { tab_id: usize, path: String, editor: String, cols: u16, rows: u16 },
    OpenShell { tab_id: usize, cols: u16, rows: u16 },
    TermInput { tab_id: usize, data: Vec<u8> },
    TermResize { tab_id: usize, cols: u16, rows: u16 },
    TermClose { tab_id: usize },
    Disconnect,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

pub enum Event {
    Connected { home: String },
    Listing { tab_id: usize, path: String, entries: Vec<Entry> },
    Status(String),
    Error(String),
    /// Transfer state changed (spinner)
    Busy(bool),
    /// After an upload/delete finishes - reload listings
    Refresh,
    Properties { path: String, size: Result<u64, String> },
    EditorsDetected(Vec<(String, bool)>),
    TermOutput { tab_id: usize, data: Vec<u8> },
    TermClosed { tab_id: usize },
    Disconnected,
}

pub async fn run(mut rx: UnboundedReceiver<Command>, tx: Sender<Event>, ctx: eframe::egui::Context) {
    let send = Arc::new(move |e: Event| {
        let _ = tx.send(e);
        ctx.request_repaint();
    });
    let mut sftp: Option<Arc<SftpSession>> = None;
    let mut session: Option<client::Handle<Handler>> = None;
    let mut terms: HashMap<usize, tokio::sync::mpsc::UnboundedSender<TermCmd>> = HashMap::new();

    while let Some(cmd) = rx.recv().await {
        match cmd {
            Command::Connect { host, port, user, auth } => {
                send(Event::Status(format!("Łączenie z {host}:{port}...")));
                match connect(&host, port, &user, auth).await {
                    Ok((h, s, home)) => {
                        sftp = Some(Arc::new(s));
                        let editors = terminal::detect_editors(&h).await;
                        session = Some(h);
                        send(Event::Connected { home });
                        send(Event::EditorsDetected(editors));
                    }
                    Err(e) => send(Event::Error(format!("Połączenie nieudane: {e:#}"))),
                }
            }
            Command::Disconnect => {
                for (_, t) in terms.drain() {
                    let _ = t.send(TermCmd::Close);
                }
                sftp = None;
                if let Some(s) = session.take() {
                    let _ = s.disconnect(russh::Disconnect::ByApplication, "", "en").await;
                }
                send(Event::Disconnected);
            }
            Command::TermInput { tab_id, data } => {
                if let Some(t) = terms.get(&tab_id) {
                    let _ = t.send(TermCmd::Input(data));
                }
            }
            Command::TermResize { tab_id, cols, rows } => {
                if let Some(t) = terms.get(&tab_id) {
                    let _ = t.send(TermCmd::Resize { cols, rows });
                }
            }
            Command::TermClose { tab_id } => {
                if let Some(t) = terms.remove(&tab_id) {
                    let _ = t.send(TermCmd::Close);
                }
            }
            other => {
                let Some(s) = sftp.clone() else {
                    send(Event::Error("Brak połączenia".into()));
                    continue;
                };
                match other {
                    Command::List { tab_id, path } => match fs::list(&s, &path).await {
                        Ok((p, entries)) => send(Event::Listing { tab_id, path: p, entries }),
                        Err(e) => send(Event::Error(format!("Nie można wczytać {path}: {e:#}"))),
                    },
                    Command::Mkdir { path } => match s.create_dir(path).await {
                        Ok(_) => send(Event::Refresh),
                        Err(e) => send(Event::Error(format!("mkdir: {e}"))),
                    },
                    Command::Properties { path } => {
                        let size = match &session {
                            Some(h) => match fs::du(h, &path).await {
                                Ok(n) => Ok(n),
                                Err(_) => fs::dir_size(&s, &path).await.map_err(|e| format!("{e:#}")),
                            },
                            None => Err("Brak połączenia".into()),
                        };
                        send(Event::Properties { path, size });
                    }
                    Command::Delete { path, is_dir } => {
                        let r = if is_dir {
                            fs::remove_recursive(&s, &path).await
                        } else {
                            s.remove_file(path).await.map_err(Into::into)
                        };
                        match r {
                            Ok(_) => send(Event::Refresh),
                            Err(e) => send(Event::Error(format!("Usuwanie: {e:#}"))),
                        }
                    }
                    Command::Upload { files, remote_dir } => {
                        send(Event::Busy(true));
                        for f in files {
                            send(Event::Status(format!("Wysyłanie {}...", f.display())));
                            if let Err(e) = fs::upload_path(&s, &f, &remote_dir).await {
                                send(Event::Error(format!("Upload {}: {e:#}", f.display())));
                            }
                        }
                        send(Event::Busy(false));
                        send(Event::Status("Wysyłanie zakończone".into()));
                        send(Event::Refresh);
                    }
                    Command::Download { remote, local, is_dir } => {
                        send(Event::Busy(true));
                        send(Event::Status(format!("Pobieranie {remote}...")));
                        let r = if is_dir {
                            fs::download_dir(&s, &remote, &local).await
                        } else {
                            fs::download(&s, &remote, &local).await
                        };
                        match r {
                            Ok(_) => send(Event::Status(format!("Zapisano {}", local.display()))),
                            Err(e) => send(Event::Error(format!("Download: {e:#}"))),
                        }
                        send(Event::Busy(false));
                    }
                    Command::DetectEditors => {
                        if let Some(h) = &session {
                            let editors = terminal::detect_editors(h).await;
                            send(Event::EditorsDetected(editors));
                        }
                    }
                    Command::OpenEditor { tab_id, path, editor, cols, rows } => {
                        if let Some(h) = &session {
                            let send_clone = Arc::clone(&send);
                            match terminal::spawn_editor(h, tab_id, path, editor, cols, rows, move |e| send_clone(e)).await {
                                Ok(t) => {
                                    terms.insert(tab_id, t);
                                }
                                Err(e) => {
                                    send(Event::Error(format!("Nie można uruchomić edytora: {e:#}")));
                                    send(Event::TermClosed { tab_id });
                                }
                            }
                        }
                    }
                    Command::OpenShell { tab_id, cols, rows } => {
                        if let Some(h) = &session {
                            let send_clone = Arc::clone(&send);
                            match terminal::spawn_shell(h, tab_id, cols, rows, move |e| send_clone(e)).await {
                                Ok(t) => {
                                    terms.insert(tab_id, t);
                                }
                                Err(e) => {
                                    send(Event::Error(format!("Nie można uruchomić terminala: {e:#}")));
                                    send(Event::TermClosed { tab_id });
                                }
                            }
                        }
                    }
                    Command::Connect { .. }
                    | Command::Disconnect
                    | Command::TermInput { .. }
                    | Command::TermResize { .. }
                    | Command::TermClose { .. } => unreachable!(),
                }
            }
        }
    }
}
