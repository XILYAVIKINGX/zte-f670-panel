// Восстановление настроек из telnet-копии (XML или BIN) через telnet.
// Меняются только выбранные пользовательские настройки и только те поля,
// которые отличаются от текущих. Остальные настройки и лишние строки не трогаются.

use std::collections::BTreeMap;
use std::path::Path;

use crate::cfgfile;
use crate::cfgmodel::{parse_xml, XmlTables};
use crate::db;
use crate::telnet::TelnetConn;
use crate::worker::WriteCmd;

const WLANCFG_FIELDS: &[&str] = &[
    "Enable",
    "ESSID",
    "ESSIDHideEnable",
    "VapIsolationEnable",
    "BeaconType",
    "WPAAuthMode",
    "WPAEncryptType",
    "11iAuthMode",
    "11iEncryptType",
    "WEPAuthMode",
    "WEPLevel",
    "WEPKeyIndex",
    "WPAGroupRekey",
];
const WLANPSK_FIELDS: &[&str] = &["PreSharedKey", "KeyPassphrase"];
const WLANBASE_FIELDS: &[&str] = &[
    "RadioStatus",
    "Channel",
    "AutoChannelEnabled",
    "TxPower",
    "11nMode",
    "11acMode",
    "BandWidth",
    "CountryCode",
    "BeaconInterval",
    "DTIM",
];
const DHCP_FIELDS: &[&str] = &[
    "ServerEnable",
    "MinAddress",
    "MaxAddress",
    "LeaseTime",
    "DomainName",
    "DNSServers1",
    "DNSServers2",
    "DNSServers3",
];
const FWPM_FIELDS: &[&str] = &[
    "Enable",
    "Name",
    "Protocol",
    "MinRemoteHost",
    "MaxRemoteHost",
    "MinExtPort",
    "MaxExtPort",
    "InternalHost",
    "MinIntPort",
    "MaxIntPort",
    "InternalMacHost",
    "MacEnable",
    "Description",
    "LeaseDuration",
    "PortMappCreator",
];
const FWPM_IDENTITY: &[&str] = &["ViewName", "WANCViewName", "WANCName"];
const BIND_FIELDS: &[&str] = &["Enable", "IPAddr", "MACAddr"];
const BIND_IDENTITY: &[&str] = &["ViewName", "Name", "HostCfgViewName"];
const DMZ_FIELDS: &[&str] = &["Enable", "InternalHost", "MacEnable", "InternalMacHost"];
const UPNP_FIELDS: &[&str] = &["EnableUPnPIGD", "ADPeriod", "TTL"];
const DNS_FIELDS: &[&str] = &[
    "DnsCMAPIEnabled",
    "DomainName",
    "SerIPAddress1",
    "SerIPAddress2",
    "SerIPAddress3",
    "SerIPAddress4",
    "SerIPAddress5",
];
const FWLEVEL_FIELDS: &[&str] = &["Level", "AntiAttack", "Ipv6SpiEnable", "NatPower"];
const DDNS_FIELDS: &[&str] = &["Enable", "DomainName", "Username", "Password", "Service"];
const SNTP_FIELDS: &[&str] = &["Enable", "NtpServer1", "NtpServer2", "NtpServer3"];
const SAMBA_FIELDS: &[&str] = &["EnableSmb", "NetbiosName", "WorkGroup", "UserName", "PassWord"];
const FTP_FIELDS: &[&str] = &["FtpEnable"];
const LOG_FIELDS: &[&str] = &["LogEnable", "LogLevel", "ServiceEnable", "ServicePort", "ServiceIp"];

struct PlannedWrite {
    cmd: WriteCmd,
    old: Option<String>,
    section: &'static str,
}

#[derive(Default)]
struct Plan {
    add_rows: Vec<(String, usize)>,
    writes: Vec<PlannedWrite>,
    sections: BTreeMap<&'static str, usize>,
    warnings: Vec<String>,
}

