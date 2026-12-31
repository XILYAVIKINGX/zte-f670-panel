// Интерфейс приложения.

use eframe::egui::{self, Color32, RichText};

use crate::cfgmodel::XmlTables;
use crate::defaults::RouterDefaults;
use crate::names;
use crate::oui;
use crate::ops;
use crate::sysinfo::{fmt_uptime, SysInfo};
use crate::telnet::ConnSettings;
use crate::theme;
use crate::worker::{Answer, Job, RefreshData, Worker, WriteCmd};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Setup,
    Dashboard,
    Wifi,
    Wan,
    Lan,
    Firewall,
    Ports,
    Dmz,
    Services,
    Users,
    AdminPass,
    Router,
    System,
    About,
    Backup,
    Web,
}

impl Page {
    const ALL: [(Page, &'static str, &'static str); 16] = [
        (Page::Setup, "Настройка сети", "🔧"),
        (Page::Router, "Настройки роутера", "🔌"),
        (Page::Web, "Веб-управление", "🖥"),
        (Page::Backup, "Резервная копия", "💾"),
        (Page::Dashboard, "Обзор", "📊"),
        (Page::Wifi, "Wi-Fi", "📶"),
        (Page::Wan, "WAN и интернет", "🌐"),
        (Page::Lan, "LAN и DHCP", "🏠"),
        (Page::Ports, "Проброс портов", "🔀"),
        (Page::Dmz, "DMZ", "🎯"),
        (Page::Firewall, "Брандмауэр", "🛡"),
        (Page::Services, "Службы", "⚙"),
        (Page::Users, "Пользователи", "👤"),
        (Page::AdminPass, "Пароль mgts", "🔑"),
        (Page::System, "Диагностика", "🔍"),
        (Page::About, "О программе", "ℹ"),
    ];

    const NAV_GROUPS: [(&'static str, &'static [Page]); 3] = [
        (
            "ПОДКЛЮЧЕНИЕ",
            &[Page::Setup, Page::Router, Page::Backup],
        ),
        (
            "РОУТЕР",
            &[
                Page::Dashboard,
                Page::Wifi,
                Page::Wan,
                Page::Lan,
                Page::Ports,
                Page::Dmz,
                Page::Firewall,
                Page::Services,
                Page::Users,
                Page::AdminPass,
            ],
        ),
        ("ПРОЧЕЕ", &[Page::System, Page::About]),
    ];

    fn meta(self) -> (&'static str, &'static str) {
        for (p, name, icon) in Page::ALL.iter() {
            if *p == self {
                return (name, icon);
            }
        }
        ("", "")
    }
}

const WEB_PAGES: [(Page, &'static str, &'static str); 14] = [
    (Page::Dashboard, "Обзор", "📊"),
    (Page::Wifi, "Wi-Fi", "📶"),
    (Page::Wan, "WAN и интернет", "🌐"),
    (Page::Lan, "LAN и DHCP", "🏠"),
    (Page::Ports, "Проброс портов", "🔀"),
    (Page::Dmz, "DMZ", "🎯"),
    (Page::Firewall, "Брандмауэр", "🛡"),
    (Page::Services, "Службы", "⚙"),
    (Page::Users, "Пользователи", "👤"),
    (Page::AdminPass, "Пароль mgts", "🔑"),
    (Page::Router, "Настройки роутера", "🔌"),
    (Page::System, "Диагностика", "🔍"),
    (Page::Backup, "Резервная копия", "💾"),
    (Page::About, "О программе", "ℹ"),
];

struct Confirm {
    title: String,
    text: String,
    danger: bool,
    writes: Vec<WriteCmd>,
    save: bool,
    job: Option<Job>,
}

struct Toast {
    text: String,
    ok: bool,
    time: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum PickerTarget {
    CfgDir,
    WebBackupFile,
    TelnetRestoreFile,
}

struct Picker {
    target: PickerTarget,
    dir: String,
    items: Vec<(String, bool)>,
    file_name: String,
    error: String,
}

pub struct App {
    defaults: RouterDefaults,
    settings: ConnSettings,
    worker: Option<Worker>,
    connected: bool,
    web_mode: bool,
    tables: XmlTables,
    sys: SysInfo,
    xml_len: usize,
    page: Page,
    log: Vec<(String, bool)>,
    toast: Option<Toast>,
    confirm: Option<Confirm>,
    wifi_list: Option<u8>,
    last_refresh: f64,
    auto_refresh: bool,
    auto_refresh_sec: f64,
    status: String,

    // Поля ввода страниц.
    wifi_ssid: Vec<String>,
    wifi_psk: Vec<String>,
    wifi_dirty: bool,
    wifi_edit_row: usize,

    lan_min: String,
    lan_max: String,
    lan_lease_h: String,
    lan_domain: String,
    lan_dns1: String,

    dmz_ip: String,
    dmz_dirty: bool,
    ddns_domain: String,
    ddns_user: String,
    ddns_pass: String,
    ddns_service: String,
    ddns_dirty: bool,
    ntp1: String,
    ntp2: String,
    ntp3: String,
    ntp_dirty: bool,
    tr069_interval: String,

    new_user_pass: String,
    new_user_pass2: String,
    user_edit_row: usize,

    port_edit_row: usize,
    port_edit_name: String,
    port_edit_proto: u32,
    port_edit_ext: String,
    port_edit_ip: String,
    port_edit_int: String,

    diag_target: String,
    diag_output: String,
    raw_cmd: String,

    cfg_path: String,
    backup_file: String,
    restore_file: String,
    restore_report: String,
    restore_preview: String,
    web_restore_preview: String,
    web_log: String,
    web_status: String,

    web_data: Option<crate::webtables::WebData>,
    web_auto_load: bool,
    web_reload_note: Option<String>,
    port_form: crate::webtables::PortRule,
    port_edit: Option<usize>,
    bind_form_ip: String,
    bind_form_mac: String,
    bind_form_name: String,
    bind_names: std::collections::BTreeMap<String, String>,
    lan_names: std::collections::BTreeMap<String, String>,
    wifi_web_edit: Option<usize>,
    wifi_web_essid: String,
    wifi_web_psk: String,
    web_dmz_ip: String,
    web_dmz_base: String,
    picker: Option<Picker>,
    device_guess: Option<oui::DeviceGuess>,
    setup_host_note: String,
    setup_port_note: String,
    setup_user_note: String,
    setup_pass_note: String,
    setup_access_note: String,
    setup_mgts_note: String,
    setup_dir_note: String,
    setup_mgts_pass: String,
    setup_web_note: String,
    setup_chain: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        let first_run = !crate::defaults::exists();
        let mut defaults = RouterDefaults::default();
        crate::defaults::load_saved(&mut defaults);
        let settings = ConnSettings {
            host: defaults.host.clone(),
            port: defaults.telnet_port,
            user: defaults.telnet_user.clone(),
            password: defaults.telnet_password.clone(),
            web_user: defaults.web_user.clone(),
            web_password: defaults.web_password.clone(),
        };
        Self {
            defaults,
            settings,
            worker: None,
            connected: false,
            web_mode: false,
            tables: XmlTables::default(),
            sys: SysInfo::default(),
            xml_len: 0,
            page: if first_run { Page::Setup } else { Page::Dashboard },
            log: Vec::new(),
            toast: None,
            confirm: None,
            wifi_list: None,
            last_refresh: 0.0,
            auto_refresh: true,
            auto_refresh_sec: 15.0,
            status: "Не подключено".into(),
            wifi_ssid: vec![String::new(); 8],
            wifi_psk: vec![String::new(); 8],
            wifi_dirty: false,
            wifi_edit_row: 0,
            lan_min: String::new(),
            lan_max: String::new(),
            lan_lease_h: String::new(),
            lan_domain: String::new(),
            lan_dns1: String::new(),
            dmz_ip: String::new(),
            dmz_dirty: false,
            ddns_domain: String::new(),
            ddns_user: String::new(),
            ddns_pass: String::new(),
            ddns_service: String::new(),
            ddns_dirty: false,
            ntp1: String::new(),
            ntp2: String::new(),
            ntp3: String::new(),
            ntp_dirty: false,
            tr069_interval: String::new(),
            new_user_pass: String::new(),
            new_user_pass2: String::new(),
            user_edit_row: 0,
            port_edit_row: 0,
            port_edit_name: String::new(),
            port_edit_proto: 1,
            port_edit_ext: String::new(),
            port_edit_ip: String::new(),
            port_edit_int: String::new(),
            diag_target: "8.8.8.8".into(),
            diag_output: String::new(),
            raw_cmd: String::new(),
            cfg_path: crate::setup::default_backup_dir(),
            backup_file: format!("{}\\ZTE_F670_backup.bin", crate::setup::default_backup_dir()),
            restore_file: String::new(),
            restore_report: String::new(),
            restore_preview: String::new(),
            web_restore_preview: String::new(),
            web_log: String::new(),
            web_status: "Веб-режим не проверялся".into(),
            web_data: None,
            web_auto_load: false,
            web_reload_note: None,
            port_form: Default::default(),
            port_edit: None,
            bind_form_ip: String::new(),
            bind_form_mac: String::new(),
            bind_form_name: String::new(),
            bind_names: names::load(),
            lan_names: names::load_lan(),
            wifi_web_edit: None,
            wifi_web_essid: String::new(),
            wifi_web_psk: String::new(),
            web_dmz_ip: String::new(),
            web_dmz_base: String::new(),
            picker: None,
            device_guess: None,
            setup_host_note: String::new(),
            setup_port_note: String::new(),
            setup_user_note: String::new(),
            setup_pass_note: String::new(),
            setup_access_note: String::new(),
            setup_mgts_note: String::new(),
            setup_dir_note: String::new(),
            setup_mgts_pass: String::new(),
            setup_web_note: String::new(),
            setup_chain: false,
        }
    }

