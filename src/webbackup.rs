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

/// Сохранить резервную копию в файл.
pub fn save_backup_file(lines: &[(String, String)], path: &std::path::Path) -> Result<(), String> {
    let mut text = String::from("# ZTE F670 backup (web)\n");
    for (k, v) in lines {
        text.push_str(k);
        text.push('\t');
        text.push_str(v);
        text.push('\n');
    }
    std::fs::write(path, text).map_err(|e| format!("Запись {}: {}", path.display(), e))
}

/// Загрузить резервную копию из файла.
pub fn load_backup_file(path: &std::path::Path) -> Result<Vec<(String, String)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Чтение {}: {}", path.display(), e))?;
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

/// Применить резервную копию через веб. Возвращает журнал действий и признак успеха.
pub fn restore_from_backup(cl: &mut WebClient, lines: &[(String, String)]) -> (Vec<String>, bool) {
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
                log.push(format!("Wi-Fi имя {}: {}", i + 1, if err == "SUCC" { "ок" } else { "ошибка" }));
            }
            Err(e) => {
                ok = false;
                log.push(format!("Wi-Fi имя {}: {}", i + 1, e));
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
                log.push(format!("Wi-Fi пароль {}: {}", i + 1, if err == "SUCC" { "ок" } else { "ошибка" }));
            }
            Err(e) => {
                ok = false;
                log.push(format!("Wi-Fi пароль {}: {}", i + 1, e));
            }
        }
    }

    // --- Проброс портов ---
    if has("fwpm.0.Name") {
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
        log.push(log_line);
    }

    // --- Привязки DHCP ---
    if has("bind.0.ip") {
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
        log.push(format!("Привязки DHCP: добавлено {}, ошибок {}", added, errors));
    }

    // --- DMZ ---
    if has("dmz.Enable") {
        let fields = vec![
            ("IF_ACTION".to_string(), "apply".into()),
            ("IF_CONFIGTAG".to_string(), "Y".into()),
            ("ViewName".to_string(), "IGD.FWDMZ.FWDMZ1".into()),
            ("Enable".to_string(), get("dmz.Enable")),
            ("WANCViewName".to_string(), "IGD.WD1.WCD1.WCIP1".into()),
            ("WANCName".to_string(), get("dmz.WANCName")),
            ("InternalHost".to_string(), get("dmz.InternalHost")),
            ("DevUniqueNum".to_string(), "0".into()),
            ("InternalMacHost".to_string(), "00:00:00:00:00:00".into()),
            ("MacEnable".to_string(), "0".into()),
        ];
        let msg = match cl.post_form("app_dmz_conf_t.gch", &fields) {
            Ok(r) => {
                let e = r.get("IF_ERRORSTR").cloned().unwrap_or_default();
                if e == "SUCC" { "ок".to_string() } else { ok = false; format!("ошибка ({e})") }
            }
            Err(e) => { ok = false; e }
        };
        log.push(format!("DMZ: {}", msg));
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
        log.push(format!("UPnP: {}", msg));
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
        log.push(format!("Брандмауэр: {}", msg));
    }

    (log, ok)
}
