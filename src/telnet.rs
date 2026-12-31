// Простой telnet-клиент для оболочки роутера ZTE F670.
// Оболочка урезанная: для чтения и правки настроек используется sendcmd.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use std::net::ToSocketAddrs;

#[derive(Clone)]
pub struct ConnSettings {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub web_user: String,
    pub web_password: String,
}

pub struct TelnetConn {
    stream: TcpStream,
    buf: Vec<u8>,
}

fn strip_iac(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if b == 0xFF && i + 1 < data.len() {
            let c = data[i + 1];
            if c == 0xFF {
                out.push(0xFF);
                i += 2;
                continue;
            }
            if matches!(c, 0xFB | 0xFC | 0xFD | 0xFE) && i + 2 < data.len() {
                i += 3;
                continue;
            }
            if c == 0xFA {
                if let Some(j) = data[i + 2..].windows(2).position(|w| w == [0xFF, 0xF0]) {
                    i = i + 2 + j + 2;
                } else {
                    i = data.len();
                }
                continue;
            }
            i += 2;
            continue;
        }
        out.push(b);
        i += 1;
    }
    out
}

impl TelnetConn {
    pub fn connect(settings: &ConnSettings) -> Result<Self, String> {
        let addr = format!("{}:{}", settings.host, settings.port);
        let stream = connect_fast(&addr, Duration::from_secs(4))?;
        let _ = stream.set_nodelay(true);
        let mut conn = Self { stream, buf: Vec::new() };

        conn.wait_for(b"login:", Duration::from_secs(8))?;
        conn.send_line(&settings.user);
        conn.wait_for(b"assword", Duration::from_secs(8))?;
        conn.send_line(&settings.password);

        // Ждём приглашение оболочки или сообщение об ошибке.
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            conn.pump(Duration::from_millis(300));
            let text = String::from_utf8_lossy(&conn.buf).to_string();
            let low = text.to_lowercase();
            if low.contains("incorrect") || low.contains("invalid") || low.contains("denied") {
                return Err("Роутер отклонил логин или пароль telnet".into());
            }
            if text.contains("/ #") || text.trim_end().ends_with('#') {
                conn.buf.clear();
                return Ok(conn);
            }
            if Instant::now() > deadline {
                return Err("Нет приглашения оболочки после входа".into());
            }
        }
    }

    fn send_line(&mut self, s: &str) {
        let line = format!("{}\r\n", s);
        let _ = self.stream.write_all(line.as_bytes());
        let _ = self.stream.flush();
    }

    fn pump(&mut self, wait: Duration) {
        let _ = self.stream.set_read_timeout(Some(wait));
        let mut tmp = [0u8; 8192];
        match self.stream.read(&mut tmp) {
            Ok(0) => {}
            Ok(n) => {
                let clean = strip_iac(&tmp[..n]);
                self.buf.extend_from_slice(&clean);
            }
            Err(_) => {}
        }
    }

    fn wait_for(&mut self, pat: &[u8], timeout: Duration) -> Result<(), String> {
        let needle: Vec<u8> = pat.iter().map(|b| b.to_ascii_lowercase()).collect();
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let hay: Vec<u8> = self.buf.iter().map(|b| b.to_ascii_lowercase()).collect();
            if hay.windows(needle.len()).any(|w| w == needle.as_slice()) {
                return Ok(());
            }
            self.pump(Duration::from_millis(200));
        }
        Err(format!("Роутер не ответил на запрос ({})", String::from_utf8_lossy(pat)))
    }

    /// Проверка, что сессия ещё жива.
    /// Команда echo на роутере запрещена, поэтому читаем /proc/uptime.
    pub fn is_alive(&mut self) -> bool {
        match self.cmd("cat /proc/uptime") {
            Ok(o) => o
                .split_whitespace()
                .next()
                .and_then(|w| w.parse::<f64>().ok())
                .is_some(),
            Err(_) => false,
        }
    }

    /// Выполнить команду оболочки и вернуть её вывод без эха и приглашения.
    pub fn cmd(&mut self, command: &str) -> Result<String, String> {
        self.buf.clear();
        self.send_line(command);
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut last_len = 0usize;
        let mut stable = 0u32;
        loop {
            self.pump(Duration::from_millis(250));
            let text = String::from_utf8_lossy(&self.buf).to_string();
            // Признак конца вывода: приглашение "/ # " или "/ #" в конце.
            if text.ends_with("/ # ") || text.ends_with("/ #") {
                break;
            }
            if text.len() == last_len {
                stable += 1;
            } else {
                stable = 0;
                last_len = text.len();
            }
            if stable >= 8 && text.len() > 0 {
                break;
            }
            if Instant::now() > deadline {
                break;
            }
        }
        let text = String::from_utf8_lossy(&self.buf).to_string();
        Ok(clean_output(&text, command))
    }

    /// Выполнить команду и ждать именно приглашение оболочки, без раннего выхода по паузе.
    /// Выполнить команду, которая долго думает перед выводом (например, скан Wi-Fi):
    /// ждать приглашение оболочки, не бросая по паузе.
    pub fn cmd_wait(&mut self, command: &str, timeout: Duration) -> Result<String, String> {
        self.cmd_prompt(command, timeout)
    }

    fn cmd_prompt(&mut self, command: &str, timeout: Duration) -> Result<String, String> {
        self.buf.clear();
        self.send_line(command);
        let deadline = Instant::now() + timeout;
        loop {
            self.pump(Duration::from_millis(250));
            let text = String::from_utf8_lossy(&self.buf).to_string();
            let t = text.trim_end();
            if t.len() > command.trim().len() && (t.ends_with("/ #") || t.ends_with('#')) {
                break;
            }
            if Instant::now() > deadline {
                return Err(format!(
                    "Роутер не вернул приглашение оболочки за {} с",
                    timeout.as_secs()
                ));
            }
        }
        let text = String::from_utf8_lossy(&self.buf).to_string();
        Ok(clean_output(&text, command))
    }

    /// Скачать файл с роутера через hexdump (файл должен быть доступен на чтение).
    /// Чтение идёт до приглашения оболочки. Если кусок пришёл неполным,
    /// он повторяется с меньшим размером.
    pub fn download_hex(&mut self, remote: &str, size: usize, chunk: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(size);
        let mut off = 0usize;
        while off < size {
            let mut len = chunk.min(4096).min(size - off);
            let mut attempt = 0u32;
            loop {
                let cmd = format!(
                    "hexdump -v -e '1/1 \"%02x\"' -s {} -n {} {}",
                    off, len, remote
                );
                let resp = self.cmd_prompt(&cmd, Duration::from_secs(30))?;
                let hex: String = resp
                    .chars()
                    .filter(|c| c.is_ascii_hexdigit())
                    .collect::<String>()
                    .to_lowercase();
                if hex.len() >= len * 2 {
                    let part = hex::decode(&hex[..len * 2]).map_err(|e| format!("Ошибка hex: {e}"))?;
                    out.extend_from_slice(&part);
                    off += len;
                    break;
                }
                attempt += 1;
                if attempt >= 4 {
                    return Err(format!(
                        "hexdump вернул {} символов вместо {} на смещении {}",
                        hex.len(),
                        len * 2,
                        off
                    ));
                }
                if len > 1024 {
                    len = (len / 2).max(1024);
                }
            }
        }
        Ok(out)
    }
}

