use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use russh::client;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::OpenFlags;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::UnboundedReceiver;

#[derive(Clone, Debug)]
pub enum Auth {
    Password(String),
}

pub enum Command {
    Connect { host: String, port: u16, user: String, auth: Auth },
    List(String),
    Upload { files: Vec<PathBuf>, remote_dir: String },
    Download { remote: String, local: PathBuf },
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
    /// Zmiana stanu transferu (do paska postępu)
    Busy(bool),
    /// Po zakończeniu uploadu/usunięcia – odśwież listing
    Refresh,
    Disconnected,
}

struct Handler;

impl client::Handler for Handler {
    type Error = anyhow::Error;

    // UWAGA: klucz serwera jest akceptowany bez weryfikacji (brak known_hosts).
    async fn check_server_key(
        &mut self,
        _key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

pub async fn run(mut rx: UnboundedReceiver<Command>, tx: Sender<Event>, ctx: eframe::egui::Context) {
    let send = {
        let tx = tx.clone();
        let ctx = ctx.clone();
        move |e: Event| {
            let _ = tx.send(e);
            ctx.request_repaint();
        }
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
                    let _ = s
                        .disconnect(russh::Disconnect::ByApplication, "", "en")
                        .await;
                }
                send(Event::Disconnected);
            }
            other => {
                let Some(s) = sftp.clone() else {
                    send(Event::Error("Brak połączenia".into()));
                    continue;
                };
                match other {
                    Command::List(path) => match list(&s, &path).await {
                        Ok((p, entries)) => send(Event::Listing { path: p, entries }),
                        Err(e) => send(Event::Error(format!("Nie można wczytać {path}: {e:#}"))),
                    },
                    Command::Mkdir { path } => {
                        match s.create_dir(path.clone()).await {
                            Ok(_) => send(Event::Refresh),
                            Err(e) => send(Event::Error(format!("mkdir: {e}"))),
                        }
                    }
                    Command::Delete { path, is_dir } => {
                        let r = if is_dir {
                            s.remove_dir(path.clone()).await
                        } else {
                            s.remove_file(path.clone()).await
                        };
                        match r {
                            Ok(_) => send(Event::Refresh),
                            Err(e) => send(Event::Error(format!("Usuwanie: {e}"))),
                        }
                    }
                    Command::Upload { files, remote_dir } => {
                        send(Event::Busy(true));
                        for f in files {
                            send(Event::Status(format!("Wysyłanie {}...", f.display())));
                            if let Err(e) = upload_path(&s, &f, &remote_dir).await {
                                send(Event::Error(format!("Upload {}: {e:#}", f.display())));
                            }
                        }
                        send(Event::Busy(false));
                        send(Event::Status("Wysyłanie zakończone".into()));
                        send(Event::Refresh);
                    }
                    Command::Download { remote, local } => {
                        send(Event::Busy(true));
                        send(Event::Status(format!("Pobieranie {remote}...")));
                        match download(&s, &remote, &local).await {
                            Ok(_) => send(Event::Status(format!("Zapisano {}", local.display()))),
                            Err(e) => send(Event::Error(format!("Download: {e:#}"))),
                        }
                        send(Event::Busy(false));
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn connect(
    host: &str,
    port: u16,
    user: &str,
    auth: Auth,
) -> anyhow::Result<(client::Handle<Handler>, SftpSession, String)> {
    let config = Arc::new(client::Config::default());
    let mut h = client::connect(config, (host, port), Handler).await?;
    let ok = match auth {
        Auth::Password(p) => h.authenticate_password(user, p).await?.success(),
    };
    if !ok {
        anyhow::bail!("serwer odrzucił uwierzytelnienie");
    }
    let ch = h.channel_open_session().await?;
    ch.request_subsystem(true, "sftp").await?;
    let sftp = SftpSession::new(ch.into_stream()).await?;
    let home = sftp.canonicalize(".").await?;
    Ok((h, sftp, home))
}

async fn list(s: &SftpSession, path: &str) -> anyhow::Result<(String, Vec<Entry>)> {
    let canon = s.canonicalize(path).await?;
    let mut entries: Vec<Entry> = s
        .read_dir(canon.clone())
        .await?
        .map(|e| Entry {
            name: e.file_name(),
            is_dir: e.file_type().is_dir(),
            size: e.metadata().size.unwrap_or(0),
        })
        .filter(|e| e.name != "." && e.name != "..")
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok((canon, entries))
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

fn upload_path<'a>(
    s: &'a SftpSession,
    local: &'a Path,
    remote_dir: &'a str,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>> {
    Box::pin(async move {
        let name = local
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("zła ścieżka"))?
            .to_string_lossy()
            .to_string();
        let remote = join(remote_dir, &name);
        if local.is_dir() {
            let _ = s.create_dir(remote.clone()).await; // może już istnieć
            let mut rd = tokio::fs::read_dir(local).await?;
            while let Some(e) = rd.next_entry().await? {
                upload_path(s, &e.path(), &remote).await?;
            }
        } else {
            let mut src = tokio::fs::File::open(local).await?;
            let mut dst = s
                .open_with_flags(
                    remote,
                    OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
                )
                .await?;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = src.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                dst.write_all(&buf[..n]).await?;
            }
            dst.shutdown().await?;
        }
        Ok(())
    })
}

async fn download(s: &SftpSession, remote: &str, local: &Path) -> anyhow::Result<()> {
    let mut src = s.open(remote.to_string()).await?;
    let mut dst = tokio::fs::File::create(local).await?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = src.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n]).await?;
    }
    dst.flush().await?;
    Ok(())
}
