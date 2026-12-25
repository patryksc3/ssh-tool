//! Persistent data: account list, settings (OS config dir) and passwords (OS credential store).

use std::path::PathBuf;

#[derive(Clone)]
pub struct Profile {
    pub name: String,
    pub host: String,
    pub port: String,
    pub user: String,
}

fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)?
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?
    };
    let dir = base.join("ssh-tool");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn profiles_path() -> Option<PathBuf> {
    Some(config_dir()?.join("profiles.txt"))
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
    Some(config_dir()?.join("settings.txt"))
}

pub struct Settings {
    pub editor: Option<String>,
    pub lang: crate::i18n::Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            editor: None,
            lang: crate::i18n::Lang::En,
        }
    }
}

pub fn load_settings() -> Settings {
    let mut out = Settings::default();
    let Some(s) = settings_path().and_then(|p| std::fs::read_to_string(p).ok()) else {
        return out;
    };
    for line in s.lines() {
        if let Some(v) = line.strip_prefix("editor=") {
            let v = v.trim();
            if !v.is_empty() {
                out.editor = Some(v.to_string());
            }
        } else if let Some(v) = line.strip_prefix("lang=") {
            if let Some(l) = crate::i18n::Lang::from_code(v) {
                out.lang = l;
            }
        }
    }
    out
}

pub fn save_settings(settings: &Settings) {
    if let Some(p) = settings_path() {
        let mut content = format!("lang={}\n", settings.lang.code());
        if let Some(ed) = &settings.editor {
            content.push_str(&format!("editor={ed}\n"));
        }
        let _ = std::fs::write(p, content);
    }
}

// Passwords go to the OS credential store (Windows Credential Manager / macOS Keychain / Secret Service).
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