fn plan_table(
    plan: &mut Plan,
    backup: &XmlTables,
    current: &XmlTables,
    section: &'static str,
    table: &'static str,
    fields: &[&str],
    identity: &[&str],
    add_missing: bool,
) -> Result<(), String> {
    let Some(brows) = backup.inner.get(table) else {
        return Ok(());
    };
    if brows.is_empty() {
        return Ok(());
    }
    let cur_n = current.count(table);
    if !add_missing && brows.len() > cur_n {
        return Err(format!(
            "В копии таблица {table} содержит {} строк, а на роутере {cur_n}. Восстановление отменено, настройки не изменены.",
            brows.len()
        ));
    }
    if !add_missing && !current.inner.contains_key(table) {
        return Err(format!(
            "На роутере нет таблицы {table}. Восстановление отменено, настройки не изменены."
        ));
    }
    if add_missing && brows.len() > cur_n {
        plan.add_rows.push((table.to_string(), brows.len() - cur_n));
    }
    for r in 0..brows.len() {
        let Some(brow) = brows.get(r) else {
            continue;
        };
        let is_new = r >= cur_n;
        let mut list: Vec<&str> = Vec::new();
        if is_new {
            list.extend_from_slice(identity);
        }
        list.extend_from_slice(fields);
        for f in list {
            let Some(v) = brow.get(f) else {
                continue;
            };
            if v == "******" {
                plan.warnings.push(format!(
                    "{}: скрытое значение в копии пропущено, не меняется",
                    what_label(backup, table, r, f)
                ));
                continue;
            }
            let old = if is_new { None } else { Some(current.cell(table, r, f)) };
            if let Some(ref old_value) = old {
                if old_value == v {
                    continue;
                }
            }
            plan.writes.push(PlannedWrite {
                cmd: WriteCmd {
                    table: table.to_string(),
                    row: r,
                    field: f.to_string(),
                    value: v.clone(),
                },
                old,
                section,
            });
            *plan.sections.entry(section).or_insert(0) += 1;
        }
    }
    Ok(())
}

fn build_plan(backup: &XmlTables, current: &XmlTables) -> Result<Plan, String> {
    let mut plan = Plan::default();
    plan_table(&mut plan, backup, current, "Wi-Fi", "WLANCfg", WLANCFG_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "Wi-Fi", "WLANPSK", WLANPSK_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "Wi-Fi", "WLANBase", WLANBASE_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "LAN и DHCP", "DHCPSHostCfg", DHCP_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "Проброс портов", "FWPM", FWPM_FIELDS, FWPM_IDENTITY, true)?;
    plan_table(&mut plan, backup, current, "Привязки MAC-IP", "DHCPSBind", BIND_FIELDS, BIND_IDENTITY, true)?;
    plan_table(&mut plan, backup, current, "DMZ", "FWDMZ", DMZ_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "UPnP", "UPnPCfg", UPNP_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "DNS", "DNSSettings", DNS_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "Брандмауэр", "FWLevel", FWLEVEL_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "DDNS", "DDNSClient", DDNS_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "SNTP", "SNTP", SNTP_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "Samba", "SambaCfg", SAMBA_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "FTP", "FTPServerCfg", FTP_FIELDS, &[], false)?;
    plan_table(&mut plan, backup, current, "Журнал", "Log", LOG_FIELDS, &[], false)?;
    Ok(plan)
}

fn on_off(v: &str) -> Option<&'static str> {
    match v {
        "1" => Some("включено"),
        "0" => Some("выключено"),
        _ => None,
    }
}

fn plain_value(table: &str, field: &str, v: &str) -> String {
    if v.is_empty() {
        return "пусто".to_string();
    }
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
        | "AntiAttack"
        | "Ipv6SpiEnable"
        | "MacEnable"
        | "ServerEnable"
        | "EnableSmb"
        | "FtpEnable"
        | "LogEnable"
        | "ServiceEnable"
        | "NatPower" => {
            if let Some(t) = on_off(v) {
                return t.to_string();
            }
        }
        "BeaconType" => match v {
            "11i" => return "WPA2 (с паролем)".into(),
            "11g" => return "WPA (с паролем)".into(),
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
        "WEPAuthMode" => match v {
            "OpenSystem" => return "открытая".into(),
            "SharedKey" => return "по общему ключу".into(),
            _ => {}
        },
        "WEPLevel" => match v {
            "WEP-64" => return "64 бита".into(),
            "WEP-128" => return "128 бит".into(),
            _ => {}
        },
        "Protocol" if table == "FWPM" => {
            return match v {
                "0" => "TCP и UDP".into(),
                "1" => "UDP".into(),
                "2" => "TCP".into(),
                _ => v.to_string(),
            }
        }
        "Level" if table == "FWLevel" => {
            return match v {
                "0" => "выключен".into(),
                "1" => "низкий".into(),
                "2" => "средний".into(),
                "3" => "высокий".into(),
                _ => v.to_string(),
            }
        }
        _ => {}
    }
    v.to_string()
}

