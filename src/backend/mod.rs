//! Backend: runs on its own thread with a tokio runtime and talks to the GUI
//! through channels (`Command` one way, `Event` the other).

mod connection;
mod fs;

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use russh::client;
use russh_sftp::client::SftpSession;
use tokio::sync::mpsc::UnboundedReceiver;

use connection::{connect, Handler};

#[derive(Clone, Debug)]
pub enum Auth {
    Password(String),
}

pub enum Command {
    Connect { host: String, port: u16, user: String, auth: Auth },
    List(String),
    Upload { files: Vec<PathBuf>, remote_dir: String },
    Download { remote: String, local: PathBuf, is_dir: bool },
    Properties { path: String },
    Mkdir { path: String },
    Delete { path: String, is_dir: bool },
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
    Listing { path: String, entries: Vec<Entry> },
    Status(String),
    Error(String),
    /// Transfer state changed (spinner)
    Busy(bool),
    /// After an upload/delete finishes - reload the listing
    Refresh,
    Properties { path: String, size: Result<u64, String> },
    Disconnected,
}

pub async fn run(mut rx: UnboundedReceiver<Command>, tx: Sender<Event>, ctx: eframe::egui::Context) {
    let send = move |e: Event| {
        let _ = tx.send(e);
        ctx.request_repaint();
    };
    let mut sftp: Option<Arc<SftpSession>> = None;
    let mut session: Option<client::Handle<Handler>> = None;

    while let Some(cmd) = rx.recv().await {
        match cmd {
            Command::Connect { host, port, user, auth } => {
                send(Event::Status(format!("Łączenie z {host}:{port}...")));
                match connect(&host, port, &user, auth).await {
                    Ok((h, s, home)) => {
                        sftp = Some(Arc::new(s));
                        session = Some(h);
                        send(Event::Connected { home });
                    }
                    Err(e) => send(Event::Error(format!("Połączenie nieudane: {e:#}"))),
                }
            }
            Command::Disconnect => {
                sftp = None;
                if let Some(s) = session.take() {
                    let _ = s.disconnect(russh::Disconnect::ByApplication, "", "en").await;
                }
                send(Event::Disconnected);
            }
            other => {
                let Some(s) = sftp.clone() else {
                    send(Event::Error("Brak połączenia".into()));
                    continue;
                };
                match other {
                    Command::List(path) => match fs::list(&s, &path).await {
                        Ok((p, entries)) => send(Event::Listing { path: p, entries }),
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
                    Command::Connect { .. } | Command::Disconnect => unreachable!(),
                }
            }
        }
    }
}
