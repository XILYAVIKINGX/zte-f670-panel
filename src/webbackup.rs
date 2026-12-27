// Резервная копия и восстановление настроек через веб (когда telnet закрыт).
// Копия — простой текстовый файл: строки «ключ<TAB>значение».

use std::collections::BTreeMap;

use crate::web::{parse_transfer_values, wlan_view, zte_decode, WebClient};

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

/// Снять резервную копию настроек через веб. Возвращает строки ключ-значение.
pub fn backup_lines(cl: &mut WebClient) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    out.push(("meta.host".into(), cl.settings.host.clone()));
    out.push(("meta.taken".into(), chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()));

    // Wi-Fi: 8 SSID.
    for i in 0..8 {
        let page = if i < 4 { "net_wlanm_essid1_t.gch" } else { "net_wlanm_essid2_t.gch" };
        let html = cl.page(&format!("{}&IF_VIEWID={}", page, wlan_view(i)))?;
        let v = vals(&html);
        out.push((format!("wifi.enable.{}", i), get(&v, "Enable")));
        out.push((format!("wifi.essid.{}", i), get(&v, "ESSID")));
        out.push((format!("wifi.hidden.{}", i), get(&v, "ESSIDHideEnable")));
        out.push((format!("wifi.isolate.{}", i), get(&v, "VapIsolationEnable")));

        let sec_page = if i < 4 { "net_wlanm_secrity1_t.gch" } else { "net_wlanm_secrity2_t.gch" };
        if let Ok(sh) = cl.page(&format!("{}&IF_VIEWID={}", sec_page, wlan_view(i))) {
            let sv = vals(&sh);
            for f in [
                "BeaconType", "WPAAuthMode", "WPAEncryptType", "11iAuthMode", "11iEncryptType",
                "KeyPassphrase", "PreSharedKey", "WPAGroupRekey", "WEPAuthMode", "WEPKeyIndex",
                "WEPEncryptionLevel",
            ] {
                out.push((format!("wifi.sec.{}.{}", i, f), get(&sv, f)));
            }
        }
    }

    // Радио 2.4 и 5 ГГц.
    for (i, page) in ["net_wlanm_conf1_t.gch", "net_wlanm_conf2_t.gch"].iter().enumerate() {
        if let Ok(h) = cl.page(page) {
            let v = vals(&h);
            for f in [
                "RadioStatus", "Channel", "AutoChannelEnabled", "TxPower", "11nMode", "11acMode",
                "BandWidth", "CountryCode", "BeaconInterval", "DTIM",
            ] {
                if let Some(x) = v.get(f) {
                    out.push((format!("radio.{}.{}", i, f), x.clone()));
                }
            }
        }
    }

    // Проброс портов.
    if let Ok(h) = cl.page("app_virtual_conf_t.gch") {
        let v = vals(&h);
        let n = inst_num(&v);
        for r in 0..n {
            for f in [
                "Enable", "Name", "Protocol", "MinExtPort", "MaxExtPort", "MinIntPort", "MaxIntPort",
                "InternalHost",
            ] {
                out.push((format!("fwpm.{}.{}", r, f), get(&v, &format!("{}{}", f, r))));
            }
        }
    }

    // Привязки DHCP.
    if let Ok(h) = cl.page("net_dhcp_static_t.gch") {
        let v = vals(&h);
        let n = inst_num(&v);
        for r in 0..n {
            out.push((format!("bind.{}.ip", r), get(&v, &format!("IPAddr{}", r))));
            out.push((format!("bind.{}.mac", r), get(&v, &format!("MACAddr{}", r))));
        }
    }

    // DMZ.
    if let Ok(h) = cl.page("app_dmz_conf_t.gch") {
        let v = vals(&h);
        for f in ["Enable", "InternalHost", "WANCName", "MacEnable", "InternalMacHost"] {
            out.push((format!("dmz.{}", f), get(&v, f)));
        }
    }

    // UPnP.
    if let Ok(h) = cl.page("app_upnp_conf_t.gch") {
        let v = vals(&h);
        for f in ["EnableUPnPIGD", "ADPeriod", "TTL"] {
            out.push((format!("upnp.{}", f), get(&v, f)));
        }
    }

    // DNS.
    if let Ok(h) = cl.page("app_dev_dns_t.gch") {
        let v = vals(&h);
        for f in [
            "DnsCMAPIEnabled", "DomainName", "SerIPAddress1", "SerIPAddress2", "SerIPAddress3",
            "SerIPAddress4", "SerIPAddress5",
        ] {
            out.push((format!("dns.{}", f), get(&v, f)));
        }
    }

    // Брандмауэр.
    if let Ok(h) = cl.page("sec_firewall_conf_t.gch") {
        let v = vals(&h);
        for f in ["Level0", "AntiAttack0", "Ipv6SpiEnable0"] {
            out.push((format!("firewall.{}", f), get(&v, f)));
        }
    }

    // LAN/DHCP.
    if let Ok(h) = cl.page("net_dhcp_dynamic_t.gch") {
        let v = vals(&h);
        for f in [
            "ServerEnable", "MinAddress", "MaxAddress", "LeaseTime", "DomainName", "DNSServer1",
            "DNSServer2", "BasicIPAddr", "SubMask",
        ] {
            out.push((format!("dhcp.{}", f), get(&v, f)));
        }
    }

    Ok(out)
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&amp;", "&")
}

