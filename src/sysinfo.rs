// Сбор системной информации с роутера через оболочку.

use crate::telnet::TelnetConn;

#[derive(Clone, Default)]
pub struct SysInfo {
    pub uptime_sec: u64,
    pub loadavg: String,
    pub mem_total_kb: u64,
    pub mem_free_kb: u64,
    pub mem_available_kb: u64,
    pub cpu_temp: Option<String>,
    pub wan_ip: String,
    pub wan_gw: String,
    pub wan_mask: String,
    pub wan_iface: String,
    pub iptv_ip: String,
    pub lan_ip: String,
    pub lan_mask: String,
    pub dns: Vec<String>,
    pub route_default: String,
    pub wifi_clients_24: Vec<WifiClient>,
    pub wifi_clients_5: Vec<WifiClient>,
    pub arp: Vec<ArpEntry>,
    pub hosts: Vec<DhcpHost>,
    pub lan_ports: Vec<LanPort>,
    pub system_time: String,
    pub mem_used_pct: f32,
}

#[derive(Clone, Default)]
pub struct DhcpHost {
    pub mac: String,
    pub ip: String,
    pub name: String,
    pub port: String,
}

#[derive(Clone, Default)]
pub struct LanPort {
    pub name: String,
    pub link: bool,
    pub speed: String,
    pub duplex: String,
}

#[derive(Clone, Default)]
pub struct WifiClient {
    pub mac: String,
    pub aid: String,
    pub chan: String,
    pub txrate: String,
    pub rxrate: String,
    pub rssi: String,
    pub mode: String,
    pub time: String,
}

#[derive(Clone, Default)]
pub struct ArpEntry {
    pub ip: String,
    pub mac: String,
    pub iface: String,
}

