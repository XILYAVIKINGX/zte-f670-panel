// Фоновый поток: держит telnet-сессию и выполняет задачи по очереди.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use crate::cfgfile;
use crate::cfgmodel::{parse_xml, XmlTables};
use crate::db;
use crate::sysinfo::{collect, SysInfo};
use crate::telnet::{ConnSettings, TelnetConn};

#[derive(Clone)]
pub struct WriteCmd {
    pub table: String,
    pub row: usize,
    pub field: String,
    pub value: String,
}

pub enum Job {
    Connect,
    Refresh,
    Apply { writes: Vec<WriteCmd>, save: bool, label: String },
    Raw(String),
    Ping { target: String, count: u32 },
    Trace { target: String },
    WifiScan,
    Reboot,
    FactoryReset,
    SaveSettings,
    Backup { dir: String },
    RestoreTelnet { path: String },
    RestorePreview { path: String },
    Disconnect,
    WebTest,
    WebBackup { dir: String },
    WebRestorePreview { path: String },
    WebRestore { path: String },
    WebLoad,
    WebPortSave { index: Option<usize>, rule: crate::webtables::PortRule },
    WebPortDelete { index: usize },
    WebBindAdd { ip: String, mac: String },
    WebBindDelete { index: usize },
    WebWifiSave { index: usize, essid: String, psk: String },
    WebWifiEnable { index: usize, enable: bool },
    WebDmz { enable: bool, ip: String },
    WebFirewall { level: String, anti_attack: bool },
    WebUpnp { enable: bool },
    WebPing { host: String },
    WebTrace { host: String },
    WebWifiScan,
    WebUserEnable { index: usize, enable: bool },
    WebSambaEnable { enable: bool },
    WebEnableTelnet { host: String, web_user: String, web_pass: String },
    SetupHost { extra: String },
    SetupEnableTelnet { host: String, web_user: String, web_pass: String },
    SetupTelnetPassword { host: String, port: u16, user: String, web_user: String, web_pass: String },
    SetupWebCheck { host: String, web_user: String, web_pass: String },
}

pub struct RefreshData {
    pub tables: XmlTables,
    pub sys: SysInfo,
    pub xml_len: usize,
}

pub enum Answer {
    Ok(String),
    Restore(String),
    RestorePreview(String),
    Refreshed(Box<RefreshData>),
    Text(String),
    /// Промежуточная строка хода работы (веб-режим).
    WebProgress(String),
    /// Предпросмотр восстановления веб-копии: какие настройки отличаются от текущих.
    WebRestorePreview(String),
    /// Итог восстановления настроек через веб: удалось ли и текст отчёта.
    WebRestoreResult { ok: bool, text: String },
    /// Резервная копия через веб сохранена: строка для журнала.
    WebBackupSaved(String),
    /// Ошибка сохранения резервной копии через веб.
    WebBackupErr(String),
    Web(Box<crate::webtables::WebData>, String),
    Notice(String),
    SetupHost(Result<String, String>),
    SetupEnable(Result<String, String>),
    SetupPassword(Result<String, String>),
    SetupWeb(Result<String, String>),
    WebUpdate {
        rules: Option<Vec<crate::webtables::PortRule>>,
        binds: Option<Vec<crate::webtables::Bind>>,
        wifi: Option<Vec<crate::webtables::WifiNet>>,
        msg: String,
    },
}

pub struct Worker {
    tx: Sender<Job>,
    pub rx: Receiver<Result<Answer, String>>,
    pub busy: bool,
}

impl Worker {
    pub fn start(settings: ConnSettings) -> Self {
        let (job_tx, job_rx) = channel::<Job>();
        let (res_tx, res_rx) = channel::<Result<Answer, String>>();
        thread::spawn(move || run(settings, job_rx, res_tx));
        Self { tx: job_tx, rx: res_rx, busy: false }
    }