fn wifi_net_label(row: usize) -> String {
    let band = if row < 4 { "2.4 ГГц" } else { "5 ГГц" };
    let n = row % 4 + 1;
    format!("Wi-Fi {band}, сеть {n}")
}

/// Простые слова: что за настройка меняется (без значения).
fn what_label(backup: &XmlTables, table: &str, row: usize, field: &str) -> String {
    match table {
        "WLANCfg" => {
            let what = match field {
                "Enable" => "включена",
                "ESSID" => "имя сети",
                "ESSIDHideEnable" => "скрывать имя сети",
                "VapIsolationEnable" => "запрет связи между устройствами сети",
                "BeaconType" => "тип защиты",
                "WPAAuthMode" => "проверка пароля (WPA)",
                "WPAEncryptType" => "шифрование (WPA)",
                "11iAuthMode" => "проверка пароля (WPA2)",
                "11iEncryptType" => "шифрование (WPA2)",
                "WEPAuthMode" => "режим WEP",
                "WEPLevel" => "длина ключа WEP",
                "WEPKeyIndex" => "номер ключа WEP",
                "WPAGroupRekey" => "смена ключа, секунд",
                other => other,
            };
            format!("{}, {}", wifi_net_label(row), what)
        }
        "WLANPSK" => {
            let what = match field {
                "PreSharedKey" => "ключ WPA",
                "KeyPassphrase" => "пароль",
                other => other,
            };
            format!("{}, {}", wifi_net_label(row), what)
        }
        "WLANBase" => {
            let band = if row == 0 { "2.4 ГГц" } else { "5 ГГц" };
            let what = match field {
                "RadioStatus" => "включён",
                "Channel" => "канал",
                "AutoChannelEnabled" => "автовыбор канала",
                "TxPower" => "мощность сигнала",
                "11nMode" => "режим 802.11n",
                "11acMode" => "режим 802.11ac",
                "BandWidth" => "ширина канала",
                "CountryCode" => "страна",
                "BeaconInterval" => "интервал служебных сигналов, мс",
                "DTIM" => "интервал DTIM",
                other => other,
            };
            format!("Wi-Fi {band}, {what}")
        }
        "DHCPSHostCfg" => match field {
            "ServerEnable" => "DHCP-сервер (раздача адресов)".into(),
            "MinAddress" => "Пул адресов DHCP, первый адрес".into(),
            "MaxAddress" => "Пул адресов DHCP, последний адрес".into(),
            "LeaseTime" => "Время аренды адреса DHCP, секунд".into(),
            "DomainName" => "Домен локальной сети".into(),
            "DNSServers1" => "DNS-сервер для устройств сети 1".into(),
            "DNSServers2" => "DNS-сервер для устройств сети 2".into(),
            "DNSServers3" => "DNS-сервер для устройств сети 3".into(),
            other => other.to_string(),
        },
        "FWPM" => {
            let name = backup.cell("FWPM", row, "Name");
            let rule = if name.trim().is_empty() {
                format!("правило {}", row + 1)
            } else {
                format!("правило «{name}»")
            };
            let what = match field {
                "Enable" => "включено",
                "Name" => "название",
                "Protocol" => "протокол",
                "MinRemoteHost" => "адрес откуда, начало",
                "MaxRemoteHost" => "адрес откуда, конец",
                "MinExtPort" => "внешний порт, начало",
                "MaxExtPort" => "внешний порт, конец",
                "InternalHost" => "адрес устройства",
                "MinIntPort" => "внутренний порт, начало",
                "MaxIntPort" => "внутренний порт, конец",
                "InternalMacHost" => "MAC-адрес устройства",
                "MacEnable" => "привязка к MAC",
                "Description" => "описание",
                "LeaseDuration" => "срок действия, секунд",
                "PortMappCreator" => "кто создал правило",
                other => other,
            };
            format!("Проброс портов, {rule}, {what}")
        }
        "DHCPSBind" => {
            let ip = backup.cell("DHCPSBind", row, "IPAddr");
            let bind = if ip.trim().is_empty() {
                format!("привязка №{}", row + 1)
            } else {
                format!("привязка №{} (IP {})", row + 1, ip.trim())
            };
            let what = match field {
                "Enable" => "включена",
                "IPAddr" => "IP-адрес",
                "MACAddr" => "MAC-адрес",
                other => other,
            };
            format!("Привязка IP к MAC, {bind}, {what}")
        }
        "FWDMZ" => match field {
            "Enable" => "DMZ (все порты на одно устройство)".into(),
            "InternalHost" => "DMZ, адрес устройства".into(),
            "MacEnable" => "DMZ, привязка к MAC".into(),
            "InternalMacHost" => "DMZ, MAC-адрес устройства".into(),
            other => format!("DMZ, {other}"),
        },
        "UPnPCfg" => match field {
            "EnableUPnPIGD" => "UPnP (автопроброс портов программами)".into(),
            "ADPeriod" => "UPnP, интервал объявлений, секунд".into(),
            "TTL" => "UPnP, время жизни записей".into(),
            other => format!("UPnP, {other}"),
        },
        "DNSSettings" => match field {
            "DnsCMAPIEnabled" => "DNS, удалённое управление".into(),
            "DomainName" => "DNS, домен".into(),
            other => {
                if let Some(n) = other.strip_prefix("SerIPAddress") {
                    format!("DNS, сервер {n}")
                } else {
                    format!("DNS, {other}")
                }
            }
        },
        "FWLevel" => match field {
            "Level" => "Брандмауэр, уровень защиты".into(),
            "AntiAttack" => "Брандмауэр, защита от сетевых атак".into(),
            "Ipv6SpiEnable" => "Брандмауэр, проверка IPv6".into(),
            "NatPower" => "Брандмауэр, NAT (общий внешний адрес)".into(),
            other => format!("Брандмауэр, {other}"),
        },
        "DDNSClient" => match field {
            "Enable" => "DDNS (доступ по имени из интернета), включено".into(),
            "DomainName" => "DDNS, домен".into(),
            "Username" => "DDNS, логин".into(),
            "Password" => "DDNS, пароль".into(),
            "Service" => "DDNS, сервис".into(),
            other => format!("DDNS, {other}"),
        },
        "SNTP" => match field {
            "Enable" => "Синхронизация времени (NTP), включено".into(),
            "NtpServer1" => "Сервер времени 1".into(),
            "NtpServer2" => "Сервер времени 2".into(),
            "NtpServer3" => "Сервер времени 3".into(),
            other => format!("Синхронизация времени, {other}"),
        },
        "SambaCfg" => match field {
            "EnableSmb" => "Сетевая папка (Samba), включено".into(),
            "NetbiosName" => "Samba, сетевое имя".into(),
            "WorkGroup" => "Samba, рабочая группа".into(),
            "UserName" => "Samba, логин".into(),
            "PassWord" => "Samba, пароль".into(),
            other => format!("Samba, {other}"),
        },
        "FTPServerCfg" => match field {
            "FtpEnable" => "FTP-сервер (доступ к файлам), включено".into(),
            other => format!("FTP-сервер, {other}"),
        },
        "Log" => match field {
            "LogEnable" => "Журнал роутера, включено".into(),
            "LogLevel" => "Журнал, уровень записи".into(),
            "ServiceEnable" => "Отправка журнала на сервер, включено".into(),
            "ServicePort" => "Журнал на сервер, порт".into(),
            "ServiceIp" => "Журнал на сервер, адрес".into(),
            other => format!("Журнал, {other}"),
        },
        _ => format!("{table}.{field}"),
    }
}

