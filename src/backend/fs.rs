//! Operations on the remote file system (SFTP).

use std::path::Path;
use std::future::Future;
use std::pin::Pin;

use russh::client;
use russh::ChannelMsg;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::OpenFlags;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::connection::Handler;
use super::Entry;
use crate::util::join;

type BoxFut<'a, T> = Pin<Box<dyn Future<Output = anyhow::Result<T>> + Send + 'a>>;

pub async fn list(s: &SftpSession, path: &str) -> anyhow::Result<(String, Vec<Entry>)> {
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

pub fn upload_path<'a>(s: &'a SftpSession, local: &'a Path, remote_dir: &'a str) -> BoxFut<'a, ()> {
    Box::pin(async move {
        let name = local
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("zła ścieżka"))?
            .to_string_lossy()
            .to_string();
        let remote = join(remote_dir, &name);
        if local.is_dir() {
            let _ = s.create_dir(remote.clone()).await; // may already exist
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

pub async fn download(s: &SftpSession, remote: &str, local: &Path) -> anyhow::Result<()> {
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

/// `local` is the destination path of the downloaded directory itself.
pub fn download_dir<'a>(s: &'a SftpSession, remote: &'a str, local: &'a Path) -> BoxFut<'a, ()> {
    Box::pin(async move {
        let (canon, entries) = list(s, remote).await?;
        tokio::fs::create_dir_all(local).await?;
        for e in entries {
            let r = join(&canon, &e.name);
            let l = local.join(&e.name);
            if e.is_dir {
                download_dir(s, &r, &l).await?;
            } else {
                download(s, &r, &l).await?;
            }
        }
        Ok(())
    })
}

pub fn remove_recursive<'a>(s: &'a SftpSession, path: &'a str) -> BoxFut<'a, ()> {
    Box::pin(async move {
        let (canon, entries) = list(s, path).await?;
        for e in entries {
            let p = join(&canon, &e.name);
            if e.is_dir {
                remove_recursive(s, &p).await?;
            } else {
                s.remove_file(p).await?;
            }
        }
        s.remove_dir(canon).await?;
        Ok(())
    })
}

/// Size computed by `du` on the server (fast); requires GNU du.
pub async fn du(h: &client::Handle<Handler>, path: &str) -> anyhow::Result<u64> {
    let mut ch = h.channel_open_session().await?;
    ch.exec(true, format!("du -sb -- '{}'", path.replace('\'', "'\\''"))).await?;
    let mut out = Vec::new();
    while let Some(m) = ch.wait().await {
        if let ChannelMsg::Data { data } = m {
            out.extend_from_slice(&data);
        }
    }
    String::from_utf8_lossy(&out)
        .split_whitespace()
        .next()
        .and_then(|x| x.parse().ok())
        .ok_or_else(|| anyhow::anyhow!("du nie zadziałał"))
}

/// Fallback: sums file sizes over SFTP.
pub fn dir_size<'a>(s: &'a SftpSession, path: &'a str) -> BoxFut<'a, u64> {
    Box::pin(async move {
        let (canon, entries) = list(s, path).await?;
        let mut total = 0;
        for e in entries {
            total += if e.is_dir { dir_size(s, &join(&canon, &e.name)).await? } else { e.size };
        }
        Ok(total)
    })
}
