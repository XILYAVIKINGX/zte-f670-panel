// Готовые операции с роутером: собирают список записей sendcmd.
// Ничего не выполняют сами — только описывают, что записать.

use crate::worker::WriteCmd;

fn w(table: &str, row: usize, field: &str, value: &str) -> WriteCmd {
    WriteCmd {
        table: table.to_string(),
        row,
        field: field.to_string(),
        value: value.to_string(),
    }
}

// ---------- Wi-Fi ----------

pub fn wifi_enable(row: usize, on: bool) -> Vec<WriteCmd> {
    vec![w("WLANCfg", row, "Enable", if on { "1" } else { "0" })]
}

pub fn wifi_ssid(row: usize, ssid: &str) -> Vec<WriteCmd> {
    vec![w("WLANCfg", row, "ESSID", ssid)]
}

pub fn wifi_psk(row: usize, psk: &str) -> Vec<WriteCmd> {
    vec![w("WLANPSK", row, "KeyPassphrase", psk)]
}

pub fn wifi_hidden(row: usize, hidden: bool) -> Vec<WriteCmd> {
    vec![w("WLANCfg", row, "ESSIDHideEnable", if hidden { "1" } else { "0" })]
}

/// Радио 2.4 ГГц (индекс 0) или 5 ГГц (индекс 1).
pub fn radio_enable(idx: usize, on: bool) -> Vec<WriteCmd> {
    vec![w("WLANBase", idx, "RadioStatus", if on { "1" } else { "0" })]
}

pub fn radio_channel(idx: usize, channel: u32) -> Vec<WriteCmd> {
    vec![
        w("WLANBase", idx, "AutoChannelEnabled", "0"),
        w("WLANBase", idx, "Channel", &channel.to_string()),
    ]
}

pub fn radio_channel_auto(idx: usize) -> Vec<WriteCmd> {
    vec![w("WLANBase", idx, "AutoChannelEnabled", "1")]
}

pub fn radio_channel_fixed(idx: usize) -> Vec<WriteCmd> {
    vec![w("WLANBase", idx, "AutoChannelEnabled", "0")]
}

pub fn radio_bandwidth(idx: usize, bw: u32) -> Vec<WriteCmd> {
    // BandWidth: 0 = 20 МГц, 1 = 40 МГц (для 2.4 ГГц); для 5 ГГц значения задаёт драйвер.
    vec![w("WLANBase", idx, "BandWidth", &bw.to_string())]
}

pub fn radio_txpower(idx: usize, pct: u32) -> Vec<WriteCmd> {
    // TxPower в процентах 1..100 (в конфиге 1 = 100%).
    vec![w("WLANBase", idx, "TxPower", &pct.to_string())]
}

pub fn wifi_mac_filter(row: usize, enable: bool, policy: u32) -> Vec<WriteCmd> {
    // ACLPolicy: 0 — выключено, 1 — разрешить только список, 2 — запретить список.
    vec![
        w("WLANCfg", row, "MACAddressControlEnabled", if enable { "1" } else { "0" }),
        w("WLANCfg", row, "ACLPolicy", &policy.to_string()),
    ]
}

pub fn wifi_isolate(row: usize, on: bool) -> Vec<WriteCmd> {
    vec![w("WLANCfg", row, "VapIsolationEnable", if on { "1" } else { "0" })]
}

// ---------- DHCP / LAN ----------

pub fn dhcp_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("DHCPSHostCfg", 0, "ServerEnable", if on { "1" } else { "0" })]
}

pub fn dhcp_range(min: &str, max: &str) -> Vec<WriteCmd> {
    vec![
        w("DHCPSHostCfg", 0, "MinAddress", min),
        w("DHCPSHostCfg", 0, "MaxAddress", max),
    ]
}

pub fn dhcp_lease(sec: u32) -> Vec<WriteCmd> {
    vec![w("DHCPSHostCfg", 0, "LeaseTime", &sec.to_string())]
}

pub fn dhcp_domain(name: &str) -> Vec<WriteCmd> {
    vec![w("DHCPSHostCfg", 0, "DomainName", name)]
}

pub fn dhcp_dns1(ip: &str) -> Vec<WriteCmd> {
    vec![w("DHCPSHostCfg", 0, "DNSServers1", ip)]
}

// ---------- Проброс портов (FWPM) ----------

pub fn portmap_enable(row: usize, on: bool) -> Vec<WriteCmd> {
    vec![w("FWPM", row, "Enable", if on { "1" } else { "0" })]
}

/// Изменить существующее правило проброса портов.
pub fn portmap_edit(
    row: usize,
    name: &str,
    proto: u32,
    ext_port: &str,
    int_ip: &str,
    int_port: &str,
) -> Vec<WriteCmd> {
    vec![
        w("FWPM", row, "Name", name),
        w("FWPM", row, "Protocol", &proto.to_string()),
        w("FWPM", row, "MinExtPort", ext_port),
        w("FWPM", row, "MaxExtPort", ext_port),
        w("FWPM", row, "InternalHost", int_ip),
        w("FWPM", row, "MinIntPort", int_port),
        w("FWPM", row, "MaxIntPort", int_port),
        w("FWPM", row, "Enable", "1"),
    ]
}