/// Одна строка предпросмотра простыми словами: что меняется и как.
fn describe_change(backup: &XmlTables, table: &str, row: usize, field: &str, old: Option<&str>, new: &str) -> String {
    let what = what_label(backup, table, row, field);
    let old_text = match old {
        Some(v) => plain_value(table, field, v),
        None => "сейчас нет".to_string(),
    };
    format!("{what}: {old_text} → {}", plain_value(table, field, new))
}

fn load_backup(path: &Path) -> Result<XmlTables, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Чтение {}: {e}", path.display()))?;
    let xml = if bytes.starts_with(&[4, 3, 2, 1]) {
        cfgfile::decrypt_web_backup(&bytes)?
    } else if bytes.starts_with(&[1, 2, 3, 4]) {
        cfgfile::decrypt_cfg(&bytes)?
    } else {
        String::from_utf8(bytes).map_err(|e| format!("Файл копии не является XML: {e}"))?
    };
    if !xml.contains("<Tbl") || !xml.contains("<DB>") {
        return Err("Файл не похож на копию роутера (нужен .bin с зашифрованной копией).".into());
    }
    let tables = parse_xml(&xml);
    if tables.is_empty() {
        return Err("В файле копии не найдено таблиц настроек.".into());
    }
    if tables.len() == 1 && tables.inner.contains_key("WebBackup") {
        return Err("Это копия из веб-режима. Восстанавливай её на вкладке «Резервная копия».".into());
    }
    Ok(tables)
}