    fn push_log(&mut self, text: &str, ok: bool) {
        let stamp = chrono::Local::now().format("%H:%M:%S").to_string();
        self.log.push((format!("[{stamp}] {text}"), ok));
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn toast(&mut self, text: &str, ok: bool) {
        self.toast = Some(Toast {
            text: text.to_string(),
            ok,
            time: now(),
        });
        self.push_log(text, ok);
    }

    fn apply(&mut self, writes: Vec<WriteCmd>, label: &str, save: bool) {
        let lan = if self.sys.lan_ip.trim().is_empty() {
            self.defaults.host.as_str()
        } else {
            self.sys.lan_ip.as_str()
        };
        if let Err(e) = crate::validate::check_writes(&writes, lan) {
            let msg = crate::validate::with_label(label, &e);
            self.toast(&msg, false);
            self.status = "Ошибка ввода".into();
            return;
        }
        if let Some(w) = self.worker.as_mut() {
            if w.busy {
                self.toast("Подожди: предыдущая операция ещё идёт", false);
                return;
            }
            w.send(Job::Apply { writes, save, label: label.to_string() });
            self.status = format!("{label}…");
        } else {
            self.toast("Сначала подключись к роутеру", false);
        }
    }

    fn danger(&mut self, title: &str, text: &str, writes: Vec<WriteCmd>, save: bool, job: Option<Job>) {
        self.confirm = Some(Confirm {
            title: title.to_string(),
            text: text.to_string(),
            danger: true,
            writes,
            save,
            job,
        });
    }

    fn connect(&mut self) {
        if let Err(e) = crate::defaults::save_saved(&self.defaults) {
            self.toast(&e, false);
        }
        self.settings = ConnSettings {
            host: self.defaults.host.clone(),
            port: self.defaults.telnet_port,
            user: self.defaults.telnet_user.clone(),
            password: self.defaults.telnet_password.clone(),
            web_user: self.defaults.web_user.clone(),
            web_password: self.defaults.web_password.clone(),
        };
        self.worker = Some(Worker::start(self.settings.clone()));
        if let Some(w) = self.worker.as_mut() {
            w.send(Job::Connect);
        }
        self.status = "Подключаюсь…".into();
    }

    fn ensure_worker(&mut self) {
        if self.worker.is_none() {
            self.worker = Some(Worker::start(self.settings.clone()));
        }
    }

    fn refresh(&mut self) {
        if let Some(w) = self.worker.as_mut() {
            if !w.busy {
                w.send(Job::Refresh);
                self.status = "Читаю настройки…".into();
            }
        }
    }

    fn poll_worker(&mut self) {
        let mut results = Vec::new();
        if let Some(w) = self.worker.as_mut() {
            while let Ok(r) = w.rx.try_recv() {
                results.push(r);
            }
            if results.is_empty() && !w.busy {
                // ничего
            }
            if !results.is_empty() && results.iter().any(|r| !matches!(r, Ok(Answer::WebProgress(_)))) {
                w.busy = false;
            }
        }
        for r in results {
            match r {
                Ok(Answer::Ok(msg)) if msg == "Сессия закрыта" => {
                    self.connected = false;
                    self.status = "Отключено".into();
                    self.toast(&msg, true);
                }
                Ok(Answer::Ok(msg)) => {
                    self.connected = true;
                    if let Some(path) = msg.strip_prefix("Сохранено: ") {
                        self.restore_file = path.trim().to_string();
                        self.restore_report.clear();
                    }
                    self.toast(&msg, true);
                    self.status = "Готово".into();
                    // После изменения настроек обновить данные.
                    self.refresh_later();
                }
                Ok(Answer::RestorePreview(text)) => {
                    self.connected = true;
                    self.restore_preview = text;
                    self.status = "Готово".into();
                }
                Ok(Answer::Restore(report)) => {
                    self.connected = true;
                    self.restore_preview.clear();
                    self.restore_report = report.clone();
                    let first = report.lines().next().unwrap_or("Готово").to_string();
                    self.toast(&first, true);
                    self.status = "Готово".into();
                    self.refresh_later();
                }
                Ok(Answer::Notice(msg)) => {
                    self.toast(&msg, true);
                    self.status = "Готово".into();
                    if msg.starts_with("Telnet включён") {
                        self.connect();
                    }
                    if self.web_mode {
                        self.web_status = msg.clone();
                        self.web_log = msg.clone();
                        self.web_reload_note = Some(msg);
                        self.web_auto_load = true;
                        if let Some(w) = self.worker.as_mut() {
                            if !w.busy {
                                w.send(Job::WebLoad);
                            }
                        }
                    }
                }
                Ok(Answer::SetupHost(r)) => match r {
                    Ok(h) => {
                        self.defaults.host = h.clone();
                        let _ = crate::defaults::save_saved(&self.defaults);
                        self.setup_host_note = format!("Найден роутер: {h}");
                        self.toast(&format!("Роутер найден: {h}"), true);
                        if self.setup_chain {
                            self.ensure_worker();
                            if let Some(w) = self.worker.as_mut() {
                                if !w.busy {
                                    w.send(Job::SetupTelnetPassword {
                                        host: self.defaults.host.clone(),
                                        port: self.defaults.telnet_port,
                                        user: self.defaults.telnet_user.clone(),
                                        web_user: self.defaults.web_user.clone(),
                                        web_pass: self.defaults.web_password.clone(),
                                    });
                                    self.status = "Проверяю вход по telnet…".into();
                                }
                            }
                        }
                    }
                    Err(e) => {
                        self.setup_host_note = e.clone();
                        self.setup_chain = false;
                        self.status = "Ошибка".into();
                        self.toast(&e, false);
                    }
                },
                Ok(Answer::SetupWeb(r)) => match r {
                    Ok(m) => {
                        self.setup_web_note = m.clone();
                        self.status = "Готово".into();
                        self.toast(&m, true);
                    }
                    Err(e) => {
                        self.setup_web_note = e.clone();
                        self.status = "Ошибка".into();
                        self.toast(&e, false);
                    }
                },
                Ok(Answer::SetupEnable(r)) => match r {
                    Ok(m) => {
                        self.setup_access_note = m.clone();
                        self.status = "Готово".into();
                        self.toast(&m, true);
                    }
                    Err(e) => {
                        self.setup_access_note = e.clone();
                        self.status = "Ошибка".into();
                        self.toast(&e, false);
                    }
                },
                Ok(Answer::SetupPassword(r)) => match r {
                    Ok(p) => {
                        self.defaults.telnet_password = p.clone();
                        let _ = crate::defaults::save_saved(&self.defaults);
                        self.setup_pass_note = "Получен автоматически: PON SN устройства из веб-интерфейса".into();
                        self.toast("Пароль telnet получен автоматически", true);
                        if self.setup_chain {
                            self.connect();
                        }
                    }
                    Err(e) => {
                        self.setup_pass_note = e.clone();
                        self.setup_chain = false;
                        self.status = "Ошибка".into();
                        self.toast(&e, false);
                    }
                },
                Ok(Answer::Refreshed(data)) => {
                    self.connected = true;
                    let mgts = crate::setup::mgts_from_tables(&data.tables);
                    self.apply_refresh(*data);
                    if let Some((u, p)) = mgts {
                        self.setup_mgts_pass = p.clone();
                        self.setup_mgts_note = format!("Получен из конфигурации: логин {u}, пароль {p}");
                    }
                    if self.setup_chain {
                        self.setup_chain = false;
                        self.setup_pass_note = "Вход по telnet выполнен".into();
                        self.setup_access_note = "Telnet работает".into();
                        self.toast("Настройка завершена: программа подключилась к роутеру", true);
                    }
                    self.status = "Готово".into();
                }
                Ok(Answer::Text(t)) => {
                    if self.page == Page::Backup || self.page == Page::Web {
                        self.web_log = t.clone();
                        self.web_status = "Готово".into();
                        self.status = "Готово".into();
                        let first = t.lines().next().unwrap_or("Готово").trim();
                        self.toast(first, true);
                    } else if self.web_mode {
                        self.diag_output = t;
                        self.web_status = "Готово".into();
                        self.status = "Готово".into();
                    } else {
                        self.connected = true;
                        self.diag_output = t;
                        self.status = "Готово".into();
                    }
                }
                Ok(Answer::WebBackupSaved(msg)) => {
                    if !self.web_log.is_empty() && !self.web_log.ends_with('\n') {
                        self.web_log.push('\n');
                    }
                    self.web_log.push_str(&msg);
                    self.web_status = "Готово".into();
                    self.status = "Готово".into();
                    self.toast("Резервная копия сохранена", true);
                }
                Ok(Answer::WebBackupErr(e)) => {
                    let line = format!("Ошибка сохранения копии: {e}");
                    if !self.web_log.is_empty() && !self.web_log.ends_with('\n') {
                        self.web_log.push('\n');
                    }
                    self.web_log.push_str(&line);
                    let first = e.lines().next().unwrap_or("Ошибка").trim();
                    let short: String = first.chars().take(60).collect();
                    self.web_status = if first.chars().count() > 60 {
                        format!("Ошибка: {short}…")
                    } else {
                        format!("Ошибка: {first}")
                    };
                    self.status = "Ошибка".into();
                    self.toast(&line, false);
                }
                Ok(Answer::WebProgress(msg)) => {
                    if !self.web_log.is_empty() && !self.web_log.ends_with('\n') {
                        self.web_log.push('\n');
                    }
                    self.web_log.push_str(&msg);
                    self.web_status = msg;
                }
                Ok(Answer::WebRestorePreview(text)) => {
                    self.web_restore_preview = text;
                    self.web_status = "Готово".into();
                    self.status = "Готово".into();
                }
                Ok(Answer::WebRestoreResult { ok, text }) => {
                    self.web_mode = true;
                    self.web_reload_note = None;
                    self.web_log = text;
                    self.web_status = if ok {
                        "Настройки восстановлены из копии".into()
                    } else {
                        "Восстановление не выполнено".into()
                    };
                    self.status = if ok { "Готово".into() } else { "Ошибка".into() };
                    self.toast(&self.web_status.clone(), ok);
                    self.refresh_later();
                }
                Ok(Answer::Web(data, msg)) => {
                    self.web_mode = true;
                    let d = *data;
                    self.fill_passport(&d.pon_sn, &d.serial, &d.mac);
                    self.web_data = Some(d);
                    let note = self.web_reload_note.take();
                    let text = note.clone().unwrap_or_else(|| msg.clone());
                    self.web_status = text.clone();
                    self.web_log = text;
                    self.status = "Готово".into();
                    if note.is_none() {
                        self.toast(&msg, true);
                    }
                    if msg.starts_with("Правило") && (msg.contains("сохранено") || msg.contains("добавлено") || msg.contains("удалено")) {
                        self.port_form = Default::default();
                        self.port_edit = None;
                    }
                    if msg.starts_with("Привязка") && (msg.contains("добавлена") || msg.contains("удалена")) {
                        self.bind_form_ip.clear();
                        self.bind_form_mac.clear();
                        self.bind_form_name.clear();
                    }
                }
                Ok(Answer::WebUpdate { rules, binds, wifi, msg }) => {
                    if self.web_data.is_some() {
                        self.web_mode = true;
                    }
                    if let Some(d) = self.web_data.as_mut() {
                        if let Some(r) = rules {
                            d.rules = r;
                        }
                        if let Some(b) = binds {
                            d.binds = b;
                        }
                        if let Some(w) = wifi {
                            d.wifi = w;
                        }
                    }
                    self.web_status = msg.clone();
                    self.web_log = msg.clone();
                    self.status = "Готово".into();
                    self.toast(&msg, true);
                    if msg.starts_with("Правило") && (msg.contains("сохранено") || msg.contains("добавлено") || msg.contains("удалено")) {
                        self.port_form = Default::default();
                        self.port_edit = None;
                    }
                    if msg.starts_with("Привязка") && (msg.contains("добавлена") || msg.contains("удалена")) {
                        self.bind_form_ip.clear();
                        self.bind_form_mac.clear();
                        self.bind_form_name.clear();
                    }
                    if msg.starts_with("Wi-Fi") {
                        self.wifi_web_edit = None;
                        self.wifi_web_essid.clear();
                        self.wifi_web_psk.clear();
                    }
                }
                Err(e) => {
                    self.web_reload_note = None;
                    self.toast(&e, false);
                    self.status = format!("Ошибка: {e}");
                    if self.page == Page::Backup || self.page == Page::Web || self.web_mode {
                        self.web_log = format!("Ошибка: {e}");
                        let first = e.lines().next().unwrap_or("Ошибка").trim();
                        let short: String = first.chars().take(60).collect();
                        self.web_status = if first.chars().count() > 60 {
                            format!("Ошибка: {short}…")
                        } else {
                            format!("Ошибка: {first}")
                        };
                    }
                    if e.contains("подключ") || e.contains("Связь потеряна") {
                        self.connected = false;
                    }
                }
            }
        }
    }

    fn refresh_later(&mut self) {
        self.last_refresh = 0.0;
    }

    /// Заполнить пустые поля паспорта устройства данными с роутера.
    fn fill_passport(&mut self, pon_sn: &str, serial: &str, mac: &str) {
        if self.defaults.pon_sn.trim().is_empty() && !pon_sn.trim().is_empty() {
            self.defaults.pon_sn = pon_sn.trim().to_string();
        }
        if self.defaults.serial.trim().is_empty() && !serial.trim().is_empty() {
            self.defaults.serial = serial.trim().to_string();
        }
        if self.defaults.mac.trim().is_empty() && !mac.trim().is_empty() {
            self.defaults.mac = mac.trim().to_string();
        }
    }

    fn apply_refresh(&mut self, data: RefreshData) {
        let tables = data.tables;
        // Поля, которые можно потерять при обновлении: заполняем, только если пользователь их не менял.
        for i in 0..8 {
            let ssid = tables.cell("WLANCfg", i, "ESSID");
            let psk = tables.cell("WLANPSK", i, "KeyPassphrase");
            if !self.wifi_dirty {
                self.wifi_ssid[i] = ssid;
                self.wifi_psk[i] = psk;
            }
        }
        if !self.lan_min.is_empty() && self.lan_dirty() {
            // оставить ввод пользователя
        } else {
            self.lan_min = tables.cell("DHCPSHostCfg", 0, "MinAddress");
            self.lan_max = tables.cell("DHCPSHostCfg", 0, "MaxAddress");
            let lease: u64 = tables.cell("DHCPSHostCfg", 0, "LeaseTime").parse().unwrap_or(86400);
            self.lan_lease_h = format!("{}", lease / 3600);
            self.lan_domain = tables.cell("DHCPSHostCfg", 0, "DomainName");
            self.lan_dns1 = tables.cell("DHCPSHostCfg", 0, "DNSServers1");
        }
        if !self.dmz_dirty {
            self.dmz_ip = tables.cell("FWDMZ", 0, "InternalHost");
        }
        if !self.ddns_dirty {
            self.ddns_domain = tables.cell("DDNSClient", 0, "DomainName");
            self.ddns_user = tables.cell("DDNSClient", 0, "Username");
            self.ddns_pass = tables.cell("DDNSClient", 0, "Password");
            self.ddns_service = tables.cell("DDNSClient", 0, "Service");
        }
        if !self.ntp_dirty {
            self.ntp1 = tables.cell("SNTP", 0, "NtpServer1");
            self.ntp2 = tables.cell("SNTP", 0, "NtpServer2");
            self.ntp3 = tables.cell("SNTP", 0, "NtpServer3");
        }
        self.tr069_interval = tables.cell("MgtServer", 0, "PeriodicInformInterval");
        // Паспорт устройства: MAC из таблицы LAN, PON SN и серийный номер из пароля telnet
        // (на роутерах МГТС пароль telnet совпадает с PON SN).
        let mac = tables.cell("LAND", 0, "MAC");
        let tel = self.defaults.telnet_password.trim().to_uppercase();
        let tel_like_sn = (tel.starts_with("ZTE") || tel.starts_with("ALCL") || tel.starts_with("HWTC"))
            && tel.len() >= 8
            && tel.len() <= 24;
        let pon = if tel_like_sn { tel } else { String::new() };
        self.fill_passport(&pon, &pon, &mac);
        self.tables = tables;
        self.sys = data.sys;
        self.xml_len = data.xml_len;
    }

    fn lan_dirty(&self) -> bool {
        let lease: u64 = self.tables.cell("DHCPSHostCfg", 0, "LeaseTime").parse().unwrap_or(86400);
        self.lan_min != self.tables.cell("DHCPSHostCfg", 0, "MinAddress")
            || self.lan_max != self.tables.cell("DHCPSHostCfg", 0, "MaxAddress")
            || self.lan_lease_h != format!("{}", lease / 3600)
            || self.lan_domain != self.tables.cell("DHCPSHostCfg", 0, "DomainName")
            || self.lan_dns1 != self.tables.cell("DHCPSHostCfg", 0, "DNSServers1")
    }

    /// Название устройства по IP: из привязок, DHCP-клиентов и ARP.
    fn device_name_by_ip(&self, ip: &str) -> Option<String> {
        let ip = ip.trim();
        if ip.is_empty() {
            return None;
        }
        let mut macs: Vec<String> = Vec::new();
        let n_binds = self.tables.count("DHCPSBind");
        for r in 0..n_binds {
            if self.tables.cell("DHCPSBind", r, "IPAddr").trim() == ip {
                let mac = self.tables.cell("DHCPSBind", r, "MACAddr").trim().to_lowercase();
                if !mac.is_empty() && !macs.contains(&mac) {
                    macs.push(mac);
                }
            }
        }
        for h in &self.sys.hosts {
            if h.ip.trim() == ip {
                let mac = h.mac.trim().to_lowercase();
                if !mac.is_empty() && !macs.contains(&mac) {
                    macs.push(mac);
                }
            }
        }
        for a in &self.sys.arp {
            if a.ip.trim() == ip {
                let mac = a.mac.trim().to_lowercase();
                if !mac.is_empty() && !macs.contains(&mac) {
                    macs.push(mac);
                }
            }
        }
        for mac in &macs {
            if let Some(n) = self.bind_names.get(mac) {
                let n = n.trim();
                if !n.is_empty() {
                    return Some(n.to_string());
                }
            }
        }
        for h in &self.sys.hosts {
            if macs.iter().any(|m| h.mac.trim().eq_ignore_ascii_case(m)) {
                let n = h.name.trim();
                if !n.is_empty() && !n.eq_ignore_ascii_case("wlan0") {
                    return Some(n.to_string());
                }
            }
        }
        None
    }

    // ------------------------------------------------------------------
    // Отрисовка
    // ------------------------------------------------------------------

    fn page_meta(&self) -> (&'static str, &'static str) {
        let pages: &[(Page, &'static str, &'static str)] = if self.web_mode { &WEB_PAGES } else { &Page::ALL };
        for (p, name, icon) in pages.iter() {
            if *p == self.page {
                return (icon, name);
            }
        }
        ("🖥", "Панель управления")
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .exact_width(242.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_SIDE)
                    .inner_margin(egui::Margin::symmetric(12.0, 0.0)),
            )
            .show(ctx, |ui| {
                // Мягкое свечение вверху панели.
                let top = ui.max_rect();
                // Тонкая линия справа.
                ui.painter().vline(
                    top.right(),
                    top.y_range(),
                    egui::Stroke::new(1.0, theme::BORDER),
                );

                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 11.0, theme::ACCENT_DIM);
                    ui.painter().rect_stroke(rect, 11.0, egui::Stroke::new(1.0, theme::ACCENT));
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Z",
                        egui::FontId::proportional(20.0),
                        Color32::WHITE,
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("ZTE F670").size(18.0).strong().color(Color32::WHITE));
                        ui.label(RichText::new("панель управления").size(11.5).color(theme::TEXT_MUTED));
                    });
                });
                ui.add_space(20.0);
                ui.label(RichText::new("  РАЗДЕЛЫ").size(10.5).strong().color(theme::TEXT_MUTED));
                ui.add_space(6.0);

                let pages: &[(Page, &'static str, &'static str)] = if self.web_mode { &WEB_PAGES } else { &Page::ALL };
                let nav_h = (ui.available_height() - 130.0).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("nav_scroll")
                    .max_height(nav_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if self.web_mode {
                            for (p, name, icon) in pages.iter().copied() {
                                if theme::nav_item(ui, icon, name, self.page == p).clicked() {
                                    self.page = p;
                                }
                            }
                        } else {
                            for (group, items) in Page::NAV_GROUPS.iter() {
                                ui.add_space(6.0);
                                ui.label(RichText::new(format!("  {group}")).size(10.0).strong().color(theme::TEXT_MUTED));
                                for p in items.iter().copied() {
                                    let (name, icon) = p.meta();
                                    if theme::nav_item(ui, icon, name, self.page == p).clicked() {
                                        self.page = p;
                                    }
                                }
                            }
                        }
                    });

                // Низ боковой панели: статус подключения.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(12.0);
                    if self.web_mode {
                        if theme::soft_button(ui, "  Отключиться от веба").clicked() {
                            self.web_disconnect();
                        }
                    } else if self.connected {
                        if theme::soft_button(ui, "  Отключиться").clicked() {
                            if let Some(w) = self.worker.as_mut() {
                                w.send(Job::Disconnect);
                            }
                            self.connected = false;
                            self.status = "Отключено".into();
                        }
                    } else if theme::primary_button(ui, "  Подключиться").clicked() {
                        self.connect();
                    }
                    ui.add_space(8.0);
                    let card = egui::Frame::none()
                        .fill(theme::CARD)
                        .stroke(egui::Stroke::new(1.0, theme::BORDER))
                        .rounding(11.0)
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            // Панель снизу рисуется снизу вверх, поэтому адрес идёт первым.
                            let sub = if self.web_mode {
                                format!("{}  •  веб-интерфейс", self.defaults.host)
                            } else {
                                format!("{}  •  порт {}", self.defaults.host, self.defaults.telnet_port)
                            };
                            ui.label(RichText::new(sub).size(11.5).color(theme::TEXT_MUTED));
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                let (c, t) = if self.web_mode {
                                    (theme::ACCENT, "Режим: веб-интерфейс")
                                } else if self.connected {
                                    (theme::OK, "Режим: telnet")
                                } else {
                                    (theme::DANGER, "Нет связи")
                                };
                                theme::dot(ui, c, 9.0);
                                ui.add_space(2.0);
                                ui.label(RichText::new(t).size(13.0).strong().color(theme::TEXT));
                            });
                        });
                    let resp = ui.interact(card.response.rect, ui.id().with("mode_card"), egui::Sense::click());
                    resp.on_hover_text("Правая кнопка — сменить режим").context_menu(|ui| self.mode_menu(ui));
                    ui.add_space(6.0);
                });
            });
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("topbar")
            .exact_height(64.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_TOP)
                    .inner_margin(egui::Margin::symmetric(20.0, 0.0)),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    egui::Stroke::new(1.0, theme::BORDER),
                );
                ui.horizontal_centered(|ui| {
                    let (icon, name) = self.page_meta();
                    ui.label(RichText::new(icon).size(17.0).color(theme::ACCENT));
                    ui.label(RichText::new(name).size(17.0).strong().color(Color32::WHITE));
                    ui.add_space(14.0);
                    if self.web_mode {
                        let r = theme::chip_click(ui, theme::ACCENT, "Подключение: веб");
                        r.on_hover_text("Правая кнопка — сменить режим").context_menu(|ui| self.mode_menu(ui));
                    } else if self.connected {
                        let r = theme::chip_click(ui, theme::OK, "Подключение: telnet");
                        r.on_hover_text("Правая кнопка — сменить режим").context_menu(|ui| self.mode_menu(ui));
                        ui.add_space(4.0);
                        theme::chip(ui, theme::OK, &fmt_uptime(self.sys.uptime_sec));
                    } else {
                        let r = theme::chip_click(ui, theme::DANGER, "Не подключено");
                        r.on_hover_text("Правая кнопка — выбрать режим").context_menu(|ui| self.mode_menu(ui));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::primary_button(ui, "🔄  Обновить").clicked() {
                            if self.web_mode {
                                if let Some(w) = self.worker.as_mut() {
                                    if !w.busy {
                                        w.send(Job::WebLoad);
                                        self.web_status = "Обновляю данные…".into();
                                    } else {
                                        self.toast("Подожди: предыдущая операция ещё идёт", false);
                                    }
                                } else {
                                    self.toast("Сначала подключись к роутеру", false);
                                }
                            } else if self.worker.as_ref().map(|w| w.busy).unwrap_or(false) {
                                self.toast("Подожди: предыдущая операция ещё идёт", false);
                            } else {
                                self.refresh();
                            }
                        }
                        if !self.web_mode {
                            if theme::soft_button(ui, "💾  Сохранить всё")
                                .on_hover_text("Записать текущие настройки во флеш-память роутера")
                                .clicked()
                            {
                                if let Some(w) = self.worker.as_mut() {
                                    if !w.busy {
                                        w.send(Job::SaveSettings);
                                        self.status = "Сохраняю настройки…".into();
                                    } else {
                                        self.toast("Подожди: предыдущая операция ещё идёт", false);
                                    }
                                } else {
                                    self.toast("Сначала подключись к роутеру", false);
                                }
                            }
                            let auto_label = if self.auto_refresh { "Авто: вкл" } else { "Авто: выкл" };
                            if theme::soft_button(ui, auto_label).clicked() {
                                self.auto_refresh = !self.auto_refresh;
                            }
                        }
                        ui.add_space(6.0);
                        // Показываем только первую строку, остальное обрезается.
                        let status_line = self.status.lines().next().unwrap_or("");
                        ui.add(
                            egui::Label::new(RichText::new(status_line).size(12.5).color(theme::TEXT_DIM))
                                .truncate(),
                        );
                    });
                });
            });
    }

    fn show_page(&mut self, ctx: &egui::Context) {
        let mut pending: Option<(Vec<WriteCmd>, String)> = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(15, 18, 26)).inner_margin(egui::Margin::same(18.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if self.web_mode {
                        match self.page {
                            Page::Backup => self.page_backup(ui),
                            Page::About => self.page_about(ui),
                            _ => self.web_page(ui),
                        }
                    } else if !self.connected && self.tables.is_empty() && self.page != Page::Backup && self.page != Page::Web && self.page != Page::Setup && self.page != Page::Router {
                        self.welcome(ui);
                    } else {
                        match self.page {
                            Page::Setup => self.page_setup(ui),
                            Page::Dashboard => self.page_dashboard(ui),
                            Page::Wifi => self.page_wifi(ui, &mut pending),
                            Page::Wan => self.page_wan(ui),
                            Page::Lan => self.page_lan(ui, &mut pending),
                            Page::Firewall => self.page_firewall(ui, &mut pending),
                            Page::Ports => self.page_ports(ui, &mut pending),
                            Page::Dmz => self.page_dmz(ui, &mut pending),
                            Page::Services => self.page_services(ui, &mut pending),
                            Page::Users => self.page_users(ui, &mut pending),
                            Page::AdminPass => self.page_admin_pass(ui),
                            Page::Router => self.page_router(ui, &mut pending),
                            Page::System => self.page_system(ui),
                            Page::About => self.page_about(ui),
                            Page::Backup => self.page_backup(ui),
                            Page::Web => self.web_page(ui),
                        }
                    }
                });
            });
        if let Some((writes, label)) = pending {
            self.apply(writes, &label, true);
        }
    }



    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.add_space(48.0);
        ui.vertical_centered(|ui| {
            egui::Frame::none()
                .fill(theme::CARD)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .rounding(20.0)
                .inner_margin(egui::Margin::symmetric(44.0, 36.0))
                .shadow(egui::Shadow {
                    offset: egui::vec2(0.0, 10.0),
                    blur: 30.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(110),
                })
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(68.0, 68.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 20.0, theme::ACCENT_DIM);
                        ui.painter().rect_stroke(rect, 20.0, egui::Stroke::new(1.5, theme::ACCENT));
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Z",
                            egui::FontId::proportional(32.0),
                            Color32::WHITE,
                        );
                        ui.add_space(14.0);
                        ui.label(RichText::new("ZTE F670").size(34.0).strong().color(Color32::WHITE));
                        ui.add_space(2.0);
                        ui.label(RichText::new("Панель управления роутером").size(16.0).color(theme::TEXT_DIM));
                        ui.add_space(20.0);
                        ui.label(
                            RichText::new("Выбери способ подключения. Логин и пароль уже заданы.")
                                .size(13.5)
                                .color(theme::TEXT_DIM),
                        );
                        ui.add_space(16.0);
                        if theme::hero_button(ui, "🔧  Настройка сети", 400.0).clicked() {
                            self.page = Page::Setup;
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Первый запуск? Открой «Настройка сети»: программа сама найдёт роутер и получит пароли.")
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(14.0);
                        if theme::hero_button(ui, "🌐  Подключиться через веб-управление", 400.0).clicked() {
                            self.web_connect();
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Веб-режим: настройки, клиенты, привязки и проброс портов через веб-интерфейс роутера.")
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(14.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("🔌  Подключиться по telnet").size(16.0).strong().color(theme::TEXT),
                                )
                                .fill(Color32::from_rgb(26, 34, 54))
                                .stroke(egui::Stroke::new(1.0, theme::BORDER_HI))
                                .rounding(11.0)
                                .min_size(egui::vec2(400.0, 44.0)),
                            )
                            .clicked()
                        {
                            self.connect();
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Telnet-режим: те же функции через команды роутера. Названия устройств, гипотеза и выбор IP из привязок работают и здесь.")
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(8.0);
                        let host = self.defaults.host.clone();
                        ui.label(
                            RichText::new(format!("Адрес роутера: {host}"))
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                });
        });
    }

    // ---------- Настройка сети (для нового пользователя) ----------

    fn page_setup(&mut self, ui: &mut egui::Ui) {
        theme::page_title(ui, "Настройка сети", "Программа сама найдёт роутер и получит нужные настройки");
        ui.add_space(12.0);
        let mut chain_clicked = false;
        let mut connect_clicked = false;
        let mut to_dashboard = false;
        let mut changed = false;
        let mut send_job: Option<Job> = None;

        panel(ui, "С чего начать", |ui| {
            ui.label(
                RichText::new("Подключи компьютер к роутеру кабелем или по Wi-Fi и нажми «Получить всё автоматически».")
                    .size(13.5)
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new("Программа сама найдёт адрес роутера, получит пароль telnet и пароль mgts. Если что-то не получится, впиши значение вручную в таблице ниже.")
                    .size(12.5)
                    .color(theme::TEXT_DIM),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "Получить всё автоматически").clicked() {
                    chain_clicked = true;
                }
                if theme::soft_button(ui, "Подключиться к роутеру").clicked() {
                    connect_clicked = true;
                }
                if self.connected && theme::soft_button(ui, "Перейти к обзору").clicked() {
                    to_dashboard = true;
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new("Веб-интерфейс: по умолчанию логин user и пароль user. Если они не подходят, впиши свои логин и пароль в таблице ниже.")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        });

        ui.add_space(10.0);
        panel(ui, "Настройки подключения", |ui| {
            egui::Grid::new("setup_grid")
                .num_columns(4)
                .spacing([12.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.label(RichText::new("Настройка").strong());
                    ui.label(RichText::new("Значение").strong());
                    ui.label(RichText::new("Автоматически").strong());
                    ui.label(RichText::new("Результат").strong());
                    ui.end_row();

                    ui.label("Адрес роутера");
                    ui.allocate_ui_with_layout(
                        egui::vec2(210.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            changed |= theme::field(ui, &mut self.defaults.host, 190.0).changed();
                        },
                    );
                    if ui.button("Получить автоматически").clicked() {
                        send_job = Some(Job::SetupHost { extra: self.defaults.host.clone() });
                    }
                    let note = if self.setup_host_note.is_empty() {
                        "обычно 192.168.1.1".to_string()
                    } else {
                        self.setup_host_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();

                    ui.label("Порт telnet");
                    ui.allocate_ui_with_layout(
                        egui::vec2(210.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let mut p = self.defaults.telnet_port as u32;
                            if ui.add(egui::DragValue::new(&mut p).range(1..=65535)).changed() {
                                self.defaults.telnet_port = p as u16;
                                changed = true;
                            }
                        },
                    );
                    if ui.button("Получить автоматически").clicked() {
                        self.defaults.telnet_port = 23;
                        self.setup_port_note = "Стандартный порт telnet — 23".into();
                        changed = true;
                    }
                    let note = if self.setup_port_note.is_empty() {
                        "стандартный порт — 23".to_string()
                    } else {
                        self.setup_port_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();

                    ui.label("Логин веб-интерфейса");
                    ui.allocate_ui_with_layout(
                        egui::vec2(210.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            changed |= theme::field(ui, &mut self.defaults.web_user, 190.0).changed();
                        },
                    );
                    if ui.button("Проверить вход").clicked() {
                        send_job = Some(Job::SetupWebCheck {
                            host: self.defaults.host.clone(),
                            web_user: self.defaults.web_user.clone(),
                            web_pass: self.defaults.web_password.clone(),
                        });
                    }
                    let note = if self.setup_web_note.is_empty() {
                        "обычно user".to_string()
                    } else {
                        self.setup_web_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();

                    ui.label("Пароль веб-интерфейса");
                    ui.allocate_ui_with_layout(
                        egui::vec2(210.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            changed |= theme::field_pw(ui, &mut self.defaults.web_password, 190.0).changed();
                        },
                    );
                    if ui.button("Проверить вход").clicked() {
                        send_job = Some(Job::SetupWebCheck {
                            host: self.defaults.host.clone(),
                            web_user: self.defaults.web_user.clone(),
                            web_pass: self.defaults.web_password.clone(),
                        });
                    }
                    let note = if self.setup_web_note.is_empty() {
                        "обычно user; если не подходит — впиши свой".to_string()
                    } else {
                        self.setup_web_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();

                    ui.label("Логин telnet");
                    ui.allocate_ui_with_layout(
                        egui::vec2(210.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            changed |= theme::field(ui, &mut self.defaults.telnet_user, 190.0).changed();
                        },
                    );
                    if ui.button("Получить автоматически").clicked() {
                        self.defaults.telnet_user = "root".into();
                        self.setup_user_note = "Логин telnet на ZTE F670 — root".into();
                        changed = true;
                    }
                    let note = if self.setup_user_note.is_empty() {
                        "на ZTE F670 — root".to_string()
                    } else {
                        self.setup_user_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();

                    ui.label("Пароль telnet");
                    ui.allocate_ui_with_layout(
                        egui::vec2(210.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            changed |= theme::field_pw(ui, &mut self.defaults.telnet_password, 190.0).changed();
                        },
                    );
                    if ui.button("Получить автоматически").clicked() {
                        send_job = Some(Job::SetupTelnetPassword {
                            host: self.defaults.host.clone(),
                            port: self.defaults.telnet_port,
                            user: self.defaults.telnet_user.clone(),
                            web_user: self.defaults.web_user.clone(),
                            web_pass: self.defaults.web_password.clone(),
                        });
                    }
                    let note = if self.setup_pass_note.is_empty() {
                        "берётся из веб-интерфейса (PON SN)".to_string()
                    } else {
                        self.setup_pass_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();

                    ui.label("Доступ к telnet (LAN)");
                    ui.label(if self.connected { "открыт" } else { "—" });
                    if ui.button("Получить автоматически").clicked() {
                        send_job = Some(Job::SetupEnableTelnet {
                            host: self.defaults.host.clone(),
                            web_user: self.defaults.web_user.clone(),
                            web_pass: self.defaults.web_password.clone(),
                        });
                    }
                    let note = if self.setup_access_note.is_empty() {
                        "включается через веб-интерфейс".to_string()
                    } else {
                        self.setup_access_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();
                });
        });

        ui.add_space(10.0);
        panel(ui, "Пароль mgts и папка для копий", |ui| {
            egui::Grid::new("setup_grid2")
                .num_columns(4)
                .spacing([12.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.label(RichText::new("Настройка").strong());
                    ui.label(RichText::new("Значение").strong());
                    ui.label(RichText::new("Автоматически").strong());
                    ui.label(RichText::new("Результат").strong());
                    ui.end_row();

                    ui.label("Пароль mgts");
                    let mut pass = self.setup_mgts_pass.clone();
                    ui.allocate_ui_with_layout(
                        egui::vec2(210.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            theme::field_ro(ui, &mut pass, 190.0);
                        },
                    );
                    if ui.button("Получить автоматически").clicked() {
                        if let Some((u, p)) = crate::setup::mgts_from_tables(&self.tables) {
                            self.setup_mgts_pass = p.clone();
                            self.setup_mgts_note = format!("Получен из конфигурации: логин {u}, пароль {p}");
                            self.toast("Пароль mgts получен", true);
                        } else if self.connected && !self.tables.is_empty() {
                            self.setup_mgts_note = "Учётная запись mgts в конфигурации не найдена".into();
                            self.toast("Пароль mgts не найден", false);
                        } else {
                            self.setup_mgts_note = "Нужно подключение по telnet: сначала получи пароль telnet и нажми «Подключиться к роутеру»".into();
                            self.toast("Сначала нужно подключиться к роутеру по telnet", false);
                        }
                    }
                    let note = if self.setup_mgts_note.is_empty() {
                        "читается из конфигурации роутера по telnet".to_string()
                    } else {
                        self.setup_mgts_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();

                    ui.label("Папка для резервных копий");
                    ui.allocate_ui_with_layout(
                        egui::vec2(310.0, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            changed |= theme::field(ui, &mut self.cfg_path, 290.0).changed();
                        },
                    );
                    if ui.button("Получить автоматически").clicked() {
                        self.cfg_path = crate::setup::default_backup_dir();
                        self.setup_dir_note = format!("Выбрана папка: {}", self.cfg_path);
                        changed = true;
                    }
                    let note = if self.setup_dir_note.is_empty() {
                        "«Документы» или рабочий стол пользователя".to_string()
                    } else {
                        self.setup_dir_note.clone()
                    };
                    setup_note(ui, &note);
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.label(
                RichText::new("Если значение в поле неверное, его можно исправить вручную прямо в таблице.")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        });

        if changed {
            let _ = crate::defaults::save_saved(&self.defaults);
        }
        if chain_clicked {
            self.setup_chain = true;
            self.cfg_path = crate::setup::default_backup_dir();
            self.setup_dir_note = format!("Выбрана папка: {}", self.cfg_path);
            self.setup_host_note.clear();
            self.setup_web_note.clear();
            self.setup_pass_note.clear();
            self.setup_access_note.clear();
            self.setup_mgts_note.clear();
            self.setup_mgts_pass.clear();
            self.ensure_worker();
            if let Some(w) = self.worker.as_mut() {
                if !w.busy {
                    w.send(Job::SetupHost { extra: self.defaults.host.clone() });
                    self.status = "Ищу роутер…".into();
                } else {
                    self.toast("Подожди: предыдущая операция ещё идёт", false);
                }
            }
        }
        if connect_clicked {
            let _ = crate::defaults::save_saved(&self.defaults);
            self.connect();
        }
        if to_dashboard {
            self.page = Page::Dashboard;
        }
        if let Some(job) = send_job {
            self.ensure_worker();
            match self.worker.as_mut() {
                Some(w) if !w.busy => {
                    self.status = "Настройка…".into();
                    w.send(job);
                }
                _ => self.toast("Подожди: предыдущая операция ещё идёт", false),
            }
        }
    }

    // ---------- Обзор ----------

    fn page_dashboard(&mut self, ui: &mut egui::Ui) {
        theme::page_title(ui, "Обзор", "Состояние роутера и соединений");
        ui.add_space(14.0);

        let cw = ((ui.available_width() - 30.0) / 4.0).max(170.0);
        ui.horizontal_wrapped(|ui| {
            card(ui, "⏱", "Время работы", &fmt_uptime(self.sys.uptime_sec), "с момента включения", Color32::from_rgb(80, 170, 250), cw);
            card(ui, "📈", "Память", &format!("{:.0}%", self.sys.mem_used_pct), &format!("занято {} из {} МБ", (self.sys.mem_total_kb - self.sys.mem_free_kb) / 1024, self.sys.mem_total_kb / 1024), Color32::from_rgb(150, 110, 230), cw);
            if card_click(ui, "📡", "Клиенты Wi-Fi 2.4 ГГц", &format!("{}", self.sys.wifi_clients_24.len()), "нажми, чтобы увидеть список", Color32::from_rgb(90, 200, 140), cw) {
                self.wifi_list = Some(0);
            }
            if card_click(ui, "📶", "Клиенты Wi-Fi 5 ГГц", &format!("{}", self.sys.wifi_clients_5.len()), "нажми, чтобы увидеть список", Color32::from_rgb(70, 190, 200), cw) {
                self.wifi_list = Some(1);
            }
        });
        ui.add_space(16.0);

        ui.columns(2, |cols| {
            panel(&mut cols[0], "Соединение", |ui| {
                info_row(ui, "WAN IP", if self.sys.wan_ip.is_empty() { "—" } else { &self.sys.wan_ip });
                info_row(ui, "Маска WAN", if self.sys.wan_mask.is_empty() { "—" } else { &self.sys.wan_mask });
                info_row(ui, "Шлюз", if self.sys.wan_gw.is_empty() { "—" } else { &self.sys.wan_gw });
                info_row(ui, "IP LAN", if self.sys.lan_ip.is_empty() { "—" } else { &self.sys.lan_ip });
                info_row(ui, "DNS", &if self.sys.dns.is_empty() { "—".into() } else { self.sys.dns.join(", ") });
                info_row(ui, "Маршрут по умолчанию", if self.sys.route_default.is_empty() { "—" } else { &self.sys.route_default });
                info_row(ui, "Время роутера", if self.sys.system_time.is_empty() { "—" } else { &self.sys.system_time });
                info_row(ui, "Load Average", if self.sys.loadavg.is_empty() { "—" } else { &self.sys.loadavg });
            });
            panel(&mut cols[1], "Главное", |ui| {
                let wlan24 = self.tables.cell("WLANCfg", 0, "Enable") == "1";
                let wlan5 = self.tables.cell("WLANCfg", 4, "Enable") == "1";
                info_row(ui, "Wi-Fi 2.4 ГГц", if wlan24 { "включён" } else { "выключен" });
                info_row(ui, "Wi-Fi 5 ГГц", if wlan5 { "включён" } else { "выключен" });
                info_row(ui, "SSID 2.4 ГГц", &self.tables.cell("WLANCfg", 0, "ESSID"));
                info_row(ui, "SSID 5 ГГц", &self.tables.cell("WLANCfg", 4, "ESSID"));
                info_row(ui, "DHCP-сервер", if self.tables.cell("DHCPSHostCfg", 0, "ServerEnable") == "1" { "включён" } else { "выключен" });
                info_row(ui, "UPnP", if self.tables.cell("UPnPCfg", 0, "EnableUPnPIGD") == "1" { "включён" } else { "выключен" });
                info_row(ui, "DDNS", if self.tables.cell("DDNSClient", 0, "Enable") == "1" { "включён" } else { "выключен" });
                info_row(ui, "Telnet", if self.tables.cell("TelnetCfg", 0, "TS_Enable") == "1" { "включён" } else { "выключен" });
                info_row(ui, "TR-069", &format!("интервал {} с", self.tables.cell("MgtServer", 0, "PeriodicInformInterval")));
            });
        });

        ui.add_space(14.0);
        let lan_ports = self.sys.lan_ports.clone();
        panel(ui, "Порты LAN", |ui| {
            if lan_ports.is_empty() {
                ui.label(RichText::new("Данных о портах LAN нет").color(theme::TEXT_DIM));
            } else {
                egui::Grid::new("tel_lan_grid").num_columns(5).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                    for h in ["Порт", "Название", "Статус", "Скорость", "Режим"] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for p in &lan_ports {
                        ui.label(&p.name);
                        let key = p.name.trim().to_lowercase();
                        let mut local = self.lan_names.get(&key).cloned().unwrap_or_default();
                        let resp = theme::field_hint(ui, &mut local, 180.0, "например, компьютер");
                        if resp.changed() {
                            if local.trim().is_empty() {
                                self.lan_names.remove(&key);
                            } else {
                                self.lan_names.insert(key.clone(), local.clone());
                            }
                            let _ = names::save_lan(&self.lan_names);
                        }
                        ui.label(if p.link { "Подключен" } else { "Не подключен" });
                        ui.label(&p.speed);
                        ui.label(&p.duplex);
                        ui.end_row();
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Названия портов LAN хранятся только в программе и на роутер не записываются.")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            }
        });

        ui.add_space(14.0);
        panel(ui, "Проброс портов (активные правила)", |ui| {
            let count = self.tables.count("FWPM");
            let mut any = false;
            for r in 0..count {
                if self.tables.cell("FWPM", r, "Enable") == "1" {
                    any = true;
                    let name = self.tables.cell("FWPM", r, "Name");
                    let ext = self.tables.cell("FWPM", r, "MinExtPort");
                    let ip = self.tables.cell("FWPM", r, "InternalHost");
                    let iport = self.tables.cell("FWPM", r, "MinIntPort");
                    let proto = match self.tables.cell("FWPM", r, "Protocol").as_str() {
                        "0" => "TCP+UDP",
                        "1" => "UDP",
                        _ => "TCP",
                    };
                    let value = match self.device_name_by_ip(&ip) {
                        Some(dev) => format!("порт {ext} -> {ip}:{iport} ({dev})"),
                        None => format!("порт {ext} -> {ip}:{iport}"),
                    };
                    info_row(ui, &format!("[{proto}] {name}"), &value);
                }
            }
            if !any {
                ui.label(RichText::new("Активных правил нет").color(Color32::from_rgb(140, 150, 168)));
            }
        });

        ui.add_space(14.0);
        panel(ui, "Устройства в сети", |ui| {
            let mut arp = self.sys.arp.clone();
            let hosts = self.sys.hosts.clone();
            arp.sort_by_key(|a| a.ip.clone());
            if arp.is_empty() {
                ui.label(RichText::new("Список пуст").color(Color32::from_rgb(140, 150, 168)));
            } else {
                ui.label(RichText::new(format!("Найдено устройств: {}", arp.len())).color(Color32::from_rgb(160, 170, 188)));
                ui.add_space(4.0);
                let mut guess: Option<oui::DeviceGuess> = None;
                egui::Grid::new("arp_grid").striped(true).num_columns(5).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new("IP").strong());
                    ui.label(RichText::new("Устройство").strong());
                    ui.label(RichText::new("MAC").strong());
                    ui.label(RichText::new("Интерфейс").strong());
                    ui.label("");
                    ui.end_row();
                    for a in arp.iter().take(40) {
                        ui.label(&a.ip);
                        let key = a.mac.to_lowercase();
                        let host = hosts.iter().find(|h| h.mac.eq_ignore_ascii_case(&a.mac));
                        let host_name = host.map(|h| h.name.trim().to_string()).unwrap_or_default();
                        let host_ok = !host_name.is_empty() && !host_name.eq_ignore_ascii_case("wlan0");
                        let mut local = self.bind_names.get(&key).cloned().unwrap_or_default();
                        let unnamed = local.trim().is_empty() && !host_ok;
                        let placeholder = if host_ok { host_name.clone() } else { "впиши название".to_string() };
                        let resp = ui
                            .allocate_ui_with_layout(
                                egui::vec2(250.0, 32.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| theme::field_hint(ui, &mut local, 230.0, &placeholder),
                            )
                            .inner;
                        if resp.changed() {
                            if local.trim().is_empty() {
                                self.bind_names.remove(&key);
                            } else {
                                self.bind_names.insert(key.clone(), local.clone());
                            }
                            let _ = names::save(&self.bind_names);
                        }
                        ui.label(&a.mac);
                        ui.label(&a.iface);
                        if unnamed {
                            if ui
                                .button("Что это?")
                                .on_hover_text("Определить устройство по MAC-адресу и имени от роутера")
                                .clicked()
                            {
                                let hostname = host.map(|h| h.name.clone()).unwrap_or_default();
                                let port = host.map(|h| phy_port_label(&h.port)).unwrap_or_default();
                                guess = Some(oui::guess(&a.mac, &hostname, &a.ip, &port));
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
                if let Some(g) = guess {
                    self.device_guess = Some(g);
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Название хранится только в программе и на роутер не записывается. Файл: {}",
                        names::file_display()
                    ))
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            }
        });
    }




    // ---------- Wi-Fi ----------

    fn page_wifi(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        theme::page_title(ui, "Wi-Fi", "Беспроводные сети и их параметры");
        ui.add_space(12.0);

        let radio24 = self.tables.cell("WLANBase", 0, "RadioStatus") == "1";
        let radio5 = self.tables.cell("WLANBase", 1, "RadioStatus") == "1";

        ui.columns(2, |cols| {
            // 2.4 ГГц
            panel(&mut cols[0], "Радио 2.4 ГГц", |ui| {
                let mut r = radio24;
                if toggle(ui, "Включить радио", r, "Выключает Wi-Fi 2.4 ГГц целиком") != r {
                    r = !r;
                    *pending = Some((ops::radio_enable(0, r), "Радио 2.4 ГГц".into()));
                }
                self.channel_row(ui, 0, "Канал 2.4 ГГц", 1, 13, pending);
                let mut bw = self.tables.cell("WLANBase", 0, "BandWidth").parse::<u32>().unwrap_or(0);
                egui::ComboBox::from_label("Ширина канала")
                    .selected_text(if bw == 1 { "40 МГц" } else { "20 МГц" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut bw, 0, "20 МГц");
                        ui.selectable_value(&mut bw, 1, "40 МГц");
                    });
                if bw != self.tables.cell("WLANBase", 0, "BandWidth").parse::<u32>().unwrap_or(0) {
                    *pending = Some((ops::radio_bandwidth(0, bw), "Ширина канала 2.4 ГГц".into()));
                }
                let mut tp = self.tables.cell("WLANBase", 0, "TxPower").parse::<u32>().unwrap_or(100);
                if tp <= 1 {
                    tp = 100;
                }
                ui.horizontal(|ui| {
                    ui.label("Мощность передатчика");
                    if ui.add(egui::Slider::new(&mut tp, 10..=100).suffix("%")).changed() {
                        // Применяем по завершении перетаскивания.
                    }
                    if tp != 100 && ui.button("Применить").clicked() {
                        *pending = Some((ops::radio_txpower(0, tp), "Мощность 2.4 ГГц".into()));
                    }
                });
            });
            // 5 ГГц
            panel(&mut cols[1], "Радио 5 ГГц", |ui| {
                let mut r = radio5;
                if toggle(ui, "Включить радио", r, "Выключает Wi-Fi 5 ГГц целиком") != r {
                    r = !r;
                    *pending = Some((ops::radio_enable(1, r), "Радио 5 ГГц".into()));
                }
                self.channel_row(ui, 1, "Канал 5 ГГц", 36, 165, pending);
                let auto = self.tables.cell("WLANBase", 1, "AutoChannelEnabled") == "1";
                if toggle(ui, "Автовыбор канала", auto, "") != auto {
                    *pending = Some((
                        if auto { ops::radio_channel_fixed(1) } else { ops::radio_channel_auto(1) },
                        "Автовыбор канала 5 ГГц".into(),
                    ));
                }
            });
        });

        ui.add_space(12.0);
        ui.label(RichText::new("Точки доступа (SSID)").size(17.0).strong().color(Color32::from_rgb(120, 200, 255)));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Редактировать точку:");
            for (idx, label) in [(0usize, "2.4G 1"), (1, "2.4G 2"), (2, "2.4G 3"), (3, "2.4G 4"), (4, "5G 1"), (5, "5G 2"), (6, "5G 3"), (7, "5G 4")] {
                ui.selectable_value(&mut self.wifi_edit_row, idx, label);
            }
        });
        ui.add_space(8.0);

        // Карточки всех 8 точек.
        let edit = self.wifi_edit_row;
        for i in 0..8 {
            let on = self.tables.cell("WLANCfg", i, "Enable") == "1";
            let hidden = self.tables.cell("WLANCfg", i, "ESSIDHideEnable") == "1";
            let ssid_cur = self.tables.cell("WLANCfg", i, "ESSID");
            let editing = i == edit;
            egui::Frame::none()
                .fill(if editing { Color32::from_rgb(28, 36, 54) } else { Color32::from_rgb(22, 26, 38) })
                .rounding(8.0)
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Точка {}  ({})", i + 1, if i < 4 { "2.4 ГГц" } else { "5 ГГц" })).size(14.5).strong().color(Color32::WHITE));
                        ui.add_space(10.0);
                        if hidden {
                            ui.label(RichText::new("скрытая").color(Color32::from_rgb(230, 180, 80)));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut en = on;
                            if switch_row(ui, &mut en, "Включена").changed() {
                                *pending = Some((ops::wifi_enable(i, en), format!("Wi-Fi точка {}", i + 1)));
                            }
                        });
                    });
                    if editing {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("Имя сети (SSID):");
                            let resp = theme::field(ui, &mut self.wifi_ssid[i], 240.0);
                            if resp.changed() {
                                self.wifi_dirty = true;
                            }
                        });
                        if self.wifi_ssid[i] != ssid_cur && !self.wifi_ssid[i].is_empty() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("Сейчас в роутере: {ssid_cur}")).size(12.0).color(Color32::from_rgb(140, 148, 165)));
                                if ui.button("Применить имя").clicked() {
                                    let v = self.wifi_ssid[i].clone();
                                    *pending = Some((ops::wifi_ssid(i, &v), format!("SSID точки {}", i + 1)));
                                    self.wifi_dirty = false;
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.label("Пароль:");
                            if theme::field_pw(ui, &mut self.wifi_psk[i], 240.0).changed() {
                                self.wifi_dirty = true;
                            }
                        });
                        let cur_psk = self.tables.cell("WLANPSK", i, "KeyPassphrase");
                        if self.wifi_psk[i] != cur_psk {
                            ui.horizontal(|ui| {
                                let len_ok = (8..=63).contains(&self.wifi_psk[i].len());
                                if !len_ok {
                                    ui.label(RichText::new("Пароль должен быть от 8 до 63 символов").color(Color32::from_rgb(240, 120, 120)));
                                }
                                let btn = ui.add_enabled(len_ok, egui::Button::new("Применить пароль"));
                                if btn.clicked() {
                                    let v = self.wifi_psk[i].clone();
                                    self.wifi_dirty = false;
                                    *pending = Some((ops::wifi_psk(i, &v), format!("Пароль точки {}", i + 1)));
                                }
                            });
                        }
                        let mut h = hidden;
                        if switch_row(ui, &mut h, "Скрывать имя сети (SSID)").changed() {
                            *pending = Some((ops::wifi_hidden(i, h), format!("Скрытость точки {}", i + 1)));
                        }
                        let iso = self.tables.cell("WLANCfg", i, "VapIsolationEnable") == "1";
                        let mut iso_v = iso;
                        if switch_row(ui, &mut iso_v, "Изоляция клиентов (они не видят друг друга)").changed() {
                            *pending = Some((ops::wifi_isolate(i, iso_v), format!("Изоляция точки {}", i + 1)));
                        }
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("SSID: {ssid_cur}")).color(Color32::from_rgb(190, 198, 214)));
                            ui.add_space(12.0);
                            ui.label(RichText::new(format!("Пароль: {}", "•".repeat(cur_psk_len(self.tables.cell("WLANPSK", i, "KeyPassphrase").as_str())))) .color(Color32::from_rgb(150, 158, 174)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Изменить").clicked() {
                                    self.wifi_edit_row = i;
                                }
                            });
                        });
                    }
                });
            ui.add_space(6.0);
        }

        ui.add_space(12.0);
        let mut clients: Vec<(String, crate::sysinfo::WifiClient)> = Vec::new();
        for c in self.sys.wifi_clients_24.iter() {
            clients.push(("2.4 ГГц".to_string(), c.clone()));
        }
        for c in self.sys.wifi_clients_5.iter() {
            clients.push(("5 ГГц".to_string(), c.clone()));
        }
        let hosts = self.sys.hosts.clone();
        let arp = self.sys.arp.clone();
        panel(ui, "Wi-Fi клиенты (сейчас в сети)", |ui| {
            if clients.is_empty() {
                ui.label(RichText::new("Нет подключённых Wi-Fi клиентов").color(theme::TEXT_DIM));
            } else {
                egui::Grid::new("tel_wifi_clients_grid").num_columns(6).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                    for h in ["Диапазон", "Устройство", "MAC-адрес", "IP-адрес", "Сигнал (дБм)", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    let mut guess: Option<oui::DeviceGuess> = None;
                    for (band, c) in &clients {
                        ui.label(band);
                        let key = c.mac.to_lowercase();
                        let host = hosts.iter().find(|h| h.mac.eq_ignore_ascii_case(&c.mac));
                        let host_name = host.map(|h| h.name.trim().to_string()).unwrap_or_default();
                        let host_ok = !host_name.is_empty() && !host_name.eq_ignore_ascii_case("wlan0");
                        let mut local = self.bind_names.get(&key).cloned().unwrap_or_default();
                        let unnamed = local.trim().is_empty() && !host_ok;
                        let placeholder = if host_ok { host_name.clone() } else { "впиши название".to_string() };
                        let resp = ui
                            .allocate_ui_with_layout(
                                egui::vec2(280.0, 32.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| theme::field_hint(ui, &mut local, 260.0, &placeholder),
                            )
                            .inner;
                        if resp.changed() {
                            if local.trim().is_empty() {
                                self.bind_names.remove(&key);
                            } else {
                                self.bind_names.insert(key.clone(), local.clone());
                            }
                            let _ = names::save(&self.bind_names);
                        }
                        ui.label(&c.mac);
                        let ip = host
                            .map(|h| h.ip.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .or_else(|| arp.iter().find(|a| a.mac.eq_ignore_ascii_case(&c.mac)).map(|a| a.ip.clone()))
                            .unwrap_or_default();
                        if ip.is_empty() {
                            ui.label(RichText::new("—").color(theme::TEXT_DIM));
                        } else {
                            ui.label(&ip);
                        }
                        ui.label(&c.rssi);
                        if unnamed {
                            if ui
                                .button("Что это?")
                                .on_hover_text("Определить устройство по MAC-адресу и имени от роутера")
                                .clicked()
                            {
                                let hostname = host.map(|h| h.name.clone()).unwrap_or_default();
                                let port = host
                                    .map(|h| phy_port_label(&h.port))
                                    .unwrap_or_else(|| format!("SSID {}", band));
                                guess = Some(oui::guess(&c.mac, &hostname, &ip, &port));
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                    if let Some(g) = guess {
                        self.device_guess = Some(g);
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Название хранится только в программе и на роутер не записывается. Оно же показывается в списках устройств. Файл: {}",
                        names::file_display()
                    ))
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            }
        });
    }

    fn channel_row(&self, ui: &mut egui::Ui, idx: usize, label: &str, from: u32, to: u32, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        let auto = self.tables.cell("WLANBase", idx, "AutoChannelEnabled") == "1";
        let cur = self.tables.cell("WLANBase", idx, "Channel").parse::<u32>().unwrap_or(from);
        ui.horizontal(|ui| {
            ui.label(label);
            let mut chosen = cur;
            egui::ComboBox::from_id_salt(format!("chan{idx}"))
                .selected_text(if auto { format!("авто (сейчас {cur})") } else { format!("{cur}") })
                .show_ui(ui, |ui| {
                    for ch in from..=to {
                        ui.selectable_value(&mut chosen, ch, format!("{ch}"));
                    }
                });
            if chosen != cur {
                *pending = Some((ops::radio_channel(idx, chosen), format!("Канал {}", if idx == 0 { "2.4 ГГц" } else { "5 ГГц" })));
            }
            if auto {
                ui.label(RichText::new("авто").size(12.0).color(theme::TEXT_MUTED));
            }
        });
    }

    // ---------- WAN ----------

    fn page_wan(&mut self, ui: &mut egui::Ui) {
        theme::page_title(ui, "WAN и интернет", "WAN-соединения задаёт станция МГТС (OMCI). Вручную их лучше не менять.");
        ui.add_space(12.0);

        let n = self.tables.count("WANC");
        for r in 0..n {
            let name = self.tables.cell("WANC", r, "WANCName");
            let view = self.tables.cell("WANC", r, "ViewName");
            let vlan = self.tables.cell("WANC", r, "VLANID");
            let serv = self.tables.cell("WANC", r, "StrServList");
            let nat = self.tables.cell("WANC", r, "IsNAT");
            let gw = self.tables.cell("WANC", r, "IsDefGW");
            let en = self.tables.cell("WANC", r, "Enable");
            let conn = self.tables.cell("WANC", r, "ConnType");
            panel(ui, &format!("Соединение {r}: {name}"), |ui| {
                info_row(ui, "Службы", &serv);
                info_row(ui, "VLAN", if vlan.is_empty() { "—" } else { &vlan });
                info_row(ui, "Тип", match conn.as_str() { "1" => "DHCP", "2" => "PPPoE", "4" => "Bridge", _ => &conn });
                info_row(ui, "NAT", if nat == "1" { "включён" } else { "выключен" });
                info_row(ui, "Шлюз по умолчанию", if gw == "1" { "да" } else { "нет" });
                info_row(ui, "Включено", if en == "1" { "да" } else { "нет" });
                info_row(ui, "View", &view);
            });
            ui.add_space(8.0);
        }

        ui.add_space(8.0);
        panel(ui, "IP-адрес от провайдера", |ui| {
            info_row(ui, "IP", if self.sys.wan_ip.is_empty() { "—" } else { &self.sys.wan_ip });
            info_row(ui, "Маска", if self.sys.wan_mask.is_empty() { "—" } else { &self.sys.wan_mask });
            info_row(ui, "Шлюз", if self.sys.wan_gw.is_empty() { "—" } else { &self.sys.wan_gw });
            info_row(ui, "DNS", &if self.sys.dns.is_empty() { "—".into() } else { self.sys.dns.join(", ") });
            ui.add_space(4.0);
            ui.label(RichText::new("Эти значения приходят по DHCP. Их нельзя задать вручную.").size(12.0).color(Color32::from_rgb(140, 148, 165)));
        });
        ui.add_space(8.0);
        panel(ui, "Проверка связи (только чтение)", |ui| {
            ui.label(RichText::new("Адрес роутера в LAN: ").size(13.0));
            info_row(ui, "IP роутера", if self.sys.lan_ip.is_empty() { "—" } else { &self.sys.lan_ip });
            info_row(ui, "Маска LAN", if self.sys.lan_mask.is_empty() { "—" } else { &self.sys.lan_mask });
        });
    }

    // ---------- LAN ----------

    fn page_lan(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        theme::page_title(ui, "LAN и DHCP", "Локальная сеть и раздача адресов");
        ui.add_space(12.0);

        panel(ui, "DHCP-сервер", |ui| {
            let en = self.tables.cell("DHCPSHostCfg", 0, "ServerEnable") == "1";
            if toggle(ui, "Включить DHCP-сервер", en, "Раздаёт IP-адреса устройствам в локальной сети") != en {
                *pending = Some((ops::dhcp_enable(!en), "DHCP-сервер".into()));
            }
            ui.add_space(8.0);
            egui::Grid::new("dhcp_grid").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                ui.label("Начало пула");
                theme::field(ui, &mut self.lan_min, 180.0);
                ui.end_row();
                ui.label("Конец пула");
                theme::field(ui, &mut self.lan_max, 180.0);
                ui.end_row();
                ui.label("Время аренды (часы)");
                theme::field(ui, &mut self.lan_lease_h, 180.0);
                ui.end_row();
                ui.label("Домен");
                theme::field(ui, &mut self.lan_domain, 180.0);
                ui.end_row();
                ui.label("DNS-сервер 1");
                theme::field(ui, &mut self.lan_dns1, 180.0);
                ui.end_row();
            });
            ui.add_space(6.0);
            if ui.button("Применить настройки DHCP").clicked() {
                match self.lan_lease_h.trim().parse::<u32>() {
                    Ok(h) if h > 0 && h <= 8784 => {
                        let lease = h.saturating_mul(3600);
                        let mut writes = ops::dhcp_range(&self.lan_min, &self.lan_max);
                        writes.extend(ops::dhcp_lease(lease));
                        writes.extend(ops::dhcp_domain(&self.lan_domain));
                        writes.extend(ops::dhcp_dns1(&self.lan_dns1));
                        *pending = Some((writes, "DHCP".into()));
                    }
                    _ => {
                        self.toast("Время аренды DHCP: впиши целое число часов от 1 до 8784", false);
                    }
                }
            }
        });

        ui.add_space(10.0);
        panel(ui, "Привязка IP к MAC (статические адреса)", |ui| {
            let n = self.tables.count("DHCPSBind");
            let hosts = self.sys.hosts.clone();
            let mut guess: Option<oui::DeviceGuess> = None;
            egui::ScrollArea::horizontal().id_salt("dhcp_bind").show(ui, |ui| {
                egui::Grid::new("bind_grid").striped(true).num_columns(5).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new("IP").strong());
                    ui.label(RichText::new("MAC").strong());
                    ui.label(RichText::new("Название").strong());
                    ui.label(RichText::new("Вкл").strong());
                    ui.label("");
                    ui.end_row();
                    for r in 0..n {
                        let ip = self.tables.cell("DHCPSBind", r, "IPAddr");
                        let mac = self.tables.cell("DHCPSBind", r, "MACAddr");
                        if ip.trim().is_empty() && mac.trim().is_empty() {
                            continue;
                        }
                        let en = self.tables.cell("DHCPSBind", r, "Enable") == "1";
                        ui.label(&ip);
                        ui.label(&mac);
                        let key = mac.to_lowercase();
                        let host = hosts.iter().find(|h| h.mac.eq_ignore_ascii_case(&mac));
                        let host_name = host.map(|h| h.name.trim().to_string()).unwrap_or_default();
                        let host_ok = !host_name.is_empty() && !host_name.eq_ignore_ascii_case("wlan0");
                        let mut local = self.bind_names.get(&key).cloned().unwrap_or_default();
                        let unnamed = local.trim().is_empty() && !host_ok;
                        let placeholder = if host_ok { host_name.clone() } else { "например, ноутбук".to_string() };
                        let shown = if local.trim().is_empty() { &placeholder } else { &local };
                        let name_w = (shown.chars().count() as f32 * 8.5 + 24.0).clamp(260.0, 640.0);
                        let resp = ui
                            .allocate_ui_with_layout(
                                egui::vec2(name_w + 20.0, 32.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| theme::field_hint(ui, &mut local, name_w, &placeholder),
                            )
                            .inner;
                        if resp.changed() {
                            if local.trim().is_empty() {
                                self.bind_names.remove(&key);
                            } else {
                                self.bind_names.insert(key.clone(), local.clone());
                            }
                            let _ = names::save(&self.bind_names);
                        }
                        let mut v = en;
                        if theme::switch(ui, &mut v).changed() {
                            *pending = Some((ops::dev_bind_enable(r, v), format!("Привязка {ip}")));
                        }
                        if unnamed {
                            if ui
                                .button("Что это?")
                                .on_hover_text("Определить устройство по MAC-адресу и имени от роутера")
                                .clicked()
                            {
                                let hostname = host.map(|h| h.name.clone()).unwrap_or_default();
                                let port = host.map(|h| phy_port_label(&h.port)).unwrap_or_default();
                                guess = Some(oui::guess(&mac, &hostname, &ip, &port));
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            });
            if let Some(g) = guess {
                self.device_guess = Some(g);
            }
            if n > 0 {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Название хранится только в программе и на роутер не записывается. Оно же показывается у Wi-Fi клиентов и в списке устройств. Файл: {}",
                        names::file_display()
                    ))
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            }
        });

        ui.add_space(10.0);
        panel(ui, "Локальная сеть", |ui| {
            info_row(ui, "IP роутера", if self.sys.lan_ip.is_empty() { "—" } else { &self.sys.lan_ip });
            info_row(ui, "Маска", if self.sys.lan_mask.is_empty() { "—" } else { &self.sys.lan_mask });
            info_row(ui, "Устройств в сети", &format!("{}", self.sys.arp.len()));
            info_row(ui, "Клиентов Wi-Fi 2.4 ГГц", &format!("{}", self.sys.wifi_clients_24.len()));
            info_row(ui, "Клиентов Wi-Fi 5 ГГц", &format!("{}", self.sys.wifi_clients_5.len()));
        });
    }

    // ---------- Брандмауэр ----------

    fn page_firewall(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        theme::page_title(ui, "Брандмауэр", "Защита и правила фильтрации");
        ui.add_space(12.0);

        panel(ui, "Уровень защиты", |ui| {
            let lvl = self.tables.cell("FWLevel", 0, "Level").parse::<u32>().unwrap_or(1);
            ui.horizontal(|ui| {
                ui.label("Уровень:");
                for (v, name) in [(1u32, "Низкий"), (2, "Средний"), (3, "Высокий")] {
                    if ui.selectable_label(lvl == v, name).clicked() && lvl != v {
                        *pending = Some((ops::firewall_level(v), format!("Уровень защиты: {name}")));
                    }
                }
            });
            ui.add_space(6.0);
            let nat = self.tables.cell("FWLevel", 0, "NatPower") == "1";
            if toggle(ui, "NAT (общий внешний IP для всех устройств)", nat, "Обычно должен быть включён") != nat {
                *pending = Some((ops::firewall_nat(!nat), "NAT".into()));
            }
            let anti = self.tables.cell("FWLevel", 0, "AntiAttack") == "1";
            if toggle(ui, "Защита от сетевых атак", anti, "") != anti {
                *pending = Some((ops::firewall_antiddos(!anti), "Защита от атак".into()));
            }
        });

        ui.add_space(10.0);
        panel(ui, "ALG (обработка протоколов)", |ui| {
            let alg = ["IsSIPAlg", "IsFTPAlg", "IsH323Alg", "IsRTSPAlg", "IsL2TPAlg", "IsPPTPAlg", "IsTFTPAlg"];
            let names = ["SIP (телефония)", "FTP", "H.323", "RTSP", "L2TP", "PPTP", "TFTP"];
            for (i, f) in alg.iter().enumerate() {
                let on = self.tables.cell("FWALG", 0, f) == "1";
                let mut v = on;
                if switch_row(ui, &mut v, names[i]).changed() {
                    *pending = Some((vec![WriteCmd { table: "FWALG".into(), row: 0, field: f.to_string(), value: if v { "1".into() } else { "0".into() } }], names[i].into()));
                }
            }
        });

        ui.add_space(10.0);
        ui.label(RichText::new("Пользовательские правила").size(16.0).strong().color(Color32::from_rgb(120, 200, 255)));
        ui.label(RichText::new("Служебные правила прошивки. Меняй осторожно: можно потерять доступ к веб-интерфейсу.").size(12.5).color(Color32::from_rgb(200, 170, 110)));
        ui.add_space(6.0);
        let n = self.tables.count("FWCustom");
        egui::Grid::new("fwc_grid").striped(true).num_columns(5).spacing([12.0, 4.0]).show(ui, |ui| {
            ui.label(RichText::new("Правило").strong());
            ui.label(RichText::new("Протокол").strong());
            ui.label(RichText::new("Уровень").strong());
            ui.label(RichText::new("Вкл").strong());
            ui.label(RichText::new("Действие").strong());
            ui.end_row();
            for r in 0..n {
                let name = self.tables.cell("FWCustom", r, "Name");
                if name.is_empty() {
                    continue;
                }
                let proto = match self.tables.cell("FWCustom", r, "Protocol").as_str() {
                    "1" => "TCP",
                    "2" => "UDP",
                    "3" => "ICMP",
                    "4" => "IP",
                    _ => "—",
                };
                let lvl = self.tables.cell("FWCustom", r, "Level");
                let en = self.tables.cell("FWCustom", r, "Enable") == "1";
                let tgt = self.tables.cell("FWCustom", r, "FilterTarget");
                ui.label(&name);
                ui.label(proto);
                ui.label(&lvl);
                let mut v = en;
                if theme::switch(ui, &mut v).changed() {
                    if name.starts_with("AllowPing") || name.contains("Forbid") {
                        self.danger(
                            "Изменить правило брандмауэра",
                            &format!("Правило «{name}». Изменение может закрыть или открыть доступ к роутеру. Продолжить?"),
                            vec![WriteCmd { table: "FWCustom".into(), row: r, field: "Enable".into(), value: if v { "1".into() } else { "0".into() } }],
                            true,
                            None,
                        );
                    } else {
                        *pending = Some((vec![WriteCmd { table: "FWCustom".into(), row: r, field: "Enable".into(), value: if v { "1".into() } else { "0".into() } }], format!("Правило {name}")));
                    }
                }
                ui.label(if tgt == "1" { "Разрешить" } else { "Запретить" });
                ui.end_row();
            }
        });
    }

    // ---------- Проброс портов ----------

    fn page_ports(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        theme::page_title(ui, "Проброс портов", "Правила перенаправления портов с интернета на устройства в локальной сети");
        ui.add_space(12.0);

        let n = self.tables.count("FWPM");
        egui::Grid::new("pm_grid").striped(true).num_columns(7).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label(RichText::new("Название").strong());
            ui.label(RichText::new("Протокол").strong());
            ui.label(RichText::new("Внеш. порт").strong());
            ui.label(RichText::new("Внутр. адрес").strong());
            ui.label(RichText::new("Внутр. порт").strong());
            ui.label(RichText::new("Вкл").strong());
            ui.label("");
            ui.end_row();
            for r in 0..n {
                let name = self.tables.cell("FWPM", r, "Name");
                if name.is_empty() {
                    continue;
                }
                let proto = match self.tables.cell("FWPM", r, "Protocol").as_str() {
                    "0" => "TCP+UDP",
                    "1" => "UDP",
                    "2" => "TCP",
                    _ => "—",
                };
                let en = self.tables.cell("FWPM", r, "Enable") == "1";
                ui.label(&name);
                ui.label(proto);
                ui.label(self.tables.cell("FWPM", r, "MinExtPort"));
                ui.label(self.tables.cell("FWPM", r, "InternalHost"));
                ui.label(self.tables.cell("FWPM", r, "MinIntPort"));
                let mut v = en;
                if theme::switch(ui, &mut v).changed() {
                    if !v && name.contains("RDP") {
                        self.danger("Выключить проброс портов", &format!("Правило «{name}» будет выключено. RDP из интернета перестанет работать. Продолжить?"), ops::portmap_enable(r, false), true, None);
                    } else {
                        *pending = Some((ops::portmap_enable(r, v), format!("Правило {name}")));
                    }
                }
                if ui.small_button("Изменить").clicked() {
                    self.port_edit_row = r;
                    self.port_edit_name = name.clone();
                    self.port_edit_proto = self.tables.cell("FWPM", r, "Protocol").parse().unwrap_or(2);
                    self.port_edit_ext = self.tables.cell("FWPM", r, "MinExtPort");
                    self.port_edit_ip = self.tables.cell("FWPM", r, "InternalHost");
                    self.port_edit_int = self.tables.cell("FWPM", r, "MinIntPort");
                }
                ui.end_row();
            }
        });

        ui.add_space(14.0);
        let n_binds = self.tables.count("DHCPSBind");
        let bind_opts: Vec<(String, String, String)> = (0..n_binds)
            .filter_map(|r| {
                let ip = self.tables.cell("DHCPSBind", r, "IPAddr").trim().to_string();
                let mac = self.tables.cell("DHCPSBind", r, "MACAddr").trim().to_string();
                if ip.is_empty() || mac.is_empty() {
                    return None;
                }
                let nm = self
                    .bind_names
                    .get(&mac.to_lowercase())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                Some((ip, mac, nm))
            })
            .collect();
        panel(ui, &format!("Редактировать правило №{}", self.port_edit_row + 1), |ui| {
            egui::Grid::new("pm_edit").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Название");
                theme::field(ui, &mut self.port_edit_name, 220.0);
                ui.end_row();
                ui.label("Протокол");
                egui::ComboBox::from_id_salt("pm_proto")
                    .selected_text(match self.port_edit_proto { 0 => "TCP+UDP", 1 => "UDP", 2 => "TCP", _ => "?" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.port_edit_proto, 2, "TCP");
                        ui.selectable_value(&mut self.port_edit_proto, 1, "UDP");
                        ui.selectable_value(&mut self.port_edit_proto, 0, "TCP+UDP");
                    });
                ui.end_row();
                ui.label("Внешний порт");
                theme::field(ui, &mut self.port_edit_ext, 220.0);
                ui.end_row();
                ui.label("Внутренний адрес");
                ui.horizontal(|ui| {
                    theme::field(ui, &mut self.port_edit_ip, 150.0);
                    let cur_ip = self.port_edit_ip.trim().to_string();
                    let cur = bind_opts.iter().find(|(ip, _, _)| ip.trim() == cur_ip);
                    let sel_text = match cur {
                        Some((ip, mac, nm)) => {
                            if nm.is_empty() {
                                format!("{} — {}", ip, mac)
                            } else {
                                format!("{} — {}", ip, nm)
                            }
                        }
                        None => "выбрать из привязок".to_string(),
                    };
                    egui::ComboBox::from_id_salt("tel_pm_host_pick")
                        .selected_text(sel_text)
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            if bind_opts.is_empty() {
                                ui.label(RichText::new("Привязок MAC-IP нет").color(theme::TEXT_DIM));
                            }
                            for (ip, mac, nm) in &bind_opts {
                                let text = if nm.is_empty() {
                                    format!("{} — {}", ip, mac)
                                } else {
                                    format!("{} — {} ({})", ip, nm, mac)
                                };
                                if ui.selectable_label(*ip == cur_ip, text).clicked() {
                                    self.port_edit_ip = ip.clone();
                                }
                            }
                        });
                });
                ui.end_row();
                ui.label("Внутренний порт");
                theme::field(ui, &mut self.port_edit_int, 220.0);
                ui.end_row();
            });
            ui.add_space(6.0);
            if ui.button("Сохранить правило").clicked() {
                let row = self.port_edit_row;
                let writes = ops::portmap_edit(
                    row,
                    &self.port_edit_name,
                    self.port_edit_proto,
                    &self.port_edit_ext,
                    &self.port_edit_ip,
                    &self.port_edit_int,
                );
                *pending = Some((writes, format!("Правило {}", self.port_edit_name)));
            }
        });
    }

    // ---------- DMZ ----------

    fn page_dmz(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        theme::page_title(ui, "DMZ", "Все входящие соединения из интернета идут на одно устройство. Опасно: устройство открыто для атак.");
        ui.add_space(12.0);

        let n_binds = self.tables.count("DHCPSBind");
        let bind_opts: Vec<(String, String, String)> = (0..n_binds)
            .filter_map(|r| {
                let ip = self.tables.cell("DHCPSBind", r, "IPAddr").trim().to_string();
                let mac = self.tables.cell("DHCPSBind", r, "MACAddr").trim().to_string();
                if ip.is_empty() || mac.is_empty() {
                    return None;
                }
                let nm = self
                    .bind_names
                    .get(&mac.to_lowercase())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                Some((ip, mac, nm))
            })
            .collect();
        panel(ui, "Хост DMZ", |ui| {
            let en = self.tables.cell("FWDMZ", 0, "Enable") == "1";
            ui.horizontal(|ui| {
                ui.label("Адрес устройства:");
                if theme::field(ui, &mut self.dmz_ip, 180.0).changed() {
                    self.dmz_dirty = true;
                }
                let cur_ip = self.dmz_ip.trim().to_string();
                let cur = bind_opts.iter().find(|(ip, _, _)| ip.trim() == cur_ip);
                let sel_text = match cur {
                    Some((ip, mac, nm)) => {
                        if nm.is_empty() {
                            format!("{} — {}", ip, mac)
                        } else {
                            format!("{} — {}", ip, nm)
                        }
                    }
                    None => "выбрать из привязок".to_string(),
                };
                egui::ComboBox::from_id_salt("tel_dmz_host_pick")
                    .selected_text(sel_text)
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        if bind_opts.is_empty() {
                            ui.label(RichText::new("Привязок MAC-IP нет").color(theme::TEXT_DIM));
                        }
                        for (ip, mac, nm) in &bind_opts {
                            let text = if nm.is_empty() {
                                format!("{} — {}", ip, mac)
                            } else {
                                format!("{} — {} ({})", ip, nm, mac)
                            };
                            if ui.selectable_label(*ip == cur_ip, text).clicked() {
                                self.dmz_ip = ip.clone();
                                self.dmz_dirty = true;
                            }
                        }
                    });
            });
            ui.add_space(6.0);
            let mut v = en;
            if switch_row(ui, &mut v, "Включить DMZ").changed() {
                if v {
                    if let Err(e) = crate::validate::ipv4(&self.dmz_ip) {
                        self.toast(&format!("Адрес DMZ: {e}"), false);
                    } else {
                        self.danger(
                            "Включить DMZ",
                            &format!("Устройство {} станет доступно из интернета по всем портам. Это сильно снижает защиту. Точно включить?", self.dmz_ip),
                            ops::dmz_enable(true),
                            true,
                            None,
                        );
                    }
                } else {
                    *pending = Some((ops::dmz_enable(false), "DMZ выключен".into()));
                }
            }
            if ui.button("Сохранить адрес").clicked() && self.dmz_ip != self.tables.cell("FWDMZ", 0, "InternalHost") {
                let ip = self.dmz_ip.clone();
                *pending = Some((ops::dmz_host(&ip), "Адрес DMZ".into()));
            }
        });
    }

    // ---------- Службы ----------

    fn page_services(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        theme::page_title(ui, "Службы", "Дополнительные сервисы роутера");
        ui.add_space(12.0);

        ui.columns(2, |cols| {
            panel(&mut cols[0], "UPnP", |ui| {
                let en = self.tables.cell("UPnPCfg", 0, "EnableUPnPIGD") == "1";
                if toggle(ui, "Включить UPnP", en, "Программы сами открывают порты. Удобно, но менее безопасно") != en {
                    *pending = Some((ops::upnp_enable(!en), "UPnP".into()));
                }
            });
            panel(&mut cols[1], "Telnet", |ui| {
                let en = self.tables.cell("TelnetCfg", 0, "TS_Enable") == "1";
                if toggle(ui, "Включить telnet", en, "Нужен для этой программы. Если выключить — пропадёт доступ") != en {
                    if !en {
                        // Включение безопасно, выключение — опасно (потеряем связь).
                        *pending = Some((ops::telnet_enable(true), "Telnet".into()));
                    } else {
                        self.danger(
                            "Выключить telnet",
                            "Программа потеряет доступ к роутеру. Сможешь включить его только через веб-интерфейс. Продолжить?",
                            ops::telnet_enable(false),
                            true,
                            None,
                        );
                    }
                }
                let lan = self.tables.cell("TelnetCfg", 0, "Lan_Enable") == "1";
                if toggle(ui, "Telnet из локальной сети", lan, "По умолчанию выключено, но доступ работает") != lan {
                    *pending = Some((ops::telnet_lan(!lan), "Telnet LAN".into()));
                }
                let wan = self.tables.cell("TelnetCfg", 0, "Wan_Enable") == "1";
                if toggle(ui, "Telnet из интернета", wan, "ОПАСНО: роутер будет доступен хакерам") != wan {
                    if !wan {
                        self.danger(
                            "Включить telnet из интернета",
                            "Роутер станет доступен из внешней сети по паролю. Это очень опасная настройка. Точно включить?",
                            ops::telnet_wan(true),
                            true,
                            None,
                        );
                    } else {
                        *pending = Some((ops::telnet_wan(false), "Telnet WAN".into()));
                    }
                }
            });
        });

        ui.add_space(10.0);
        panel(ui, "DDNS (доменное имя для вашего IP)", |ui| {
            let en = self.tables.cell("DDNSClient", 0, "Enable") == "1";
            let mut v = en;
            if switch_row(ui, &mut v, "Включить DDNS").changed() {
                *pending = Some((ops::ddns_enable(v), "DDNS".into()));
            }
            ui.add_space(6.0);
            egui::Grid::new("ddns_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Доменное имя");
                if theme::field(ui, &mut self.ddns_domain, 240.0).changed() { self.ddns_dirty = true; }
                ui.end_row();
                ui.label("Пользователь");
                if theme::field(ui, &mut self.ddns_user, 240.0).changed() { self.ddns_dirty = true; }
                ui.end_row();
                ui.label("Пароль");
                if theme::field_pw(ui, &mut self.ddns_pass, 240.0).changed() { self.ddns_dirty = true; }
                ui.end_row();
                ui.label("Служба");
                if theme::field(ui, &mut self.ddns_service, 240.0).changed() { self.ddns_dirty = true; }
                ui.end_row();
            });
            ui.add_space(6.0);
            if ui.button("Сохранить DDNS").clicked() {
                let (d, u, p, s) = (self.ddns_domain.clone(), self.ddns_user.clone(), self.ddns_pass.clone(), self.ddns_service.clone());
                self.ddns_dirty = false;
                *pending = Some((ops::ddns_set(&d, &u, &p, &s), "DDNS".into()));
            }
        });

        ui.add_space(10.0);
        panel(ui, "SNTP (точное время)", |ui| {
            let en = self.tables.cell("SNTP", 0, "Enable") == "1";
            let mut v = en;
            if switch_row(ui, &mut v, "Включить синхронизацию времени").changed() {
                *pending = Some((ops::ntp_enable(v), "SNTP".into()));
            }
            ui.add_space(6.0);
            egui::Grid::new("ntp_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Сервер 1");
                if theme::field(ui, &mut self.ntp1, 240.0).changed() { self.ntp_dirty = true; }
                ui.end_row();
                ui.label("Сервер 2");
                if theme::field(ui, &mut self.ntp2, 240.0).changed() { self.ntp_dirty = true; }
                ui.end_row();
                ui.label("Сервер 3");
                if theme::field(ui, &mut self.ntp3, 240.0).changed() { self.ntp_dirty = true; }
                ui.end_row();
            });
            ui.add_space(6.0);
            if ui.button("Сохранить серверы времени").clicked() {
                let mut writes = ops::ntp_server(0, &self.ntp1);
                writes.extend(ops::ntp_server(1, &self.ntp2));
                writes.extend(ops::ntp_server(2, &self.ntp3));
                self.ntp_dirty = false;
                *pending = Some((writes, "SNTP".into()));
            }
        });

        ui.add_space(10.0);
        ui.columns(2, |cols| {
            panel(&mut cols[0], "Samba (общий диск по сети)", |ui| {
                let en = self.tables.cell("SambaCfg", 0, "EnableSmb") == "1";
                if toggle(ui, "Включить файловый сервер", en, " Нужен USB-диск в роутере") != en {
                    *pending = Some((ops::samba_enable(!en), "Samba".into()));
                }
                let name = self.tables.cell("SambaCfg", 0, "NetbiosName");
                let wg = self.tables.cell("SambaCfg", 0, "WorkGroup");
                info_row(ui, "Имя", &name);
                info_row(ui, "Рабочая группа", &wg);
            });
            panel(&mut cols[1], "FTP-сервер", |ui| {
                let en = self.tables.cell("FTPServerCfg", 0, "FtpEnable") == "1";
                if toggle(ui, "Включить FTP-сервер", en, "Доступ к файлам по сети") != en {
                    *pending = Some((ops::ftp_enable(!en), "FTP".into()));
                }
                info_row(ui, "Порт", &self.tables.cell("FTPServerCfg", 0, "ServerPort"));
            });
        });

        ui.add_space(10.0);
        panel(ui, "Журнал событий", |ui| {
            let en = self.tables.cell("Log", 0, "LogEnable") == "1";
            let mut v = en;
            if switch_row(ui, &mut v, "Вести журнал").changed() {
                *pending = Some((ops::log_enable(v), "Журнал".into()));
            }
            ui.horizontal(|ui| {
                ui.label("Уровень логирования:");
                let lvl = self.tables.cell("Log", 0, "LogLevel").parse::<u32>().unwrap_or(7);
                for l in [0u32, 3, 5, 7] {
                    if ui.selectable_label(lvl == l, format!("{l}")).clicked() && lvl != l {
                        *pending = Some((ops::log_level(l), "Уровень журнала".into()));
                    }
                }
            });
        });
    }

    // ---------- Пользователи ----------

    fn page_users(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        let host = self.defaults.host.clone();
        theme::page_title(ui, "Пользователи веб-интерфейса", &format!("Учётные записи для входа на http://{host}"));
        ui.add_space(12.0);

        let n = self.tables.count("DevAuthInfo");
        for r in 0..n {
            let user = self.tables.cell("DevAuthInfo", r, "User");
            let app = self.tables.cell("DevAuthInfo", r, "AppID");
            let lvl = self.tables.cell("DevAuthInfo", r, "Level");
            let en = self.tables.cell("DevAuthInfo", r, "Enable") == "1";
            let pass = self.tables.cell("DevAuthInfo", r, "Pass");
            let kind = match app.as_str() {
                "1" => "веб-интерфейс",
                "2" => "telnet",
                "4" => "служебная",
                "5" => "Samba",
                _ => "другая",
            };
            let title = if user.is_empty() { format!("Учётка {} ({kind})", r + 1) } else { format!("{user} ({kind})") };
            panel(ui, &title, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Логин:");
                    let mut u = user.clone();
                    theme::field_ro(ui, &mut u, 160.0);
                    ui.label("Уровень:");
                    ui.label(RichText::new(if lvl == "1" { "администратор" } else { "пользователь" }).strong());
                    ui.label("Пароль:");
                    ui.label(RichText::new("•".repeat(pass.chars().count().min(16))).monospace());
                });
                ui.horizontal(|ui| {
                    let mut e = en;
                    if switch_row(ui, &mut e, "Включена").changed() {
                        if r <= 1 && !e {
                            self.danger(
                                "Выключить учётную запись",
                                &format!("Учётка «{title}» будет выключена. Если это твой единственный вход в веб, ты потеряешь доступ. Продолжить?"),
                                ops::dev_user_enable(r, false),
                                true,
                                None,
                            );
                        } else {
                            *pending = Some((ops::dev_user_enable(r, e), format!("Учётка {title}")));
                        }
                    }
                    if ui.small_button("Сменить пароль").clicked() {
                        self.user_edit_row = r;
                        self.new_user_pass.clear();
                        self.new_user_pass2.clear();
                    }
                });
            });
            ui.add_space(6.0);
        }

        ui.add_space(8.0);
        panel(ui, &format!("Смена пароля для учётки №{}", self.user_edit_row + 1), |ui| {
            let uname = self.tables.cell("DevAuthInfo", self.user_edit_row, "User");
            ui.label(format!("Учётка: {}", if uname.is_empty() { "—" } else { &uname }));
            ui.horizontal(|ui| {
                ui.label("Новый пароль:");
                theme::field_pw(ui, &mut self.new_user_pass, 200.0);
            });
            ui.horizontal(|ui| {
                ui.label("Повторите:");
                theme::field_pw(ui, &mut self.new_user_pass2, 200.0);
            });
            ui.add_space(4.0);
            if ui.button("Сменить пароль").clicked() {
                if self.new_user_pass.len() < 8 {
                    self.toast("Пароль должен быть не короче 8 символов", false);
                } else if self.new_user_pass != self.new_user_pass2 {
                    self.toast("Пароли не совпадают", false);
                } else {
                    let row = self.user_edit_row;
                    let pass = self.new_user_pass.clone();
                    self.new_user_pass.clear();
                    self.new_user_pass2.clear();
                    *pending = Some((ops::dev_user_password(row, &pass), format!("Пароль учётки №{}", row + 1)));
                }
            }
        });
    }

    // ---------- Настройки роутера (подключение) ----------

    fn page_router(&mut self, ui: &mut egui::Ui, pending: &mut Option<(Vec<WriteCmd>, String)>) {
        theme::page_title(ui, "Настройки роутера", "Параметры устройства и доступа. Эти поля можно менять.");
        ui.add_space(12.0);

        panel(ui, "Подключение по telnet", |ui| {
            let mut changed = false;
            egui::Grid::new("conn_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Адрес роутера");
                changed |= theme::field(ui, &mut self.defaults.host, 220.0).changed();
                ui.end_row();
                ui.label("Порт telnet");
                let mut p = self.defaults.telnet_port as u32;
                if ui.add(egui::DragValue::new(&mut p).range(1..=65535)).changed() {
                    self.defaults.telnet_port = p as u16;
                    changed = true;
                }
                ui.end_row();
                ui.label("Логин telnet");
                changed |= theme::field(ui, &mut self.defaults.telnet_user, 220.0).changed();
                ui.end_row();
                ui.label("Пароль telnet");
                changed |= theme::field_pw(ui, &mut self.defaults.telnet_password, 220.0).changed();
                ui.end_row();
            });
            if changed {
                if let Err(e) = crate::defaults::save_saved(&self.defaults) {
                    self.toast(&e, false);
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "Подключиться с этими настройками").clicked() {
                    self.connect();
                }
                if theme::soft_button(ui, "Только сохранить в программе").clicked() {
                    match crate::defaults::save_saved(&self.defaults) {
                        Ok(()) => self.toast("Настройки подключения сохранены в программе", true),
                        Err(e) => self.toast(&e, false),
                    }
                }
                if theme::soft_button(ui, "Включить telnet через веб-интерфейс").clicked() {
                    self.settings = ConnSettings {
                        host: self.defaults.host.clone(),
                        port: self.defaults.telnet_port,
                        user: self.defaults.telnet_user.clone(),
                        password: self.defaults.telnet_password.clone(),
                        web_user: self.defaults.web_user.clone(),
                        web_password: self.defaults.web_password.clone(),
                    };
                    if !self.connected {
                        self.worker = Some(Worker::start(self.settings.clone()));
                    } else {
                        self.ensure_worker();
                    }
                    self.confirm = Some(Confirm {
                        title: "Включить telnet через веб".into(),
                        text: format!("Программа войдёт в веб-интерфейс роутера под логином «{}» и в разделе «Безопасность — Контроль доступа» переключит правило LAN на «Разрешить». Доступ к telnet из локальной сети откроется. Продолжить?", self.defaults.web_user),
                        danger: true,
                        writes: Vec::new(),
                        save: false,
                        job: Some(Job::WebEnableTelnet {
                            host: self.defaults.host.clone(),
                            web_user: self.defaults.web_user.clone(),
                            web_pass: self.defaults.web_password.clone(),
                        }),
                    });
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Адрес, порт и логин с паролем telnet запоминаются и подставляются при следующем запуске.").size(12.0).color(Color32::from_rgb(140, 148, 165)));
        });

        ui.add_space(10.0);
        panel(ui, "Вход в веб-интерфейс", |ui| {
            let mut changed = false;
            egui::Grid::new("web_cred_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Логин веб-интерфейса");
                changed |= theme::field(ui, &mut self.defaults.web_user, 220.0).changed();
                ui.end_row();
                ui.label("Пароль веб-интерфейса");
                changed |= theme::field_pw(ui, &mut self.defaults.web_password, 220.0).changed();
                ui.end_row();
            });
            if changed {
                if let Err(e) = crate::defaults::save_saved(&self.defaults) {
                    self.toast(&e, false);
                }
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("По умолчанию user и user. Эти логин и пароль используются для веб-режима, включения telnet через веб и автоматической настройки. Если они не подходят, впиши данные для входа в веб-интерфейс роутера.")
                    .size(12.0)
                    .color(Color32::from_rgb(140, 148, 165)),
            );
        });

        ui.add_space(10.0);
        panel(ui, "Паспорт устройства (для справки)", |ui| {
            egui::Grid::new("dev_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("PON SN");
                theme::field(ui, &mut self.defaults.pon_sn, 240.0);
                ui.end_row();
                ui.label("Серийный номер");
                theme::field(ui, &mut self.defaults.serial, 240.0);
                ui.end_row();
                ui.label("MAC-адрес");
                theme::field(ui, &mut self.defaults.mac, 240.0);
                ui.end_row();
                ui.label("ACS (TR-069)");
                theme::field(ui, &mut self.defaults.acs_url, 360.0);
                ui.end_row();
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Эти поля заполняются автоматически из данных роутера. Роутер они не меняют.").size(12.0).color(Color32::from_rgb(140, 148, 165)));
        });

        ui.add_space(10.0);
        panel(ui, "TR-069 (удалённое управление от оператора)", |ui| {
            let url = self.tables.cell("MgtServer", 0, "URL");
            let en = self.tables.cell("MgtServer", 0, "PeriodicInformEnable") == "1";
            info_row(ui, "ACS URL", if url.is_empty() { "—" } else { &url });
            ui.horizontal(|ui| {
                ui.label("Интервал (сек):");
                theme::field(ui, &mut self.tr069_interval, 100.0);
                if ui.button("Сохранить").clicked() {
                    match self.tr069_interval.trim().parse::<u32>() {
                        Ok(sec) if sec > 0 => {
                            *pending = Some((ops::tr069_interval(sec), "Интервал TR-069".into()));
                        }
                        _ => {
                            self.toast("Интервал TR-069: впиши целое число секунд больше нуля", false);
                        }
                    }
                }
            });
            ui.add_space(6.0);
            let mut v = en;
            if switch_row(ui, &mut v, "Периодическое информирование").changed() {
                if !v {
                    self.danger(
                        "Выключить TR-069",
                        "Оператор перестанет периодически проверять роутер. Это может быть нарушением договора, а настройки и телефония могут перестать обновляться. Продолжить?",
                        ops::tr069_enable_periodic(false),
                        true,
                        None,
                    );
                } else {
                    *pending = Some((ops::tr069_enable_periodic(true), "TR-069".into()));
                }
            }
        });

        ui.add_space(10.0);
        panel(ui, "Резервная копия и опасные действия", |ui| {
            ui.label(RichText::new("Сохранение и восстановление настроек, перезагрузка и сброс — в разделе «Резервная копия».").size(12.5).color(theme::TEXT_DIM));
            ui.add_space(4.0);
            if theme::soft_button(ui, "Открыть «Резервная копия»").clicked() {
                self.page = Page::Backup;
            }
        });
    }

    // ---------- Веб-режим: страницы по разделам ----------

    fn web_connect(&mut self) {
        self.web_mode = true;
        self.web_data = None;
        self.page = Page::Dashboard;
        self.web_auto_load = true;
        self.web_status = "Подключаюсь через веб…".into();
        self.status = "Веб-подключение…".into();
        self.settings = ConnSettings {
            host: self.defaults.host.clone(),
            port: self.defaults.telnet_port,
            user: self.defaults.telnet_user.clone(),
            password: self.defaults.telnet_password.clone(),
            web_user: self.defaults.web_user.clone(),
            web_password: self.defaults.web_password.clone(),
        };
        self.worker = Some(Worker::start(self.settings.clone()));
        if let Some(w) = self.worker.as_mut() {
            w.send(Job::WebLoad);
        }
    }

    fn web_disconnect(&mut self) {
        self.web_mode = false;
        self.web_data = None;
        self.web_auto_load = false;
        self.web_status = "Веб-режим не подключён".into();
        self.status = "Отключено".into();
        self.page = Page::Dashboard;
        self.wifi_web_edit = None;
        self.port_edit = None;
    }

    /// Переключиться с веб-режима на telnet.
    fn switch_to_telnet(&mut self) {
        self.web_mode = false;
        self.web_data = None;
        self.web_auto_load = false;
        self.web_status = "Веб-режим не подключён".into();
        self.wifi_web_edit = None;
        self.port_edit = None;
        self.page = Page::Dashboard;
        self.connect();
    }

    /// Меню смены режима (вызывается по правой кнопке на бейдже или карточке режима).
    fn mode_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(230.0);
        if self.web_mode {
            ui.label(RichText::new("Сейчас: веб-режим").size(12.0).color(theme::TEXT_MUTED));
            if ui.button("Переключиться на telnet").clicked() {
                ui.close_menu();
                self.switch_to_telnet();
            }
            if ui.button("Отключиться от веба").clicked() {
                ui.close_menu();
                self.web_disconnect();
            }
        } else if self.connected {
            ui.label(RichText::new("Сейчас: telnet").size(12.0).color(theme::TEXT_MUTED));
            if ui.button("Переключиться на веб").clicked() {
                ui.close_menu();
                self.web_connect();
            }
            if ui.button("Отключиться от telnet").clicked() {
                ui.close_menu();
                if let Some(w) = self.worker.as_mut() {
                    w.send(Job::Disconnect);
                }
                self.connected = false;
                self.status = "Отключено".into();
            }
        } else {
            ui.label(RichText::new("Сейчас нет связи").size(12.0).color(theme::TEXT_MUTED));
            if ui.button("Подключиться по telnet").clicked() {
                ui.close_menu();
                self.connect();
            }
            if ui.button("Подключиться через веб").clicked() {
                ui.close_menu();
                self.web_connect();
            }
        }
    }

    fn web_page(&mut self, ui: &mut egui::Ui) {
        self.ensure_worker();
        if !self.web_auto_load && self.web_data.is_none() {
            self.web_auto_load = true;
            if let Some(w) = self.worker.as_mut() {
                if !w.busy {
                    w.send(Job::WebLoad);
                    self.web_status = "Читаю данные с роутера…".into();
                }
            }
        }
        let mut action: Option<Job> = None;
        let data = self.web_data.clone();
        let title = match self.page {
            Page::Dashboard => "Обзор",
            Page::Wifi => "Wi-Fi",
            Page::Wan => "WAN и интернет",
            Page::Lan => "LAN и DHCP",
            Page::Ports => "Проброс портов",
            Page::Dmz => "DMZ",
            Page::Firewall => "Брандмауэр и DNS",
            Page::Services => "Службы",
            Page::Users => "Пользователи",
            Page::AdminPass => "Пароль mgts",
            Page::Router => "Настройки роутера",
            Page::System => "Диагностика",
            _ => "Веб-управление",
        };
        theme::page_title(ui, title, "");
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "🔄  Обновить данные").clicked() {
                action = Some(Job::WebLoad);
            }
            ui.label(RichText::new(&self.web_status).size(13.0).color(Color32::from_rgb(160, 200, 235)));
        });
        ui.add_space(10.0);

        if let Some(d) = data {
            match self.page {
                Page::Dashboard => self.web_dashboard(ui, &d),
                Page::Wifi => self.web_wifi(ui, &d, &mut action),
                Page::Wan => self.web_wan(ui, &d),
                Page::Lan => self.web_lan(ui, &d, &mut action),
                Page::Firewall => self.web_firewall(ui, &d, &mut action),
                Page::Ports => self.web_ports(ui, &d, &mut action),
                Page::Dmz => self.web_dmz(ui, &d, &mut action),
                Page::Services => self.web_services(ui, &d, &mut action),
                Page::Users => self.web_users(ui, &d, &mut action),
                Page::AdminPass => self.web_admin_pass(ui),
                Page::Router => self.web_router(ui, &d),
                Page::System => self.web_system(ui, &mut action),
                _ => {}
            }
        } else {
            ui.add_space(20.0);
            ui.label(RichText::new("Нажми «Обновить данные», чтобы прочитать настройки с роутера.").color(Color32::from_rgb(180, 190, 210)));
        }

        if let Some(job) = action {
            let label = match &job {
                Job::WebLoad => "Обновляю данные…",
                Job::WebPortSave { index: Some(_), .. } => "Сохраняю правило…",
                Job::WebPortSave { .. } => "Добавляю правило…",
                Job::WebPortDelete { .. } => "Удаляю правило…",
                Job::WebBindAdd { .. } => "Добавляю привязку…",
                Job::WebBindDelete { .. } => "Удаляю привязку…",
                Job::WebWifiSave { .. } => "Сохраняю Wi-Fi…",
                Job::WebDmz { enable, .. } => if *enable { "Включаю DMZ…" } else { "Выключаю DMZ…" },
                Job::WebFirewall { .. } => "Сохраняю брандмауэр…",
                Job::WebUpnp { .. } => "Сохраняю UPnP…",
                Job::WebPing { .. } => "Проверяю связь…",
                Job::WebTrace { .. } => "Трассирую маршрут…",
                Job::WebWifiScan => "Сканирую Wi-Fi…",
                Job::WebUserEnable { .. } => "Меняю учётную запись…",
                Job::WebSambaEnable { .. } => "Сохраняю Samba…",
                _ => "Отправляю на роутер…",
            };
            match self.worker.as_mut() {
                Some(w) if !w.busy => {
                    self.web_status = label.into();
                    w.send(job);
                }
                _ => {
                    self.web_status = "Подожди: предыдущая операция ещё идёт".into();
                    self.toast("Подожди: предыдущая операция ещё идёт", false);
                }
            }
        }
    }

    fn web_dashboard(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData) {
        panel(ui, "Устройство", |ui| {
            egui::Grid::new("web_info_grid").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                for (k, v) in &d.info {
                    ui.label(RichText::new(k).color(Color32::from_rgb(160, 170, 190)));
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
        ui.add_space(10.0);
        panel(ui, "Порты LAN", |ui| {
            egui::Grid::new("web_lan_grid").num_columns(5).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                for h in ["Порт", "Название", "Статус", "Скорость", "Режим"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for b in &d.lan {
                    let val = |key: &str| b.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
                    let port = val("Ethernet-порт");
                    ui.label(&port);
                    let key = port.trim().to_lowercase();
                    let mut local = self.lan_names.get(&key).cloned().unwrap_or_default();
                    let resp = theme::field_hint(ui, &mut local, 180.0, "например, компьютер");
                    if resp.changed() {
                        if local.trim().is_empty() {
                            self.lan_names.remove(&key);
                        } else {
                            self.lan_names.insert(key.clone(), local.clone());
                        }
                        let _ = names::save_lan(&self.lan_names);
                    }
                    ui.label(val("Статус"));
                    ui.label(val("Скорость"));
                    ui.label(val("Режим"));
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Названия портов LAN хранятся только в программе и на роутер не записываются.")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        });
        ui.add_space(10.0);
        panel(ui, "Кратко", |ui| {
            let wan = d.wan.first();
            if let Some(w) = wan {
                let g = |k: &str| w.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default();
                ui.label(format!("Интернет: {} • IP {} • шлюз {}", g("IPv4 статус соединения"), g("IP"), g("IPv4 шлюз")));
            }
            ui.label(format!("Wi-Fi клиентов сейчас: {}", d.clients.len()));
            ui.label(format!("Правил проброса: {} • Привязок MAC-IP: {}", d.rules.len(), d.binds.len()));
        });
    }

    fn web_wifi(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData, action: &mut Option<Job>) {
        panel(ui, "Wi-Fi сети (настройки)", |ui| {
            egui::Grid::new("web_wifi_grid").num_columns(6).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                for h in ["Диапазон", "Имя сети", "Вкл", "Пароль", "", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, w) in d.wifi.iter().enumerate() {
                    ui.label(&w.band);
                    ui.label(&w.essid);
                    ui.label(if w.enable { "да" } else { "нет" });
                    ui.label(&w.psk);
                    if ui.button("Изменить").clicked() {
                        self.wifi_web_edit = Some(i);
                        self.wifi_web_essid = w.essid.clone();
                        self.wifi_web_psk = w.psk.clone();
                    }
                    if ui.button(if w.enable { "Выключить" } else { "Включить" }).clicked() {
                        let (title, text) = if w.enable {
                            (
                                "Выключить Wi-Fi сеть",
                                format!(
                                    "Выключить сеть «{}» ({})? Устройства, подключённые к ней, потеряют связь.",
                                    w.essid, w.band
                                ),
                            )
                        } else {
                            (
                                "Включить Wi-Fi сеть",
                                format!("Включить сеть «{}» ({})?", w.essid, w.band),
                            )
                        };
                        self.confirm = Some(Confirm {
                            title: title.to_string(),
                            text,
                            danger: w.enable,
                            writes: Vec::new(),
                            save: false,
                            job: Some(Job::WebWifiEnable { index: i, enable: !w.enable }),
                        });
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = self.wifi_web_edit {
                ui.add_space(10.0);
                let band = d.wifi.get(i).map(|w| w.band.clone()).unwrap_or_default();
                ui.label(RichText::new(format!("Изменить Wi-Fi сеть №{} ({})", i + 1, band)).strong());
                egui::Grid::new("web_wifi_form").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Имя сети");
                    theme::field(ui, &mut self.wifi_web_essid, 260.0);
                    ui.end_row();
                    ui.label("Пароль");
                    theme::field(ui, &mut self.wifi_web_psk, 260.0);
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, "Сохранить Wi-Fi").clicked() {
                        *action = Some(Job::WebWifiSave {
                            index: i,
                            essid: self.wifi_web_essid.clone(),
                            psk: self.wifi_web_psk.clone(),
                        });
                    }
                    if ui.button("Отмена").clicked() {
                        self.wifi_web_edit = None;
                    }
                    ui.label(
                        RichText::new("Пароль: 8–63 символов. После сохранения устройства отключатся и потребуют новый пароль.")
                            .size(12.0)
                            .color(Color32::from_rgb(230, 190, 130)),
                    );
                });
            }
        });
        ui.add_space(10.0);
        panel(ui, "Wi-Fi клиенты (сейчас в сети)", |ui| {
            if d.clients.is_empty() {
                ui.label("Нет подключённых Wi-Fi клиентов");
            } else {
                egui::Grid::new("web_clients_grid").num_columns(6).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                    for h in ["Диапазон", "Устройство", "MAC-адрес", "IP-адрес", "Сигнал (дБм)", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    let mut guess: Option<oui::DeviceGuess> = None;
                    for c in &d.clients {
                        ui.label(&c.band);
                        let key = c.mac.to_lowercase();
                        let mut local = self
                            .bind_names
                            .get(&key)
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default();
                        let host = d.hosts.iter().find(|h| h.mac.eq_ignore_ascii_case(&c.mac));
                        let host_name = host.map(|h| h.name.trim().to_string()).unwrap_or_default();
                        let host_ok = !host_name.is_empty() && !host_name.eq_ignore_ascii_case("wlan0");
                        let unnamed = local.is_empty() && !host_ok;
                        let placeholder = if host_ok { host_name.clone() } else { "впиши название".to_string() };
                        let resp = ui
                            .allocate_ui_with_layout(
                                egui::vec2(280.0, 32.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| theme::field_hint(ui, &mut local, 260.0, &placeholder),
                            )
                            .inner;
                        if resp.changed() {
                            if local.trim().is_empty() {
                                self.bind_names.remove(&key);
                            } else {
                                self.bind_names.insert(key.clone(), local.clone());
                            }
                            let _ = names::save(&self.bind_names);
                        }
                        ui.label(&c.mac);
                        let ip = host
                            .map(|h| h.ip.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .or_else(|| {
                                d.binds
                                    .iter()
                                    .find(|b| b.mac.eq_ignore_ascii_case(&c.mac))
                                    .map(|b| b.ip.clone())
                            })
                            .unwrap_or_default();
                        if ip.is_empty() {
                            ui.label(RichText::new("—").color(theme::TEXT_DIM));
                        } else {
                            ui.label(&ip);
                        }
                        ui.label(&c.rssi);
                        if unnamed {
                            if ui
                                .button("Что это?")
                                .on_hover_text("Определить устройство по MAC-адресу и имени от роутера")
                                .clicked()
                            {
                                let ip = host.map(|h| h.ip.clone()).unwrap_or_default();
                                let port = host.map(|h| h.port.clone()).unwrap_or_default();
                                guess = Some(oui::guess(&c.mac, &host_name, &ip, &port));
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                    if let Some(g) = guess {
                        self.device_guess = Some(g);
                    }
                });
            }
        });
    }

    fn web_wan(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData) {
        panel(ui, "Интернет (WAN)", |ui| {
            if d.wan.is_empty() {
                ui.label("Нет данных");
            }
            for (i, b) in d.wan.iter().enumerate() {
                ui.label(RichText::new(format!("Соединение {}", i + 1)).strong());
                egui::Grid::new(format!("web_wan_grid_{}", i)).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                    for (k, v) in b {
                        if v.is_empty() {
                            continue;
                        }
                        ui.label(RichText::new(k).color(Color32::from_rgb(160, 170, 190)));
                        ui.label(v);
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
            }
        });
    }

    fn web_lan(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData, action: &mut Option<Job>) {
        panel(ui, "DHCP-сервер", |ui| {
            let label_for = |k: &str| -> &'static str {
                match k {
                    "ServerEnable" => "DHCP-сервер",
                    "MinAddress" => "Пул: начало",
                    "MaxAddress" => "Пул: конец",
                    "LeaseTime" => "Аренда, сек",
                    "DomainName" => "Домен",
                    "DNSServer1" => "DNS 1",
                    "DNSServer2" => "DNS 2",
                    "BasicIPAddr" => "IP роутера",
                    "SubMask" => "Маска",
                    _ => "",
                }
            };
            egui::Grid::new("web_dhcp_grid").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                for (k, v) in &d.dhcp {
                    let lbl = label_for(k);
                    if lbl.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(lbl).color(Color32::from_rgb(160, 170, 190)));
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
        ui.add_space(10.0);
        panel(ui, "Привязки MAC-IP (DHCP)", |ui| {
            if d.binds.is_empty() {
                ui.label(RichText::new("Привязок нет").color(theme::TEXT_DIM));
            } else {
                egui::Grid::new("web_binds_grid").num_columns(4).spacing([14.0, 6.0]).striped(true).show(ui, |ui| {
                    for h in ["IP-адрес", "MAC-адрес", "Название устройства", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    let mut guess: Option<oui::DeviceGuess> = None;
                    for (i, b) in d.binds.iter().enumerate() {
                        ui.label(&b.ip);
                        ui.label(&b.mac);
                        let key = b.mac.to_lowercase();
                        let mut name = self.bind_names.get(&key).cloned().unwrap_or_default();
                        let unnamed = name.trim().is_empty();
                        let resp = theme::field_hint(ui, &mut name, 190.0, "например, ноутбук");
                        if resp.changed() {
                            if name.trim().is_empty() {
                                self.bind_names.remove(&key);
                            } else {
                                self.bind_names.insert(key.clone(), name);
                            }
                            let _ = names::save(&self.bind_names);
                        }
                        ui.horizontal(|ui| {
                            if unnamed
                                && ui
                                    .button("Что это?")
                                    .on_hover_text("Определить устройство по MAC-адресу и имени от роутера")
                                    .clicked()
                            {
                                let host = d.hosts.iter().find(|h| h.mac.eq_ignore_ascii_case(&b.mac));
                                let hostname = host.map(|h| h.name.clone()).unwrap_or_default();
                                let port = host.map(|h| h.port.clone()).unwrap_or_default();
                                guess = Some(oui::guess(&b.mac, &hostname, &b.ip, &port));
                            }
                            if ui.button("Удалить").clicked() {
                                *action = Some(Job::WebBindDelete { index: i });
                            }
                        });
                        ui.end_row();
                    }
                    if let Some(g) = guess {
                        self.device_guess = Some(g);
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Название хранится только в программе и на роутер не записывается. Оно же показывается у Wi-Fi клиентов. Файл: {}",
                        names::file_display()
                    ))
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Добавить привязку").strong());
            ui.horizontal(|ui| {
                ui.label("IP");
                theme::field(ui, &mut self.bind_form_ip, 130.0);
                ui.label("MAC");
                theme::field(ui, &mut self.bind_form_mac, 165.0);
                ui.label("Название");
                theme::field_hint(ui, &mut self.bind_form_name, 180.0, "необязательно");
                if theme::primary_button(ui, "Добавить").clicked() {
                    let key = self.bind_form_mac.trim().to_lowercase();
                    let nm = self.bind_form_name.trim().to_string();
                    if !key.is_empty() && !nm.is_empty() {
                        self.bind_names.insert(key, nm);
                        let _ = names::save(&self.bind_names);
                    }
                    *action = Some(Job::WebBindAdd { ip: self.bind_form_ip.clone(), mac: self.bind_form_mac.clone() });
                }
            });
            ui.label(
                RichText::new("Пример: IP 192.168.1.50, MAC d8:30:62:5f:84:70. Лимит роутера — 10 привязок.")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        });
    }

    fn web_firewall(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData, action: &mut Option<Job>) {
        let get = |k: &str| d.firewall.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default();
        panel(ui, "Брандмауэр", |ui| {
            let cur_level = get("Level0");
            let cur_anti = get("AntiAttack0") == "1";
            ui.label(RichText::new("Уровень защиты:").color(Color32::from_rgb(160, 170, 190)));
            ui.horizontal(|ui| {
                let names = [("0", "Выключен"), ("1", "Низкий"), ("2", "Средний"), ("3", "Высокий")];
                for (val, name) in names {
                    if ui.selectable_label(cur_level == val, name).clicked() && cur_level != val {
                        *action = Some(Job::WebFirewall { level: val.to_string(), anti_attack: cur_anti });
                    }
                }
            });
            ui.add_space(4.0);
            let mut anti = cur_anti;
            if switch_row(ui, &mut anti, "Защита от взлома (AntiAttack)").changed() {
                *action = Some(Job::WebFirewall { level: cur_level.clone(), anti_attack: anti });
            }
            ui.add_space(4.0);
            ui.label(RichText::new(format!("SPI IPv6: {}", if get("Ipv6SpiEnable0") == "1" { "включён" } else { "выключен" })).color(Color32::from_rgb(160, 170, 190)));
        });
        ui.add_space(10.0);
        panel(ui, "DNS", |ui| {
            let label_for = |k: &str| -> &'static str {
                match k {
                    "DnsCMAPIEnabled" => "DNS через WAN",
                    "DomainName" => "Домен",
                    "SerIPAddress1" => "DNS сервер",
                    _ => "",
                }
            };
            egui::Grid::new("web_dns_grid").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                for (k, v) in &d.dns {
                    let lbl = label_for(k);
                    if lbl.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(lbl).color(Color32::from_rgb(160, 170, 190)));
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
    }

    fn web_dmz(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData, action: &mut Option<Job>) {
        let get = |k: &str| d.dmz.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let enabled = get("Enable") == "1";
        let cur_ip = get("InternalHost");
        let cur_disp = if cur_ip == "0.0.0.0" { String::new() } else { cur_ip.clone() };
        if self.web_dmz_base != cur_disp {
            if self.web_dmz_ip == self.web_dmz_base {
                self.web_dmz_ip = cur_disp.clone();
            }
            self.web_dmz_base = cur_disp;
        }
        panel(ui, "DMZ", |ui| {
            ui.label("Все входящие соединения из интернета идут на одно устройство. Опасно: устройство открыто для атак.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Адрес устройства:");
                theme::field(ui, &mut self.web_dmz_ip, 180.0);
                let cur_ip_text = self.web_dmz_ip.trim().to_string();
                if !d.binds.is_empty() {
                    let sel = if cur_ip_text.is_empty() { "выбрать из привязок".to_string() } else { cur_ip_text.clone() };
                    egui::ComboBox::from_id_salt("web_dmz_pick")
                        .selected_text(sel)
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            for b in &d.binds {
                                let nm = self.bind_names.get(&b.mac.to_lowercase()).cloned().unwrap_or_default();
                                let text = if nm.is_empty() { format!("{} — {}", b.ip, b.mac) } else { format!("{} — {}", b.ip, nm) };
                                if ui.selectable_label(b.ip == cur_ip_text, text).clicked() {
                                    self.web_dmz_ip = b.ip.clone();
                                }
                            }
                        });
                }
            });
            ui.add_space(6.0);
            ui.label(format!("Сейчас: {}", if enabled { format!("включён ({})", if cur_ip.is_empty() { "—" } else { &cur_ip }) } else { "выключен".to_string() }));
            if !enabled && !cur_ip.is_empty() && cur_ip != "0.0.0.0" {
                ui.label(RichText::new(format!("Сохранённый адрес: {}", cur_ip)).size(12.5).color(theme::TEXT_DIM));
            }
            if d.dmz.is_empty() {
                ui.label(RichText::new("Роутер не отдал страницу DMZ. Нажми «Обновить данные».").size(12.5).color(theme::DANGER));
            }
            if !d.dmz6.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("Правила IPv6 DMZ:").strong());
                let n6 = d.dmz6.len() / 2;
                egui::Grid::new("web_dmz6_grid").num_columns(2).spacing([16.0, 4.0]).striped(true).show(ui, |ui| {
                    for k in 0..n6 {
                        let en = d.dmz6.iter().find(|(x, _)| x == &format!("enable{}", k)).map(|(_, v)| v == "1").unwrap_or(false);
                        let host = d.dmz6.iter().find(|(x, _)| x == &format!("host{}", k)).map(|(_, v)| v.clone()).unwrap_or_default();
                        ui.label(if en { "включено" } else { "выключено" });
                        ui.label(&host);
                        ui.end_row();
                    }
                });
            }
            ui.add_space(6.0);
            let ip = self.web_dmz_ip.trim().to_string();
            if !enabled {
                if theme::primary_button(ui, "Включить DMZ").clicked() {
                    if let Err(e) = crate::validate::ipv4(&ip) {
                        self.toast(&format!("Адрес DMZ: {e}"), false);
                    } else {
                        self.danger(
                            "Включить DMZ",
                            &format!("Устройство {} станет доступно из интернета по всем портам. Это сильно снижает защиту. Точно включить?", ip),
                            vec![],
                            false,
                            Some(Job::WebDmz { enable: true, ip: ip.clone() }),
                        );
                    }
                }
            } else {
                if theme::danger_button(ui, "Выключить DMZ").clicked() {
                    self.danger(
                        "Выключить DMZ",
                        "Доступ из интернета ко всем портам устройства закроется. Продолжить?",
                        vec![],
                        false,
                        Some(Job::WebDmz { enable: false, ip: cur_ip.clone() }),
                    );
                }
                if !ip.is_empty() && ip != cur_ip && theme::soft_button(ui, "Сохранить новый адрес").clicked() {
                    if let Err(e) = crate::validate::ipv4(&ip) {
                        self.toast(&format!("Адрес DMZ: {e}"), false);
                    } else {
                        *action = Some(Job::WebDmz { enable: true, ip: ip.clone() });
                    }
                }
            }
        });
    }

    fn web_services(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData, action: &mut Option<Job>) {
        let upnp = d.upnp.iter().find(|(k, _)| k == "EnableUPnPIGD").map(|(_, v)| v == "1").unwrap_or(false);
        panel(ui, "UPnP", |ui| {
            ui.horizontal(|ui| {
                let mut v = upnp;
                if switch_row(ui, &mut v, "Включить UPnP").changed() {
                    if v {
                        *action = Some(Job::WebUpnp { enable: true });
                    } else {
                        self.danger(
                            "Выключить UPnP",
                            "Программы больше не смогут сами открывать порты. Продолжить?",
                            vec![],
                            false,
                            Some(Job::WebUpnp { enable: false }),
                        );
                    }
                }
            });
            ui.label(RichText::new("Программы сами открывают порты. Удобно, но менее безопасно.").size(12.0).color(theme::TEXT_MUTED));
        });
        ui.add_space(10.0);
        let samba = d.samba.iter().find(|(k, _)| k == "EnableSmb").map(|(_, v)| v == "1").unwrap_or(false);
        panel(ui, "Samba (файловый сервер)", |ui| {
            let mut v = samba;
            if switch_row(ui, &mut v, "Включить Samba").changed() {
                *action = Some(Job::WebSambaEnable { enable: v });
            }
            let name = d.samba.iter().find(|(k, _)| k == "NetbiosName").map(|(_, v)| v.clone()).unwrap_or_default();
            let user = d.samba.iter().find(|(k, _)| k == "UserName").map(|(_, v)| v.clone()).unwrap_or_default();
            ui.label(RichText::new(format!("Имя хоста: {} • Пользователь: {}", if name.is_empty() { "—" } else { &name }, if user.is_empty() { "—" } else { &user })).color(theme::TEXT_DIM));
        });
        ui.add_space(10.0);
        let log_en = d.log.iter().find(|(k, _)| k == "LogEnable").map(|(_, v)| v == "1").unwrap_or(false);
        panel(ui, "Журнал", |ui| {
            ui.label(format!("Журнал: {}", if log_en { "включён" } else { "выключен" }));
            let lvl = d.log.iter().find(|(k, _)| k == "LogLevel").map(|(_, v)| v.clone()).unwrap_or_default();
            let names = ["Авария", "Тревога", "Критический", "Ошибка", "Предупреждение", "Заметка", "Информационный", "Отладка"];
            let lvl_name = lvl.parse::<usize>().ok().and_then(|i| names.get(i).copied()).unwrap_or("—");
            ui.label(RichText::new(format!("Уровень: {}", lvl_name)).color(theme::TEXT_DIM));
        });
    }

    fn web_users(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData, action: &mut Option<Job>) {
        panel(ui, "Учётные записи веб-интерфейса", |ui| {
            if d.users.is_empty() {
                ui.label(RichText::new("Учётные записи не найдены").color(theme::TEXT_DIM));
            }
            for u in &d.users {
                let kind = match u.kind.as_str() {
                    "1" => "веб-интерфейс",
                    "2" => "telnet",
                    "4" => "служебная",
                    "5" => "Samba",
                    _ => "другая",
                };
                let lvl = if u.level == "1" { "администратор" } else { "пользователь" };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} ({})", u.user, kind)).strong());
                    ui.label(RichText::new(format!("уровень: {lvl}")).color(theme::TEXT_DIM));
                });
                ui.horizontal(|ui| {
                    let mut en = u.enable;
                    if switch_row(ui, &mut en, "Включена").changed() {
                        if u.index == 0 && !en {
                            self.danger(
                                "Выключить учётную запись",
                                &format!("Учётка «{}» будет выключена. Если это твой единственный вход в веб, ты потеряешь доступ. Продолжить?", u.user),
                                vec![],
                                false,
                                Some(Job::WebUserEnable { index: u.index, enable: false }),
                            );
                        } else {
                            *action = Some(Job::WebUserEnable { index: u.index, enable: en });
                        }
                    }
                    ui.label(RichText::new("Пароль меняется только на странице «Пользователи» в telnet-режиме.").size(12.0).color(theme::TEXT_MUTED));
                });
                ui.add_space(6.0);
            }
        });
    }

    fn web_admin_pass(&mut self, ui: &mut egui::Ui) {
        panel(ui, "Пароль mgts", |ui| {
            ui.label("В веб-интерфейсе учётная запись mgts не показывается.");
            ui.add_space(4.0);
            ui.label(
                RichText::new("Пароль mgts хранится в конфигурации роутера. Его можно прочитать в telnet-режиме на странице «Пароль mgts». В веб-режиме это недоступно.")
                    .size(12.5)
                    .color(theme::TEXT_DIM),
            );
        });
    }

    fn web_router(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData) {
        panel(ui, "Устройство", |ui| {
            egui::Grid::new("web_router_info").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                for (k, v) in &d.info {
                    if v.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(k).color(Color32::from_rgb(160, 170, 190)));
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
        ui.add_space(10.0);
        panel(ui, "Подключение (настройки программы)", |ui| {
            let mut changed = false;
            egui::Grid::new("web_router_conn").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Адрес роутера");
                changed |= theme::field(ui, &mut self.defaults.host, 220.0).changed();
                ui.end_row();
                ui.label("Логин веб-интерфейса");
                changed |= theme::field(ui, &mut self.defaults.web_user, 220.0).changed();
                ui.end_row();
                ui.label("Пароль веб-интерфейса");
                changed |= theme::field_pw(ui, &mut self.defaults.web_password, 220.0).changed();
                ui.end_row();
            });
            if changed {
                let _ = crate::defaults::save_saved(&self.defaults);
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Эти поля меняются только в программе. На роутер они не записываются.").size(12.0).color(theme::TEXT_MUTED));
        });
        ui.add_space(10.0);
        panel(ui, "Резервная копия и опасные действия", |ui| {
            ui.label(RichText::new("Сохранение и восстановление настроек, перезагрузка и сброс — в разделе «Резервная копия».").size(12.5).color(theme::TEXT_DIM));
        });
    }

    fn web_system(&mut self, ui: &mut egui::Ui, action: &mut Option<Job>) {
        panel(ui, "Ping", |ui| {
            ui.horizontal(|ui| {
                ui.label("Адрес:");
                theme::field(ui, &mut self.diag_target, 180.0);
                if theme::soft_button(ui, "Проверить").clicked() {
                    *action = Some(Job::WebPing { host: self.diag_target.clone() });
                }
                if theme::soft_button(ui, "Traceroute").clicked() {
                    *action = Some(Job::WebTrace { host: self.diag_target.clone() });
                }
            });
        });
        ui.add_space(10.0);
        panel(ui, "Сканирование Wi-Fi вокруг", |ui| {
            if theme::soft_button(ui, "Начать сканирование").clicked() {
                *action = Some(Job::WebWifiScan);
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Показывает сети рядом и уровень их сигнала").size(12.0).color(Color32::from_rgb(140, 148, 165)));
        });
        ui.add_space(10.0);
        panel(ui, "Вывод", |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.label(RichText::new(if self.diag_output.is_empty() { "Здесь появится результат" } else { &self.diag_output }).monospace().size(12.5).color(Color32::from_rgb(190, 220, 200)));
            });
        });
    }

    fn web_ports(&mut self, ui: &mut egui::Ui, d: &crate::webtables::WebData, action: &mut Option<Job>) {
        use crate::webtables::proto_label;
        panel(ui, "Проброс портов", |ui| {
            if d.rules.is_empty() {
                ui.label("Правил нет");
            } else {
                let pair = |a: &str, b: &str| if a == b { a.to_string() } else { format!("{}–{}", a, b) };
                egui::Grid::new("web_rules_grid").num_columns(7).spacing([12.0, 4.0]).striped(true).show(ui, |ui| {
                    for h in ["Вкл", "Название", "Протокол", "Внешние порты", "Внутренние порты", "IP", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, r) in d.rules.iter().enumerate() {
                        ui.label(if r.enable { "да" } else { "нет" });
                        ui.label(&r.name);
                        ui.label(proto_label(&r.proto));
                        ui.label(pair(&r.ext_min, &r.ext_max));
                        ui.label(pair(&r.int_min, &r.int_max));
                        ui.label(&r.host);
                        ui.horizontal(|ui| {
                            if ui.button("Изменить").clicked() {
                                self.port_edit = Some(i);
                                self.port_form = r.clone();
                            }
                            if ui.button("Удалить").clicked() {
                                *action = Some(Job::WebPortDelete { index: i });
                            }
                        });
                        ui.end_row();
                    }
                });
            }
            ui.add_space(10.0);
            let editing = self.port_edit.is_some();
            ui.label(RichText::new(if editing { "Изменить правило" } else { "Добавить правило" }).strong());
            egui::Grid::new("web_port_form").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Название");
                theme::field(ui, &mut self.port_form.name, 260.0);
                ui.end_row();
                ui.label("Включено");
                switch_row(ui, &mut self.port_form.enable, "да").changed();
                ui.end_row();
                ui.label("Протокол");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.port_form.proto, "0".to_string(), "TCP");
                    ui.selectable_value(&mut self.port_form.proto, "1".to_string(), "UDP");
                    ui.selectable_value(&mut self.port_form.proto, "2".to_string(), "TCP и UDP");
                });
                ui.end_row();
                ui.label("Внешние порты");
                ui.horizontal(|ui| {
                    ui.label("с");
                    theme::field(ui, &mut self.port_form.ext_min, 70.0);
                    ui.label("по");
                    theme::field(ui, &mut self.port_form.ext_max, 70.0);
                });
                ui.end_row();
                ui.label("Внутренние порты");
                ui.horizontal(|ui| {
                    ui.label("с");
                    theme::field(ui, &mut self.port_form.int_min, 70.0);
                    ui.label("по");
                    theme::field(ui, &mut self.port_form.int_max, 70.0);
                });
                ui.end_row();
                ui.label("IP-адрес устройства");
                ui.horizontal(|ui| {
                    theme::field(ui, &mut self.port_form.host, 150.0);
                    let options: Vec<(String, String, String)> = d
                        .binds
                        .iter()
                        .map(|b| {
                            let nm = self
                                .bind_names
                                .get(&b.mac.to_lowercase())
                                .map(|s| s.trim().to_string())
                                .unwrap_or_default();
                            (b.ip.clone(), b.mac.clone(), nm)
                        })
                        .collect();
                    let cur_ip = self.port_form.host.trim().to_string();
                    let cur = options.iter().find(|(ip, _, _)| ip.trim() == cur_ip);
                    let sel_text = match cur {
                        Some((ip, mac, nm)) => {
                            if nm.is_empty() {
                                format!("{} — {}", ip, mac)
                            } else {
                                format!("{} — {}", ip, nm)
                            }
                        }
                        None => "выбрать из привязок".to_string(),
                    };
                    egui::ComboBox::from_id_salt("port_host_pick")
                        .selected_text(sel_text)
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            if options.is_empty() {
                                ui.label(RichText::new("Привязок MAC-IP нет").color(theme::TEXT_DIM));
                            }
                            for (ip, mac, nm) in &options {
                                let text = if nm.is_empty() {
                                    format!("{} — {}", ip, mac)
                                } else {
                                    format!("{} — {} ({})", ip, nm, mac)
                                };
                                if ui.selectable_label(*ip == cur_ip, text).clicked() {
                                    self.port_form.host = ip.clone();
                                }
                            }
                        });
                });
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if editing {
                    if theme::primary_button(ui, "Сохранить изменения").clicked() {
                        *action = Some(Job::WebPortSave { index: self.port_edit, rule: self.port_form.clone() });
                    }
                    if ui.button("Отмена").clicked() {
                        self.port_edit = None;
                        self.port_form = Default::default();
                    }
                } else if theme::primary_button(ui, "Добавить правило").clicked() {
                    *action = Some(Job::WebPortSave { index: None, rule: self.port_form.clone() });
                }
                ui.label(RichText::new("Порты 1–65535. Лимит роутера — 12 правил.").size(12.0).color(Color32::from_rgb(140, 150, 168)));
            });
        });
    }

    // ---------- Выбор папки и файла ----------


    fn open_picker(&mut self, target: PickerTarget) {
        let file_mode = target != PickerTarget::CfgDir;
        let source = match target {
            PickerTarget::CfgDir => self.cfg_path.clone(),
            PickerTarget::WebBackupFile => self.backup_file.clone(),
            PickerTarget::TelnetRestoreFile => self.restore_file.clone(),
        };
        let candidate = if file_mode {
            std::path::Path::new(&source)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            source.clone()
        };
        let start = if std::path::Path::new(&candidate).is_dir() {
            candidate
        } else {
            user_folder("Desktop").unwrap_or_else(|| "C:\\".to_string())
        };
        let file_name = if file_mode {
            std::path::Path::new(&source)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        let (items, error) = match fs_list(&start) {
            Ok(v) => (v, String::new()),
            Err(e) => (Vec::new(), e),
        };
        self.picker = Some(Picker { target, dir: start, items, file_name, error });
    }

    fn picker_goto(&mut self, dir: String) {
        if let Some(p) = self.picker.as_mut() {
            match fs_list(&dir) {
                Ok(items) => {
                    p.dir = dir;
                    p.items = items;
                    p.error.clear();
                }
                Err(e) => p.error = e,
            }
        }
    }

    fn show_picker(&mut self, ctx: &egui::Context) {
        if self.picker.is_none() {
            return;
        }
        let mut nav: Option<String> = None;
        let mut chosen: Option<String> = None;
        let mut cancel = false;
        {
            let p = self.picker.as_mut().unwrap();
            let file_mode = p.target != PickerTarget::CfgDir;
            let title = match p.target {
                PickerTarget::CfgDir => "Выбор папки для резервной копии",
                PickerTarget::WebBackupFile => "Выбор файла резервной копии",
                PickerTarget::TelnetRestoreFile => "Выбор файла telnet-копии",
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(true)
                .default_width(560.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Папка:");
                        ui.label(RichText::new(&p.dir).monospace().color(Color32::from_rgb(160, 210, 255)));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Быстрый переход:");
                        if let Some(d) = user_folder("Desktop") {
                            if ui.button("Рабочий стол").clicked() {
                                nav = Some(d);
                            }
                        }
                        if let Some(d) = user_folder("Documents") {
                            if ui.button("Мои документы").clicked() {
                                nav = Some(d);
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Вверх").clicked() {
                            if let Some(par) = std::path::Path::new(&p.dir).parent() {
                                nav = Some(par.to_string_lossy().to_string());
                            }
                        }
                        for letter in (b'A'..=b'Z').rev() {
                            let d = format!("{}:\\", letter as char);
                            if std::path::Path::new(&d).exists() && ui.small_button(format!("{}:", letter as char)).clicked() {
                                nav = Some(d);
                            }
                        }
                    });
                    if !p.error.is_empty() {
                        ui.label(RichText::new(&p.error).color(Color32::from_rgb(255, 140, 140)));
                    }
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        if p.items.is_empty() {
                            ui.label("Нет папок и файлов");
                        }
                        for (name, is_dir) in &p.items {
                            let text = if *is_dir { format!("📁  {}", name) } else { format!("📄  {}", name) };
                            let selected = file_mode && !*is_dir && p.file_name == *name;
                            if ui.selectable_label(selected, text).clicked() {
                                if *is_dir {
                                    let base = std::path::PathBuf::from(&p.dir).join(name);
                                    nav = Some(base.to_string_lossy().to_string());
                                } else {
                                    p.file_name = name.clone();
                                }
                            }
                        }
                    });
                    ui.separator();
                    if file_mode {
                        ui.horizontal(|ui| {
                            ui.label("Имя файла:");
                            theme::field(ui, &mut p.file_name, 360.0);
                        });
                        if ui.button(RichText::new("Выбрать этот файл").size(14.0)).clicked() && !p.file_name.trim().is_empty() {
                            let base = std::path::PathBuf::from(&p.dir).join(p.file_name.trim());
                            chosen = Some(base.to_string_lossy().to_string());
                        }
                    } else if ui.button(RichText::new("Выбрать эту папку").size(14.0)).clicked() {
                        chosen = Some(p.dir.clone());
                    }
                    if ui.button("Отмена").clicked() {
                        cancel = true;
                    }
                });
        }
        if let Some(nd) = nav {
            self.picker_goto(nd);
        }
        if let Some(c) = chosen {
            let target = self.picker.as_ref().map(|p| p.target).unwrap_or(PickerTarget::CfgDir);
            match target {
                PickerTarget::CfgDir => self.cfg_path = c,
                PickerTarget::WebBackupFile => self.backup_file = c,
                PickerTarget::TelnetRestoreFile => self.restore_file = c,
            }
            self.picker = None;
        } else if cancel {
            self.picker = None;
        }
    }

    // ---------- Пароль mgts ----------

    fn page_admin_pass(&mut self, ui: &mut egui::Ui) {
        theme::page_title(ui, "Пароль mgts", "Пароль и включение учётной записи администратора mgts");
        ui.add_space(12.0);

        let n = self.tables.count("DevAuthInfo");
        let mut row = 0usize;
        let mut found = false;
        for r in 0..n {
            if self.tables.cell("DevAuthInfo", r, "User").eq_ignore_ascii_case("mgts") {
                row = r;
                found = true;
                break;
            }
        }
        let user = self.tables.cell("DevAuthInfo", row, "User");
        let pass = self.tables.cell("DevAuthInfo", row, "Pass");
        let enable = self.tables.cell("DevAuthInfo", row, "Enable");
        let level = self.tables.cell("DevAuthInfo", row, "Level");
        let app = self.tables.cell("DevAuthInfo", row, "AppID");

        if !found || pass.is_empty() || pass == "******" {
            panel(ui, "Учётная запись mgts", |ui| {
                ui.label(RichText::new("В текущей конфигурации роутера не найден пароль учётной записи mgts.").color(theme::TEXT));
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Подключись к роутеру по telnet и нажми «Обновить» вверху — программа заново прочитает конфигурацию.")
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                );
            });
            return;
        }

        let mut copied = false;
        let mut set_enable: Option<(usize, bool)> = None;
        panel(ui, "Учётная запись mgts", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Логин").size(13.0).color(theme::TEXT_DIM));
                ui.add_space(4.0);
                let mut u = user.clone();
                theme::field_ro(ui, &mut u, 220.0);
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Пароль").size(13.0).color(theme::TEXT_DIM));
                ui.add_space(4.0);
                let mut p = pass.clone();
                theme::field_ro(ui, &mut p, 260.0);
                if theme::soft_button(ui, "Скопировать пароль").clicked() {
                    ui.output_mut(|o| o.copied_text = pass.clone());
                    copied = true;
                }
            });
            ui.add_space(10.0);
            info_row(ui, "Уровень доступа", if level == "1" { "администратор" } else { "пользователь" });
            info_row(
                ui,
                "Назначение",
                match app.as_str() {
                    "1" => "веб-интерфейс",
                    "2" => "telnet",
                    "4" => "служебная",
                    "5" => "Samba",
                    _ => "другая",
                },
            );
            let state = if enable == "1" {
                "учётная запись включена".to_string()
            } else {
                format!("учётная запись выключена (Enable={})", if enable.is_empty() { "0" } else { &enable })
            };
            info_row(ui, "Состояние", &state);
            if enable != "1" {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Учётная запись выключена. Чтобы войти под mgts, её нужно включить. Пароль при включении не меняется.")
                        .size(12.5)
                        .color(Color32::from_rgb(240, 190, 100)),
                );
                ui.add_space(8.0);
                if theme::primary_button(ui, "Включить учётную запись mgts").clicked() {
                    set_enable = Some((row, true));
                }
            } else {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Учётная запись включена — можно войти в веб-интерфейс как mgts.")
                        .size(12.5)
                        .color(theme::OK),
                );
                ui.add_space(8.0);
                if theme::danger_button(ui, "Выключить учётную запись mgts").clicked() {
                    set_enable = Some((row, false));
                }
            }
        });

        ui.add_space(10.0);
        panel(ui, "Как получен пароль", |ui| {
            ui.label(
                RichText::new("Пароль прочитан из таблицы DevAuthInfo текущей расшифрованной конфигурации роутера (db_user_cfg.xml). Получение пароля ничего не меняет на роутере. Включение учётной записи выполняется отдельной кнопкой и не меняет пароль.")
                    .size(12.5)
                    .color(theme::TEXT_DIM),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Для входа открой http://192.168.1.1 и укажи логин mgts и этот пароль.")
                    .size(12.5)
                    .color(theme::TEXT_MUTED),
            );
        });

        if let Some((r, enable)) = set_enable {
            if enable {
                self.danger(
                    "Включить учётную запись mgts",
                    "Учётная запись mgts получит полные права администратора в веб-интерфейсе. Пароль останется прежним. Продолжить?",
                    ops::dev_user_enable(r, true),
                    true,
                    None,
                );
            } else {
                self.danger(
                    "Выключить учётную запись mgts",
                    "Вход в веб-интерфейс под mgts перестанет работать. Пароль останется прежним, его можно будет снова получить на этой вкладке. Продолжить?",
                    ops::dev_user_enable(r, false),
                    true,
                    None,
                );
            }
        }

        if copied {
            self.toast("Пароль mgts скопирован", true);
        }
    }

    // ---------- Резервная копия (веб-режим) ----------

    fn page_backup(&mut self, ui: &mut egui::Ui) {
        if self.web_mode {
            self.page_backup_web(ui);
        } else {
            self.page_backup_telnet(ui);
        }
    }

    fn page_backup_telnet(&mut self, ui: &mut egui::Ui) {
        self.ensure_worker();
        theme::page_title(ui, "Резервная копия", "Сохранение и восстановление настроек через telnet. Копия — файл .bin, как в веб-интерфейсе роутера.");
        ui.add_space(12.0);
        if !self.connected {
            ui.label(RichText::new("Сейчас нет связи по telnet. Нажми «Подключиться» внизу слева.").size(13.0).color(Color32::from_rgb(230, 180, 80)));
            ui.add_space(8.0);
        }

        panel(ui, "Сохранение настроек в файл", |ui| {
            ui.label("Папка для копии:");
            ui.horizontal(|ui| {
                theme::field(ui, &mut self.cfg_path, 420.0);
                if ui.button("Обзор…").clicked() {
                    self.open_picker(PickerTarget::CfgDir);
                }
            });
            ui.add_space(6.0);
            if theme::primary_button(ui, "💾  Сохранить резервную копию").clicked() {
                if let Some(w) = self.worker.as_mut() {
                    if !w.busy {
                        w.send(Job::Backup { dir: self.cfg_path.clone() });
                        self.status = "Скачиваю конфиг…".into();
                    } else {
                        self.toast("Подожди: предыдущая операция ещё идёт", false);
                    }
                } else {
                    self.toast("Сначала подключись к роутеру", false);
                }
            }
            ui.label(
                RichText::new("Файл .bin, зашифрован как родная резервная копия роутера. В копию входят все настройки роутера.")
                    .size(12.0)
                    .color(Color32::from_rgb(150, 158, 174)),
            );
        });

        ui.add_space(10.0);
        panel(ui, "Восстановление из файла", |ui| {
            ui.label("Файл копии (.bin, зашифрованная резервная копия):");
            ui.horizontal(|ui| {
                theme::field(ui, &mut self.restore_file, 480.0);
                if ui.button("Обзор…").clicked() {
                    self.open_picker(PickerTarget::TelnetRestoreFile);
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::soft_button(ui, "📋  Предпросмотр изменений").clicked() {
                    let path = self.restore_file.trim().to_string();
                    if path.is_empty() {
                        self.toast("Укажи файл копии", false);
                    } else if !std::path::Path::new(&path).is_file() {
                        self.toast("Файл копии не найден", false);
                    } else {
                        self.restore_preview.clear();
                        self.restore_report.clear();
                        if let Some(w) = self.worker.as_mut() {
                            if !w.busy {
                                w.send(Job::RestorePreview { path });
                                self.status = "Читаю копию и настройки роутера…".into();
                            } else {
                                self.toast("Подожди: предыдущая операция ещё идёт", false);
                            }
                        }
                    }
                }
                ui.label(RichText::new("Покажет поля, которые изменятся. Настройки роутера не меняются.").size(12.0).color(Color32::from_rgb(150, 158, 174)));
            });
            if !self.restore_preview.is_empty() {
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(theme::INPUT)
                    .stroke(egui::Stroke::new(1.0, theme::BORDER))
                    .rounding(9.0)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("restore_preview_scroll")
                            .max_height(320.0)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&self.restore_preview)
                                        .monospace()
                                        .size(12.0)
                                        .color(Color32::from_rgb(200, 222, 240)),
                                );
                            });
                    });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::danger_button(ui, "Восстановить настройки из копии").clicked() {
                    let path = self.restore_file.trim().to_string();
                    if path.is_empty() {
                        self.toast("Укажи файл копии", false);
                    } else if !std::path::Path::new(&path).is_file() {
                        self.toast("Файл копии не найден", false);
                    } else {
                        self.danger(
                            "Восстановить настройки из копии",
                            "Будут восстановлены Wi-Fi, LAN/DHCP, проброс портов, привязки MAC-IP, DMZ, UPnP, DNS, брандмауэр, DDNS, SNTP, Samba, FTP и журнал. WAN, TR-069, пользователи, telnet и телефония останутся как сейчас. Лишние текущие правила и привязки не удаляются. Изменённые поля будут сохранены во флеш-память роутера. Продолжить?",
                            vec![],
                            false,
                            Some(Job::RestoreTelnet { path }),
                        );
                    }
                }
                ui.label(RichText::new("Меняются только поля, которые отличаются от текущих. Сначала нажми «Предпросмотр изменений».").size(12.0).color(Color32::from_rgb(150, 158, 174)));
            });
            if !self.restore_report.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(&self.restore_report)
                        .monospace()
                        .size(12.0)
                        .color(Color32::from_rgb(180, 215, 190)),
                );
            }
        });

        ui.add_space(10.0);
        panel(ui, "Опасные действия", |ui| {
            let danger_btn = |ui: &mut egui::Ui, text: &str| -> bool {
                ui.add(
                    egui::Button::new(RichText::new(text).size(14.5).strong().color(Color32::from_rgb(255, 232, 232)))
                        .fill(Color32::from_rgb(120, 32, 36))
                        .stroke(egui::Stroke::new(1.0, Color32::from_rgb(224, 78, 78)))
                        .rounding(9.0)
                        .min_size(egui::vec2(260.0, 38.0)),
                )
                .clicked()
            };
            if danger_btn(ui, "Перезагрузить роутер") {
                self.danger(
                    "Перезагрузить роутер",
                    "Связь оборвётся на 1–3 минуты. Продолжить?",
                    vec![],
                    false,
                    Some(Job::Reboot),
                );
            }
            ui.add_space(6.0);
            if danger_btn(ui, "Сбросить всё к заводским настройкам") {
                self.danger(
                    "Полный сброс роутера",
                    "Все настройки будут стёрты: Wi-Fi, пароли, проброс портов, телефония. Роутер нужно будет заново настроить, доступ в интернет и телефон могут пропасть до прихода мастера. Точно сбросить?",
                    vec![],
                    false,
                    Some(Job::FactoryReset),
                );
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Сброс и перезагрузка всегда требуют подтверждения.").size(12.0).color(Color32::from_rgb(150, 158, 174)));
        });
    }

    fn page_backup_web(&mut self, ui: &mut egui::Ui) {
        self.ensure_worker();
        theme::page_title(ui, "Резервная копия", "Сохранение и восстановление настроек через веб-интерфейс роутера. Работает, когда telnet закрыт.");
        ui.add_space(12.0);

        panel(ui, "Вход в веб-интерфейс", |ui| {
            ui.label(format!("Адрес роутера: {}   •   Логин веб-интерфейса: {}", self.defaults.host, self.defaults.web_user));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if theme::soft_button(ui, "  Проверить вход").clicked() {
                    if let Some(w) = self.worker.as_mut() {
                        if !w.busy {
                            w.send(Job::WebTest);
                            self.web_status = "Проверяю вход…".into();
                        }
                    }
                }
                ui.label(RichText::new(&self.web_status).size(13.0).color(Color32::from_rgb(160, 200, 235)));
            });
        });

        ui.add_space(10.0);
        panel(ui, "Сохранение настроек в файл", |ui| {
            ui.label("Папка для копии:");
            ui.horizontal(|ui| {
                theme::field(ui, &mut self.cfg_path, 420.0);
                if ui.button("Обзор…").clicked() {
                    self.open_picker(PickerTarget::CfgDir);
                }
            });
            ui.add_space(6.0);
            if theme::primary_button(ui, "💾  Сохранить резервную копию").clicked() {
                if let Some(w) = self.worker.as_mut() {
                    if !w.busy {
                        w.send(Job::WebBackup { dir: self.cfg_path.clone() });
                        self.web_status = "Читаю настройки и сохраняю…".into();
                    } else {
                        self.toast("Подожди: предыдущая операция ещё идёт", false);
                    }
                } else {
                    self.toast("Сначала подключись к роутеру", false);
                }
            }
            ui.label(
                RichText::new("Файл .bin, зашифрованный как родная резервная копия роутера. В копию входят: Wi-Fi (имена, пароли, скрытость), проброс портов, привязки MAC-IP, DMZ, UPnP, DNS, брандмауэр, LAN/DHCP.")
                    .size(12.0)
                    .color(Color32::from_rgb(150, 158, 174)),
            );
        });

        ui.add_space(10.0);
        panel(ui, "Восстановление из файла", |ui| {
            ui.label("Путь к файлу копии (.bin):");
            ui.horizontal(|ui| {
                theme::field(ui, &mut self.backup_file, 520.0);
                if ui.button("Обзор…").clicked() {
                    self.open_picker(PickerTarget::WebBackupFile);
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::soft_button(ui, "📋  Предпросмотр изменений").clicked() {
                    let path = self.backup_file.trim().to_string();
                    if path.is_empty() {
                        self.toast("Укажи файл копии", false);
                    } else if !std::path::Path::new(&path).is_file() {
                        self.toast("Файл копии не найден", false);
                    } else {
                        self.web_restore_preview.clear();
                        if let Some(w) = self.worker.as_mut() {
                            if !w.busy {
                                w.send(Job::WebRestorePreview { path });
                                self.web_status = "Читаю копию и настройки роутера…".into();
                            } else {
                                self.toast("Подожди: предыдущая операция ещё идёт", false);
                            }
                        }
                    }
                }
                ui.label(RichText::new("Покажет настройки, которые изменятся. Настройки роутера не меняются.").size(12.0).color(Color32::from_rgb(150, 158, 174)));
            });
            if !self.web_restore_preview.is_empty() {
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(theme::INPUT)
                    .stroke(egui::Stroke::new(1.0, theme::BORDER))
                    .rounding(9.0)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("web_restore_preview_scroll")
                            .max_height(240.0)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&self.web_restore_preview)
                                        .monospace()
                                        .size(12.0)
                                        .color(Color32::from_rgb(200, 222, 240)),
                                );
                            });
                    });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::danger_button(ui, "Восстановить настройки из копии").clicked() {
                    let path = self.backup_file.trim().to_string();
                    if path.is_empty() {
                        self.toast("Укажи файл копии", false);
                    } else if !std::path::Path::new(&path).is_file() {
                        self.toast("Файл копии не найден", false);
                    } else {
                        self.danger(
                            "Восстановить настройки из копии",
                            "Будут заменены Wi-Fi, проброс портов, привязки MAC-IP, DMZ, UPnP, брандмауэр, DNS, LAN/DHCP (адрес роутера, маска, пул адресов, время аренды). Перед изменением программа сохранит текущие настройки. Если какой-то шаг не пройдёт, прежние настройки будут возвращены. Восстановление может занять несколько минут. Продолжить?",
                            vec![],
                            false,
                            Some(Job::WebRestore { path }),
                        );
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Будут заменены Wi-Fi, проброс портов, привязки MAC-IP, DMZ, UPnP, брандмауэр, DNS, LAN/DHCP. Восстановление может занять несколько минут; ход работы виден в журнале ниже.").size(12.0).color(Color32::from_rgb(220, 150, 150)));
        });

        ui.add_space(10.0);
        panel(ui, "Журнал веб-режима", |ui| {
            egui::ScrollArea::vertical().max_height(260.0).stick_to_bottom(true).show(ui, |ui| {
                if self.web_log.is_empty() {
                    ui.label(RichText::new("Пока пусто").color(Color32::from_rgb(140, 148, 165)));
                }
                for line in self.web_log.lines() {
                    let t = line.trim_end();
                    if t.is_empty() {
                        ui.add_space(6.0);
                        continue;
                    }
                    let low = t.to_lowercase();
                    let bad = low.contains("ошибка") || low.contains("не удалось") || low.contains("остановлено") || low.contains("отменено");
                    let good = low.ends_with(": ок")
                        || low.ends_with(": без изменений")
                        || low.starts_with("настройки восстановлены")
                        || low.starts_with("проверка: все")
                        || low.starts_with("прежние настройки возвращены");
                    let rich = if bad {
                        RichText::new(t).size(12.5).color(Color32::from_rgb(240, 120, 120))
                    } else if good {
                        RichText::new(t).size(12.5).color(Color32::from_rgb(120, 205, 140))
                    } else if t.ends_with('…') {
                        RichText::new(t).size(12.5).color(Color32::from_rgb(150, 190, 230))
                    } else {
                        RichText::new(t).size(12.5).strong().color(Color32::from_rgb(225, 230, 240))
                    };
                    ui.label(rich);
                }
            });
        });
    }

    // ---------- Диагностика ----------

    fn page_system(&mut self, ui: &mut egui::Ui) {
        theme::page_title(ui, "Диагностика", "Проверка связи и служебные команды");
        ui.add_space(12.0);

        panel(ui, "Ping", |ui| {
            ui.horizontal(|ui| {
                ui.label("Адрес:");
                theme::field(ui, &mut self.diag_target, 180.0);
                if theme::soft_button(ui, "Проверить").clicked() {
                    let t = self.diag_target.clone();
                    if let Some(w) = self.worker.as_mut() {
                        if !w.busy {
                            w.send(Job::Ping { target: t, count: 4 });
                            self.status = "Ping…".into();
                        } else {
                            self.toast("Подожди: предыдущая операция ещё идёт", false);
                        }
                    } else {
                        self.toast("Сначала подключись к роутеру", false);
                    }
                }
                if theme::soft_button(ui, "Traceroute").clicked() {
                    let t = self.diag_target.clone();
                    if let Some(w) = self.worker.as_mut() {
                        if !w.busy {
                            w.send(Job::Trace { target: t });
                            self.status = "Traceroute…".into();
                        } else {
                            self.toast("Подожди: предыдущая операция ещё идёт", false);
                        }
                    } else {
                        self.toast("Сначала подключись к роутеру", false);
                    }
                }
            });
        });

        ui.add_space(10.0);
        panel(ui, "Сканирование Wi-Fi вокруг", |ui| {
            if theme::soft_button(ui, "Начать сканирование").clicked() {
                if let Some(w) = self.worker.as_mut() {
                    if !w.busy {
                        w.send(Job::WifiScan);
                        self.status = "Сканирую Wi-Fi…".into();
                    } else {
                        self.toast("Подожди: предыдущая операция ещё идёт", false);
                    }
                } else {
                    self.toast("Сначала подключись к роутеру", false);
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Показывает сети рядом и уровень их сигнала").size(12.0).color(Color32::from_rgb(140, 148, 165)));
        });

        ui.add_space(10.0);
        panel(ui, "Своя команда оболочки", |ui| {
            ui.horizontal(|ui| {
                theme::field_hint(ui, &mut self.raw_cmd, 420.0, "например: cat /proc/uptime");
                if theme::soft_button(ui, "Выполнить").clicked() {
                    let c = self.raw_cmd.clone();
                    if !c.is_empty() {
                        if let Some(w) = self.worker.as_mut() {
                            if !w.busy {
                                w.send(Job::Raw(c));
                                self.status = "Выполняю…".into();
                            } else {
                                self.toast("Подожди: предыдущая операция ещё идёт", false);
                            }
                        } else {
                            self.toast("Сначала подключись к роутеру", false);
                        }
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Команда выполняется от root. Осторожно: некоторые команды могут изменить настройки.").size(12.0).color(Color32::from_rgb(200, 170, 110)));
        });

        ui.add_space(10.0);
        panel(ui, "Вывод", |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.label(RichText::new(if self.diag_output.is_empty() { "Здесь появится результат" } else { &self.diag_output }).monospace().size(12.5).color(Color32::from_rgb(190, 220, 200)));
            });
        });

        ui.add_space(10.0);
        panel(ui, "Сводка", |ui| {
            info_row(ui, "Прошивка", "V1.1.10P3T21");
            info_row(ui, "PON SN", &self.defaults.pon_sn);
            info_row(ui, "Серийный номер", &self.defaults.serial);
            info_row(ui, "MAC", &self.defaults.mac);
            info_row(ui, "Размер конфига", &format!("{} байт", self.xml_len));
            info_row(ui, "Таблиц в конфиге", &format!("{}", self.tables.len()));
        });
    }

    // ---------- О программе ----------

    fn page_about(&mut self, ui: &mut egui::Ui) {
        theme::page_title(ui, "О программе", "Сведения о программе и журнал действий");
        ui.add_space(12.0);
        panel(ui, "ZTE F670 — панель управления", |ui| {
            ui.label("Программа для управления роутером ZTE F670 (МГТС) с компьютера.");
            ui.label("Подключается по telnet, читает настройки и меняет их через sendcmd.");
            ui.label("");
            ui.label(RichText::new("Как это работает").strong());
            ui.label("• Настройки читаются из флеш-конфига роутера и расшифровываются.");
            ui.label("• Изменения пишутся в базу роутера и сразу сохраняются во флеш.");
            ui.label("• Сквозные и опасные команды требуют подтверждения.");
            ui.add_space(8.0);
            ui.label(RichText::new("Важно").strong().color(Color32::from_rgb(230, 180, 80)));
            ui.label("• Не отключай питание во время сохранения настроек.");
            ui.label("• Не выключай telnet, иначе программа потеряет связь.");
            ui.label("• Перед опасными действиями сделай резервную копию конфига.");
        });

        ui.add_space(10.0);
        panel(ui, "Журнал действий", |ui| {
            egui::ScrollArea::vertical().max_height(300.0).stick_to_bottom(true).show(ui, |ui| {
                if self.log.is_empty() {
                    ui.label(RichText::new("Пока пусто").color(Color32::from_rgb(140, 148, 165)));
                }
                for (line, ok) in &self.log {
                    ui.label(
                        RichText::new(line)
                            .monospace()
                            .size(12.0)
                            .color(if *ok { Color32::from_rgb(170, 210, 185) } else { Color32::from_rgb(240, 130, 130) }),
                    );
                }
            });
        });
    }
}

fn phy_port_label(phy: &str) -> String {
    match phy.trim().to_lowercase().as_str() {
        "eth0" => "LAN1".into(),
        "eth1" => "LAN2".into(),
        "eth2" => "LAN3".into(),
        "eth3" => "LAN4".into(),
        "wlan0" => "SSID 2.4 ГГц".into(),
        "wlan4" => "SSID 5 ГГц".into(),
        other => other.to_string(),
    }
}

fn panel(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(3.0, 15.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0, theme::ACCENT);
            ui.add_space(3.0);
            ui.label(RichText::new(title).size(15.0).strong().color(theme::ACCENT_SOFT));
        });
        ui.add_space(8.0);
        add(ui);
    });
}

