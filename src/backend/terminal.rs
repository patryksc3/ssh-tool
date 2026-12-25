//! Editor availability detection and interactive PTY terminal sessions.

use russh::{client, ChannelMsg};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use super::connection::Handler;
use super::Event;

/// Candidate terminal editors shown in the picker and settings.
pub const EDITORS: &[&str] = &["nvim", "vim", "vi", "nano", "micro", "hx", "emacs"];

pub enum TermCmd {
    Input(Vec<u8>),
    Resize { cols: u16, rows: u16 },
    Close,
}

/// Checks which editors from `EDITORS` are installed on the remote server.
pub async fn detect_editors(h: &client::Handle<Handler>) -> Vec<(String, bool)> {
    let list = EDITORS.join(" ");
    let script = format!("for c in {list}; do command -v \"$c\" >/dev/null 2>&1 && echo \"$c\"; done");
    let mut found = Vec::new();
    if let Ok(mut ch) = h.channel_open_session().await {
        let cmd = format!("sh -c '{}'", script.replace('\'', "'\\''"));
        if ch.exec(true, cmd).await.is_ok() {
            let mut out = Vec::new();
            while let Some(m) = ch.wait().await {
                if let ChannelMsg::Data { data } = m {
                    out.extend_from_slice(&data);
                }
            }
            for line in String::from_utf8_lossy(&out).lines() {
                found.push(line.trim().to_string());
            }
        }
    }
    EDITORS
        .iter()
        .map(|name| ((*name).to_string(), found.iter().any(|f| f == *name)))
        .collect()
}

/// Spawns a PTY SSH channel running an editor on `path` for the given `tab_id`.
pub async fn spawn_editor(
    h: &client::Handle<Handler>,
    tab_id: usize,
    path: String,
    editor: String,
    cols: u16,
    rows: u16,
    send: impl Fn(Event) + Send + 'static,
) -> anyhow::Result<UnboundedSender<TermCmd>> {
    let ch = h.channel_open_session().await?;
    ch.request_pty(false, "xterm-256color", cols as u32, rows as u32, 0, 0, &[])
        .await?;
    let escaped = path.replace('\'', "'\\''");
    let cmd = format!("{editor} -- '{escaped}'");
    ch.exec(true, cmd).await?;
    Ok(pump_channel(ch, tab_id, send))
}

/// Spawns a PTY SSH channel running the remote user's default login shell.
/// If `cwd` is provided, changes into that directory before exec-ing the shell.
pub async fn spawn_shell(
    h: &client::Handle<Handler>,
    tab_id: usize,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    send: impl Fn(Event) + Send + 'static,
) -> anyhow::Result<UnboundedSender<TermCmd>> {
    let ch = h.channel_open_session().await?;
    ch.request_pty(false, "xterm-256color", cols as u32, rows as u32, 0, 0, &[])
        .await?;
    match cwd {
        Some(dir) => {
            let escaped = dir.replace('\'', "'\\''");
            let cmd = format!("cd -- '{escaped}' && exec \"${{SHELL:-/bin/sh}}\" -l");
            ch.exec(true, cmd).await?;
        }
        None => {
            ch.request_shell(false).await?;
        }
    }
    Ok(pump_channel(ch, tab_id, send))
}

fn pump_channel(
    mut ch: russh::Channel<client::Msg>,
    tab_id: usize,
    send: impl Fn(Event) + Send + 'static,
) -> UnboundedSender<TermCmd> {
    let (tx, mut rx) = unbounded_channel::<TermCmd>();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                msg = ch.wait() => {
                    match msg {
                        Some(ChannelMsg::Data { data }) => {
                            send(Event::TermOutput { tab_id, data: data.to_vec() });
                        }
                        Some(ChannelMsg::ExtendedData { data, .. }) => {
                            send(Event::TermOutput { tab_id, data: data.to_vec() });
                        }
                        Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                            break;
                        }
                        _ => {}
                    }
                }
                cmd = rx.recv() => {
                    match cmd {
                        Some(TermCmd::Input(bytes)) => {
                            if ch.data_bytes(bytes).await.is_err() {
                                break;
                            }
                        }
                        Some(TermCmd::Resize { cols, rows }) => {
                            let _ = ch.window_change(cols as u32, rows as u32, 0, 0).await;
                        }
                        Some(TermCmd::Close) | None => {
                            let _ = ch.close().await;
                            break;
                        }
                    }
                }
            }
        }
        send(Event::TermClosed { tab_id });
    });
    tx
}