fn rollback(
    conn: &mut TelnetConn,
    applied_existing: &[(WriteCmd, String)],
    added: &[(String, usize, usize)],
) -> Vec<String> {
    let mut errs = Vec::new();
    for (w, old) in applied_existing.iter().rev() {
        if let Err(e) = db::set_cell(conn, &w.table, w.row, &w.field, old) {
            errs.push(format!("{}.{}[{}] = {old}: {e}", w.table, w.field, w.row));
        }
    }
    for (table, start, count) in added.iter().rev() {
        for k in (0..*count).rev() {
            if let Err(e) = db::del_row(conn, table, start + k) {
                errs.push(format!("удаление {table}[{}]: {e}", start + k));
            }
        }
    }
    if errs.is_empty() {
        let _ = db::save(conn);
    }
    errs
}

/// Предпросмотр восстановления: прочитать копию и текущий конфиг роутера,
/// показать поля, которые изменятся. Ничего не записывает в роутер.
pub fn preview(conn: &mut TelnetConn, path: &Path) -> Result<String, String> {
    let backup = load_backup(path)?;
    let current_xml = cfgfile::fetch_cfg(conn)?;
    let current = parse_xml(&current_xml);
    let plan = build_plan(&backup, &current)?;
    let mut lines = Vec::new();
    if plan.writes.is_empty() && plan.add_rows.is_empty() {
        lines.push("Изменений нет: настройки на роутере уже совпадают с копией.".to_string());
        if !plan.warnings.is_empty() {
            lines.push(format!("Замечания: {}", plan.warnings.join("; ")));
        }
        return Ok(lines.join("\n"));
    }
    let cmds: Vec<WriteCmd> = plan.writes.iter().map(|p| p.cmd.clone()).collect();
    if let Err(e) = crate::validate::check_writes(&cmds, "") {
        return Err(format!("Проверка копии: {e}. Восстановление не будет выполнено."));
    }
    let added: usize = plan.add_rows.iter().map(|(_, n)| *n).sum();
    let mut head = format!("Проверка копии прошла. Изменится настроек: {}.", plan.writes.len());
    if added > 0 {
        head.push_str(&format!(" Добавится новых записей: {added}."));
    }
    lines.push(head);
    for (table, n) in &plan.add_rows {
        let what = match table.as_str() {
            "FWPM" => "правил проброса портов",
            "DHCPSBind" => "привязок IP к MAC",
            _ => "новых записей",
        };
        lines.push(format!("Добавится {what}: {n}."));
    }
    let mut current_section = "";
    for pw in &plan.writes {
        if pw.section != current_section {
            current_section = pw.section;
            if !current_section.is_empty() {
                lines.push(String::new());
            }
            lines.push(format!("== {current_section} =="));
        }
        lines.push(describe_change(
            &backup,
            &pw.cmd.table,
            pw.cmd.row,
            &pw.cmd.field,
            pw.old.as_deref(),
            &pw.cmd.value,
        ));
    }
    if !plan.warnings.is_empty() {
        lines.push(String::new());
        lines.push(format!("Замечания: {}", plan.warnings.join("; ")));
    }
    Ok(lines.join("\n"))
}

