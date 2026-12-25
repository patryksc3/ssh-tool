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

#[derive(Clone, Debug)]
pub struct ProcessInfo {
    pub pid: String,
    pub user: String,
    pub cpu: f32,
    pub mem: f32,
    pub command: String,
}

#[derive(Clone, Debug)]
pub struct SystemStats {
    pub cpu_percent: f32,
    pub cores: u32,
    pub load_avg: String,
    pub uptime_secs: u64,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
    pub top_cpu: Vec<ProcessInfo>,
    pub top_mem: Vec<ProcessInfo>,
}

/// Collects CPU, RAM, swap, root disk usage, uptime, and top processes in a single SSH exec call.
pub async fn fetch_system_stats(h: &client::Handle<Handler>) -> Result<SystemStats, String> {
    let mut ch = h
        .channel_open_session()
        .await
        .map_err(|e| format!("{e:#}"))?;
    let script = r#"
echo "===STAT1==="
head -n 1 /proc/stat
sleep 0.25
echo "===STAT2==="
head -n 1 /proc/stat
echo "===MEM==="
grep -E '^(MemTotal|MemAvailable|SwapTotal|SwapFree):' /proc/meminfo
echo "===LOAD==="
cat /proc/loadavg
echo "===UPTIME==="
cat /proc/uptime
echo "===NPROC==="
nproc 2>/dev/null || echo 1
echo "===DISK==="
df -B1 / 2>/dev/null | tail -n 1
echo "===PS_CPU==="
ps -eo pid,user,%cpu,%mem,comm --sort=-%cpu --no-headers | head -n 15
echo "===PS_MEM==="
ps -eo pid,user,%cpu,%mem,comm --sort=-%mem --no-headers | head -n 15
"#;
    ch.exec(true, format!("sh -c '{}'", script.replace('\'', "'\\''")))
        .await
        .map_err(|e| format!("{e:#}"))?;

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    while let Some(msg) = ch.wait().await {
        match msg {
            ChannelMsg::Data { data } => stdout.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => stderr.extend_from_slice(&data),
            _ => {}
        }
    }

    let text = String::from_utf8_lossy(&stdout);
    if text.trim().is_empty() {
        let err = String::from_utf8_lossy(&stderr).trim().to_string();
        return Err(if err.is_empty() {
            "empty response from server".into()
        } else {
            err
        });
    }

    let section = |name: &str| -> String {
        let marker = format!("==={name}===");
        let mut inside = false;
        let mut lines = Vec::new();
        for l in text.lines() {
            if l == marker {
                inside = true;
                continue;
            }
            if inside {
                if l.starts_with("===") && l.ends_with("===") {
                    break;
                }
                lines.push(l);
            }
        }
        lines.join("\n")
    };

    let parse_stat = |s: &str| -> Option<(u64, u64)> {
        let nums: Vec<u64> = s
            .split_whitespace()
            .skip(1)
            .filter_map(|v| v.parse().ok())
            .collect();
        if nums.len() < 4 {
            return None;
        }
        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
        let total: u64 = nums.iter().sum();
        Some((idle, total))
    };

    let cpu_percent = match (parse_stat(&section("STAT1")), parse_stat(&section("STAT2"))) {
        (Some((i1, t1)), Some((i2, t2))) if t2 > t1 => {
            let dt = (t2 - t1) as f32;
            let di = (i2.saturating_sub(i1)) as f32;
            ((dt - di) / dt * 100.0).clamp(0.0, 100.0)
        }
        _ => 0.0,
    };

    let mut mem_total = 0u64;
    let mut mem_avail = 0u64;
    let mut swap_total = 0u64;
    let mut swap_free = 0u64;
    for l in section("MEM").lines() {
        let mut parts = l.split_whitespace();
        let key = parts.next().unwrap_or("");
        let kb: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let bytes = kb.saturating_mul(1024);
        match key {
            "MemTotal:" => mem_total = bytes,
            "MemAvailable:" => mem_avail = bytes,
            "SwapTotal:" => swap_total = bytes,
            "SwapFree:" => swap_free = bytes,
            _ => {}
        }
    }

    let load_avg = section("LOAD")
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ");

    let uptime_secs = section("UPTIME")
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;

    let cores = section("NPROC").trim().parse().unwrap_or(1);

    let disk = section("DISK");
    let disk_fields: Vec<&str> = disk.split_whitespace().collect();
    let disk_total = disk_fields.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
    let disk_used = disk_fields.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);

    let parse_ps = |s: &str| -> Vec<ProcessInfo> {
        s.lines()
            .filter_map(|l| {
                let mut f = l.split_whitespace();
                let pid = f.next()?.to_string();
                let user = f.next()?.to_string();
                let cpu = f.next()?.parse().unwrap_or(0.0);
                let mem = f.next()?.parse().unwrap_or(0.0);
                let command = f.collect::<Vec<_>>().join(" ");
                Some(ProcessInfo {
                    pid,
                    user,
                    cpu,
                    mem,
                    command,
                })
            })
            .collect()
    };

    Ok(SystemStats {
        cpu_percent,
        cores,
        load_avg,
        uptime_secs,
        mem_used: mem_total.saturating_sub(mem_avail),
        mem_total,
        swap_used: swap_total.saturating_sub(swap_free),
        swap_total,
        disk_used,
        disk_total,
        top_cpu: parse_ps(&section("PS_CPU")),
        top_mem: parse_ps(&section("PS_MEM")),
    })
}