fn toggle(ui: &mut egui::Ui, label: &str, value: bool, hint: &str) -> bool {
    let mut v = value;
    let resp = theme::switch(ui, &mut v);
    let text = ui.add(egui::Label::new(RichText::new(label).size(13.5).color(theme::TEXT)).sense(egui::Sense::click()));
    if text.clicked() {
        v = !v;
    }
    let resp = resp.union(text);
    if !hint.is_empty() {
        resp.on_hover_text(hint);
    }
    v
}


fn switch_row(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    let resp = theme::switch(ui, value);
    let mut text = ui.add(egui::Label::new(RichText::new(label).size(13.5).color(theme::TEXT)).sense(egui::Sense::click()));
    if text.clicked() {
        *value = !*value;
        text.mark_changed();
        return resp.union(text);
    }
    resp.union(text)
}

fn setup_note(ui: &mut egui::Ui, text: &str) {
    let galley = ui.painter().layout(
        text.to_owned(),
        egui::FontId::proportional(12.0),
        theme::TEXT_DIM,
        250.0,
    );
    let h = galley.size().y.max(16.0);
    ui.allocate_ui_with_layout(
        egui::vec2(250.0, h),
        egui::Layout::top_down(egui::Align::LEFT),
        |ui| {
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(theme::TEXT_DIM)).wrap());
        },
    );
}

