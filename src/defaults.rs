// Значения по умолчанию для роутера.
// Их можно менять прямо в интерфейсе программы.

use std::path::PathBuf;

#[derive(Clone)]
pub struct RouterDefaults {
    pub host: String,
    pub web_port: u16,
    pub telnet_port: u16,
    pub user: String,
    pub password: String,
    pub telnet_user: String,
    pub telnet_password: String,
    pub web_user: String,
    pub web_password: String,
    pub pon_sn: String,
    pub serial: String,
    pub mac: String,
    pub acs_url: String,
}

impl Default for RouterDefaults {
    fn default() -> Self {
        Self {
            host: "192.168.1.1".into(),
            web_port: 80,
            telnet_port: 23,
            user: "mgts".into(),
            password: String::new(),
            telnet_user: "root".into(),
            telnet_password: String::new(),
            web_user: "user".into(),
            web_password: "user".into(),
            pon_sn: String::new(),
            serial: String::new(),
            mac: String::new(),
            acs_url: "http://acs.mgts-spdop.ru:7547".into(),
        }
    }
}

fn conn_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ZTE F670 Panel").join("connection.txt")
}

/// Есть ли уже сохранённые настройки подключения (false — первый запуск).
pub fn exists() -> bool {
    conn_file_path().is_file()
}

/// Прочитать сохранённые адрес, порт и логин с паролем telnet.
pub fn load_saved(defaults: &mut RouterDefaults) {
    let Ok(text) = std::fs::read_to_string(conn_file_path()) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('\t') else {
            continue;
        };
        match key.trim() {
            "host" if !val.trim().is_empty() => defaults.host = val.trim().to_string(),
            "port" => {
                if let Ok(p) = val.trim().parse::<u16>() {
                    if p > 0 {
                        defaults.telnet_port = p;
                    }
                }
            }
            "user" if !val.trim().is_empty() => defaults.telnet_user = val.trim().to_string(),
            "password" if !val.is_empty() => defaults.telnet_password = val.to_string(),
            "web_user" if !val.trim().is_empty() => defaults.web_user = val.trim().to_string(),
            "web_password" if !val.is_empty() => defaults.web_password = val.to_string(),
            _ => {}
        }
    }
}

/// Сохранить адрес, порт и логин с паролем telnet в профиль пользователя.
pub fn save_saved(defaults: &RouterDefaults) -> Result<(), String> {
    let path = conn_file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    }
    let mut text = String::from("# Настройки подключения (программа ZTE F670)\n");
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    text.push_str(&format!("host\t{}\n", clean(&defaults.host)));
    text.push_str(&format!("port\t{}\n", defaults.telnet_port));
    text.push_str(&format!("user\t{}\n", clean(&defaults.telnet_user)));
    text.push_str(&format!("password\t{}\n", clean(&defaults.telnet_password)));
    text.push_str(&format!("web_user\t{}\n", clean(&defaults.web_user)));
    text.push_str(&format!("web_password\t{}\n", clean(&defaults.web_password)));
    std::fs::write(path, text).map_err(|e| format!("Не удалось сохранить настройки подключения: {e}"))
}