fn connect_fast(addr: &str, timeout: Duration) -> Result<TcpStream, String> {
    use std::net::SocketAddr;
    let mut addrs: Vec<SocketAddr> = addr
        .to_socket_addrs()
        .map_err(|e| format!("Не удалось разобрать адрес {addr}: {e}"))?
        .collect();
    addrs.sort_by_key(|a| if a.is_ipv4() { 0 } else { 1 });
    for a in addrs {
        if let Ok(s) = TcpStream::connect_timeout(&a, timeout) {
            return Ok(s);
        }
    }
    Err(format!(
        "Нет ответа на порту {addr}. Похоже, доступ по telnet выключен в роутере или порт заблокирован. Веб-интерфейс при этом может работать."
    ))
}

fn clean_output(raw: &str, command: &str) -> String {
    let raw = raw.replace('\r', "");
    let mut lines: Vec<&str> = raw.lines().collect();
    // Убрать эхо команды (первая строка).
    if let Some(first) = lines.first() {
        if first.trim() == command.trim() || first.trim().starts_with(command.trim()) {
            lines.remove(0);
        }
    }
    // Убрать приглашение в конце последней строки.
    let mut text = lines.join("\n");
    if let Some(pos) = text.rfind("/ # ") {
        text.truncate(pos);
    } else if text.trim_end().ends_with("/ #") {
        let t = text.trim_end();
        text = t[..t.len().saturating_sub(3)].to_string();
    }
    text.trim_end().to_string()
}

/// Собрать значение для sendcmd: строки с пробелами и спецсимволами — в кавычках.
pub fn quote_value(v: &str) -> Result<String, String> {
    if v.contains('\n') || v.contains('\r') {
        return Err("Значение не должно содержать перевод строки".into());
    }
    if v.contains('"') {
        return Err("Значение не должно содержать двойные кавычки".into());
    }
    if v.is_empty() {
        return Ok("\"\"".into());
    }
    if v.contains(' ') {
        Ok(format!("\"{}\"", v))
    } else {
        Ok(v.to_string())
    }
}