fn info_row(ui: &mut egui::Ui, name: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).size(13.0).color(theme::TEXT_DIM));
        ui.label(RichText::new("·").size(13.0).color(theme::TEXT_MUTED));
        ui.label(RichText::new(value).size(13.0).strong().color(theme::TEXT));
    });
}

fn card(ui: &mut egui::Ui, icon: &str, title: &str, value: &str, sub: &str, accent: Color32, width: f32) {
    card_draw(ui, icon, title, value, sub, accent, width, false);
}

/// Плитка, на которую можно нажать. Возвращает true при клике.
fn card_click(ui: &mut egui::Ui, icon: &str, title: &str, value: &str, sub: &str, accent: Color32, width: f32) -> bool {
    card_draw(ui, icon, title, value, sub, accent, width, true)
}

fn card_draw(ui: &mut egui::Ui, icon: &str, title: &str, value: &str, sub: &str, accent: Color32, width: f32, clickable: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(width, 104.0),
        if clickable { egui::Sense::click() } else { egui::Sense::hover() },
    );
    let resp = if clickable { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    let hovered = clickable && resp.hovered();
    ui.painter().rect_filled(rect, 14.0, if hovered { theme::CARD_HI } else { theme::CARD });
    ui.painter().rect_stroke(rect, 14.0, egui::Stroke::new(1.0, if hovered { theme::BORDER_HI } else { theme::BORDER }));
    let bar = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + 1.0, rect.min.y + 14.0),
        egui::vec2(3.5, rect.height() - 28.0),
    );
    ui.painter().rect_filled(bar, 2.0, accent);
    let ic = egui::Rect::from_min_size(egui::pos2(rect.min.x + 18.0, rect.min.y + 14.0), egui::vec2(28.0, 28.0));
    ui.painter().rect_filled(
        ic,
        8.0,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36),
    );
    ui.painter().text(
        ic.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(15.0),
        accent,
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 54.0, rect.min.y + 28.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        theme::TEXT_DIM,
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 18.0, rect.min.y + 48.0),
        egui::Align2::LEFT_TOP,
        value,
        egui::FontId::proportional(26.0),
        Color32::WHITE,
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 18.0, rect.min.y + 88.0),
        egui::Align2::LEFT_CENTER,
        sub,
        egui::FontId::proportional(11.0),
        theme::TEXT_MUTED,
    );
    clickable && resp.clicked()
}