/// Сохранить резервную копию в файл .bin в родном формате роутера
/// (зашифрован, как файл резервной копии из веб-интерфейса роутера).
pub fn save_backup_file(lines: &[(String, String)], path: &std::path::Path) -> Result<(), String> {
    let mut xml = String::from("<DB>\n<Tbl name=\"WebBackup\" RowCount=\"1\">\n<Row No=\"0\">\n");
    for (k, v) in lines {
        xml.push_str(&format!("<DM name=\"{}\" val=\"{}\"/>\n", xml_escape(k), xml_escape(v)));
    }
    xml.push_str("</Row>\n</Tbl>\n</DB>\n");
    let bin = crate::cfgfile::encrypt_web_backup(&xml);
    std::fs::write(path, bin).map_err(|e| format!("Запись {}: {}", path.display(), e))
}

/// Загрузить резервную копию из файла (.bin в родном формате, а также старые .txt).
pub fn load_backup_file(path: &std::path::Path) -> Result<Vec<(String, String)>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Чтение {}: {}", path.display(), e))?;
    if bytes.starts_with(&[4, 3, 2, 1]) {
        let xml = crate::cfgfile::decrypt_web_backup(&bytes)?;
        let mut out = Vec::new();
        let mut pos = 0usize;
        while let Some(p) = xml[pos..].find("<DM name=\"") {
            let start = pos + p + 10;
            let rest = &xml[start..];
            let Some(q) = rest.find('"') else { break };
            let name = xml_unescape(&rest[..q]);
            let after = &rest[q..];
            let val = match after.find("val=\"") {
                Some(v) => {
                    let vr = &after[v + 5..];
                    match vr.find('"') {
                        Some(e) => xml_unescape(&vr[..e]),
                        None => String::new(),
                    }
                }
                None => String::new(),
            };
            out.push((name, val));
            pos = start + q;
        }
        if out.is_empty() {
            return Err("В файле копии не найдено настроек.".into());
        }
        return Ok(out);
    }
    let text = String::from_utf8(bytes).map_err(|e| format!("Файл копии не подходит: {e}"))?;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once('\t') {
            out.push((k.to_string(), v.to_string()));
        }
    }
    Ok(out)
}

/// Проверить значения резервной копии перед восстановлением через веб.
pub fn validate_backup(lines: &[(String, String)]) -> Result<(), String> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in lines {
        map.insert(k.clone(), v.clone());
    }
    let get = |k: &str| -> String { map.get(k).cloned().unwrap_or_default() };
    let has = |k: &str| -> bool { map.contains_key(k) };

    // Проброс портов.
    let mut r = 0usize;
    while has(&format!("fwpm.{}.Name", r)) {
        let name = get(&format!("fwpm.{}.Name", r)).trim().to_string();
        if !name.is_empty() {
            let ext_min = crate::validate::port(&get(&format!("fwpm.{}.MinExtPort", r)))
                .map_err(|e| format!("Копия, правило «{name}», внешний порт: {e}"))?;
            let ext_max = crate::validate::port(&get(&format!("fwpm.{}.MaxExtPort", r)))
                .map_err(|e| format!("Копия, правило «{name}», внешний порт: {e}"))?;
            let int_min = crate::validate::port(&get(&format!("fwpm.{}.MinIntPort", r)))
                .map_err(|e| format!("Копия, правило «{name}», внутренний порт: {e}"))?;
            let int_max = crate::validate::port(&get(&format!("fwpm.{}.MaxIntPort", r)))
                .map_err(|e| format!("Копия, правило «{name}», внутренний порт: {e}"))?;
            if ext_min > ext_max {
                return Err(format!("Копия, правило «{name}»: начало внешних портов больше конца"));
            }
            if int_min > int_max {
                return Err(format!("Копия, правило «{name}»: начало внутренних портов больше конца"));
            }
            crate::validate::ipv4(&get(&format!("fwpm.{}.InternalHost", r)))
                .map_err(|e| format!("Копия, правило «{name}», внутренний адрес: {e}"))?;
        }
        r += 1;
    }

    // Привязки MAC-IP.
    let mut r = 0usize;
    while has(&format!("bind.{}.ip", r)) || has(&format!("bind.{}.mac", r)) {
        let ip = get(&format!("bind.{}.ip", r));
        let mac = get(&format!("bind.{}.mac", r));
        if !ip.trim().is_empty() || !mac.trim().is_empty() {
            crate::validate::ipv4(&ip).map_err(|e| format!("Копия, привязка №{}: {e}", r + 1))?;
            crate::validate::mac(&mac).map_err(|e| format!("Копия, привязка №{}: {e}", r + 1))?;
        }
        r += 1;
    }

    // DMZ.
    if has("dmz.InternalHost") {
        let ip = get("dmz.InternalHost");
        if !ip.trim().is_empty() {
            crate::validate::ipv4(&ip).map_err(|e| format!("Копия, DMZ: {e}"))?;
        }
    }

    // LAN/DHCP.
    let min_s = get("dhcp.MinAddress");
    let max_s = get("dhcp.MaxAddress");
    if !min_s.trim().is_empty() || !max_s.trim().is_empty() {
        crate::validate::ipv4(&min_s).map_err(|e| format!("Копия, начало пула DHCP: {e}"))?;
        crate::validate::ipv4(&max_s).map_err(|e| format!("Копия, конец пула DHCP: {e}"))?;
        let to_u = |s: &str| -> u32 {
            let mut v = 0u32;
            for p in s.trim().split('.') {
                v = (v << 8) | p.parse::<u32>().unwrap_or(0);
            }
            v
        };
        let min = to_u(&min_s);
        let max = to_u(&max_s);
        if min > max {
            return Err(format!("Копия: начало пула DHCP ({min_s}) больше конца ({max_s})"));
        }
        if (min & 0xffff_ff00) != (max & 0xffff_ff00) {
            return Err("Копия: начало и конец пула DHCP должны быть в одной сети".into());
        }
        let base = get("dhcp.BasicIPAddr");
        if !base.trim().is_empty() {
            let b = to_u(&base);
            if (min & 0xffff_ff00) != (b & 0xffff_ff00) {
                return Err(format!("Копия: пул DHCP не в той же сети, что адрес роутера ({base})"));
            }
        }
    }
    for k in ["dhcp.DNSServer1", "dhcp.DNSServer2", "dns.SerIPAddress1", "dns.SerIPAddress2", "dns.SerIPAddress3", "dns.SerIPAddress4", "dns.SerIPAddress5"] {
        let v = get(k);
        if !v.trim().is_empty() {
            crate::validate::ipv4(&v).map_err(|e| format!("Копия, {k}: {e}"))?;
        }
    }
    if has("dhcp.LeaseTime") {
        let v = get("dhcp.LeaseTime");
        let n = v.trim().parse::<u64>().map_err(|_| format!("Копия, время аренды DHCP: «{v}» — не число"))?;
        if n == 0 {
            return Err("Копия: время аренды DHCP должно быть больше нуля".into());
        }
    }
    Ok(())
}

