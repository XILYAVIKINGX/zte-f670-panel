// Управление роутером через веб: чтение подключений и настроек,
// таблицы проброса портов и привязок MAC-IP.

use std::collections::BTreeMap;

use crate::web::{parse_transfer_values, wlan_view, zte_decode, WebClient};

#[derive(Clone, Default)]
pub struct PortRule {
    pub name: String,
    pub enable: bool,
    pub proto: String,
    pub ext_min: String,
    pub ext_max: String,
    pub int_min: String,
    pub int_max: String,
    pub host: String,
}

#[derive(Clone, Default)]
pub struct Bind {
    pub ip: String,
    pub mac: String,
}

#[derive(Clone, Default)]
pub struct WifiClient {
    pub band: String,
    pub mac: String,
    pub rssi: String,
}

#[derive(Clone, Default)]
pub struct NetHost {
    pub mac: String,
    pub ip: String,
    pub name: String,
    pub port: String,
}

#[derive(Clone, Default)]
pub struct WifiNet {
    pub band: String,
    pub essid: String,
    pub enable: bool,
    pub psk: String,
}

#[derive(Clone, Default)]
pub struct WebData {
    pub info: Vec<(String, String)>,
    pub pon_sn: String,
    pub serial: String,
    pub mac: String,
    pub wan: Vec<Vec<(String, String)>>,
    pub lan: Vec<Vec<(String, String)>>,
    pub clients: Vec<WifiClient>,
    pub hosts: Vec<NetHost>,
    pub wifi: Vec<WifiNet>,
    pub rules: Vec<PortRule>,
    pub binds: Vec<Bind>,
    pub dhcp: Vec<(String, String)>,
    pub dns: Vec<(String, String)>,
    pub upnp: Vec<(String, String)>,
    pub firewall: Vec<(String, String)>,
    pub dmz: Vec<(String, String)>,
    pub dmz6: Vec<(String, String)>,
    pub users: Vec<WebUser>,
    pub log: Vec<(String, String)>,
    pub samba: Vec<(String, String)>,
}

#[derive(Clone, Default)]
pub struct WebUser {
    pub index: usize,
    pub user: String,
    pub kind: String,
    pub level: String,
    pub enable: bool,
}

#[derive(Clone, Default)]
pub struct WifiScanNet {
    pub essid: String,
    pub mac: String,
    pub channel: String,
    pub signal: String,
    pub auth: String,
}

pub fn proto_label(p: &str) -> &'static str {
    match p {
        "0" => "TCP",
        "1" => "UDP",
        "2" => "TCP и UDP",
        _ => "?",
    }
}