    pub fn send(&mut self, job: Job) {
        self.busy = true;
        let _ = self.tx.send(job);
    }
}

    fn run(settings: ConnSettings, rx: Receiver<Job>, tx: Sender<Result<Answer, String>>) {
    let mut conn: Option<TelnetConn> = None;

    while let Ok(job) = rx.recv() {
        if is_web_job(&job) {
            let res = run_web_job(&settings, job, &tx);
            let _ = tx.send(res);
            continue;
        }
        if matches!(job, Job::Disconnect) {
            conn = None;
            let _ = tx.send(Ok(Answer::Ok("Сессия закрыта".into())));
            continue;
        }
        if conn.is_none() {
            match TelnetConn::connect(&settings) {
                Ok(c) => conn = Some(c),
                Err(e) => {
                    let _ = tx.send(Err(e));
                    continue;
                }
            }
        }
        let alive = conn.as_mut().map(|c| c.is_alive()).unwrap_or(false);
        if !alive {
            match TelnetConn::connect(&settings) {
                Ok(nc) => conn = Some(nc),
                Err(e) => {
                    conn = None;
                    let _ = tx.send(Err(format!("Связь потеряна: {e}")));
                    continue;
                }
            }
        }

        let mut drop_conn = false;
        let res: Result<Answer, String> = {
            let c = conn.as_mut().unwrap();
            match job {
                Job::Connect => Ok(Answer::Ok("Подключение установлено".into())),
                Job::Refresh => refresh(c),
                Job::Apply { writes, save, label } => {
                    let res = (|| -> Result<Answer, String> {
                        crate::validate::check_writes(&writes, "")
                            .map_err(|e| crate::validate::with_label(&label, &e))?;
                        let xml = cfgfile::fetch_cfg(c)?;
                        let current = parse_xml(&xml);
                        let old: Vec<Option<String>> = writes
                            .iter()
                            .map(|w| {
                                current
                                    .inner
                                    .get(&w.table)
                                    .and_then(|rows| rows.get(w.row))
                                    .and_then(|row| row.get(&w.field))
                                    .cloned()
                            })
                            .collect();
                        match db::apply_writes(c, &writes, &old, save) {
                            Ok(()) => Ok(Answer::Ok(format!("{label}: применено и сохранено"))),
                            Err(e) => Err(format!("{label}: {e}")),
                        }
                    })();
                    res
                }
                Job::Raw(cmd) => c.cmd(&cmd).map(Answer::Text),
                Job::Ping { target, count } => {
                    let cmd = format!("ping -c {} {}", count, target);
                    c.cmd(&cmd).map(Answer::Text)
                }
                Job::Trace { target } => {
                    let cmd = format!("traceroute -m 15 -w 1 {}", target);
                    c.cmd(&cmd).map(Answer::Text)
                }
                Job::WifiScan => c.cmd_wait("iwlist wlan0 scan", std::time::Duration::from_secs(25)).map(|t| {
                    if t.trim().is_empty() {
                        Answer::Text("Список сетей пуст: роутер не вернул данные сканирования.".into())
                    } else {
                        let nets = crate::sysinfo::parse_iwlist(&t);
                        if nets.is_empty() {
                            Answer::Text(t)
                        } else {
                            Answer::Text(crate::sysinfo::format_scan_nets(&nets))
                        }
                    }
                }),
                Job::Reboot => {
                    let out = c.cmd("reboot").unwrap_or_default();
                    Ok(Answer::Ok(format!("Команда перезагрузки отправлена. {}", out).trim().to_string()))
                }
                Job::FactoryReset => {
                    // Полный сброс настроек устройства.
                    let out = c.cmd("sendcmd 01 DB reset").unwrap_or_default();
                    drop_conn = true;
                    Ok(Answer::Ok(format!("Запущен сброс. Роутер перезагрузится.\n{out}")))
                }
                Job::SaveSettings => db::save(c).map(Answer::Ok),
                Job::Backup { dir } => backup(c, &dir),
                Job::RestoreTelnet { path } => {
                    crate::restore::restore(c, std::path::Path::new(&path)).map(Answer::Restore)
                }
                Job::RestorePreview { path } => {
                    crate::restore::preview(c, std::path::Path::new(&path)).map(Answer::RestorePreview)
                }
                Job::Disconnect => Ok(Answer::Ok("Сессия закрыта".into())),
                Job::WebTest
                | Job::WebBackup { .. }
                | Job::WebRestorePreview { .. }
                | Job::WebRestore { .. }
                | Job::WebLoad
                | Job::WebPortSave { .. }
                | Job::WebPortDelete { .. }
                | Job::WebBindAdd { .. }
                | Job::WebBindDelete { .. }
                | Job::WebWifiSave { .. }
                | Job::WebWifiEnable { .. }
                | Job::WebDmz { .. }
                | Job::WebFirewall { .. }
                | Job::WebUpnp { .. }
                | Job::WebPing { .. }
                | Job::WebTrace { .. }
                | Job::WebWifiScan
                | Job::WebUserEnable { .. }
                | Job::WebSambaEnable { .. }
                | Job::WebEnableTelnet { .. }
                | Job::SetupHost { .. }
                | Job::SetupEnableTelnet { .. }
                | Job::SetupTelnetPassword { .. }
                | Job::SetupWebCheck { .. } => Err("Веб-задача не должна попадать в telnet-ветку".into()),
            }
        };
        if drop_conn {
            conn = None;
        }
        let _ = tx.send(res);
    }
}