fn section_of(key: &str) -> &'static str {
    match key.split('.').next().unwrap_or("") {
        "wifi" => {
            if key.starts_with("wifi.sec.") {
                "Wi-Fi: пароли и защита"
            } else {
                "Wi-Fi: сети"
            }
        }
        "radio" => "Радио Wi-Fi",
        "fwpm" => "Проброс портов",
        "bind" => "Привязки MAC-IP",
        "dmz" => "DMZ",
        "upnp" => "UPnP",
        "dns" => "DNS",
        "firewall" => "Брандмауэр",
        "dhcp" => "LAN и DHCP",
        _ => "Прочее",
    }
}

fn num1(i: &str) -> String {
    i.parse::<usize>()
        .map(|n| (n + 1).to_string())
        .unwrap_or_else(|_| i.to_string())
}

fn on_off(v: &str) -> Option<&'static str> {
    match v {
        "1" => Some("включено"),
        "0" => Some("выключено"),
        _ => None,
    }
}

/// Значение настройки понятными словами.
fn plain_value(key: &str, v: &str) -> String {
    if v.is_empty() {
        return "пусто".to_string();
    }
    let field = key.rsplit('.').next().unwrap_or("");
    match field {
        "Enable"
        | "ESSIDHideEnable"
        | "VapIsolationEnable"
        | "RadioStatus"
        | "AutoChannelEnabled"
        | "11nMode"
        | "11acMode"
        | "EnableUPnPIGD"
        | "DnsCMAPIEnabled"
        | "AntiAttack0"
        | "Ipv6SpiEnable0"
        | "MacEnable"
        | "ServerEnable" => {
            if let Some(t) = on_off(v) {
                return t.to_string();
            }
        }
        "BeaconType" => match v {
            "11i" => return "WPA2".into(),
            "11g" => return "WPA".into(),
            "Basic" => return "без пароля".into(),
            _ => {}
        },
        "WPAAuthMode" | "11iAuthMode" => match v {
            "PSKAuthentication" => return "по паролю".into(),
            "EAPAuthentication" => return "по логину и паролю".into(),
            "None" => return "без проверки".into(),
            _ => {}
        },
        "WPAEncryptType" | "11iEncryptType" => match v {
            "AESEncryption" => return "AES".into(),
            "TKIPEncryption" => return "TKIP".into(),
            _ => {}
        },
        "Protocol" if key.starts_with("fwpm.") => return crate::webtables::proto_label(v).into(),
        _ => {}
    }
    v.to_string()
}

