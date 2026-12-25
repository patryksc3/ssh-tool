//! Remote utility commands (Docker containers, future tools/scripts).

use russh::{client, ChannelMsg};

use super::connection::Handler;

#[derive(Clone, Debug)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub state: String,
    pub ports: String,
}

/// Lists Docker containers on the remote server (both running and stopped).
pub async fn list_docker_containers(
    h: &client::Handle<Handler>,
) -> Result<Vec<DockerContainer>, String> {
    let mut ch = h
        .channel_open_session()
        .await
        .map_err(|e| format!("{e:#}"))?;
    let cmd = "docker ps -a --format '{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.State}}\t{{.Ports}}'";
    ch.exec(true, cmd).await.map_err(|e| format!("{e:#}"))?;

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut exit_code: Option<u32> = None;

    while let Some(msg) = ch.wait().await {
        match msg {
            ChannelMsg::Data { data } => stdout.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => stderr.extend_from_slice(&data),
            ChannelMsg::ExitStatus { exit_status } => exit_code = Some(exit_status),
            _ => {}
        }
    }

    if let Some(code) = exit_code.filter(|&c| c != 0) {
        let err = String::from_utf8_lossy(&stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("docker exited with code {code}")
        } else {
            err
        });
    }

    let text = String::from_utf8_lossy(&stdout);
    let mut containers = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.splitn(6, '\t');
        containers.push(DockerContainer {
            id: fields.next().unwrap_or("").to_string(),
            name: fields.next().unwrap_or("").to_string(),
            image: fields.next().unwrap_or("").to_string(),
            status: fields.next().unwrap_or("").to_string(),
            state: fields.next().unwrap_or("").to_string(),
            ports: fields.next().unwrap_or("").to_string(),
        });
    }

    Ok(containers)
}
