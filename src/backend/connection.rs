//! Establishing the SSH connection and the SFTP session.

use std::sync::Arc;

use russh::client;
use russh_sftp::client::SftpSession;

use super::Auth;

pub struct Handler;

impl client::Handler for Handler {
    type Error = anyhow::Error;

    // WARNING: the server key is accepted without verification (no known_hosts).
    async fn check_server_key(
        &mut self,
        _key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

pub async fn connect(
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