// ---------- DMZ ----------

pub fn dmz_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("FWDMZ", 0, "Enable", if on { "1" } else { "0" })]
}

pub fn dmz_host(ip: &str) -> Vec<WriteCmd> {
    vec![w("FWDMZ", 0, "InternalHost", ip)]
}

// ---------- UPnP ----------

pub fn upnp_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("UPnPCfg", 0, "EnableUPnPIGD", if on { "1" } else { "0" })]
}

// ---------- DDNS ----------

pub fn ddns_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("DDNSClient", 0, "Enable", if on { "1" } else { "0" })]
}

pub fn ddns_set(domain: &str, user: &str, pass: &str, service: &str) -> Vec<WriteCmd> {
    vec![
        w("DDNSClient", 0, "DomainName", domain),
        w("DDNSClient", 0, "Username", user),
        w("DDNSClient", 0, "Password", pass),
        w("DDNSClient", 0, "Service", service),
    ]
}

// ---------- SNTP ----------

pub fn ntp_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("SNTP", 0, "Enable", if on { "1" } else { "0" })]
}

pub fn ntp_server(idx: usize, server: &str) -> Vec<WriteCmd> {
    vec![w("SNTP", 0, &format!("NtpServer{}", idx + 1), server)]
}

// ---------- Telnet ----------

pub fn telnet_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("TelnetCfg", 0, "TS_Enable", if on { "1" } else { "0" })]
}

pub fn telnet_lan(on: bool) -> Vec<WriteCmd> {
    vec![w("TelnetCfg", 0, "Lan_Enable", if on { "1" } else { "0" })]
}

pub fn telnet_wan(on: bool) -> Vec<WriteCmd> {
    vec![w("TelnetCfg", 0, "Wan_Enable", if on { "1" } else { "0" })]
}

// ---------- Samba ----------

pub fn samba_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("SambaCfg", 0, "EnableSmb", if on { "1" } else { "0" })]
}

pub fn samba_settings(name: &str, workgroup: &str, user: &str, pass: &str) -> Vec<WriteCmd> {
    vec![
        w("SambaCfg", 0, "NetbiosName", name),
        w("SambaCfg", 0, "WorkGroup", workgroup),
        w("SambaCfg", 0, "UserName", user),
        w("SambaCfg", 0, "PassWord", pass),
    ]
}

// ---------- FTP ----------

pub fn ftp_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("FTPServerCfg", 0, "FtpEnable", if on { "1" } else { "0" })]
}

// ---------- Межсетевой экран ----------

pub fn firewall_level(level: u32) -> Vec<WriteCmd> {
    vec![w("FWLevel", 0, "Level", &level.to_string())]
}

pub fn firewall_nat(on: bool) -> Vec<WriteCmd> {
    vec![w("FWLevel", 0, "NatPower", if on { "1" } else { "0" })]
}

pub fn firewall_antiddos(on: bool) -> Vec<WriteCmd> {
    vec![w("FWLevel", 0, "AntiAttack", if on { "1" } else { "0" })]
}

// ---------- Учётные записи веб ----------

pub fn dev_user_enable(row: usize, on: bool) -> Vec<WriteCmd> {
    vec![w("DevAuthInfo", row, "Enable", if on { "1" } else { "0" })]
}

pub fn dev_user_password(row: usize, pass: &str) -> Vec<WriteCmd> {
    vec![w("DevAuthInfo", row, "Pass", pass)]
}

pub fn dev_user_level(row: usize, level: u32) -> Vec<WriteCmd> {
    vec![w("DevAuthInfo", row, "Level", &level.to_string())]
}

// ---------- TR-069 ----------

pub fn tr069_enable_periodic(on: bool) -> Vec<WriteCmd> {
    vec![w("MgtServer", 0, "PeriodicInformEnable", if on { "1" } else { "0" })]
}

pub fn tr069_interval(sec: u32) -> Vec<WriteCmd> {
    vec![w("MgtServer", 0, "PeriodicInformInterval", &sec.to_string())]
}

// ---------- Логи ----------

pub fn log_enable(on: bool) -> Vec<WriteCmd> {
    vec![w("Log", 0, "LogEnable", if on { "1" } else { "0" })]
}

pub fn log_level(level: u32) -> Vec<WriteCmd> {
    vec![w("Log", 0, "LogLevel", &level.to_string())]
}

pub fn log_remote(enable: bool, port: u16, ip: &str) -> Vec<WriteCmd> {
    vec![
        w("Log", 0, "ServiceEnable", if enable { "1" } else { "0" }),
        w("Log", 0, "ServicePort", &port.to_string()),
        w("Log", 0, "ServiceIp", ip),
    ]
}

// ---------- Очистка правил (опасные) ----------

pub fn clear_fwpm_row(row: usize) -> Vec<WriteCmd> {
    vec![w("FWPM", row, "Enable", "0")]
}

pub fn clear_dhcp_bind(row: usize) -> Vec<WriteCmd> {
    vec![w("DHCPSBind", row, "Enable", "0")]
}

pub fn dev_bind_enable(row: usize, on: bool) -> Vec<WriteCmd> {
    vec![w("DHCPSBind", row, "Enable", if on { "1" } else { "0" })]
}