/// Одна строка предпросмотра простыми словами: что поменяется и как.
fn describe_change(key: &str, old: &str, new: &str, lines_map: &BTreeMap<&str, &str>) -> String {
    let parts: Vec<&str> = key.split('.').collect();
    let pair = format!("{} → {}", plain_value(key, old), plain_value(key, new));
    match parts.as_slice() {
        ["wifi", "enable", i] => format!("Wi-Fi сеть {}: {}", num1(i), pair),
        ["wifi", "essid", i] => format!("Wi-Fi сеть {}, имя сети: {}", num1(i), pair),
        ["wifi", "hidden", i] => format!("Wi-Fi сеть {}, скрывать имя: {}", num1(i), pair),
        ["wifi", "isolate", i] => format!("Wi-Fi сеть {}, запрет связи между устройствами: {}", num1(i), pair),
        ["wifi", "sec", i, f] => {
            let what = match *f {
                "KeyPassphrase" => "пароль",
                "PreSharedKey" => "ключ WPA",
                "BeaconType" => "тип защиты",
                "WPAAuthMode" => "проверка пароля (WPA)",
                "WPAEncryptType" => "шифрование (WPA)",
                "11iAuthMode" => "проверка пароля (WPA2)",
                "11iEncryptType" => "шифрование (WPA2)",
                "WPAGroupRekey" => "смена ключа, секунд",
                "WEPAuthMode" => "режим WEP",
                "WEPKeyIndex" => "номер ключа WEP",
                "WEPEncryptionLevel" => "длина ключа WEP",
                other => other,
            };
            format!("Wi-Fi сеть {}, {}: {}", num1(i), what, pair)
        }
        ["radio", i, f] => {
            let band = if *i == "0" { "2.4 ГГц" } else { "5 ГГц" };
            match *f {
                "RadioStatus" => format!("Wi-Fi {band}: {pair}"),
                "Channel" => format!("Wi-Fi {band}, канал: {pair}"),
                "AutoChannelEnabled" => format!("Wi-Fi {band}, автовыбор канала: {pair}"),
                "TxPower" => format!("Wi-Fi {band}, мощность сигнала: {pair}"),
                "11nMode" => format!("Wi-Fi {band}, режим 802.11n: {pair}"),
                "11acMode" => format!("Wi-Fi {band}, режим 802.11ac: {pair}"),
                "BandWidth" => format!("Wi-Fi {band}, ширина канала: {pair}"),
                "CountryCode" => format!("Wi-Fi {band}, страна: {pair}"),
                "BeaconInterval" => format!("Wi-Fi {band}, интервал маяка: {pair}"),
                "DTIM" => format!("Wi-Fi {band}, DTIM: {pair}"),
                other => format!("Wi-Fi {band}, {other}: {pair}"),
            }
        }
        ["fwpm", r, f] => {
            let name = lines_map
                .get(format!("fwpm.{r}.Name").as_str())
                .map(|s| s.to_string())
                .unwrap_or_default();
            let rule = if name.trim().is_empty() {
                format!("правило {}", num1(r))
            } else {
                format!("правило «{}»", name)
            };
            let what = match *f {
                "Enable" => return format!("Проброс портов, {rule}: {pair}"),
                "Name" => "название",
                "Protocol" => "протокол",
                "MinExtPort" => "внешний порт, начало",
                "MaxExtPort" => "внешний порт, конец",
                "MinIntPort" => "внутренний порт, начало",
                "MaxIntPort" => "внутренний порт, конец",
                "InternalHost" => "адрес устройства",
                other => other,
            };
            format!("Проброс портов, {rule}, {what}: {pair}")
        }
        ["bind", r, f] => {
            let what = if *f == "ip" { "IP-адрес" } else { "MAC-адрес" };
            format!("Привязка IP к MAC №{}, {what}: {pair}", num1(r))
        }
        ["dmz", f] => match *f {
            "Enable" => format!("DMZ: {pair}"),
            "InternalHost" => format!("DMZ, адрес устройства: {pair}"),
            "WANCName" => format!("DMZ, WAN-соединение: {pair}"),
            "MacEnable" => format!("DMZ, привязка к MAC: {pair}"),
            "InternalMacHost" => format!("DMZ, MAC-адрес устройства: {pair}"),
            other => format!("DMZ, {other}: {pair}"),
        },
        ["upnp", f] => match *f {
            "EnableUPnPIGD" => format!("UPnP: {pair}"),
            "ADPeriod" => format!("UPnP, интервал объявлений: {pair}"),
            "TTL" => format!("UPnP, время жизни записей: {pair}"),
            other => format!("UPnP, {other}: {pair}"),
        },
        ["dns", f] => match *f {
            "DnsCMAPIEnabled" => format!("DNS, удалённое управление: {pair}"),
            "DomainName" => format!("DNS, домен: {pair}"),
            other => {
                if let Some(n) = other.strip_prefix("SerIPAddress") {
                    format!("DNS, сервер {n}: {pair}")
                } else {
                    format!("DNS, {other}: {pair}")
                }
            }
        },
        ["firewall", f] => match *f {
            "Level0" => format!("Брандмауэр, уровень защиты: {pair}"),
            "AntiAttack0" => format!("Брандмауэр, защита от атак: {pair}"),
            "Ipv6SpiEnable0" => format!("Брандмауэр, проверка IPv6: {pair}"),
            other => format!("Брандмауэр, {other}: {pair}"),
        },
        ["dhcp", f] => match *f {
            "ServerEnable" => format!("DHCP-сервер: {pair}"),
            "MinAddress" => format!("Пул адресов DHCP, начало: {pair}"),
            "MaxAddress" => format!("Пул адресов DHCP, конец: {pair}"),
            "LeaseTime" => format!("DHCP, время аренды адреса, секунд: {pair}"),
            "DomainName" => format!("DHCP, домен: {pair}"),
            "DNSServer1" => format!("DHCP, DNS-сервер 1: {pair}"),
            "DNSServer2" => format!("DHCP, DNS-сервер 2: {pair}"),
            "BasicIPAddr" => format!("Адрес роутера: {pair}"),
            "SubMask" => format!("Маска сети: {pair}"),
            other => format!("DHCP, {other}: {pair}"),
        },
        _ => format!("{key}: {pair}"),
    }
}