fn cur_psk_len(s: &str) -> usize {
    s.chars().count().min(16)
}

/// Папка пользователя (Рабочий стол, Документы): сначала в OneDrive, потом в профиле.
fn user_folder(sub: &str) -> Option<String> {
    let user = std::env::var("USERPROFILE").ok().or_else(|| {
        std::env::var("USERNAME").ok().map(|u| format!("C:\\Users\\{u}"))
    })?;
    for cand in [format!("{user}\\OneDrive\\{sub}"), format!("{user}\\{sub}")] {
        if std::path::Path::new(&cand).is_dir() {
            return Some(cand);
        }
    }
    None
}

/// Служебные папки и файлы, которые не надо показывать в выборе файла.
fn is_service_entry(ent: &std::fs::DirEntry, name: &str, is_dir: bool) -> bool {
    if name.starts_with('.') || name.starts_with('$') || name.starts_with("~$") {
        return true;
    }
    let low = name.to_lowercase();
    if matches!(
        low.as_str(),
        "desktop.ini"
            | "thumbs.db"
            | "ehthumbs.db"
            | "system volume information"
            | "appdata"
            | "temp"
            | "tmp"
            | "temporary internet files"
    ) {
        return true;
    }
    if !is_dir && (low.ends_with(".tmp") || low.ends_with(".temp")) {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(md) = ent.metadata() {
            let a = md.file_attributes();
            // Скрытые (0x2) и системные (0x4).
            if a & 0x2 != 0 || a & 0x4 != 0 {
                return true;
            }
        }
    }
    false
}