fn html_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'&' {
            if let Some(e) = s[i..].find(';') {
                let ent = &s[i + 1..i + e];
                let rep: Option<String> = if let Some(rest) = ent.strip_prefix('#') {
                    if let Some(hex) = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
                        u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).map(|c| c.to_string())
                    } else {
                        rest.parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string())
                    }
                } else {
                    match ent {
                        "amp" => Some("&".into()),
                        "lt" => Some("<".into()),
                        "gt" => Some(">".into()),
                        "quot" => Some("\"".into()),
                        "apos" => Some("'".into()),
                        "nbsp" => Some(" ".into()),
                        _ => None,
                    }
                };
                if let Some(r) = rep {
                    out.push_str(&r);
                    i += e + 1;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or('?');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Убрать скрипты и теги, раскодировать HTML-сущности, сжать пробелы.
fn clean_text(s: &str) -> String {
    let mut no_script = String::new();
    let low = s.to_lowercase();
    let mut i = 0usize;
    while i < s.len() {
        if low[i..].starts_with("<script") {
            if let Some(p) = low[i..].find("</script>") {
                i += p + 9;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap_or('?');
        no_script.push(ch);
        i += ch.len_utf8();
    }
    let mut text = String::new();
    let mut in_tag = false;
    for ch in no_script.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(ch),
            _ => {}
        }
    }
    let text = html_decode(&text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_lowercase();
    let pat = format!("{}=", name.to_lowercase());
    let mut start = 0usize;
    while let Some(p) = low[start..].find(&pat) {
        let abs = start + p;
        // нужно, чтобы перед именем был пробел или начало
        if abs > 0 {
            let prev = low[..abs].chars().last().unwrap_or(' ');
            if !prev.is_whitespace() && prev != '<' {
                start = abs + 1;
                continue;
            }
        }
        let rest = &tag[abs + pat.len()..];
        let trimmed = rest.trim_start();
        if let Some(r) = trimmed.strip_prefix('"') {
            let end = r.find('"').unwrap_or(r.len());
            return Some(html_decode(&r[..end]));
        }
        if let Some(r) = trimmed.strip_prefix('\'') {
            let end = r.find('\'').unwrap_or(r.len());
            return Some(html_decode(&r[..end]));
        }
        let end = trimmed
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap_or(trimmed.len());
        return Some(html_decode(&trimmed[..end]));
    }
    None
}

fn cell_value(html: &str) -> String {
    let low = html.to_lowercase();
    if let Some(ts) = low.find("<input") {
        let rest = &html[ts..];
        let tag_end = rest.find('>').map(|e| e + 1).unwrap_or(rest.len());
        let tag = &rest[..tag_end];
        if let Some(v) = attr_value(tag, "value") {
            return v;
        }
        return String::new();
    }
    clean_text(html)
}

/// Пары «подпись — значение» из таблиц HTML (ячейки tdleft / следующая td).
pub fn parse_info_pairs(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = html[pos..].find("class=\"tdleft\"") {
        let at = pos + rel;
        let after = &html[at..];
        let Some(gt) = after.find('>') else { break };
        let cstart = at + gt + 1;
        let Some(end_rel) = html[cstart..].find("</td>") else { break };
        let label = clean_text(&html[cstart..cstart + end_rel]);
        let next_start = cstart + end_rel + 5;
        let Some(td2_rel) = html[next_start..].find("<td") else { break };
        let td2 = next_start + td2_rel;
        let Some(gt2) = html[td2..].find('>') else { break };
        let c2 = td2 + gt2 + 1;
        let Some(end2_rel) = html[c2..].find("</td>") else { break };
        let value = cell_value(&html[c2..c2 + end2_rel]);
        out.push((label, value));
        pos = c2 + end2_rel + 5;
    }
    out
}

fn split_blocks(pairs: Vec<(String, String)>, first_key: &str) -> Vec<Vec<(String, String)>> {
    let mut out: Vec<Vec<(String, String)>> = Vec::new();
    let mut cur: Vec<(String, String)> = Vec::new();
    for (k, v) in pairs {
        if k == first_key && !cur.is_empty() {
            out.push(cur);
            cur = Vec::new();
        }
        cur.push((k, v));
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn vals(html: &str) -> BTreeMap<String, String> {
    let raw = parse_transfer_values(html);
    let mut out = BTreeMap::new();
    for (k, v) in raw {
        out.insert(zte_decode(&k).trim().to_string(), zte_decode(&v).trim().to_string());
    }
    out
}

fn get(v: &BTreeMap<String, String>, k: &str) -> String {
    v.get(k).cloned().unwrap_or_default()
}

fn inst_num(v: &BTreeMap<String, String>) -> usize {
    v.get("IF_INSTNUM").and_then(|x| x.parse().ok()).unwrap_or(0)
}

fn read_wifi(cl: &mut WebClient, out: &mut Vec<WifiNet>, clients: &mut Vec<WifiClient>) {
    for i in 0..8 {
        let band = if i < 4 { "2.4 ГГц" } else { "5 ГГц" };
        let page = if i < 4 { "net_wlanm_essid1_t.gch" } else { "net_wlanm_essid2_t.gch" };
        let mut net = WifiNet { band: band.into(), ..Default::default() };
        if let Ok(h) = cl.page(&format!("{}&IF_VIEWID={}", page, wlan_view(i))) {
            let v = vals(&h);
            net.essid = get(&v, "ESSID");
            net.enable = get(&v, "Enable") == "1";
        }
        let sec_page = if i < 4 { "net_wlanm_secrity1_t.gch" } else { "net_wlanm_secrity2_t.gch" };
        if let Ok(h) = cl.page(&format!("{}&IF_VIEWID={}", sec_page, wlan_view(i))) {
            let v = vals(&h);
            net.psk = get(&v, "KeyPassphrase");
        }
        out.push(net);
    }
    for (page, band) in [("net_wlanm_assoc1_t.gch", "2.4 ГГц"), ("net_wlanm_assoc2_t.gch", "5 ГГц")] {
        if let Ok(h) = cl.page(page) {
            let v = vals(&h);
            let mut k = 0usize;
            loop {
                let mac = get(&v, &format!("ADMACAddress{}", k));
                let rssi = get(&v, &format!("RSSI{}", k));
                if !v.contains_key(&format!("ADMACAddress{}", k)) {
                    break;
                }
                if !mac.is_empty() && mac != "00:00:00:00:00:00" {
                    clients.push(WifiClient { band: band.into(), mac, rssi });
                }
                k += 1;
                if k > 200 {
                    break;
                }
            }
        }
    }
}

/// Прочитать всё: сведения, подключения, настройки, таблицы.
pub fn load_web_data(cl: &mut WebClient) -> Result<WebData, String> {
    let mut d = WebData::default();
    if let Ok(h) = cl.page("status_dev_info_t.gch") {
        d.info = parse_info_pairs(&h);
        d.serial = d.info.iter().find(|(k, _)| k == "Серийный номер").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
        d.pon_sn = crate::setup::extract_pon_sn(&h).unwrap_or_default();
        if !d.pon_sn.is_empty() {
            if let Some(row) = d.info.iter_mut().find(|(k, _)| k == "PON Серийный номер") {
                row.1 = d.pon_sn.clone();
            } else {
                d.info.push(("PON Серийный номер".to_string(), d.pon_sn.clone()));
            }
        }
    }
    if let Ok(h) = cl.page("IPv46_status_wan2_if_t.gch") {
        d.wan = split_blocks(parse_info_pairs(&h), "Тип");
        for b in &d.wan {
            if let Some((_, v)) = b.iter().find(|(k, _)| k.eq_ignore_ascii_case("WAN MAC")) {
                if !v.trim().is_empty() {
                    d.mac = v.trim().to_string();
                    break;
                }
            }
        }
    }
    if let Ok(h) = cl.page("pon_status_lan_info_t.gch") {
        d.lan = split_blocks(parse_info_pairs(&h), "Ethernet-порт");
    }
    read_wifi(cl, &mut d.wifi, &mut d.clients);

    if let Ok(rules) = load_rules(cl) {
        d.rules = rules;
    }
    if let Ok(binds) = load_binds(cl) {
        d.binds = binds;
    }
    if let Ok(h) = cl.page("net_dhcp_dynamic_t.gch") {
        let v = vals(&h);
        for f in ["ServerEnable", "MinAddress", "MaxAddress", "LeaseTime", "DomainName", "DNSServer1", "DNSServer2", "BasicIPAddr", "SubMask"] {
            d.dhcp.push((f.into(), get(&v, f)));
        }
        // Список устройств в сети: MAC, имя (hostname), IP, порт или Wi-Fi сеть.
        let mut k = 0usize;
        loop {
            if !v.contains_key(&format!("MACAddr{}", k)) {
                break;
            }
            let mac = get(&v, &format!("MACAddr{}", k));
            if !mac.is_empty() {
                d.hosts.push(NetHost {
                    mac,
                    ip: get(&v, &format!("IPAddr{}", k)),
                    name: get(&v, &format!("HostName{}", k)),
                    port: get(&v, &format!("PhyPortName{}", k)),
                });
            }
            k += 1;
            if k > 200 {
                break;
            }
        }
    }
    if let Ok(h) = cl.page("app_dev_dns_t.gch") {
        let v = vals(&h);
        for f in ["DnsCMAPIEnabled", "DomainName", "SerIPAddress1"] {
            d.dns.push((f.into(), get(&v, f)));
        }
    }
    if let Ok(h) = cl.page("app_upnp_conf_t.gch") {
        let v = vals(&h);
        for f in ["EnableUPnPIGD", "ADPeriod", "TTL"] {
            d.upnp.push((f.into(), get(&v, f)));
        }
    }
    if let Ok(h) = cl.page("sec_firewall_conf_t.gch") {
        let v = vals(&h);
        for f in ["Level0", "AntiAttack0", "Ipv6SpiEnable0"] {
            d.firewall.push((f.into(), get(&v, f)));
        }
    }
    if let Ok(h) = cl.page("app_dmz_conf_t.gch") {
        let v = vals(&h);
        for f in ["Enable", "InternalHost", "WANCName", "WANCViewName", "MacEnable", "InternalMacHost"] {
            d.dmz.push((f.into(), get(&v, f)));
        }
        // Правила IPv6 DMZ: страница отдаёт список через IF_IPv6AddrNUM, а поля правил — с номером.
        let n = v.get("IF_IPv6AddrNUM").and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        for k in 0..n {
            let host = get(&v, &format!("IF_IPv6AddrInternalV6Host{}", k));
            let enable = get(&v, &format!("IF_IPv6AddrEnable{}", k));
            if !host.is_empty() || !enable.is_empty() {
                d.dmz6.push((format!("enable{}", k), enable));
                d.dmz6.push((format!("host{}", k), host));
            }
        }
    }
    if let Ok(h) = cl.page("manager_user_conf_t.gch") {
        let v = vals(&h);
        let mut k = 0usize;
        loop {
            let key = format!("Username{}", k);
            if !v.contains_key(&key) {
                break;
            }
            d.users.push(WebUser {
                index: k,
                user: get(&v, &key),
                kind: get(&v, &format!("Type{}", k)),
                level: get(&v, &format!("Right{}", k)),
                enable: get(&v, &format!("Enable{}", k)) == "1",
            });
            k += 1;
            if k > 32 {
                break;
            }
        }
    }
    if let Ok(h) = cl.page("manager_log_conf_t.gch") {
        let v = vals(&h);
        for f in ["LogEnable", "LogLevel", "ServiceEnable", "ServiceIp"] {
            d.log.push((f.into(), get(&v, f)));
        }
    }
    if let Ok(h) = cl.page("app_samba_cfg_t.gch") {
        let v = vals(&h);
        for f in ["EnableSmb", "AutoRun", "NetbiosName", "UserName"] {
            d.samba.push((f.into(), get(&v, f)));
        }
    }
    Ok(d)
}

/// Только список Wi-Fi сетей (имя, включена, пароль).
pub fn load_wifi_nets(cl: &mut WebClient) -> Result<Vec<WifiNet>, String> {
    let mut out = Vec::new();
    for i in 0..8 {
        let band = if i < 4 { "2.4 ГГц" } else { "5 ГГц" };
        let page = if i < 4 { "net_wlanm_essid1_t.gch" } else { "net_wlanm_essid2_t.gch" };
        let mut net = WifiNet { band: band.into(), ..Default::default() };
        let h = cl.page(&format!("{}&IF_VIEWID={}", page, wlan_view(i)))?;
        let v = vals(&h);
        net.essid = get(&v, "ESSID");
        net.enable = get(&v, "Enable") == "1";
        let sec_page = if i < 4 { "net_wlanm_secrity1_t.gch" } else { "net_wlanm_secrity2_t.gch" };
        if let Ok(sh) = cl.page(&format!("{}&IF_VIEWID={}", sec_page, wlan_view(i))) {
            let sv = vals(&sh);
            net.psk = get(&sv, "KeyPassphrase");
        }
        out.push(net);
    }
    Ok(out)
}

/// Изменить имя сети и пароль Wi-Fi (SSID номер 0..7).
pub fn wifi_save(cl: &mut WebClient, idx: usize, essid: &str, psk: &str) -> Result<String, String> {
    if idx >= 8 {
        return Err("Неверный номер Wi-Fi сети".into());
    }
    let essid = essid.trim().to_string();
    if essid.is_empty() {
        return Err("Имя сети не может быть пустым".into());
    }
    if essid.chars().count() > 32 {
        return Err("Имя сети — не больше 32 символов".into());
    }
    let psk = psk.trim().to_string();
    if psk.len() < 8 || psk.len() > 63 {
        return Err("Пароль Wi-Fi должен быть от 8 до 63 символов".into());
    }
    let view = wlan_view(idx);
    let essid_page = if idx < 4 { "net_wlanm_essid1_t.gch" } else { "net_wlanm_essid2_t.gch" };
    let cur = vals(&cl.page(&format!("{}&IF_VIEWID={}", essid_page, view))?);
    let en = if get(&cur, "Enable").is_empty() { "1".to_string() } else { get(&cur, "Enable") };
    let hid = if get(&cur, "ESSIDHideEnable").is_empty() { "0".to_string() } else { get(&cur, "ESSIDHideEnable") };
    let iso = if get(&cur, "VapIsolationEnable").is_empty() { "0".to_string() } else { get(&cur, "VapIsolationEnable") };
    let essid_fields = vec![
        ("IF_ACTION".to_string(), "apply".to_string()),
        ("IF_CONFIGTAG".to_string(), "Y".to_string()),
        ("IF_VIEWID".to_string(), view.clone()),
        ("Enable".to_string(), en),
        ("ESSID".to_string(), essid.clone()),
        ("ESSIDHideEnable".to_string(), hid),
        ("VapIsolationEnable".to_string(), iso),
        ("MaxUserNum".to_string(), "32".to_string()),
        ("Priority".to_string(), "0".to_string()),
    ];
    let resp = cl.post_form(essid_page, &essid_fields)?;
    check_resp(&resp)?;

    let sec_page = if idx < 4 { "net_wlanm_secrity1_t.gch" } else { "net_wlanm_secrity2_t.gch" };
    let cur_sec = vals(&cl.page(&format!("{}&IF_VIEWID={}", sec_page, view))?);
    let bt = get(&cur_sec, "BeaconType");
    let bt = if bt.is_empty() { "11i".to_string() } else { bt };
    let sec_fields = vec![
        ("IF_ACTION".to_string(), "apply".to_string()),
        ("IF_CONFIGTAG".to_string(), "Y".to_string()),
        ("IF_PSKTAG".to_string(), "Y".to_string()),
        ("IF_WEPKEYTAG".to_string(), "N".to_string()),
        ("IF_VIEWID".to_string(), view),
        ("BeaconType".to_string(), bt),
        ("WPAAuthMode".to_string(), "PSKAuthentication".to_string()),
        ("WPAEncryptType".to_string(), "AESEncryption".to_string()),
        ("11iAuthMode".to_string(), "PSKAuthentication".to_string()),
        ("11iEncryptType".to_string(), "AESEncryption".to_string()),
        ("KeyPassphrase".to_string(), psk),
        ("PreSharedKey".to_string(), String::new()),
        ("WPAGroupRekey".to_string(), "0".to_string()),
        ("WEPAuthMode".to_string(), "None".to_string()),
        ("WEPKeyIndex".to_string(), "1".to_string()),
        ("WEPEncryptionLevel".to_string(), "40-bit".to_string()),
        ("WPAEAPServerIp".to_string(), "0.0.0.0".to_string()),
        ("RadiusPort".to_string(), "0".to_string()),
        ("RadiusServerPort".to_string(), "0".to_string()),
        ("WPAEAPSecret".to_string(), String::new()),
        ("MasterAuthServerIP".to_string(), "0.0.0.0".to_string()),
        ("MasterAuthServerPort".to_string(), "1812".to_string()),
        ("MasterAuthServerSecret".to_string(), "12345678".to_string()),
        ("MasterAcctServerIP".to_string(), "0.0.0.0".to_string()),
        ("MasterAcctServerPort".to_string(), "1813".to_string()),
        ("MasterAcctServerSecret".to_string(), "12345678".to_string()),
        ("BackupAuthServerIP".to_string(), "0.0.0.0".to_string()),
        ("BackupAuthServerPort".to_string(), "1812".to_string()),
        ("BackupAuthServerSecret".to_string(), "12345678".to_string()),
        ("BackupAcctServerIP".to_string(), "0.0.0.0".to_string()),
        ("BackupAcctServerPort".to_string(), "1813".to_string()),
        ("BackupAcctServerSecret".to_string(), "12345678".to_string()),
        ("ReauthPeriod".to_string(), "3600".to_string()),
        ("PreAuth".to_string(), "0".to_string()),
        ("AuthServiceMode".to_string(), "0".to_string()),
    ];
    let resp = cl.post_form(sec_page, &sec_fields)?;
    check_resp(&resp)?;
    Ok(format!("Wi-Fi «{}» сохранено: имя и пароль применены", essid))
}

/// Включить или выключить Wi-Fi сеть (SSID номер 0..7).
pub fn wifi_set_enable(cl: &mut WebClient, idx: usize, enable: bool) -> Result<String, String> {
    if idx >= 8 {
        return Err("Неверный номер Wi-Fi сети".into());
    }
    let view = wlan_view(idx);
    let page = if idx < 4 { "net_wlanm_essid1_t.gch" } else { "net_wlanm_essid2_t.gch" };
    let cur = vals(&cl.page(&format!("{}&IF_VIEWID={}", page, view))?);
    let essid = get(&cur, "ESSID");
    let hid = if get(&cur, "ESSIDHideEnable").is_empty() { "0".to_string() } else { get(&cur, "ESSIDHideEnable") };
    let iso = if get(&cur, "VapIsolationEnable").is_empty() { "0".to_string() } else { get(&cur, "VapIsolationEnable") };
    let fields = vec![
        ("IF_ACTION".to_string(), "apply".to_string()),
        ("IF_CONFIGTAG".to_string(), "Y".to_string()),
        ("IF_VIEWID".to_string(), view),
        ("Enable".to_string(), if enable { "1".to_string() } else { "0".to_string() }),
        ("ESSID".to_string(), essid.clone()),
        ("ESSIDHideEnable".to_string(), hid),
        ("VapIsolationEnable".to_string(), iso),
        ("MaxUserNum".to_string(), "32".to_string()),
        ("Priority".to_string(), "0".to_string()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    Ok(format!("Wi-Fi «{}» {}", essid, if enable { "включена" } else { "выключена" }))
}

/// Только таблица проброса портов.
pub fn load_rules(cl: &mut WebClient) -> Result<Vec<PortRule>, String> {
    let h = cl.page("app_virtual_conf_t.gch")?;
    let v = vals(&h);
    let n = inst_num(&v);
    let mut out = Vec::new();
    for r in 0..n {
        out.push(PortRule {
            enable: get(&v, &format!("Enable{}", r)) == "1",
            name: get(&v, &format!("Name{}", r)),
            proto: get(&v, &format!("Protocol{}", r)),
            ext_min: get(&v, &format!("MinExtPort{}", r)),
            ext_max: get(&v, &format!("MaxExtPort{}", r)),
            int_min: get(&v, &format!("MinIntPort{}", r)),
            int_max: get(&v, &format!("MaxIntPort{}", r)),
            host: get(&v, &format!("InternalHost{}", r)),
        });
    }
    Ok(out)
}

/// Только таблица привязок MAC-IP.
pub fn load_binds(cl: &mut WebClient) -> Result<Vec<Bind>, String> {
    let h = cl.page("net_dhcp_static_t.gch")?;
    let v = vals(&h);
    let n = inst_num(&v);
    let mut out = Vec::new();
    for r in 0..n {
        out.push(Bind {
            ip: get(&v, &format!("IPAddr{}", r)),
            mac: get(&v, &format!("MACAddr{}", r)),
        });
    }
    Ok(out)
}

fn check_resp(resp: &BTreeMap<String, String>) -> Result<(), String> {
    match resp.get("IF_ERRORSTR").map(|s| zte_decode(s)) {
        Some(s) if s == "SUCC" => Ok(()),
        Some(other) if !other.is_empty() => Err(format!("Роутер отклонил: {}", other.trim())),
        _ => Err("Роутер не подтвердил действие (нет ответа SUCC)".into()),
    }
}

fn check_port(s: &str, what: &str) -> Result<String, String> {
    let t = s.trim();
    match t.parse::<u32>() {
        Ok(p) if (1..=65535).contains(&p) => Ok(p.to_string()),
        _ => Err(format!("{what}: нужен номер порта от 1 до 65535")),
    }
}

fn check_ipv4(s: &str) -> Result<String, String> {
    let t = s.trim();
    let parts: Vec<&str> = t.split('.').collect();
    if parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.parse::<u8>().is_ok()) {
        Ok(t.to_string())
    } else {
        Err("Адрес должен быть вида 192.168.1.23".into())
    }
}

fn check_mac(s: &str) -> Result<String, String> {
    let t = s.trim().to_lowercase();
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit())) {
        Ok(t)
    } else {
        Err("MAC-адрес должен быть вида 7c:83:34:b1:47:c2".into())
    }
}

fn normalize_rule(r: &PortRule) -> Result<PortRule, String> {
    let name = r.name.trim().to_string();
    if name.is_empty() {
        return Err("Укажи название правила".into());
    }
    if name.chars().count() > 32 {
        return Err("Название правила — не больше 32 символов".into());
    }
    let proto = match r.proto.trim() {
        "0" | "1" | "2" => r.proto.trim().to_string(),
        _ => "2".to_string(),
    };
    let ext_min = check_port(&r.ext_min, "Внешний порт (начало)")?;
    let ext_max_s = if r.ext_max.trim().is_empty() { ext_min.clone() } else { check_port(&r.ext_max, "Внешний порт (конец)")? };
    let int_min = if r.int_min.trim().is_empty() { ext_min.clone() } else { check_port(&r.int_min, "Внутренний порт (начало)")? };
    let int_max_s = if r.int_max.trim().is_empty() { int_min.clone() } else { check_port(&r.int_max, "Внутренний порт (конец)")? };
    if ext_min.parse::<u32>().unwrap_or(0) > ext_max_s.parse::<u32>().unwrap_or(0) {
        return Err("Начальный внешний порт больше конечного".into());
    }
    if int_min.parse::<u32>().unwrap_or(0) > int_max_s.parse::<u32>().unwrap_or(0) {
        return Err("Начальный внутренний порт больше конечного".into());
    }
    let host = check_ipv4(&r.host)?;
    Ok(PortRule {
        name,
        enable: r.enable,
        proto,
        ext_min,
        ext_max: ext_max_s,
        int_min,
        int_max: int_max_s,
        host,
    })
}

/// Добавить правило (index = None) или изменить существующее (index = Some).
pub fn port_save(cl: &mut WebClient, index: Option<usize>, rule: &PortRule) -> Result<String, String> {
    let r = normalize_rule(rule)?;
    let page = "app_virtual_conf_t.gch";
    let v = vals(&cl.page(page)?);
    let n = inst_num(&v);
    if index.is_none() && n >= 12 {
        return Err("Уже 12 правил — это предел роутера. Удали ненужное правило.".into());
    }
    let mut fields: Vec<(String, String)> = Vec::new();
    match index {
        Some(i) => {
            fields.push(("IF_ACTION".into(), "apply".into()));
            fields.push(("IF_INDEX".into(), i.to_string()));
        }
        None => {
            fields.push(("IF_ACTION".into(), "new".into()));
            fields.push(("IF_INDEX".into(), "-1".into()));
            fields.push(("ViewName".into(), format!("IGD.WD1.WCD1.WCIP1.FWPM{}", n + 1)));
        }
    }
    fields.push(("IF_INSTNUM".into(), n.to_string()));
    fields.push(("WANCViewName".into(), "IGD.WD1.WCD1.WCIP1".into()));
    fields.push(("WANCName".into(), "omci_ipv4_dhcp_1".into()));
    fields.push(("Enable".into(), if r.enable { "1".into() } else { "0".into() }));
    fields.push(("Name".into(), r.name));
    fields.push(("Protocol".into(), r.proto));
    fields.push(("MinRemoteHost".into(), "0.0.0.0".into()));
    fields.push(("MaxRemoteHost".into(), "0.0.0.0".into()));
    fields.push(("MinExtPort".into(), r.ext_min));
    fields.push(("MaxExtPort".into(), r.ext_max));
    fields.push(("MinIntPort".into(), r.int_min));
    fields.push(("MaxIntPort".into(), r.int_max));
    fields.push(("InternalHost".into(), r.host));
    fields.push(("InternalMacHost".into(), "00:00:00:00:00:00".into()));
    fields.push(("MacEnable".into(), "0".into()));
    fields.push(("Description".into(), String::new()));
    fields.push(("LeaseDuration".into(), "0".into()));
    fields.push(("PortMappCreator".into(), String::new()));
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    Ok(if index.is_some() { "Правило изменено".into() } else { "Правило добавлено".into() })
}

pub fn port_delete(cl: &mut WebClient, index: usize) -> Result<String, String> {
    let page = "app_virtual_conf_t.gch";
    let v = vals(&cl.page(page)?);
    let n = inst_num(&v);
    let fields = vec![
        ("IF_ACTION".to_string(), "delete".to_string()),
        ("IF_INDEX".to_string(), index.to_string()),
        ("IF_INSTNUM".to_string(), n.to_string()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    Ok("Правило удалено".into())
}

pub fn bind_add(cl: &mut WebClient, ip: &str, mac: &str) -> Result<String, String> {
    let ip = check_ipv4(ip)?;
    let mac = check_mac(mac)?;
    let page = "net_dhcp_static_t.gch";
    let v = vals(&cl.page(page)?);
    let n = inst_num(&v);
    let fields = vec![
        ("IF_ACTION".to_string(), "new".to_string()),
        ("IF_INDEX".to_string(), "-1".to_string()),
        ("IF_INSTNUM".to_string(), n.to_string()),
        ("ViewName".to_string(), format!("IGD.LD1.HostCfg.Bind{}", n + 1)),
        ("HostCfgViewName".to_string(), "IGD.LD1.HostCfg".to_string()),
        ("IPAddr".to_string(), ip),
        ("MACAddr".to_string(), mac),
    ];
    let resp = cl.post_form(page, &fields)?;
    if let Err(e) = check_resp(&resp) {
        if e.contains("превышают") || e.contains("допустимые") {
            return Err(format!("{} Похоже, достигнут предел числа привязок (10). Удали лишнюю и повтори.", e.trim_end_matches('.')));
        }
        return Err(e);
    }
    Ok("Привязка добавлена".into())
}

pub fn bind_delete(cl: &mut WebClient, index: usize) -> Result<String, String> {
    let page = "net_dhcp_static_t.gch";
    let v = vals(&cl.page(page)?);
    let n = inst_num(&v);
    let fields = vec![
        ("IF_ACTION".to_string(), "delete".to_string()),
        ("IF_INDEX".to_string(), index.to_string()),
        ("IF_INSTNUM".to_string(), n.to_string()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    Ok("Привязка удалена".into())
}

/// Разрешить доступ к telnet из локальной сети через «Безопасность → Контроль доступа».
/// Меняет только правило LAN: режим «Разрешить» (FilterTarget=1), включение и услугу TELNET.
pub fn first_select_option(html: &str, select_id: &str) -> Option<(String, String)> {
    let low = html.to_lowercase();
    let pat = format!("id=\"{}\"", select_id.to_lowercase());
    let mut pos = 0usize;
    while let Some(p) = low[pos..].find(&pat) {
        let at = pos + p;
        let Some(gt) = html[at..].find('>') else { break };
        let start = at + gt + 1;
        let Some(end_rel) = low[start..].find("</select>") else { break };
        let body = &html[start..start + end_rel];
        if let Some(op) = body.find("<option") {
            let tag_rest = &body[op..];
            let Some(tag_end) = tag_rest.find('>') else { return None };
            let tag = &tag_rest[..tag_end + 1];
            let value = attr_value(tag, "value").unwrap_or_default();
            let text_rest = &tag_rest[tag_end + 1..];
            let text_end = text_rest.find('<').unwrap_or(text_rest.len());
            let text = html_decode(text_rest[..text_end].trim());
            return Some((value.trim().to_string(), text));
        }
        pos = start;
    }
    None
}

/// Включить или выключить DMZ через веб. `ip` — адрес устройства (пустой — не менять).
/// При ошибке и при неверном результате настройки DMZ возвращаются как были.
pub fn dmz_save(cl: &mut WebClient, enable: bool, ip: &str) -> Result<String, String> {
    let page = "app_dmz_conf_t.gch";
    let html = cl.page(page)?;
    let v = vals(&html);
    let view = get(&v, "ViewName");
    let view = if view.is_empty() { "IGD.FWDMZ.FWDMZ1".to_string() } else { view };
    let (wan_view, wan_name) = if get(&v, "WANCViewName").is_empty() {
        first_select_option(&html, "Frm_WanName")
            .ok_or_else(|| "На странице DMZ не найдено WAN-соединение. DMZ не изменён.".to_string())?
    } else {
        (get(&v, "WANCViewName"), get(&v, "WANCName"))
    };
    let cur_host = get(&v, "InternalHost");
    let old_enable = get(&v, "Enable") == "1";
    let host = ip.trim();
    let host = if host.is_empty() { cur_host.clone() } else { host.to_string() };
    if enable && host.is_empty() {
        return Err("Укажи адрес устройства для DMZ".into());
    }
    let host = if host.is_empty() { "0.0.0.0".to_string() } else { host };
    let cur_mac_enable = if get(&v, "MacEnable").is_empty() { "0".to_string() } else { get(&v, "MacEnable") };
    let cur_mac = {
        let m = get(&v, "InternalMacHost");
        if m.is_empty() { "00:00:00:00:00:00".to_string() } else { m }
    };
    let dev_unique = if get(&v, "DevUniqueNum").is_empty() { "0".to_string() } else { get(&v, "DevUniqueNum") };
    let build = |enable: bool, host: &str| -> Vec<(String, String)> {
        vec![
            ("ViewName".to_string(), view.clone()),
            ("Enable".to_string(), if enable { "1".into() } else { "0".into() }),
            ("WANCViewName".to_string(), wan_view.clone()),
            ("WANCName".to_string(), wan_name.clone()),
            ("InternalHost".to_string(), host.to_string()),
            ("DevUniqueNum".to_string(), dev_unique.clone()),
            ("InternalMacHost".to_string(), cur_mac.clone()),
            ("MacEnable".to_string(), cur_mac_enable.clone()),
            ("IF_ACTION".to_string(), "apply".to_string()),
            ("IF_ACTIONv6".to_string(), String::new()),
            ("IF_IPv6AddrNUM".to_string(), "0".to_string()),
        ]
    };
    let check = |cl: &mut WebClient| -> Result<(), String> {
        let after = vals(&cl.page(page)?);
        let want_en = if enable { "1" } else { "0" };
        if get(&after, "Enable") != want_en {
            return Err(if enable {
                "Роутер не включил DMZ".to_string()
            } else {
                "Роутер не выключил DMZ".to_string()
            });
        }
        if enable && get(&after, "InternalHost") != host {
            return Err(format!("Роутер не сохранил адрес DMZ ({host})"));
        }
        Ok(())
    };
    let attempt = |cl: &mut WebClient| -> Result<(), String> {
        let resp = cl.post_form(page, &build(enable, &host))?;
        match resp.get("IF_ERRORSTR").map(|s| s.as_str()) {
            Some("SUCC") => {}
            Some(other) => {
                let mut msg = format!("Роутер отклонил настройку DMZ (ответ {other}).");
                if enable {
                    msg.push_str(" Возможно, не подходит адрес или WAN-соединение.");
                } else if cur_host == "0.0.0.0" || cur_host.is_empty() {
                    msg.push_str(" Похоже, выключенный DMZ с пустым адресом роутер не принимает.");
                }
                return Err(msg);
            }
            None => return Err("Роутер не подтвердил настройку DMZ (нет ответа SUCC).".into()),
        }
        check(cl)
    };
    match attempt(cl) {
        Ok(()) => {
            if enable {
                Ok(format!("DMZ включён: {}", host))
            } else {
                Ok("DMZ выключен".into())
            }
        }
        Err(e) => {
            // Если роутер ничего не изменил, откат не нужен.
            let old_state_matches = |after: &BTreeMap<String, String>| -> bool {
                get(after, "Enable") == if old_enable { "1" } else { "0" }
                    && (cur_host.is_empty() || get(after, "InternalHost") == cur_host)
            };
            let now_state = cl.page(page).map(|h| vals(&h)).unwrap_or_default();
            if old_state_matches(&now_state) {
                return Err(format!("{e} Настройки DMZ не изменены."));
            }
            // Откат: вернуть прежние значения DMZ.
            let rb = cl.post_form(page, &build(old_enable, &cur_host));
            let rb_ok = match rb {
                Ok(ref r) => r.get("IF_ERRORSTR").map(|s| s.as_str()) == Some("SUCC"),
                Err(_) => false,
            };
            let after_rb = cl.page(page).map(|h| vals(&h)).unwrap_or_default();
            let restored = rb_ok && old_state_matches(&after_rb);
            if restored {
                Err(format!("{e} Прежние настройки DMZ возвращены."))
            } else {
                Err(format!("{e} Не удалось вернуть прежние настройки DMZ. Проверь страницу DMZ."))
            }
        }
    }
}

/// Уровень брандмауэра и защита от атак через веб.
pub fn firewall_save(cl: &mut WebClient, level: &str, anti_attack: bool) -> Result<String, String> {
    let page = "sec_firewall_conf_t.gch";
    let html = cl.page(page)?;
    let v = vals(&html);
    let cur = vals(&cl.page(page)?);
    let fields = vec![
        ("OBJNAME0".to_string(), if get(&v, "OBJNAME0").is_empty() { "OBJ_FWLEVEL_ID".into() } else { get(&v, "OBJNAME0") }),
        ("IF_ACTION".to_string(), "apply".to_string()),
        ("IACTION".to_string(), String::new()),
        ("IMNAME".to_string(), String::new()),
        ("IDENTITY".to_string(), String::new()),
        ("Level".to_string(), String::new()),
        ("AntiAttack".to_string(), String::new()),
        ("Ipv6SpiEnable".to_string(), String::new()),
        ("LISTFLAG".to_string(), if get(&v, "LISTFLAG").is_empty() { "0".into() } else { get(&v, "LISTFLAG") }),
        ("INSTNUM".to_string(), if get(&v, "INSTNUM").is_empty() { "1".into() } else { get(&v, "INSTNUM") }),
        ("IACTION0".to_string(), "apply".to_string()),
        ("IMNAME0".to_string(), if get(&v, "IMNAME0").is_empty() { "OBJ_FWLEVEL_ID".into() } else { get(&v, "IMNAME0") }),
        ("IDENTITY0".to_string(), get(&v, "IDENTITY0")),
        ("Level0".to_string(), level.to_string()),
        ("AntiAttack0".to_string(), if anti_attack { "1".into() } else { "0".into() }),
        ("Ipv6SpiEnable0".to_string(), if get(&cur, "Ipv6SpiEnable0").is_empty() { "1".into() } else { get(&cur, "Ipv6SpiEnable0") }),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    let after = vals(&cl.page(page)?);
    if get(&after, "Level0") != level {
        return Err("Роутер не применил уровень брандмауэра".into());
    }
    Ok(format!("Брандмауэр: уровень {}, защита от атак {}", level, if anti_attack { "включена" } else { "выключена" }))
}

/// Включить или выключить UPnP через веб.
pub fn upnp_save(cl: &mut WebClient, enable: bool) -> Result<String, String> {
    let page = "app_upnp_conf_t.gch";
    let v = vals(&cl.page(page)?);
    let fields = vec![
        ("EnableUPnPIGD".to_string(), if enable { "1".into() } else { "0".into() }),
        ("WanName".to_string(), get(&v, "WanName")),
        ("Wanv6Name".to_string(), get(&v, "Wanv6Name")),
        ("LanName".to_string(), if get(&v, "LanName").is_empty() { "IGD.LD1".into() } else { get(&v, "LanName") }),
        ("ADPeriod".to_string(), if get(&v, "ADPeriod").is_empty() { "30".into() } else { get(&v, "ADPeriod") }),
        ("TTL".to_string(), if get(&v, "TTL").is_empty() { "4".into() } else { get(&v, "TTL") }),
        ("IF_ACTION".to_string(), "apply".to_string()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    let after = vals(&cl.page(page)?);
    let want = if enable { "1" } else { "0" };
    if get(&after, "EnableUPnPIGD") != want {
        return Err("Роутер не применил UPnP".into());
    }
    Ok(format!("UPnP {}", if enable { "включён" } else { "выключен" }))
}

/// Проверить связь (ping) через веб-интерфейс.
pub fn ping_web(cl: &mut WebClient, host: &str) -> Result<String, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("Укажи адрес для проверки".into());
    }
    let page = "manager_dev_ping_t.gch";
    let fields = vec![
        ("Host".to_string(), host.to_string()),
        ("Interface".to_string(), String::new()),
        ("IF_ACTION".to_string(), "new".to_string()),
        ("IF_IDLE".to_string(), "submit".to_string()),
        ("IF_TIME".to_string(), "NULL".to_string()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    for i in 0..15 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let html = cl.page(page)?;
        let v = vals(&html);
        let out = textarea_value(&html);
        if !out.trim().is_empty() {
            return Ok(out);
        }
        let left = get(&v, "IF_TIME");
        if left == "0" || i == 14 {
            break;
        }
    }
    Err("Роутер не вернул результат ping. Подожди и повтори.".into())
}

/// Трассировка маршрута (traceroute) через веб-интерфейс.
pub fn trace_web(cl: &mut WebClient, host: &str) -> Result<String, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("Укажи адрес для трассировки".into());
    }
    let page = "manager_trace_route_t.gch";
    let fields = vec![
        ("Host".to_string(), host.to_string()),
        ("Interface".to_string(), String::new()),
        ("Timeout".to_string(), "5000".to_string()),
        ("MaxHopCount".to_string(), "30".to_string()),
        ("Protocol".to_string(), "ICMP".to_string()),
        ("Control".to_string(), "0".to_string()),
        ("IF_ACTION".to_string(), "start".to_string()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    for i in 0..20 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let html = cl.page(page)?;
        let v = vals(&html);
        let out = textarea_value(&html);
        if !out.trim().is_empty() && get(&v, "Flag") == "0" {
            return Ok(out);
        }
        if i == 19 {
            break;
        }
    }
    let html = cl.page(page)?;
    let out = textarea_value(&html);
    if !out.trim().is_empty() {
        return Ok(out);
    }
    Err("Роутер не вернул результат traceroute".into())
}

/// Сканирование Wi-Fi вокруг через веб.
pub fn wifi_scan_web(cl: &mut WebClient) -> Result<Vec<WifiScanNet>, String> {
    let page = "net_wlan_scan1_t.gch";
    let fields = vec![
        ("IF_ACTION".to_string(), "apply".to_string()),
        ("IF_MGetFlag".to_string(), "0".to_string()),
        ("SCAN_TIME".to_string(), "NULL".to_string()),
    ];
    let _ = cl.post_form(page, &fields)?;
    std::thread::sleep(std::time::Duration::from_secs(2));
    let mut out = Vec::new();
    for _ in 0..20 {
        let resp = cl.post_form(page, &[("IF_ACTION".to_string(), String::new()), ("IF_MGetFlag".to_string(), "1".to_string())])?;
        let n = resp.get("IF_INSTNUM").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        if n > 0 {
            for k in 0..n {
                let g = |f: &str| resp.get(&format!("{}{}", f, k)).cloned().unwrap_or_default();
                let essid = g("Essid");
                if essid.is_empty() {
                    continue;
                }
                out.push(WifiScanNet {
                    essid,
                    mac: g("MacAddr"),
                    channel: g("Channel"),
                    signal: g("Signal"),
                    auth: g("AuthMode"),
                });
            }
            if !out.is_empty() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    if out.is_empty() {
        return Err("Роутер не нашёл Wi-Fi сети рядом. Повтори сканирование.".into());
    }
    Ok(out)
}

/// Включить или выключить учётную запись веб-интерфейса через веб.
pub fn user_enable_web(cl: &mut WebClient, index: usize, enable: bool) -> Result<String, String> {
    let page = "manager_user_conf_t.gch";
    let cur = vals(&cl.page(page)?);
    let uname = get(&cur, &format!("Username{}", index));
    if uname.is_empty() {
        return Err("Учётная запись не найдена".into());
    }
    let fields = vec![
        ("IF_ACTION".to_string(), "edit".to_string()),
        ("IF_INDEX".to_string(), (index + 1).to_string()),
        ("Type".to_string(), get(&cur, &format!("Type{}", index))),
        ("Enable".to_string(), if enable { "1".into() } else { "0".into() }),
        ("Username".to_string(), uname.clone()),
        ("Password".to_string(), get(&cur, &format!("Password{}", index))),
        ("Right".to_string(), get(&cur, &format!("Right{}", index))),
        ("IF_USERNAMEMODIFY".to_string(), "0".to_string()),
        ("IF_OLDUSERNAME".to_string(), uname.clone()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    let after = vals(&cl.page(page)?);
    let want = if enable { "1" } else { "0" };
    if get(&after, &format!("Enable{}", index)) != want {
        return Err("Роутер не изменил состояние учётной записи".into());
    }
    Ok(format!("Учётная запись «{}» {}", uname, if enable { "включена" } else { "выключена" }))
}

/// Включить или выключить Samba-сервер через веб.
pub fn samba_enable_web(cl: &mut WebClient, enable: bool) -> Result<String, String> {
    let page = "app_samba_cfg_t.gch";
    let cur = vals(&cl.page(page)?);
    let fields = vec![
        ("IF_ACTION".to_string(), "apply".to_string()),
        ("NetbiosName".to_string(), if get(&cur, "NetbiosName").is_empty() { "smbshare".into() } else { get(&cur, "NetbiosName") }),
        ("EnableSmb".to_string(), if enable { "1".into() } else { "0".into() }),
        ("AutoRun".to_string(), get(&cur, "AutoRun")),
        ("UserName".to_string(), get(&cur, "UserName")),
        ("AuthType".to_string(), get(&cur, "AuthType")),
        ("PassWord".to_string(), String::new()),
    ];
    let resp = cl.post_form(page, &fields)?;
    check_resp(&resp)?;
    let after = vals(&cl.page(page)?);
    let want = if enable { "1" } else { "0" };
    if get(&after, "EnableSmb") != want {
        return Err("Роутер не применил настройку Samba".into());
    }
    Ok(format!("Samba {}", if enable { "включена" } else { "выключена" }))
}

fn textarea_value(html: &str) -> String {
    let low = html.to_lowercase();
    if let Some(p) = low.find("<textarea") {
        if let Some(gt) = html[p..].find('>') {
            let start = p + gt + 1;
            if let Some(end_rel) = low[start..].find("</textarea>") {
                return html_decode(&html[start..start + end_rel]).trim().to_string();
            }
        }
    }
    String::new()
}

pub fn enable_telnet_web(cl: &mut WebClient) -> Result<String, String> {
    const PAGE: &str = "sec_sc_t.gch";
    const SC_PARA: [&str; 12] = [
        "ViewName", "Enable", "INCViewName", "INCName", "MinSrcIp", "MinSrcMask", "MaxSrcIp",
        "FilterTarget", "Servise", "IPMode", "Prefix", "PrefixLen",
    ];
    let h = cl.page(PAGE)?;
    let v = vals(&h);
    let n = inst_num(&v);
    let is_lan = |i: usize| get(&v, &format!("INCViewName{}", i)).eq_ignore_ascii_case("IGD.LD1");
    let serv = |i: usize| get(&v, &format!("Servise{}", i)).parse::<u32>().unwrap_or(0);
    // Сначала правила LAN, где уже отмечен TELNET (бит 8).
    let mut targets: Vec<usize> = (0..n).filter(|i| is_lan(*i) && serv(*i) & 8 != 0).collect();
    if targets.is_empty() {
        let lan: Vec<usize> = (0..n).filter(|i| is_lan(*i)).collect();
        if lan.len() == 1 {
            targets = lan;
        } else if lan.is_empty() {
            return Err("В разделе «Контроль доступа» не найдено ни одного правила для LAN. Включи telnet в веб-интерфейсе вручную.".into());
        } else {
            return Err("В разделе «Контроль доступа» несколько правил для LAN без услуги TELNET. Включи telnet в веб-интерфейсе вручную.".into());
        }
    }
    let mut changed = false;
    for i in targets.iter().copied() {
        let row = |k: &str| get(&v, &format!("{}{}", k, i));
        let en = row("Enable") == "1";
        let ft = row("FilterTarget");
        let s = serv(i);
        if en && ft == "1" && s & 8 != 0 {
            continue;
        }
        let mut fields: Vec<(String, String)> = Vec::new();
        for k in [
            "IF_ACTION", "IF_ERRORSTR", "IF_ERRORPARAM", "IF_ERRORTYPE", "ViewName", "Enable",
            "INCViewName", "INCName", "MinSrcIp", "MinSrcMask", "MaxSrcIp", "FilterTarget",
            "Servise", "IPMode", "Prefix", "PrefixLen", "IF_INDEX", "IF_IPMode", "IF_INSTNUM",
        ] {
            fields.push((k.to_string(), String::new()));
        }
        for j in 0..n {
            for k in SC_PARA {
                let key = format!("{}{}", k, j);
                fields.push((key.clone(), get(&v, &key)));
            }
        }
        let set = |fields: &mut Vec<(String, String)>, k: &str, val: &str| {
            for f in fields.iter_mut() {
                if f.0 == k {
                    f.1 = val.to_string();
                    return;
                }
            }
            fields.push((k.to_string(), val.to_string()));
        };
        for k in SC_PARA {
            let val = match k {
                "Enable" => "1".to_string(),
                "FilterTarget" => "1".to_string(),
                "Servise" => (s | 8).to_string(),
                _ => row(k),
            };
            set(&mut fields, k, &val);
        }
        set(&mut fields, "IF_ACTION", "apply");
        set(&mut fields, "IF_INDEX", &i.to_string());
        set(&mut fields, "IF_IPMode", &get(&v, "IF_IPMode"));
        set(&mut fields, "IF_INSTNUM", &n.to_string());
        let resp = cl.post_form(PAGE, &fields)?;
        check_resp(&resp)?;
        changed = true;
    }
    // Проверить, что роутер применил изменение.
    let h2 = cl.page(PAGE)?;
    let v2 = vals(&h2);
    for i in targets.iter().copied() {
        let en = get(&v2, &format!("Enable{}", i)) == "1";
        let ft = get(&v2, &format!("FilterTarget{}", i));
        let s: u32 = get(&v2, &format!("Servise{}", i)).parse().unwrap_or(0);
        if !en || ft != "1" || s & 8 == 0 {
            return Err("Роутер не применил изменение в разделе «Контроль доступа». Включи telnet в веб-интерфейсе вручную.".into());
        }
    }
    if changed {
        Ok("Telnet включён: в разделе «Контроль доступа» правило LAN переключено на «Разрешить».".into())
    } else {
        Ok("Telnet уже разрешён: в разделе «Контроль доступа» правило LAN стоит на «Разрешить».".into())
    }
}
