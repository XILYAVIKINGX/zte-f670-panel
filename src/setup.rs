// Автоматическая настройка подключения для нового пользователя.
// Поиск роутера в сети, получение пароля telnet из веб-интерфейса и чтение пароля mgts.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use crate::cfgmodel::XmlTables;
use crate::telnet::{ConnSettings, TelnetConn};
use crate::web::{WebClient, WebSettings};
use crate::webtables;

fn is_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.parse::<u8>().is_ok())
}

fn connect_tcp(addr: &str, ms: u64) -> Option<TcpStream> {
    let sa: SocketAddr = addr.parse().ok()?;
    TcpStream::connect_timeout(&sa, Duration::from_millis(ms)).ok()
}

/// Адреса для поиска роутера: шлюз компьютера и типовые адреса роутеров.
pub fn candidate_hosts() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |h: &str| {
        let h = h.trim();
        if is_ipv4(h) && h != "0.0.0.0" && !out.iter().any(|x| x == h) {
            out.push(h.to_string());
        }
    };
    if let Ok(o) = std::process::Command::new("route")
        .args(["print", "-4", "0.0.0.0"])
        .output()
    {
        let text = String::from_utf8_lossy(&o.stdout);
        for line in text.lines() {
            let t: Vec<&str> = line.split_whitespace().collect();
            if t.len() >= 4 && t[0] == "0.0.0.0" && t[1] == "0.0.0.0" {
                push(t[2]);
            }
        }
    }
    for h in [
        "192.168.1.1",
        "192.168.0.1",
        "192.168.100.1",
        "192.168.10.1",
        "192.168.88.1",
        "10.0.0.1",
    ] {
        push(h);
    }
    out
}

/// Проверить, что по адресу отвечает веб-интерфейс роутера ZTE.
fn probe_http(host: &str) -> bool {
    let addr = format!("{host}:80");
    let Some(mut s) = connect_tcp(&addr, 1500) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(1500)));
    let req = format!(
        "GET / HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Mozilla/5.0\r\nConnection: close\r\n\r\n"
    );
    if s.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut buf = [0u8; 4096];
    let mut text = String::new();
    while text.len() < 16_000 {
        match s.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => text.push_str(&String::from_utf8_lossy(&buf[..n])),
        }
    }
    ["Frm_Logintoken", "getpage.gch", "checkValidateCode", "F670", "ZTE"]
        .iter()
        .any(|p| text.contains(p))
}

/// Найти адрес роутера автоматически.
pub fn detect_host(extra: Option<&str>) -> Result<String, String> {
    let mut list: Vec<String> = Vec::new();
    if let Some(e) = extra {
        let e = e.trim();
        if is_ipv4(e) {
            list.push(e.to_string());
        }
    }
    for h in candidate_hosts() {
        if !list.contains(&h) {
            list.push(h);
        }
    }
    for h in &list {
        if probe_http(h) {
            return Ok(h.clone());
        }
    }
    Err("Не удалось найти роутер автоматически. Проверь, что компьютер подключён к роутеру, и впиши адрес роутера вручную (обычно 192.168.1.1).".into())
}

fn web_client(host: &str, web_user: &str, web_pass: &str) -> WebClient {
    WebClient::new(WebSettings {
        host: host.to_string(),
        port: 80,
        user: web_user.to_string(),
        password: web_pass.to_string(),
    })
}

fn web_login_msg(host: &str, web_user: &str, e: String) -> String {
    format!("Не удалось войти в веб-интерфейс {host} под логином «{web_user}»: {e} Если данные не подходят, впиши свои логин и пароль веб-интерфейса в таблице.")
}

/// Проверить вход в веб-интерфейс с заданными логином и паролем.
pub fn check_web(host: &str, web_user: &str, web_pass: &str) -> Result<String, String> {
    let mut cl = web_client(host, web_user, web_pass);
    cl.login().map_err(|e| web_login_msg(host, web_user, e))?;
    match cl.page("status_dev_info_t.gch") {
        Ok(_) => Ok(format!("Вход в веб-интерфейс выполнен под логином «{web_user}»")),
        Err(e) => Ok(format!("Вход выполнен, но страница устройства не открылась: {e}")),
    }
}