pub fn collect(conn: &mut TelnetConn) -> SysInfo {
    let mut info = SysInfo::default();

    if let Ok(txt) = conn.cmd("cat /proc/uptime") {
        info.uptime_sec = txt
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<f64>().ok())
            .map(|f| f as u64)
            .unwrap_or(0);
    }
    if let Ok(txt) = conn.cmd("cat /proc/loadavg") {
        info.loadavg = txt.lines().next().unwrap_or("").trim().to_string();
    }
    if let Ok(txt) = conn.cmd("cat /proc/meminfo") {
        for line in txt.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let val: u64 = parts[1].parse().unwrap_or(0);
                match parts[0] {
                    "MemTotal:" => info.mem_total_kb = val,
                    "MemFree:" => info.mem_free_kb = val,
                    "MemAvailable:" => info.mem_available_kb = val,
                    _ => {}
                }
            }
        }
        if info.mem_total_kb > 0 {
            let used = info.mem_total_kb.saturating_sub(info.mem_free_kb);
            info.mem_used_pct = used as f32 / info.mem_total_kb as f32 * 100.0;
        }
    }
    if let Ok(txt) = conn.cmd("cat /proc/net/arp") {
        for line in txt.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 6 && p[3] != "00:00:00:00:00:00" {
                info.arp.push(ArpEntry {
                    ip: p[0].to_string(),
                    mac: p[3].to_string(),
                    iface: p[5].to_string(),
                });
            }
        }
    }
    // Интерфейсы: адреса и маски.
    if let Ok(txt) = conn.cmd("ifconfig") {
        let mut iface = String::new();
        for line in txt.lines() {
            let trimmed = line.trim();
            if !line.starts_with(' ') && !line.starts_with('\t') {
                iface = trimmed.split_whitespace().next().unwrap_or("").to_string();
            }
            if trimmed.starts_with("inet addr:") {
                let addr = trimmed
                    .split_whitespace()
                    .find_map(|w| w.strip_prefix("addr:"))
                    .unwrap_or("")
                    .trim_start_matches("inet")
                    .to_string();
                let addr = if addr.is_empty() {
                    trimmed.split_whitespace().nth(1).unwrap_or("").trim_start_matches("addr:").to_string()
                } else {
                    addr
                };
                let mask = trimmed
                    .split_whitespace()
                    .find_map(|w| w.strip_prefix("Mask:"))
                    .unwrap_or("")
                    .to_string();
                match iface.as_str() {
                    "br0" => {
                        info.lan_ip = addr.clone();
                        info.lan_mask = mask.clone();
                    }
                    "nbif1" => {
                        info.wan_ip = addr.clone();
                        info.wan_mask = mask.clone();
                        info.wan_iface = "nbif1".into();
                    }
                    "nbif2" => {
                        if info.iptv_ip.is_empty() {
                            info.iptv_ip = addr.clone();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if let Ok(txt) = conn.cmd("ip route") {
        for line in txt.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("default") {
                info.route_default = trimmed.to_string();
                if let Some(idx) = trimmed.find("via ") {
                    info.wan_gw = trimmed[idx + 4..].split_whitespace().next().unwrap_or("").to_string();
                }
            }
        }
    }
    if let Ok(txt) = conn.cmd("cat /etc/resolv.conf") {
        for line in txt.lines() {
            if let Some(rest) = line.trim().strip_prefix("nameserver") {
                let ip = rest.trim().to_string();
                if !ip.is_empty() && !info.dns.contains(&ip) {
                    info.dns.push(ip);
                }
            }
        }
    }
    if let Ok(txt) = conn.cmd("date") {
        info.system_time = txt.lines().next().unwrap_or("").trim().to_string();
    }
    if let Ok(txt) = conn.cmd("wlanconfig wlan0 list") {
        parse_wlan_list(&txt, &mut info.wifi_clients_24);
    }
    if let Ok(txt) = conn.cmd("wlanconfig wlan4 list") {
        parse_wlan_list(&txt, &mut info.wifi_clients_5);
    }
    // Устройства из таблицы DHCP: MAC, IP, имя и порт (нужны для подсказок и названий).
    if let Ok(txt) = conn.cmd("sendcmd 01 DB p DHCPSHostInfo") {
        if let Some(t) = crate::db::parse_table(&txt) {
            for row in &t.rows {
                let g = |k: &str| row.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
                let mac = g("MacAddr");
                if !mac.trim().is_empty() {
                    info.hosts.push(DhcpHost {
                        mac,
                        ip: g("IpAddr"),
                        name: g("HostName"),
                        port: g("PhyPort"),
                    });
                }
            }
        }
    }
    // Порты LAN: имя порта и живое состояние линка/скорости из коммутатора.
    if let Ok(txt) = conn.cmd("sendcmd 01 DB p LANInfo") {
        if let Some(t) = crate::db::parse_table(&txt) {
            for row in &t.rows {
                let g = |k: &str| row.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
                let name = g("LanName");
                if !name.starts_with("LAN") {
                    continue;
                }
                let sw = g("SWPortNo");
                let mut link = false;
                let mut speed_code = String::new();
                let mut duplex_code = String::new();
                if !sw.is_empty() {
                    if let Ok(st) = conn.cmd(&format!("switchtst -gplinkstatus {}", sw)) {
                        for line in st.lines() {
                            let l = line.trim();
                            if let Some(v) = l.strip_prefix("link = ") {
                                link = v.trim() == "1";
                            } else if let Some(v) = l.strip_prefix("speed = ") {
                                speed_code = v.trim().to_string();
                            } else if let Some(v) = l.strip_prefix("duplex = ") {
                                duplex_code = v.trim().to_string();
                            }
                        }
                    }
                }
                let speed = match speed_code.as_str() {
                    "0" => "10M",
                    "1" => "100M",
                    "2" => "1000M",
                    _ => "—",
                };
                let duplex = if !link {
                    "—"
                } else if duplex_code == "1" {
                    "Полный дуплекс"
                } else {
                    "Полудуплекс"
                };
                info.lan_ports.push(LanPort {
                    name,
                    link,
                    speed: if link { speed.to_string() } else { "—".to_string() },
                    duplex: duplex.to_string(),
                });
            }
        }
    }
    info
}

fn parse_wlan_list(txt: &str, out: &mut Vec<WifiClient>) {
    for line in txt.lines().skip(1) {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() >= 6 && p[0].contains(':') {
            out.push(WifiClient {
                mac: p[0].to_string(),
                aid: p[1].to_string(),
                chan: p[2].to_string(),
                txrate: p[3].to_string(),
                rxrate: p[4].to_string(),
                rssi: p[5].to_string(),
                mode: p.last().map(|s| s.to_string()).unwrap_or_default(),
                time: p.get(7).map(|s| s.to_string()).unwrap_or_default(),
            });
        }
    }
}

/// Одна найденная Wi-Fi сеть (из iwlist wlan0 scan).
pub struct ScanNet {
    pub ssid: String,
    pub mac: String,
    pub chan: String,
    pub signal: i32,
    pub security: String,
}

/// Разобрать вывод iwlist wlan0 scan в список сетей.
pub fn parse_iwlist(txt: &str) -> Vec<ScanNet> {
    let mut out: Vec<ScanNet> = Vec::new();
    let mut cur: Option<ScanNet> = None;
    let mut wpa = false;
    let mut wpa2 = false;
    let mut encrypt = false;
    for line in txt.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("Cell ") {
            if let Some(n) = cur.take() {
                out.push(finish_net(n, encrypt, wpa, wpa2));
            }
            let mac = rest.split("Address:").nth(1).unwrap_or("").trim().to_string();
            cur = Some(ScanNet { ssid: String::new(), mac, chan: String::new(), signal: 0, security: String::new() });
            wpa = false;
            wpa2 = false;
            encrypt = false;
            continue;
        }
        let Some(n) = cur.as_mut() else { continue };
        if let Some(rest) = l.strip_prefix("ESSID:") {
            n.ssid = rest.trim().trim_matches('"').to_string();
        } else if l.starts_with("Frequency:") {
            if let Some(i) = l.find("Channel ") {
                n.chan = l[i + 8..].trim_matches(')').trim().to_string();
            }
        } else if let Some(i) = l.find("Signal level=") {
            let v = &l[i + 13..];
            let num: String = v.chars().take_while(|c| *c == '-' || c.is_ascii_digit()).collect();
            if let Ok(sig) = num.parse::<i32>() {
                n.signal = sig;
            }
        } else if l.starts_with("Encryption key:") {
            encrypt = l.ends_with("on");
        } else if l.starts_with("IE: IEEE 802.11i/WPA2") {
            wpa2 = true;
        } else if l.starts_with("IE: WPA Version") || l.starts_with("IE: IEEE 802.11i/WPA ") {
            wpa = true;
        } else if l.starts_with("Authentication Suites") {
            if l.contains("802.1x") || l.to_lowercase().contains("eap") {
                wpa2 = true;
            }
        }
    }
    if let Some(n) = cur.take() {
        out.push(finish_net(n, encrypt, wpa, wpa2));
    }
    out
}

fn finish_net(mut n: ScanNet, encrypt: bool, wpa: bool, wpa2: bool) -> ScanNet {
    n.security = if !encrypt {
        "открытая".into()
    } else if wpa2 && wpa {
        "WPA/WPA2".into()
    } else if wpa2 {
        "WPA2".into()
    } else if wpa {
        "WPA".into()
    } else {
        "защищена".into()
    };
    n
}

/// Текст для окна вывода: полосы сигнала и ровные столбцы.
pub fn format_scan_nets(nets: &[ScanNet]) -> String {
    let mut list: Vec<&ScanNet> = nets.iter().collect();
    list.sort_by(|a, b| b.signal.cmp(&a.signal));
    let ssid_w = list.iter().map(|n| n.ssid.chars().count()).max().unwrap_or(4).clamp(4, 28);
    let mac_w = 17usize;
    let hints: Vec<String> = list.iter().map(|n| crate::oui::scan_hint(&n.mac, &n.ssid)).collect();
    let hint_w = hints.iter().map(|h| h.chars().count()).max().unwrap_or(10).clamp(10, 58);
    let mut s = String::new();
    s.push_str(&format!("Найдено сетей: {}\n", list.len()));
    s.push_str(&format!("{:<w$}  {:<mw$}  {:<4}  {:<14}  {:<11}  {}", "Название сети", "MAC-адрес", "Канал", "Сигнал", "Защита", "Похоже на", w = ssid_w, mw = mac_w));
    s.push_str("\n");
    for (n, hint0) in list.iter().zip(hints.iter()) {
        let mut hint = hint0.clone();
        if hint.chars().count() > hint_w {
            hint = hint.chars().take(hint_w - 1).collect::<String>() + "…";
        }
        let mut name = if n.ssid.is_empty() { "(без имени)".to_string() } else { n.ssid.clone() };
        if name.chars().count() > ssid_w {
            name = name.chars().take(ssid_w.saturating_sub(1)).collect::<String>() + "…";
        }
        let mac = if n.mac.trim().is_empty() { "-".to_string() } else { n.mac.clone() };
        s.push_str(&format!(
            "{:<w$}  {:<mw$}  {:<4}  {:<14}  {:<11}  {}\n",
            name,
            mac,
            if n.chan.is_empty() { "-".to_string() } else { n.chan.clone() },
            signal_view(n.signal),
            n.security,
            hint,
            w = ssid_w,
            mw = mac_w
        ));
    }
    s.push_str("\n«Похоже на» — это предположение по названию сети и MAC-адресу, а не точные данные.");
    s.trim_end().to_string()
}

/// Сигнал как полоски и дБм.
pub fn signal_view(dbm: i32) -> String {
    let bars = if dbm >= -55 {
        4
    } else if dbm >= -67 {
        3
    } else if dbm >= -78 {
        2
    } else {
        1
    };
    let mut s = String::new();
    for i in 1..=4 {
        if i <= bars {
            s.push('█');
        } else {
            s.push('░');
        }
    }
    format!("{} {} дБм", s, dbm)
}

pub fn fmt_uptime(sec: u64) -> String {
    let d = sec / 86400;
    let h = (sec % 86400) / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if d > 0 {
        format!("{d} д {h} ч {m} мин")
    } else if h > 0 {
        format!("{h} ч {m} мин")
    } else {
        format!("{m} мин {s} с")
    }
}
