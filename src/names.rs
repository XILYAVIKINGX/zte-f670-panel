// Локальные названия устройств (подписи к привязкам MAC-IP).
// Роутер такие названия не хранит, поэтому они лежат в файле в профиле пользователя.

use std::collections::BTreeMap;
use std::path::PathBuf;

fn file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ZTE F670 Panel").join("device_names.txt")
}

/// Путь к файлу названий (для показа пользователю).
pub fn file_display() -> String {
    file_path().to_string_lossy().to_string()
}

/// Прочитать названия: MAC (строчными буквами) → название.
pub fn load() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(file_path()) {
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with('#') {
                continue;
            }
            if let Some((mac, name)) = line.split_once('\t') {
                let m = mac.trim().to_lowercase();
                if !m.is_empty() && !name.trim().is_empty() {
                    out.insert(m, name.to_string());
                }
            }
        }
    }
    out
}

// --- Названия портов LAN (LAN1, LAN2, ...). Отдельный файл. ---

fn lan_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ZTE F670 Panel").join("lan_port_names.txt")
}

/// Прочитать названия портов LAN: имя порта (строчными) → название.
pub fn load_lan() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(lan_file_path()) {
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with('#') {
                continue;
            }
            if let Some((port, name)) = line.split_once('\t') {
                let p = port.trim().to_lowercase();
                if !p.is_empty() && !name.trim().is_empty() {
                    out.insert(p, name.to_string());
                }
            }
        }
    }
    out
}

/// Сохранить названия портов LAN в файл.
pub fn save_lan(map: &BTreeMap<String, String>) -> Result<(), String> {
    let path = lan_file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    }
    let mut text = String::from("# Названия портов LAN (программа ZTE F670)\n");
    for (port, name) in map {
        let n: String = name.chars().map(|c| if c == '\t' || c == '\r' || c == '\n' { ' ' } else { c }).collect();
        if !n.trim().is_empty() {
            text.push_str(&format!("{}\t{}\n", port, n));
        }
    }
    std::fs::write(path, text).map_err(|e| format!("Не удалось сохранить названия портов: {e}"))
}

/// Сохранить названия в файл.
pub fn save(map: &BTreeMap<String, String>) -> Result<(), String> {
    let path = file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    }
    let mut text = String::from("# Названия устройств для привязок MAC-IP (программа ZTE F670)\n");
    for (mac, name) in map {
        let n: String = name.chars().map(|c| if c == '\t' || c == '\r' || c == '\n' { ' ' } else { c }).collect();
        if !n.trim().is_empty() {
            text.push_str(&format!("{}\t{}\n", mac, n));
        }
    }
    std::fs::write(path, text).map_err(|e| format!("Не удалось сохранить названия: {e}"))
}
