// Проверка вводимых значений перед отправкой на роутер.

use std::collections::HashMap;

use crate::worker::WriteCmd;

/// Проверить IPv4-адрес. Возвращает адрес без пробелов по краям.
pub fn ipv4(s: &str) -> Result<String, String> {
    let t = s.trim();
    let parts: Vec<&str> = t.split('.').collect();
    let good = parts.len() == 4
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 3
                && p.chars().all(|c| c.is_ascii_digit())
                && p.parse::<u8>().is_ok()
        });
    if good {
        Ok(t.to_string())
    } else {
        Err(format!("«{t}» — не адрес. Нужен адрес вида 192.168.1.23"))
    }
}

/// Проверить номер порта.
pub fn port(s: &str) -> Result<u16, String> {
    let t = s.trim();
    match t.parse::<u32>() {
        Ok(p) if (1..=65535).contains(&p) => Ok(p as u16),
        _ => Err(format!("«{t}» — не номер порта. Нужно число от 1 до 65535")),
    }
}

/// Проверить MAC-адрес.
pub fn mac(s: &str) -> Result<String, String> {
    let t = s.trim().to_lowercase();
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit())) {
        Ok(t)
    } else {
        Err(format!("«{}» — не MAC-адрес. Нужен вид 7c:83:34:b1:47:c2", s.trim()))
    }
}

/// Добавить название операции к тексту ошибки, если его ещё нет в начале.
pub fn with_label(label: &str, e: &str) -> String {
    if e.starts_with(&format!("{label}:")) {
        e.to_string()
    } else {
        format!("{label}: {e}")
    }
}

fn ip_u32(s: &str) -> Option<u32> {
    let ok = ipv4(s).ok()?;
    let mut out = 0u32;
    for p in ok.split('.') {
        out = (out << 8) | p.parse::<u32>().ok()?;
    }
    Some(out)
}

/// Проверить пачку записей перед отправкой.
/// `lan_ip` — адрес роутера в локальной сети (для проверки пула DHCP).
pub fn check_writes(writes: &[WriteCmd], lan_ip: &str) -> Result<(), String> {
    let mut dhcp_min: Option<String> = None;
    let mut dhcp_max: Option<String> = None;
    let mut fw_ports: HashMap<(usize, &'static str), (Option<u16>, Option<u16>)> = HashMap::new();

    for w in writes {
        let v = w.value.trim();
        match (w.table.as_str(), w.field.as_str()) {
            ("FWPM", "MinExtPort") => {
                let p = port(v).map_err(|e| format!("Внешний порт правила: {e}"))?;
                fw_ports.entry((w.row, "ext")).or_default().0 = Some(p);
            }
            ("FWPM", "MaxExtPort") => {
                let p = port(v).map_err(|e| format!("Внешний порт правила: {e}"))?;
                fw_ports.entry((w.row, "ext")).or_default().1 = Some(p);
            }
            ("FWPM", "MinIntPort") => {
                let p = port(v).map_err(|e| format!("Внутренний порт правила: {e}"))?;
                fw_ports.entry((w.row, "int")).or_default().0 = Some(p);
            }
            ("FWPM", "MaxIntPort") => {
                let p = port(v).map_err(|e| format!("Внутренний порт правила: {e}"))?;
                fw_ports.entry((w.row, "int")).or_default().1 = Some(p);
            }
            ("FWPM", "InternalHost") => {
                ipv4(v).map_err(|e| format!("Внутренний адрес правила: {e}"))?;
            }
            ("FWPM", "Name") => {
                if v.is_empty() {
                    return Err("У правила должно быть название".into());
                }
            }
            ("FWDMZ", "InternalHost") => {
                if !v.is_empty() {
                    ipv4(v).map_err(|e| format!("Адрес DMZ: {e}"))?;
                }
            }
            ("DHCPSBind", "IPAddr") => {
                if !v.is_empty() {
                    ipv4(v).map_err(|e| format!("Адрес привязки: {e}"))?;
                }
            }
            ("DHCPSBind", "MACAddr") => {
                if !v.is_empty() {
                    mac(v).map_err(|e| format!("MAC-адрес привязки: {e}"))?;
                }
            }
            ("DHCPSHostCfg", "MinAddress") => {
                ipv4(v).map_err(|e| format!("Начало пула DHCP: {e}"))?;
                dhcp_min = Some(v.to_string());
            }
            ("DHCPSHostCfg", "MaxAddress") => {
                ipv4(v).map_err(|e| format!("Конец пула DHCP: {e}"))?;
                dhcp_max = Some(v.to_string());
            }
            ("DHCPSHostCfg", "DNSServers1") | ("DHCPSHostCfg", "DNSServers2") | ("DHCPSHostCfg", "DNSServers3") => {
                if !v.is_empty() {
                    ipv4(v).map_err(|e| format!("DNS-сервер в LAN: {e}"))?;
                }
            }
            ("DHCPSHostCfg", "LeaseTime") => {
                let n = v.parse::<u64>().map_err(|_| format!("Время аренды DHCP: «{v}» — не число"))?;
                if n == 0 || n > 366 * 86400 {
                    return Err("Время аренды DHCP должно быть от 1 секунды до 366 дней".into());
                }
            }
            ("Log", "ServiceIp") => {
                if !v.is_empty() {
                    ipv4(v).map_err(|e| format!("Адрес сервера журнала: {e}"))?;
                }
            }
            ("Log", "ServicePort") => {
                port(v).map_err(|e| format!("Порт сервера журнала: {e}"))?;
            }
            ("MgtServer", "PeriodicInformInterval") => {
                let n = v.parse::<u32>().map_err(|_| format!("Интервал TR-069: «{v}» — не число"))?;
                if n == 0 {
                    return Err("Интервал TR-069 должен быть больше нуля".into());
                }
            }
            _ => {}
        }
    }

    for ((row, kind), (lo, hi)) in fw_ports {
        if let (Some(a), Some(b)) = (lo, hi) {
            if a > b {
                let what = if kind == "ext" { "внешних портов" } else { "внутренних портов" };
                return Err(format!("Правило №{}: начало диапазона {what} больше конца", row + 1));
            }
        }
    }

    if let (Some(min_s), Some(max_s)) = (dhcp_min, dhcp_max) {
        let min = ip_u32(&min_s).unwrap_or(0);
        let max = ip_u32(&max_s).unwrap_or(0);
        if min > max {
            return Err(format!("Начало пула DHCP ({min_s}) больше конца пула ({max_s})"));
        }
        if (min & 0xffff_ff00) != (max & 0xffff_ff00) {
            return Err(format!("Начало ({min_s}) и конец ({max_s}) пула должны быть в одной сети, например 192.168.1.x"));
        }
        let last_min = min & 0xff;
        let last_max = max & 0xff;
        if last_min == 0 || last_max == 255 {
            return Err("Пул DHCP не должен начинаться с адреса .0 и заканчиваться адресом .255".into());
        }
        let lan = lan_ip.trim();
        if let Some(lan_u) = ip_u32(lan) {
            if (min & 0xffff_ff00) != (lan_u & 0xffff_ff00) {
                return Err(format!("Пул DHCP должен быть в той же сети, что и адрес роутера ({lan})"));
            }
            if min <= lan_u && lan_u <= max {
                return Err(format!("Пул DHCP не должен включать адрес роутера ({lan})"));
            }
        }
    }

    Ok(())
}