/// Включить доступ к telnet из локальной сети через «Контроль доступа» веб-интерфейса.
pub fn enable_telnet(host: &str, web_user: &str, web_pass: &str) -> Result<String, String> {
    let mut cl = web_client(host, web_user, web_pass);
    cl.login().map_err(|e| web_login_msg(host, web_user, e))?;
    webtables::enable_telnet_web(&mut cl)
}

/// PON SN со страницы «Информация об устройстве» (он же пароль telnet на роутерах МГТС).
pub fn extract_pon_sn(html: &str) -> Option<String> {
    let mut pos = 0usize;
    while let Some(p) = html[pos..].find("var sn = ") {
        let rest = &html[pos + p + 9..];
        let t = rest.trim_start();
        if let Some(r) = t.strip_prefix('"') {
            if let Some(e) = r.find('"') {
                let v = r[..e].trim();
                if !v.is_empty() && v.len() <= 64 {
                    return Some(v.to_uppercase());
                }
            }
        }
        pos = pos + p + 1;
    }
    None
}

fn try_telnet(host: &str, port: u16, user: &str, password: &str) -> bool {
    let cs = ConnSettings {
        host: host.to_string(),
        port,
        user: user.to_string(),
        password: password.to_string(),
        web_user: String::new(),
        web_password: String::new(),
    };
    // Успешный вход подтверждается приглашением оболочки.
    // Команду echo на этом роутере выполнять нельзя (Access Denied).
    TelnetConn::connect(&cs).is_ok()
}

/// Получить пароль telnet автоматически: взять PON SN из веб-интерфейса,
/// при необходимости разрешить telnet через «Контроль доступа» и проверить вход.
pub fn auto_telnet_password(
    host: &str,
    port: u16,
    user: &str,
    web_user: &str,
    web_pass: &str,
) -> Result<String, String> {
    let mut cl = web_client(host, web_user, web_pass);
    cl.login().map_err(|e| {
        format!(
            "{} Впиши пароль telnet вручную.",
            web_login_msg(host, web_user, e)
        )
    })?;
    let html = cl.page("status_dev_info_t.gch").map_err(|e| {
        format!("Не удалось прочитать сведения об устройстве в веб-интерфейсе ({e}). Впиши пароль telnet вручную.")
    })?;
    let Some(sn) = extract_pon_sn(&html) else {
        return Err(
            "Не удалось определить PON SN устройства в веб-интерфейсе. Впиши пароль telnet вручную."
                .into(),
        );
    };
    if try_telnet(host, port, user, &sn) {
        return Ok(sn);
    }
    // Telnet закрыт — разрешаем его в разделе «Контроль доступа» и пробуем ещё раз.
    let enabled = webtables::enable_telnet_web(&mut cl);
    if let Err(e) = enabled {
        return Err(format!(
            "Пароль telnet получен, но войти не удалось, а включить telnet через веб не получилось: {e} Впиши пароль telnet вручную или включи telnet в веб-интерфейсе."
        ));
    }
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(500));
        if try_telnet(host, port, user, &sn) {
            return Ok(sn);
        }
    }
    Err("Telnet включён через веб-интерфейс, но вход не получился. Подожди немного и нажми «Получить автоматически» ещё раз или впиши пароль telnet вручную.".into())
}

/// Папка для резервных копий по умолчанию: «Документы» пользователя, иначе рабочий стол.
pub fn default_backup_dir() -> String {
    if let Ok(p) = std::env::var("USERPROFILE") {
        let base = std::path::PathBuf::from(&p);
        for sub in ["Documents", "OneDrive\\Documents", "OneDrive\\Desktop", "Desktop"] {
            let d = base.join(sub);
            if d.is_dir() {
                return d.to_string_lossy().to_string();
            }
        }
        if base.is_dir() {
            return base.to_string_lossy().to_string();
        }
    }
    "C:\\".to_string()
}

/// Логин и пароль учётной записи mgts из таблиц конфигурации роутера.
pub fn mgts_from_tables(tables: &XmlTables) -> Option<(String, String)> {
    let n = tables.count("DevAuthInfo");
    for r in 0..n {
        let user = tables.cell("DevAuthInfo", r, "User");
        if user.eq_ignore_ascii_case("mgts") {
            let pass = tables.cell("DevAuthInfo", r, "Pass");
            if !pass.is_empty() && pass != "******" {
                return Some((user, pass));
            }
        }
    }
    None
}