/// Восстановить настройки из копии. Возвращает текст отчёта.
pub fn restore(conn: &mut TelnetConn, path: &Path) -> Result<String, String> {
    let backup = load_backup(path)?;
    let current_xml = cfgfile::fetch_cfg(conn)?;
    let current = parse_xml(&current_xml);
    let plan = build_plan(&backup, &current)?;

    if plan.writes.is_empty() && plan.add_rows.is_empty() {
        return Ok("Настройки уже совпадают с копией. Ничего не изменено.".into());
    }
    let cmds: Vec<WriteCmd> = plan.writes.iter().map(|p| p.cmd.clone()).collect();
    crate::validate::check_writes(&cmds, "")
        .map_err(|e| format!("Проверка копии: {e}. Восстановление отменено, настройки не изменены."))?;

    let mut added: Vec<(String, usize, usize)> = Vec::new();
    for (table, count) in &plan.add_rows {
        let start = current.count(table);
        let mut made = 0usize;
        for _ in 0..*count {
            match db::add_row(conn, table) {
                Ok(new_len) => {
                    made += 1;
                    if new_len != start + made {
                        let rb = rollback(conn, &[], &[(table.clone(), start, made)]);
                        return Err(format!(
                            "Таблица {table}: после добавления строки роутер вернул {new_len} строк вместо {}. {}",
                            start + made,
                            if rb.is_empty() { "Изменения отменены." } else { "Не удалось полностью отменить изменения." }
                        ));
                    }
                }
                Err(e) => {
                    let rb = rollback(conn, &[], &[(table.clone(), start, made)]);
                    return Err(format!(
                        "Не удалось добавить строку в {table}: {e}. {}",
                        if rb.is_empty() { "Изменения отменены." } else { "Не удалось полностью отменить изменения." }
                    ));
                }
            }
        }
        added.push((table.clone(), start, made));
    }

    let mut applied_existing: Vec<(WriteCmd, String)> = Vec::new();
    for pw in &plan.writes {
        if let Err(e) = db::set_cell(conn, &pw.cmd.table, pw.cmd.row, &pw.cmd.field, &pw.cmd.value) {
            let rb = rollback(conn, &applied_existing, &added);
            return Err(format!(
                "Ошибка записи {}.{}[{}]: {e}. {}",
                pw.cmd.table,
                pw.cmd.field,
                pw.cmd.row,
                if rb.is_empty() {
                    "Изменения отменены, настройки не сохранены.".to_string()
                } else {
                    format!("Не удалось полностью отменить изменения: {}", rb.join("; "))
                }
            ));
        }
        if let Some(old) = &pw.old {
            // Поле с тем же значением не менялось; скрытое (******) вернуть нельзя.
            // Такие поля при откате не трогаем и ошибкой не считаем.
            if old != &pw.cmd.value && old != "******" && !old.is_empty() {
                applied_existing.push((pw.cmd.clone(), old.clone()));
            }
        }
    }

    if let Err(e) = db::save(conn) {
        let rb = rollback(conn, &applied_existing, &added);
        return Err(format!(
            "Не удалось сохранить настройки: {e}. {}",
            if rb.is_empty() {
                "Изменения отменены.".to_string()
            } else {
                format!("Не удалось полностью отменить изменения: {}", rb.join("; "))
            }
        ));
    }

    let mut lines = Vec::new();
    lines.push(format!(
        "Настройки из копии восстановлены: изменено полей {}, добавлено строк {}.",
        plan.writes.len(),
        added.iter().map(|(_, _, n)| *n).sum::<usize>()
    ));
    for (section, n) in &plan.sections {
        lines.push(format!("• {section}: {n}"));
    }
    lines.push("Лишние текущие строки правил и привязок не удалялись.".into());
    lines.push("WAN, TR-069, пользователи, telnet и телефония не изменялись.".into());
    if !plan.warnings.is_empty() {
        lines.push(format!("Замечания: {}", plan.warnings.join("; ")));
    }

    // Проверка после сохранения: роутер должен отдавать значения из копии.
    match cfgfile::fetch_cfg(conn) {
        Ok(xml) => {
            let after = parse_xml(&xml);
            let mut bad = Vec::new();
            for pw in &plan.writes {
                let got = after.cell(&pw.cmd.table, pw.cmd.row, &pw.cmd.field);
                if got != pw.cmd.value {
                    bad.push(format!("{}.{}[{}]", pw.cmd.table, pw.cmd.field, pw.cmd.row));
                }
            }
            if bad.is_empty() {
                lines.push("Проверка: все восстановленные поля совпадают с копией.".into());
            } else {
                let short: Vec<String> = bad.iter().take(5).cloned().collect();
                lines.push(format!(
                    "Проверка: не совпало полей {}{}",
                    bad.len(),
                    if bad.len() > short.len() {
                        format!(" (например: {})", short.join(", "))
                    } else {
                        format!(": {}", short.join(", "))
                    }
                ));
            }
        }
        Err(e) => lines.push(format!("Проверка после сохранения не выполнена: {e}")),
    }

    Ok(lines.join("\n"))
}
