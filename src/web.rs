// Веб-клиент роутера ZTE F670 (запасной путь, когда telnet закрыт).
// Вход: SHA-256(пароль + случайное число), затем cookie SID.
// Чтение страниц настроек и запись через формы (IF_ACTION=apply/new/delete).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use sha2::{Digest, Sha256};

#[derive(Clone)]
pub struct WebSettings {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
}

pub struct WebClient {
    pub settings: WebSettings,
    pub sid: String,
}

fn rand_u64() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    let mut x = t ^ 0x2545_F491_4F6C_DD1D;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

pub fn hex_str(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        s.push_str(&format!("{:02x}", x));
    }
    s
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|x| u8::from_str_radix(x, 16).ok());
                if let Some(v) = h {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(b[i]);
                    i += 1;
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Раскодировать строку ZTE вида "VIKING\x20GPON\x202G" в обычный текст.
pub fn zte_decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && (b[i + 1] == b'x' || b[i + 1] == b'X') {
            let hi = (b[i + 2] as char).to_digit(16);
            let lo = (b[i + 3] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn zte_encode(v: &str) -> String {
    let mut out = String::new();
    for b in v.as_bytes() {
        if *b < 0x20 || *b > 0x7e {
            out.push_str(&format!("\\x{:02x}", b));
        } else {
            out.push(*b as char);
        }
    }
    out
}

impl WebClient {
    pub fn new(settings: WebSettings) -> Self {
        Self { settings, sid: String::new() }
    }

    fn http(&mut self, path: &str, body: Option<&str>, with_cookie: bool) -> Result<(u16, String, String), String> {
        let addr = format!("{}:{}", self.settings.host, self.settings.port);
        let mut stream = TcpStream::connect(&addr).map_err(|e| format!("Не удалось подключиться к {addr}: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(25)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_nodelay(true);
        let host = format!("{}:{}", self.settings.host, self.settings.port);
        let mut head = String::new();
        match body {
            Some(b) => {
                head.push_str(&format!("POST {} HTTP/1.1\r\n", path));
                head.push_str(&format!("Host: {}\r\n", host));
                head.push_str("User-Agent: Mozilla/5.0\r\n");
                head.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
                head.push_str(&format!("Content-Length: {}\r\n", b.len()));
                head.push_str(&format!("Referer: http://{}/\r\n", host));
                head.push_str("Connection: close\r\n");
            }
            None => {
                head.push_str(&format!("GET {} HTTP/1.1\r\n", path));
                head.push_str(&format!("Host: {}\r\n", host));
                head.push_str("User-Agent: Mozilla/5.0\r\n");
                head.push_str(&format!("Referer: http://{}/\r\n", host));
                head.push_str("Connection: close\r\n");
            }
        }
        if with_cookie && !self.sid.is_empty() {
            head.push_str(&format!("Cookie: SID={}; _TESTCOOKIESUPPORT=1\r\n", self.sid));
        } else {
            // Роутер требует эту cookie даже при входе.
            head.push_str("Cookie: _TESTCOOKIESUPPORT=1\r\n");
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).map_err(|e| format!("Отправка запроса: {e}"))?;
        if let Some(b) = body {
            stream.write_all(b.as_bytes()).map_err(|e| format!("Отправка данных: {e}"))?;
        }
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).map_err(|e| format!("Чтение ответа: {e}"))?;
        let sep = raw.windows(4).position(|w| w == b"\r\n\r\n");
        let (hbytes, bbytes) = match sep {
            Some(p) => (&raw[..p], &raw[p + 4..]),
            None => (&raw[..], &[][..]),
        };
        let headers = String::from_utf8_lossy(hbytes).to_string();
        let status = headers
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        let body_bytes = if headers.to_lowercase().contains("transfer-encoding: chunked") {
            dechunk(bbytes)
        } else {
            bbytes.to_vec()
        };
        for line in headers.lines() {
            let low = line.to_lowercase();
            if low.starts_with("set-cookie:") {
                if let Some(p) = line.find("SID=") {
                    let rest = &line[p + 4..];
                    let end = rest.find(';').unwrap_or(rest.len());
                    let sid = rest[..end].trim().to_string();
                    if sid.len() >= 16 {
                        self.sid = sid;
                    }
                }
            }
        }
        Ok((status, headers, String::from_utf8_lossy(&body_bytes).to_string()))
    }

    pub fn login(&mut self) -> Result<(), String> {
        self.sid.clear();
        let (status, _h, page) = self.http("/", None, false)?;
        if status != 200 && status != 302 {
            return Err(format!("Роутер ответил кодом {status} на запрос страницы входа"));
        }
        let token = token_from_root(&page);
        let rnd: u64 = 10_000_000 + (rand_u64() % 89_999_999);
        let mut hsh = Sha256::new();
        hsh.update(self.settings.password.as_bytes());
        hsh.update(rnd.to_string().as_bytes());
        let pw_hash = hex_str(&hsh.finalize());
        let body = format!(
            "action=login&Username={}&Password={}&UserRandomNum={}&Frm_Logintoken={}&frashnum=",
            url_encode(&self.settings.user),
            pw_hash,
            rnd,
            url_encode(&token)
        );
        let (st2, _h2, p2) = self.http("/", Some(&body), false)?;
        if p2.contains("не верна") || p2.contains("неверна") {
            return Err("Веб-пароль не подходит. Проверь логин и пароль веб-интерфейса.".into());
        }
        if self.sid.is_empty() {
            return Err(format!("Вход не выполнен (код {st2}). Проверь логин и пароль."));
        }
        Ok(())
    }

    fn ensure_login(&mut self) -> Result<(), String> {
        if self.sid.is_empty() {
            self.login()?;
        }
        Ok(())
    }

    /// Загрузить страницу настроек (nextpage=...). Возвращает HTML.
    pub fn page(&mut self, nextpage: &str) -> Result<String, String> {
        self.ensure_login()?;
        let path = format!("/getpage.gch?pid=1002&nextpage={}", nextpage);
        let (status, _h, html) = self.http(&path, None, true)?;
        if status == 302 {
            self.login()?;
            let (st2, _h2, html2) = self.http(&path, None, true)?;
            if st2 != 200 {
                return Err(format!("Страница {nextpage}: код ответа {st2}"));
            }
            return Ok(html2);
        }
        if status != 200 {
            return Err(format!("Страница {nextpage}: код ответа {status}"));
        }
        Ok(html)
    }

    /// Значения со страницы (блок Transfer_meaning), уже раскодированные.
    pub fn page_values(&mut self, nextpage: &str) -> Result<BTreeMap<String, String>, String> {
        let html = self.page(nextpage)?;
        let raw = parse_transfer_values(&html);
        let mut out = BTreeMap::new();
        for (k, v) in raw {
            out.insert(zte_decode(&k).trim().to_string(), v);
        }
        Ok(out)
    }

    /// Отправить форму на страницу. Возвращает значения ответной страницы.
    pub fn post_form(&mut self, nextpage: &str, fields: &[(String, String)]) -> Result<BTreeMap<String, String>, String> {
        self.ensure_login()?;
        let path = format!("/getpage.gch?pid=1002&nextpage={}", nextpage);
        for attempt in 0..2 {
            let html = self.page(nextpage)?;
            let token = parse_token(&html);
            let mut all: Vec<(String, String)> = Vec::new();
            all.push(("_SESSION_TOKEN".to_string(), token));
            all.extend(fields.iter().cloned());
            let body: String = all
                .iter()
                .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
                .collect::<Vec<_>>()
                .join("&");
            let (status, _h, resp) = self.http(&path, Some(&body), true)?;
            if status == 200 {
                let raw = parse_transfer_values(&resp);
                let mut out = BTreeMap::new();
                for (k, v) in raw {
                    out.insert(zte_decode(&k).trim().to_string(), zte_decode(&v));
                }
                return Ok(out);
            }
            if status == 302 && attempt == 0 {
                self.login()?;
                continue;
            }
            return Err(format!("Отправка формы {nextpage}: код ответа {status}"));
        }
        Err(format!("Отправка формы {nextpage}: не удалось"))
    }
}

fn token_from_root(page: &str) -> String {
    // В HTML есть скрытое поле Frm_Logintoken с пустым value и скрипт,
    // который подставляет туда число: getObj("Frm_Logintoken").value = "123";
    let mut pos = 0usize;
    while let Some(p) = page[pos..].find("Frm_Logintoken") {
        let start = pos + p;
        let rest = &page[start..];
        if let Some(q) = rest.find(".value") {
            let after = &rest[q..];
            if let Some(eq) = after.find('=') {
                let v = after[eq + 1..].trim_start();
                if v.starts_with('"') {
                    let vv = &v[1..];
                    if let Some(e) = vv.find('"') {
                        let tok = &vv[..e];
                        if !tok.is_empty() {
                            return tok.to_string();
                        }
                    }
                }
            }
        }
        pos = start + 1;
    }
    String::new()
}

fn dechunk(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let mut j = i;
        while j + 1 < b.len() && !(b[j] == b'\r' && b[j + 1] == b'\n') {
            j += 1;
        }
        let line = String::from_utf8_lossy(&b[i..j]);
        let size_s = line.split(';').next().unwrap_or("").trim();
        let size = match usize::from_str_radix(size_s, 16) {
            Ok(v) => v,
            Err(_) => break,
        };
        i = j + 2;
        if size == 0 || i + size > b.len() {
            break;
        }
        out.extend_from_slice(&b[i..i + size]);
        i += size + 2;
    }
    out
}

/// Все пары поле=значение из вызовов Transfer_meaning('поле','значение').
/// Значения возвращаются как в HTML (с \x-последовательностями).
pub fn parse_transfer_values(html: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let pat = "Transfer_meaning('";
    let mut pos = 0usize;
    while let Some(p) = html[pos..].find(pat) {
        let start = pos + p + pat.len();
        let rest = &html[start..];
        let Some(q1) = rest.find('\'') else { break };
        let name = &rest[..q1];
        let after = &rest[q1 + 1..];
        let Some(c) = after.find(',') else { break };
        let val_part = &after[c + 1..];
        let trimmed = val_part.trim_start();
        if !trimmed.starts_with('\'') {
            pos = start;
            continue;
        }
        let val_rest = &trimmed[1..];
        let Some(q2) = val_rest.find('\'') else { break };
        let value = &val_rest[..q2];
        // Позиция после закрывающей кавычки значения.
        let consumed_val = (val_part.len() - trimmed.len()) + 1 + q2 + 1;
        map.insert(name.to_string(), value.to_string());
        pos = start + q1 + 1 + c + 1 + consumed_val;
        if pos <= start {
            pos = start + 1;
        }
    }
    map
}

pub fn parse_token(html: &str) -> String {
    if let Some(p) = html.find("var session_token = \"") {
        let rest = &html[p + 21..];
        if let Some(e) = rest.find('"') {
            return rest[..e].to_string();
        }
    }
    String::new()
}

// ---------------------------------------------------------------------------
// Резервная копия настроек, снятая через веб
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
pub struct BackupData {
    pub taken: String,
    pub host: String,
    pub wifi_ssid: Vec<String>,
    pub wifi_psk: Vec<String>,
    pub wifi_enable: Vec<String>,
    pub wifi_hidden: Vec<String>,
    pub wifi_sec: Vec<Vec<(String, String)>>,
    pub portmap: Vec<Vec<(String, String)>>,
    pub bind: Vec<(String, String)>,
    pub dmz: Vec<(String, String)>,
    pub upnp: Vec<(String, String)>,
    pub dns: Vec<(String, String)>,
    pub firewall: Vec<(String, String)>,
    pub sections: Vec<(String, Vec<(String, String)>)>,
}

pub fn wlan_view(idx: usize) -> String {
    format!("IGD.LD1.WLAN{}", idx + 1)
}

/// Имена полей, которые относятся к настройкам Wi-Fi (ESSID/PSK).
pub const WIFI_SEC_FIELDS: [&str; 8] = [
    "BeaconType", "WPAAuthMode", "WPAEncryptType", "11iAuthMode", "11iEncryptType", "KeyPassphrase",
    "PreSharedKey", "WPAGroupRekey",
];