fn is_web_job(job: &Job) -> bool {
    matches!(
        job,
        Job::WebTest
            | Job::WebBackup { .. }
            | Job::WebRestorePreview { .. }
            | Job::WebRestore { .. }
            | Job::WebLoad
            | Job::WebPortSave { .. }
            | Job::WebPortDelete { .. }
            | Job::WebBindAdd { .. }
            | Job::WebBindDelete { .. }
            | Job::WebWifiSave { .. }
            | Job::WebWifiEnable { .. }
            | Job::WebDmz { .. }
            | Job::WebFirewall { .. }
            | Job::WebUpnp { .. }
            | Job::WebPing { .. }
            | Job::WebTrace { .. }
            | Job::WebWifiScan
            | Job::WebUserEnable { .. }
            | Job::WebSambaEnable { .. }
            | Job::WebEnableTelnet { .. }
            | Job::SetupHost { .. }
            | Job::SetupEnableTelnet { .. }
            | Job::SetupTelnetPassword { .. }
            | Job::SetupWebCheck { .. }
    )
}

fn web_progress(tx: &Sender<Result<Answer, String>>, msg: &str) {
    let _ = tx.send(Ok(Answer::WebProgress(msg.to_string())));
}

fn run_web_job(
    settings: &ConnSettings,
    job: Job,
    tx: &Sender<Result<Answer, String>>,
) -> Result<Answer, String> {
    use crate::web::{WebClient, WebSettings};
    use crate::webbackup;
    let ws = WebSettings {
        host: settings.host.clone(),
        port: 80,
        user: settings.web_user.clone(),
        password: settings.web_password.clone(),
    };
    let mut cl = WebClient::new(ws);
    match job {
        Job::WebTest => {
            cl.login()?;
            let v = cl.page_values("status_dev_info_t.gch")?;
            let _ = v;
            Ok(Answer::Text("Веб-вход выполнен. Доступ к настройкам через веб открыт.".into()))
        }
        Job::WebBackup { dir } => {
            let saved = (|| -> Result<String, String> {
                cl.login()?;
                let lines = webbackup::backup_lines(&mut cl)?;
                let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S").to_string();
                let base = std::path::Path::new(&dir);
                std::fs::create_dir_all(base).map_err(|e| format!("Папка {dir}: {e}"))?;
                let path = base.join(format!("ZTE_F670_backup_{}.bin", stamp));
                webbackup::save_backup_file(&lines, &path)?;
                Ok(format!("Резервная копия сохранена: {}", path.display()))
            })();
            match saved {
                Ok(msg) => Ok(Answer::WebBackupSaved(msg)),
                Err(e) => Ok(Answer::WebBackupErr(e)),
            }
        }
        Job::WebRestorePreview { path } => {
            cl.login()?;
            let lines = webbackup::load_backup_file(std::path::Path::new(&path))?;
            webbackup::validate_backup(&lines)?;
            let current = webbackup::backup_lines(&mut cl)?;
            Ok(Answer::WebRestorePreview(webbackup::preview_from_backup(&lines, &current)))
        }
        Job::WebRestore { path } => {
            cl.login()?;
            let lines = webbackup::load_backup_file(std::path::Path::new(&path))?;
            web_progress(tx, "Проверяю файл копии…");
            webbackup::validate_backup(&lines)?;
            web_progress(tx, "Читаю текущие настройки роутера…");
            let snapshot = webbackup::backup_lines(&mut cl)?;
            web_progress(tx, "Применяю настройки из копии…");
            let (log, ok) = webbackup::restore_from_backup(&mut cl, &lines, &mut |line| web_progress(tx, line));
            if ok {
                return Ok(Answer::WebRestoreResult { ok: true, text: log.join("\n") });
            }
            web_progress(tx, "Возвращаю прежние настройки…");
            let (rb_log, rb_ok) = webbackup::restore_from_backup(&mut cl, &snapshot, &mut |line| web_progress(tx, line));
            let mut all = log;
            all.push(String::new());
            if rb_ok {
                all.push("Восстановление остановлено из-за ошибки. Прежние настройки возвращены.".into());
            } else {
                all.push("Восстановление остановлено из-за ошибки. Не удалось полностью вернуть прежние настройки:".into());
            }
            all.extend(rb_log);
            Ok(Answer::WebRestoreResult { ok: false, text: all.join("\n") })
        }
        Job::WebLoad => {
            cl.login()?;
            let data = crate::webtables::load_web_data(&mut cl)?;
            Ok(Answer::Web(Box::new(data), "Данные получены".into()))
        }
        Job::WebPortSave { index, rule } => {
            cl.login()?;
            let base = crate::webtables::port_save(&mut cl, index, &rule)?;
            let want_enable = rule.enable;
            let want_name = rule.name.trim().to_string();
            let mut rules = crate::webtables::load_rules(&mut cl)?;
            let mut msg = base;
            match index {
                Some(i) => {
                    // Роутер может показать новое значение не сразу — подождём и проверим.
                    let mut ok = false;
                    for _ in 0..8 {
                        if let Some(r) = rules.get(i) {
                            if r.enable == want_enable && r.name == want_name {
                                ok = true;
                                break;
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        rules = crate::webtables::load_rules(&mut cl)?;
                    }
                    if ok {
                        msg = format!(
                            "Правило «{}» сохранено и применено: {}",
                            want_name,
                            if want_enable { "включено" } else { "выключено" }
                        );
                    } else {
                        msg = format!(
                            "Правило «{}» отправлено, но роутер показывает прежнее значение. Нажми «Обновить данные».",
                            want_name
                        );
                    }
                }
                None => {
                    msg = format!(
                        "Правило «{}» добавлено: {}",
                        want_name,
                        if want_enable { "включено" } else { "выключено" }
                    );
                }
            }
            Ok(Answer::WebUpdate { rules: Some(rules), binds: None, wifi: None, msg })
        }
        Job::WebPortDelete { index } => {
            cl.login()?;
            let _ = crate::webtables::port_delete(&mut cl, index)?;
            let rules = crate::webtables::load_rules(&mut cl)?;
            Ok(Answer::WebUpdate { rules: Some(rules), binds: None, wifi: None, msg: "Правило удалено".into() })
        }
        Job::WebBindAdd { ip, mac } => {
            cl.login()?;
            let _ = crate::webtables::bind_add(&mut cl, &ip, &mac)?;
            let binds = crate::webtables::load_binds(&mut cl)?;
            Ok(Answer::WebUpdate { rules: None, binds: Some(binds), wifi: None, msg: format!("Привязка {} — {} добавлена", ip.trim(), mac.trim()) })
        }
        Job::WebBindDelete { index } => {
            cl.login()?;
            let _ = crate::webtables::bind_delete(&mut cl, index)?;
            let binds = crate::webtables::load_binds(&mut cl)?;
            Ok(Answer::WebUpdate { rules: None, binds: Some(binds), wifi: None, msg: "Привязка удалена".into() })
        }
        Job::WebWifiSave { index, essid, psk } => {
            cl.login()?;
            let msg = crate::webtables::wifi_save(&mut cl, index, &essid, &psk)?;
            let wifi = crate::webtables::load_wifi_nets(&mut cl)?;
            Ok(Answer::WebUpdate { rules: None, binds: None, wifi: Some(wifi), msg })
        }
        Job::WebWifiEnable { index, enable } => {
            cl.login()?;
            let base = crate::webtables::wifi_set_enable(&mut cl, index, enable)?;
            let mut nets = crate::webtables::load_wifi_nets(&mut cl)?;
            let mut ok = false;
            for _ in 0..8 {
                if nets.get(index).map(|n| n.enable == enable).unwrap_or(false) {
                    ok = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
                nets = crate::webtables::load_wifi_nets(&mut cl)?;
            }
            let msg = if ok {
                format!("{base}. Настройка применена.")
            } else {
                format!("{base}, но роутер показывает прежнее состояние. Нажми «Обновить данные».")
            };
            Ok(Answer::WebUpdate { rules: None, binds: None, wifi: Some(nets), msg })
        }
        Job::WebDmz { enable, ip } => {
            cl.login()?;
            let msg = crate::webtables::dmz_save(&mut cl, enable, &ip)?;
            Ok(Answer::Notice(msg))
        }
        Job::WebFirewall { level, anti_attack } => {
            cl.login()?;
            let msg = crate::webtables::firewall_save(&mut cl, &level, anti_attack)?;
            Ok(Answer::Notice(msg))
        }
        Job::WebUpnp { enable } => {
            cl.login()?;
            let msg = crate::webtables::upnp_save(&mut cl, enable)?;
            Ok(Answer::Notice(msg))
        }
        Job::WebPing { host } => {
            cl.login()?;
            let out = crate::webtables::ping_web(&mut cl, &host)?;
            Ok(Answer::Text(out))
        }
        Job::WebTrace { host } => {
            cl.login()?;
            let out = crate::webtables::trace_web(&mut cl, &host)?;
            Ok(Answer::Text(out))
        }
        Job::WebWifiScan => {
            cl.login()?;
            let nets = crate::webtables::wifi_scan_web(&mut cl)?;
            let list: Vec<crate::sysinfo::ScanNet> = nets
                .iter()
                .map(|n| {
                    let sig = n
                        .signal
                        .split(|c: char| !c.is_ascii_digit() && c != '-')
                        .find(|t| !t.is_empty())
                        .and_then(|t| t.parse::<i32>().ok())
                        .unwrap_or(0);
                    let up = n.auth.to_uppercase();
                    let auth = if n.auth.trim().is_empty() {
                        "защищена".to_string()
                    } else if up.contains("WPA2") && up.contains("WPA ") {
                        "WPA/WPA2".into()
                    } else if up.contains("WPA2") {
                        "WPA2".into()
                    } else if up.contains("WPA") {
                        "WPA".into()
                    } else {
                        n.auth.clone()
                    };
                    let ssid = if n.essid.trim().is_empty() {
                        "(без имени)".to_string()
                    } else {
                        n.essid.clone()
                    };
                    crate::sysinfo::ScanNet {
                        ssid,
                        mac: n.mac.clone(),
                        chan: n.channel.clone(),
                        signal: sig,
                        security: auth,
                    }
                })
                .collect();
            Ok(Answer::Text(crate::sysinfo::format_scan_nets(&list)))
        }
        Job::WebUserEnable { index, enable } => {
            cl.login()?;
            let msg = crate::webtables::user_enable_web(&mut cl, index, enable)?;
            Ok(Answer::Notice(msg))
        }
        Job::WebSambaEnable { enable } => {
            cl.login()?;
            let msg = crate::webtables::samba_enable_web(&mut cl, enable)?;
            Ok(Answer::Notice(msg))
        }
        Job::WebEnableTelnet { host, web_user, web_pass } => {
            let msg = crate::setup::enable_telnet(&host, &web_user, &web_pass)?;
            Ok(Answer::Notice(msg))
        }
        Job::SetupHost { extra } => {
            let e = if extra.trim().is_empty() { None } else { Some(extra.as_str()) };
            Ok(Answer::SetupHost(crate::setup::detect_host(e)))
        }
        Job::SetupEnableTelnet { host, web_user, web_pass } => Ok(Answer::SetupEnable(
            crate::setup::enable_telnet(&host, &web_user, &web_pass),
        )),
        Job::SetupTelnetPassword { host, port, user, web_user, web_pass } => Ok(Answer::SetupPassword(
            crate::setup::auto_telnet_password(&host, port, &user, &web_user, &web_pass),
        )),
        Job::SetupWebCheck { host, web_user, web_pass } => Ok(Answer::SetupWeb(
            crate::setup::check_web(&host, &web_user, &web_pass),
        )),
        _ => Err("Неизвестная веб-задача".into()),
    }
}

fn backup(c: &mut TelnetConn, dir: &str) -> Result<Answer, String> {
    let xml = cfgfile::fetch_cfg(c)?;
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S").to_string();
    let base = std::path::Path::new(dir);
    std::fs::create_dir_all(base).map_err(|e| format!("Папка {dir}: {e}"))?;
    // Копия в родном формате роутера: .bin, зашифрованный как файл из веб-интерфейса.
    let bin = cfgfile::encrypt_web_backup(&xml);
    let path = base.join(format!("ZTE_F670_config_{stamp}.bin"));
    std::fs::write(&path, &bin).map_err(|e| format!("Запись файла: {e}"))?;
    Ok(Answer::Ok(format!("Сохранено: {}", path.to_string_lossy())))
}

fn refresh(c: &mut TelnetConn) -> Result<Answer, String> {
    let xml = cfgfile::fetch_cfg(c)?;
    let tables = parse_xml(&xml);
    let sys = collect(c);
    Ok(Answer::Refreshed(Box::new(RefreshData {
        tables,
        sys,
        xml_len: xml.len(),
    })))
}
