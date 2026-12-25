//! Persistent data: account list (file in %APPDATA%) and passwords (OS credential store).

use std::path::PathBuf;

#[derive(Clone)]
pub struct Profile {
    pub name: String,
    pub host: String,
    pub port: String,
    pub user: String,
}

fn profiles_path() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("ssh-tool");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("profiles.txt"))
}

// Format: name<TAB>host<TAB>port<TAB>user, one line per account.
pub fn load_profiles() -> Vec<Profile> {
    let Some(s) = profiles_path().and_then(|p| std::fs::read_to_string(p).ok()) else {
        return vec![];
    };
    s.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some(Profile {
                name: f.next()?.into(),
                host: f.next()?.into(),
                port: f.next()?.into(),
                user: f.next()?.into(),
            })
        })
        .collect()
}

pub fn save_profiles(list: &[Profile]) {
    if let Some(p) = profiles_path() {
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let out: String = list
            .iter()
            .map(|x| {
                format!(
                    "{}\t{}\t{}\t{}\n",
                    clean(&x.name),
                    clean(&x.host),
                    clean(&x.port),
                    clean(&x.user)
                )
            })
            .collect();
        let _ = std::fs::write(p, out);
    }
}

fn settings_path() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("ssh-tool");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("settings.txt"))
}

pub fn load_editor() -> Option<String> {
    let s = std::fs::read_to_string(settings_path()?).ok()?;
    s.lines()
        .find_map(|l| l.strip_prefix("editor="))
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
}

pub fn save_editor(editor: Option<&str>) {
    if let Some(p) = settings_path() {
        let content = match editor {
            Some(ed) => format!("editor={ed}\n"),
            None => String::new(),
        };
        let _ = std::fs::write(p, content);
    }
}

// Passwords go to the Windows Credential Manager, never to a plain file.
fn entry(host: &str, port: &str, user: &str) -> Option<keyring::Entry> {
    keyring::Entry::new("ssh-tool", &format!("{user}@{host}:{port}")).ok()
}

pub fn load_password(host: &str, port: &str, user: &str) -> Option<String> {
    entry(host, port, user)?.get_password().ok()
}

/// `Some(password)` stores it, `None` deletes it.
pub fn save_password(host: &str, port: &str, user: &str, pw: Option<&str>) {
    if let Some(e) = entry(host, port, user) {
        match pw {
            Some(p) => {
                let _ = e.set_password(p);
            }
            None => {
                let _ = e.delete_credential();
            }
        }
    }
}
