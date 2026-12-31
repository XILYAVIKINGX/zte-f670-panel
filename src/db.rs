// Разбор таблиц sendcmd (XML) и операции с базой настроек роутера.
// Все записи идут через "sendcmd 01 DB" (01 вместо 1 обходит запрет оболочки).

use crate::telnet::{quote_value, TelnetConn};
use crate::worker::WriteCmd;

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub name: String,
    pub rows: Vec<Vec<(String, String)>>,
}

impl Table {
    pub fn get(&self, row: usize, field: &str) -> Option<&str> {
        self.rows
            .get(row)
            .and_then(|r| r.iter().find(|(k, _)| k == field).map(|(_, v)| v.as_str()))
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
}

/// Разбор ответа "sendcmd 01 DB p Table".
pub fn parse_table(xml: &str) -> Option<Table> {
    let mut table = Table::default();
    // Имя таблицы.
    if let Some(p) = xml.find("<Tbl name=\"") {
        let rest = &xml[p + 11..];
        if let Some(e) = rest.find('"') {
            table.name = rest[..e].to_string();
        }
    }
    let mut pos = 0usize;
    while let Some(r) = xml[pos..].find("<Row No=\"") {
        let start = pos + r + 9;
        let rest = &xml[start..];
        let end_quote = match rest.find('"') {
            Some(e) => e,
            None => break,
        };
        let row_body_start = match rest[end_quote..].find('>') {
            Some(e) => start + end_quote + e + 1,
            None => break,
        };
        let row_end_rel = match xml[row_body_start..].find("</Row>") {
            Some(e) => e,
            None => break,
        };
        let body = &xml[row_body_start..row_body_start + row_end_rel];
        let mut fields = Vec::new();
        let mut p2 = 0usize;
        while let Some(d) = body[p2..].find("<DM name=\"") {
            let s = p2 + d + 10;
            let restd = &body[s..];
            let nq = match restd.find('"') {
                Some(e) => e,
                None => break,
            };
            let name = restd[..nq].to_string();
            let after = &restd[nq..];
            let val = if let Some(v) = after.find("val=\"") {
                match after[v + 5..].find('"') {
                    Some(ve) => after[v + 5..v + 5 + ve].to_string(),
                    None => String::new(),
                }
            } else {
                String::new()
            };
            fields.push((name, val));
            p2 = s + nq;
        }
        table.rows.push(fields);
        pos = row_body_start + row_end_rel + 6;
    }
    Some(table)
}

/// Прочитать таблицу целиком.
pub fn print_table(conn: &mut TelnetConn, name: &str) -> Result<Table, String> {
    let out = conn.cmd(&format!("sendcmd 01 DB p {}", name))?;
    parse_table(&out).ok_or_else(|| format!("Не удалось разобрать таблицу {name}: {}", short(&out)))
}

/// Прочитать одну ячейку. Только для незамаскированных полей.
pub fn get_cell(conn: &mut TelnetConn, table: &str, row: usize, field: &str) -> Result<String, String> {
    let t = print_table(conn, table)?;
    if t.get(row, field).is_none() {
        return Err(format!("Нет поля {}.{}[{}]", table, field, row));
    }
    let s = conn.cmd(&format!("sendcmd 01 DB get {} {} {}", table, row, field))?;
    // Формат ответа: значение в кавычках или нет. Берём последнюю непустую строку после эха.
    let val = s
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .last()
        .unwrap_or("")
        .trim_matches('"')
        .to_string();
    Ok(val)
}

/// Проверка ошибки в ответе роутера. Строки таблиц (начинаются с «<»)
/// не считаются: в них бывают имена полей вроде LastError.
pub fn has_router_error(out: &str) -> bool {
    out.lines()
        .map(|l| l.trim())
        .filter(|l| !l.starts_with('<'))
        .any(|l| {
            l.contains("Error")
                || l.contains("error")
                || l.contains("failed")
                || l.contains("Access Denied")
                || l.contains("not find")
        })
}

pub fn set_cell(conn: &mut TelnetConn, table: &str, row: usize, field: &str, value: &str) -> Result<(), String> {
    let q = quote_value(value)?;
    let out = conn.cmd(&format!("sendcmd 01 DB set {} {} {} {}", table, row, field, q))?;
    if has_router_error(&out) {
        return Err(format!("Ошибка установки {}.{} = {}: {}", table, field, value, short(&out)));
    }
    Ok(())
}

pub fn save(conn: &mut TelnetConn) -> Result<String, String> {
    let out = conn.cmd("sendcmd 01 DB save")?;
    Ok(if out.trim().is_empty() {
        "Настройки роутера сохранены во флеш-память".to_string()
    } else {
        out
    })
}

/// Записать пачку изменений и сохранить. При ошибке записи или сохранения
/// вернуть уже записанные поля к прежним значениям.
pub fn apply_writes(
    conn: &mut TelnetConn,
    writes: &[WriteCmd],
    old: &[Option<String>],
    save_flag: bool,
) -> Result<(), String> {
    let mut applied: Vec<(usize, Option<String>)> = Vec::new();
    let mut fail: Option<String> = None;
    for (i, w) in writes.iter().enumerate() {
        let prev = old.get(i).and_then(|o| o.as_ref()).cloned();
        // Поле не менялось — писать не нужно. При откате его трогать тоже не нужно.
        if prev.as_deref() == Some(w.value.as_str()) {
            continue;
        }
        if let Err(e) = set_cell(conn, &w.table, w.row, &w.field, &w.value) {
            fail = Some(format!("Ошибка записи {}.{}[{}]: {e}", w.table, w.field, w.row));
            break;
        }
        // Скрытое значение (******) вернуть нельзя: поле не откатывается и не считается ошибкой.
        applied.push((i, prev.filter(|o| o != "******" && !o.is_empty())));
    }
    if fail.is_none() && save_flag {
        if let Err(e) = save(conn) {
            fail = Some(format!("Не удалось сохранить настройки: {e}"));
        }
    }
    let Some(err) = fail else {
        return Ok(());
    };
    let mut rb_errs: Vec<String> = Vec::new();
    for (i, o) in applied.iter().rev() {
        let w = &writes[*i];
        let Some(o) = o else {
            continue;
        };
        if let Err(e) = set_cell(conn, &w.table, w.row, &w.field, o) {
            rb_errs.push(format!("{}.{}[{}]: {e}", w.table, w.field, w.row));
        }
    }
    if rb_errs.is_empty() {
        let _ = save(conn);
        Err(format!("{err}. Изменения отменены, настройки не сохранены."))
    } else {
        Err(format!("{err}. Не удалось полностью отменить изменения: {}", rb_errs.join("; ")))
    }
}

/// Добавить строку в таблицу. Возвращает новое число строк.
pub fn add_row(conn: &mut TelnetConn, table: &str) -> Result<usize, String> {
    let out = conn.cmd(&format!("sendcmd 01 DB addr {}", table))?;
    if has_router_error(&out) {
        return Err(format!("Ошибка добавления строки в {table}: {}", short(&out)));
    }
    let t = parse_table(&out).ok_or_else(|| format!("Не удалось разобрать ответ addr {table}: {}", short(&out)))?;
    Ok(t.len())
}

/// Удалить строку таблицы.
pub fn del_row(conn: &mut TelnetConn, table: &str, row: usize) -> Result<(), String> {
    let out = conn.cmd(&format!("sendcmd 01 DB delr {} {}", table, row))?;
    if has_router_error(&out) {
        return Err(format!("Ошибка удаления строки {table}[{row}]: {}", short(&out)));
    }
    Ok(())
}

fn short(s: &str) -> String {
    let t: String = s.chars().take(200).collect();
    t.replace('\n', " ")
}