/// Предпросмотр восстановления веб-копии: показать настройки, которые отличаются от текущих.
/// Ничего не меняет на роутере.
pub fn preview_from_backup(lines: &[(String, String)], current: &[(String, String)]) -> String {
    let mut cur: BTreeMap<&str, &str> = BTreeMap::new();
    for (k, v) in current {
        cur.insert(k.as_str(), v.as_str());
    }
    let mut lines_map: BTreeMap<&str, &str> = BTreeMap::new();
    for (k, v) in lines {
        lines_map.insert(k.as_str(), v.as_str());
    }
    let mut changes: Vec<(&'static str, String)> = Vec::new();
    for (k, v) in lines {
        if k.starts_with("meta.") {
            continue;
        }
        let old = cur.get(k.as_str()).copied().unwrap_or("");
        if old != v {
            changes.push((section_of(k), describe_change(k, old, v, &lines_map)));
        }
    }
    if changes.is_empty() {
        return "Изменений нет: настройки на роутере уже совпадают с копией.".to_string();
    }
    let mut out = Vec::new();
    out.push(format!("Проверка копии прошла. Изменится настроек: {}.", changes.len()));
    let mut last = "";
    for (sec, text) in &changes {
        if *sec != last {
            last = sec;
            out.push(String::new());
            out.push(format!("== {sec} =="));
        }
        out.push(text.clone());
    }
    out.join("\n")
}

fn log_push(log: &mut Vec<String>, progress: &mut dyn FnMut(&str), s: String) {
    progress(&s);
    log.push(s);
}

/// Применить резервную копию через веб. Возвращает журнал действий и признак успеха.
/// `progress` получает каждую строку журнала сразу, пока идёт работа.
pub fn restore_from_backup(
    cl: &mut WebClient,
    lines: &[(String, String)],
    progress: &mut dyn FnMut(&str),
) -> (Vec<String>, bool) {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in lines {
        map.insert(k.clone(), v.clone());
    }
    let mut log: Vec<String> = Vec::new();
    let mut ok = true;
    let get = |k: &str| -> String { map.get(k).cloned().unwrap_or_default() };
    let has = |k: &str| -> bool { map.contains_key(k) };

    // --- Wi-Fi: имена сетей ---
    for i in 0..8 {
        if !has(&format!("wifi.essid.{}", i)) {
            continue;
        }
        let ssid = get(&format!("wifi.essid.{}", i));
        let en = get(&format!("wifi.enable.{}", i));
        let hid = get(&format!("wifi.hidden.{}", i));
        let iso = get(&format!("wifi.isolate.{}", i));
        let page = if i < 4 { "net_wlanm_essid1_t.gch" } else { "net_wlanm_essid2_t.gch" };
        let fields = vec![
            ("IF_ACTION".to_string(), "apply".to_string()),
            ("IF_CONFIGTAG".to_string(), "Y".to_string()),
            ("IF_VIEWID".to_string(), wlan_view(i)),
            ("Enable".to_string(), if en.is_empty() { "0".into() } else { en }),
            ("ESSID".to_string(), ssid),
            ("ESSIDHideEnable".to_string(), if hid == "1" { "1".into() } else { "0".into() }),
            ("VapIsolationEnable".to_string(), if iso == "1" { "1".into() } else { "0".into() }),
            ("MaxUserNum".to_string(), "32".to_string()),
            ("Priority".to_string(), "0".to_string()),
        ];
        match cl.post_form(page, &fields) {
            Ok(r) => {
                let err = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                if err != "SUCC" {
                    ok = false;
                }
                log_push(&mut log, progress, format!("Wi-Fi имя {}: {}", i + 1, if err == "SUCC" { "ок" } else { "ошибка" }));
            }
            Err(e) => {
                ok = false;
                log_push(&mut log, progress, format!("Wi-Fi имя {}: {}", i + 1, e));
            }
        }
    }

    // --- Wi-Fi: пароли и тип защиты ---
    for i in 0..8 {
        if !has(&format!("wifi.sec.{}.KeyPassphrase", i)) {
            continue;
        }
        let psk = get(&format!("wifi.sec.{}.KeyPassphrase", i));
        let bt = get(&format!("wifi.sec.{}.BeaconType", i));
        let page = if i < 4 { "net_wlanm_secrity1_t.gch" } else { "net_wlanm_secrity2_t.gch" };
        let fields = vec![
            ("IF_ACTION".to_string(), "apply".to_string()),
            ("IF_CONFIGTAG".to_string(), "Y".to_string()),
            ("IF_PSKTAG".to_string(), "Y".to_string()),
            ("IF_WEPKEYTAG".to_string(), "N".to_string()),
            ("IF_VIEWID".to_string(), wlan_view(i)),
            ("BeaconType".to_string(), if bt.is_empty() { "11i".into() } else { bt }),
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
        match cl.post_form(page, &fields) {
            Ok(r) => {
                let err = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                if err != "SUCC" {
                    ok = false;
                }
                log_push(&mut log, progress, format!("Wi-Fi пароль {}: {}", i + 1, if err == "SUCC" { "ок" } else { "ошибка" }));
            }
            Err(e) => {
                ok = false;
                log_push(&mut log, progress, format!("Wi-Fi пароль {}: {}", i + 1, e));
            }
        }
    }

    // --- Проброс портов ---
    if has("fwpm.0.Name") {
        progress("Проброс портов: заменяю правила…");
        let mut log_line = String::new();
        let cur_n = cl.page("app_virtual_conf_t.gch").map(|h| inst_num(&vals(&h))).unwrap_or(0);
        for r in (0..cur_n).rev() {
            let fields = vec![
                ("IF_ACTION".to_string(), "delete".into()),
                ("IF_INDEX".to_string(), r.to_string()),
                ("IF_INSTNUM".to_string(), cur_n.to_string()),
            ];
            let _ = cl.post_form("app_virtual_conf_t.gch", &fields);
        }
        let mut added = 0usize;
        let mut errors = 0usize;
        let mut r = 0usize;
        while has(&format!("fwpm.{}.Name", r)) {
            let fields = vec![
                ("IF_ACTION".to_string(), "new".into()),
                ("IF_INDEX".to_string(), "-1".into()),
                ("IF_INSTNUM".to_string(), r.to_string()),
                ("ViewName".to_string(), format!("IGD.WD1.WCD1.WCIP1.FWPM{}", r + 1)),
                ("WANCViewName".to_string(), "IGD.WD1.WCD1.WCIP1".into()),
                ("WANCName".to_string(), "omci_ipv4_dhcp_1".into()),
                ("Enable".to_string(), get(&format!("fwpm.{}.Enable", r))),
                ("Name".to_string(), get(&format!("fwpm.{}.Name", r))),
                ("Protocol".to_string(), get(&format!("fwpm.{}.Protocol", r))),
                ("MinRemoteHost".to_string(), "0.0.0.0".into()),
                ("MaxRemoteHost".to_string(), "0.0.0.0".into()),
                ("MinExtPort".to_string(), get(&format!("fwpm.{}.MinExtPort", r))),
                ("MaxExtPort".to_string(), get(&format!("fwpm.{}.MaxExtPort", r))),
                ("MinIntPort".to_string(), get(&format!("fwpm.{}.MinIntPort", r))),
                ("MaxIntPort".to_string(), get(&format!("fwpm.{}.MaxIntPort", r))),
                ("InternalHost".to_string(), get(&format!("fwpm.{}.InternalHost", r))),
                ("InternalMacHost".to_string(), "00:00:00:00:00:00".into()),
                ("MacEnable".to_string(), "0".into()),
                ("Description".to_string(), String::new()),
                ("LeaseDuration".to_string(), "0".into()),
                ("PortMappCreator".to_string(), String::new()),
            ];
            match cl.post_form("app_virtual_conf_t.gch", &fields) {
                Ok(resp) => {
                    if resp.get("IF_ERRORSTR").map(|s| s.as_str()) == Some("SUCC") {
                        added += 1;
                    } else {
                        errors += 1;
                    }
                }
                Err(_) => errors += 1,
            }
            r += 1;
        }
        if errors > 0 {
            ok = false;
        }
        log_line.push_str(&format!("Проброс портов: добавлено {}, ошибок {}", added, errors));
        log_push(&mut log, progress, log_line);
    }

    // --- Привязки DHCP ---
    if has("bind.0.ip") {
        progress("Привязки MAC-IP: заменяю список…");
        let cur_n = cl.page("net_dhcp_static_t.gch").map(|h| inst_num(&vals(&h))).unwrap_or(0);
        for r in (0..cur_n).rev() {
            let fields = vec![
                ("IF_ACTION".to_string(), "delete".into()),
                ("IF_INDEX".to_string(), r.to_string()),
                ("IF_INSTNUM".to_string(), cur_n.to_string()),
            ];
            let _ = cl.post_form("net_dhcp_static_t.gch", &fields);
        }
        let mut added = 0usize;
        let mut errors = 0usize;
        let mut r = 0usize;
        while has(&format!("bind.{}.ip", r)) || has(&format!("bind.{}.mac", r)) {
            let fields = vec![
                ("IF_ACTION".to_string(), "new".into()),
                ("IF_INDEX".to_string(), "-1".into()),
                ("IF_INSTNUM".to_string(), r.to_string()),
                ("ViewName".to_string(), format!("IGD.LD1.HostCfg.Bind{}", r + 1)),
                ("HostCfgViewName".to_string(), "IGD.LD1.HostCfg".into()),
                ("IPAddr".to_string(), get(&format!("bind.{}.ip", r))),
                ("MACAddr".to_string(), get(&format!("bind.{}.mac", r))),
            ];
            match cl.post_form("net_dhcp_static_t.gch", &fields) {
                Ok(resp) => {
                    if resp.get("IF_ERRORSTR").map(|s| s.as_str()) == Some("SUCC") {
                        added += 1;
                    } else {
                        errors += 1;
                    }
                }
                Err(_) => errors += 1,
            }
            r += 1;
        }
        if errors > 0 {
            ok = false;
        }
        log_push(&mut log, progress, format!("Привязки DHCP: добавлено {}, ошибок {}", added, errors));
    }

    // --- DMZ ---
    if has("dmz.Enable") {
        let g = |m: &BTreeMap<String, String>, k: &str| -> String { m.get(k).cloned().unwrap_or_default() };
        let page = "app_dmz_conf_t.gch";
        let want_en = get("dmz.Enable");
        let want_host = {
            let h = get("dmz.InternalHost");
            if h.trim().is_empty() { "0.0.0.0".to_string() } else { h }
        };
        match cl.page(page) {
            Err(e) => {
                ok = false;
                log_push(&mut log, progress, format!("DMZ: ошибка ({e})"));
            }
            Ok(html) => {
                let v = vals(&html);
                let cur_en = g(&v, "Enable");
                let cur_host = g(&v, "InternalHost");
                if cur_en == want_en && (want_host == "0.0.0.0" || cur_host == want_host) {
                    log_push(&mut log, progress, "DMZ: без изменений".into());
                } else {
                    let view = {
                        let x = g(&v, "ViewName");
                        if x.is_empty() { "IGD.FWDMZ.FWDMZ1".to_string() } else { x }
                    };
                    let (wan_view, wan_name) = if g(&v, "WANCViewName").is_empty() {
                        crate::webtables::first_select_option(&html, "Frm_WanName").unwrap_or_default()
                    } else {
                        (g(&v, "WANCViewName"), g(&v, "WANCName"))
                    };
                    if wan_view.is_empty() && wan_name.is_empty() {
                        ok = false;
                        log_push(&mut log, progress, "DMZ: ошибка (на странице не найдено WAN-соединение)".into());
                    } else {
                        // Выключенный DMZ с адресом 0.0.0.0 роутер не принимает: оставляем текущий адрес.
                        let post_host = if want_en != "1" && want_host == "0.0.0.0" {
                            if cur_host.is_empty() { "0.0.0.0".to_string() } else { cur_host.clone() }
                        } else {
                            want_host.clone()
                        };
                        let dev_unique = {
                            let x = g(&v, "DevUniqueNum");
                            if x.is_empty() { "0".to_string() } else { x }
                        };
                        let mac_enable = if has("dmz.MacEnable") { get("dmz.MacEnable") } else { g(&v, "MacEnable") };
                        let mac = if has("dmz.InternalMacHost") { get("dmz.InternalMacHost") } else { g(&v, "InternalMacHost") };
                        let fields = vec![
                            ("IF_ACTION".to_string(), "apply".into()),
                            ("IF_CONFIGTAG".to_string(), "Y".into()),
                            ("ViewName".to_string(), view),
                            ("Enable".to_string(), want_en.clone()),
                            ("WANCViewName".to_string(), wan_view),
                            ("WANCName".to_string(), wan_name),
                            ("InternalHost".to_string(), post_host),
                            ("DevUniqueNum".to_string(), dev_unique),
                            ("InternalMacHost".to_string(), mac),
                            ("MacEnable".to_string(), mac_enable),
                        ];
                        let msg = match cl.post_form(page, &fields) {
                            Ok(r) => {
                                let e = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                                if e == "SUCC" {
                                    match cl.page(page).map(|h| vals(&h)) {
                                        Ok(a) => {
                                            let host_ok = want_host == "0.0.0.0" || g(&a, "InternalHost") == want_host;
                                            if g(&a, "Enable") == want_en && host_ok {
                                                "ок".to_string()
                                            } else {
                                                ok = false;
                                                "ошибка (роутер не применил значения)".to_string()
                                            }
                                        }
                                        Err(_) => "ок".to_string(),
                                    }
                                } else {
                                    ok = false;
                                    format!("ошибка ({e})")
                                }
                            }
                            Err(e) => { ok = false; e }
                        };
                        log_push(&mut log, progress, format!("DMZ: {}", msg));
                    }
                }
            }
        }
    }

    // --- UPnP ---
    if has("upnp.EnableUPnPIGD") {
        let fields = vec![
            ("IF_ACTION".to_string(), "apply".into()),
            ("IF_CONFIGTAG".to_string(), "Y".into()),
            ("EnableUPnPIGD".to_string(), get("upnp.EnableUPnPIGD")),
            ("ADPeriod".to_string(), get("upnp.ADPeriod")),
            ("TTL".to_string(), get("upnp.TTL")),
            ("LanName".to_string(), "IGD.LD1".into()),
        ];
        let msg = match cl.post_form("app_upnp_conf_t.gch", &fields) {
            Ok(r) => {
                let e = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                if e == "SUCC" { "ок".to_string() } else { ok = false; format!("ошибка ({e})") }
            }
            Err(e) => { ok = false; e }
        };
        log_push(&mut log, progress, format!("UPnP: {}", msg));
    }

    // --- Брандмауэр ---
    if has("firewall.Level0") {
        let fields = vec![
            ("IF_ACTION".to_string(), "apply".into()),
            ("Level0".to_string(), get("firewall.Level0")),
            ("AntiAttack0".to_string(), get("firewall.AntiAttack0")),
            ("Ipv6SpiEnable0".to_string(), get("firewall.Ipv6SpiEnable0")),
        ];
        let msg = match cl.post_form("sec_firewall_conf_t.gch", &fields) {
            Ok(r) => {
                let e = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                if e == "SUCC" { "ок".to_string() } else { ok = false; format!("ошибка ({e})") }
            }
            Err(e) => { ok = false; e }
        };
        log_push(&mut log, progress, format!("Брандмауэр: {}", msg));
    }

    // --- DNS ---
    if has("dns.SerIPAddress1") || has("dns.DnsCMAPIEnabled") {
        let page = "app_dev_dns_t.gch";
        let names = [
            "DnsCMAPIEnabled",
            "DomainName",
            "SerIPAddress1",
            "SerIPAddress2",
            "SerIPAddress3",
            "SerIPAddress4",
            "SerIPAddress5",
            "SerIPv6Address1",
            "SerIPv6Address2",
            "SerIPv6Address3",
            "SerIPv6Address4",
            "SerIPv6Address5",
        ];
        match cl.page(page) {
            Err(e) => {
                ok = false;
                log_push(&mut log, progress, format!("DNS: ошибка ({e})"));
            }
            Ok(html) => {
                let cur = vals(&html);
                // Что должно стать после восстановления: из копии, а если поля в копии нет — как сейчас.
                let want = |f: &str| -> String {
                    let k = format!("dns.{f}");
                    if has(&k) {
                        get(&k)
                    } else {
                        cur.get(f).cloned().unwrap_or_default()
                    }
                };
                let mut fields: Vec<(String, String)> = Vec::new();
                for f in names {
                    fields.push((f.to_string(), want(f)));
                }
                fields.push(("IF_ACTION".to_string(), "apply".into()));
                let msg = match cl.post_form(page, &fields) {
                    Ok(r) => {
                        let e = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                        if e != "SUCC" {
                            ok = false;
                            format!("ошибка ({e})")
                        } else {
                            match cl.page(page).map(|h| vals(&h)) {
                                Ok(a) => {
                                    let good = names.iter().all(|f| {
                                        if has(&format!("dns.{f}")) {
                                            a.get(*f).cloned().unwrap_or_default() == want(f)
                                        } else {
                                            true
                                        }
                                    });
                                    if good {
                                        "ок".to_string()
                                    } else {
                                        ok = false;
                                        "ошибка (роутер не применил значения)".to_string()
                                    }
                                }
                                Err(_) => "ок".to_string(),
                            }
                        }
                    }
                    Err(e) => {
                        ok = false;
                        e
                    }
                };
                log_push(&mut log, progress, format!("DNS: {}", msg));
            }
        }
    }

    // --- LAN и DHCP ---
    if has("dhcp.ServerEnable") || has("dhcp.MinAddress") || has("dhcp.MaxAddress") {
        let page = "net_dhcp_dynamic_t.gch";
        let names = [
            "ServerEnable",
            "MinAddress",
            "MaxAddress",
            "LeaseTime",
            "DomainName",
            "DNSServer1",
            "DNSServer2",
            "BasicIPAddr",
            "SubMask",
        ];
        match cl.page(page) {
            Err(e) => {
                ok = false;
                log_push(&mut log, progress, format!("LAN и DHCP: ошибка ({e})"));
            }
            Ok(html) => {
                let cur = vals(&html);
                let want = |f: &str| -> Option<String> {
                    let k = format!("dhcp.{f}");
                    if has(&k) {
                        Some(get(&k))
                    } else {
                        None
                    }
                };
                // Поля формы: прочие берём с текущей страницы, нужные — из копии.
                let keep = [
                    "Enable",
                    "ViewName",
                    "LANDViewName",
                    "Configurable",
                    "IPv6Addr",
                    "IPv6PrefLen",
                    "RelayEnable",
                    "DnsServerSource",
                    "SecEnable",
                    "SecIPAddr",
                    "SecNetMask",
                ];
                let mut fields: Vec<(String, String)> = Vec::new();
                for k in keep {
                    fields.push((k.to_string(), cur.get(k).cloned().unwrap_or_default()));
                }
                for f in names {
                    let v = match want(f) {
                        Some(w) => w,
                        None => cur.get(f).cloned().unwrap_or_default(),
                    };
                    fields.push((f.to_string(), v));
                }
                let mask = match want("SubMask") {
                    Some(m) => m,
                    None => cur.get("SubMask").cloned().unwrap_or_default(),
                };
                fields.push(("SubnetMask".to_string(), mask));
                fields.push(("IP_Protocol".to_string(), "IPv4".into()));
                fields.push(("IP_URL_IP".to_string(), cl.settings.host.clone()));
                fields.push(("IF_ACTION".to_string(), "apply".into()));
                let msg = match cl.post_form(page, &fields) {
                    Ok(r) => {
                        let e = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                        if e != "SUCC" {
                            ok = false;
                            format!("ошибка ({e})")
                        } else {
                            match cl.page(page).map(|h| vals(&h)) {
                                Ok(a) => {
                                    let good = names.iter().all(|f| match want(f) {
                                        Some(w) => a.get(*f).cloned().unwrap_or_default() == w,
                                        None => true,
                                    });
                                    if good {
                                        "ок".to_string()
                                    } else {
                                        ok = false;
                                        "ошибка (роутер не применил значения)".to_string()
                                    }
                                }
                                Err(_) => "ок".to_string(),
                            }
                        }
                    }
                    Err(e) => {
                        ok = false;
                        e
                    }
                };
                log_push(&mut log, progress, format!("LAN и DHCP: {}", msg));
            }
        }
    }

    (log, ok)
}