fn fs_list(dir: &str) -> Result<Vec<(String, bool)>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("Не удалось открыть {}: {}", dir, e))?;
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        let is_dir = ent.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_service_entry(&ent, &name, is_dir) {
            continue;
        }
        out.push((name, is_dir));
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    Ok(out)
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();

        // Автообновление раз в N секунд.
        if self.auto_refresh && self.connected && !self.web_mode {
            let t = now();
            if t - self.last_refresh > self.auto_refresh_sec {
                self.last_refresh = t;
                self.refresh();
            }
        }
        if self.connected || self.confirm.is_some() || self.toast.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }

        self.sidebar(ctx);
        self.top_bar(ctx);
        self.show_page(ctx);

        // Окно подтверждения.
        let mut do_confirm = false;
        let mut do_cancel = false;
        if let Some(c) = self.confirm.as_ref() {
            egui::Window::new("Подтверждение")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(480.0);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if c.danger { "!" } else { "?" })
                                .size(22.0)
                                .color(if c.danger { theme::DANGER } else { theme::ACCENT }),
                        );
                        ui.label(
                            RichText::new(&c.title)
                                .size(18.0)
                                .strong()
                                .color(if c.danger { Color32::from_rgb(255, 150, 150) } else { Color32::WHITE }),
                        );
                    });
                    ui.add_space(10.0);
                    ui.label(RichText::new(&c.text).size(13.5).color(theme::TEXT));
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        let btn = if c.danger {
                            egui::Button::new(RichText::new("Да, продолжить").size(14.0).strong().color(Color32::from_rgb(255, 232, 232)))
                                .fill(Color32::from_rgb(120, 32, 36))
                                .stroke(egui::Stroke::new(1.0, Color32::from_rgb(224, 78, 78)))
                                .rounding(9.0)
                                .min_size(egui::vec2(150.0, 34.0))
                        } else {
                            egui::Button::new(RichText::new("Да, продолжить").size(14.0).strong().color(Color32::WHITE))
                                .fill(theme::ACCENT_DIM)
                                .stroke(egui::Stroke::new(1.0, theme::ACCENT))
                                .rounding(9.0)
                                .min_size(egui::vec2(150.0, 34.0))
                        };
                        if ui.add(btn).clicked() {
                            do_confirm = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Отмена").size(14.0).color(theme::TEXT))
                                    .fill(Color32::from_rgb(26, 34, 54))
                                    .stroke(egui::Stroke::new(1.0, theme::BORDER))
                                    .rounding(9.0)
                                    .min_size(egui::vec2(100.0, 34.0)),
                            )
                            .clicked()
                        {
                            do_cancel = true;
                        }
                    });
                });
        }
        if do_confirm {
            if let Some(c) = self.confirm.take() {
                if let Some(job) = c.job {
                    if let Some(w) = self.worker.as_mut() {
                        if !w.busy {
                            self.web_status = "Отправляю на роутер…".into();
                            if matches!(job, Job::WebRestore { .. }) {
                                self.web_log = "Начинаю восстановление настроек из копии…".into();
                                self.web_restore_preview.clear();
                                self.web_status = "Восстанавливаю настройки…".into();
                            }
                            w.send(job);
                        } else {
                            self.web_status = "Подожди: предыдущая операция ещё идёт".into();
                            self.toast("Подожди: предыдущая операция ещё идёт", false);
                        }
                    }
                } else if !c.writes.is_empty() {
                    self.apply(c.writes, &c.title, c.save);
                }
            }
        } else if do_cancel {
            self.confirm = None;
            self.toast("Отменено", true);
        }

        // Окно со списком Wi-Fi клиентов.
        let mut wifi_list_close = false;
        if let Some(which) = self.wifi_list {
            let (title, clients, band) = if which == 0 {
                ("Клиенты Wi-Fi 2.4 ГГц", &self.sys.wifi_clients_24, "2.4 ГГц")
            } else {
                ("Клиенты Wi-Fi 5 ГГц", &self.sys.wifi_clients_5, "5 ГГц")
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(560.0);
                    ui.add_space(4.0);
                    if clients.is_empty() {
                        ui.label(RichText::new(format!("Подключённых клиентов в сети {band} сейчас нет")).color(theme::TEXT_DIM));
                    } else {
                        egui::Grid::new("wifi_clients_popup").num_columns(4).spacing([14.0, 5.0]).striped(true).show(ui, |ui| {
                            for h in ["MAC-адрес", "Канал", "Скорость", "Сигнал"] {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();
                            for c in clients.iter() {
                                ui.label(RichText::new(&c.mac).monospace());
                                ui.label(&c.chan);
                                ui.label(format!("{} / {}", c.txrate, c.rxrate));
                                ui.label(format!("{} дБм", c.rssi));
                                ui.end_row();
                            }
                        });
                        ui.add_space(6.0);
                        let name_of = |mac: &str| -> String {
                            let mac_up = mac.trim().to_uppercase();
                            let by_mac = self.sys.hosts.iter().find(|h| h.mac.trim().to_uppercase() == mac_up);
                            if let Some(h) = by_mac {
                                if let Some(n) = self.bind_names.get(&h.mac.trim().to_uppercase()) {
                                    if !n.trim().is_empty() {
                                        return n.clone();
                                    }
                                }
                                if !h.name.trim().is_empty() {
                                    return h.name.clone();
                                }
                            }
                            String::new()
                        };
                        let mut any_name = false;
                        for c in clients.iter() {
                            if !name_of(&c.mac).is_empty() {
                                any_name = true;
                                break;
                            }
                        }
                        if any_name {
                            ui.label(RichText::new("Названия устройств").size(12.5).color(theme::TEXT_DIM));
                            ui.add_space(2.0);
                            for c in clients.iter() {
                                let n = name_of(&c.mac);
                                if !n.is_empty() {
                                    ui.label(RichText::new(format!("{} — {}", c.mac, n)).size(12.5).color(theme::TEXT));
                                }
                            }
                        }
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if theme::soft_button(ui, "Закрыть").clicked() {
                            wifi_list_close = true;
                        }
                    });
                });
        }
        if wifi_list_close {
            self.wifi_list = None;
        }

        // Окно «Определение устройства».
        let mut guess_close = false;
        let mut guess_save: Option<(String, String)> = None;
        if let Some(g) = self.device_guess.as_ref() {
            egui::Window::new("Определение устройства")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(540.0);
                    ui.add_space(4.0);
                    ui.label(RichText::new("Что это может быть").size(18.0).strong().color(Color32::WHITE));
                    ui.add_space(10.0);
                    info_row(ui, "MAC-адрес", &g.mac);
                    if !g.ip.is_empty() {
                        info_row(ui, "IP-адрес", &g.ip);
                    }
                    if !g.port.is_empty() {
                        info_row(ui, "Подключение", &g.port);
                    }
                    if !g.hostname.trim().is_empty() {
                        info_row(ui, "Имя от роутера", g.hostname.trim());
                    }
                    info_row(ui, "Производитель по MAC", &g.vendor);
                    ui.add_space(10.0);
                    ui.label(RichText::new("Гипотеза").size(12.5).color(theme::TEXT_DIM));
                    ui.add_space(2.0);
                    if g.hypothesis.is_empty() {
                        ui.label(RichText::new("Точных признаков нет. Возможно, это обычное устройство в сети.").color(theme::TEXT));
                    }
                    for line in &g.hypothesis {
                        ui.label(RichText::new(format!("•  {line}")).size(13.0).color(theme::TEXT));
                    }
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Это только догадка по MAC-адресу и имени. Точное название можно вписать в разделе «LAN и DHCP», карточка «Привязки MAC-IP».")
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if theme::primary_button(ui, &format!("Записать название «{}»", g.suggested)).clicked() {
                            guess_save = Some((g.mac.clone(), g.suggested.clone()));
                            guess_close = true;
                        }
                        if theme::soft_button(ui, "Закрыть").clicked() {
                            guess_close = true;
                        }
                    });
                });
        }
        if let Some((mac, name)) = guess_save {
            self.bind_names.insert(mac.to_lowercase(), name);
            let _ = names::save(&self.bind_names);
            self.toast("Название устройства сохранено", true);
        }
        if guess_close {
            self.device_guess = None;
        }

        self.show_picker(ctx);

        // Всплывающее сообщение.
        let mut close_toast = false;
        if let Some(t) = self.toast.as_ref() {
            if now() - t.time > 5.0 {
                close_toast = true;
            } else {
                egui::Window::new("toast")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-18.0, -18.0])
                    .frame(
                        egui::Frame::none()
                            .fill(theme::CARD)
                            .stroke(egui::Stroke::new(1.0, if t.ok { theme::OK } else { theme::DANGER }))
                            .rounding(12.0)
                            .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                            .shadow(egui::Shadow {
                                offset: egui::vec2(0.0, 6.0),
                                blur: 18.0,
                                spread: 0.0,
                                color: Color32::from_black_alpha(120),
                            }),
                    )
                    .show(ctx, |ui| {
                        ui.set_max_width(480.0);
                        ui.horizontal(|ui| {
                            let color = if t.ok { theme::OK } else { theme::DANGER };
                            theme::dot(ui, color, 10.0);
                            ui.add_space(2.0);
                            ui.add(egui::Label::new(RichText::new(&t.text).color(theme::TEXT).size(13.5)).wrap());
                            ui.add_space(6.0);
                            if ui
                                .add(egui::Button::new(RichText::new("×").size(15.0).color(theme::TEXT_DIM)).frame(false))
                                .clicked()
                            {
                                close_toast = true;
                            }
                        });
                    });
            }
        }
        if close_toast {
            self.toast = None;
        }
    }
}
