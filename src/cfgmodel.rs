// Разбор XML флеш-конфига на таблицы.

use std::collections::HashMap;

/// Таблица: имя -> список строк, каждая строка = список (поле, значение).
#[derive(Default, Clone)]
pub struct XmlTables {
    pub inner: HashMap<String, Vec<HashMap<String, String>>>,
}

pub fn parse_xml(xml: &str) -> XmlTables {
    let mut out: XmlTables = XmlTables::default();
    let mut pos = 0usize;
    while let Some(t) = xml[pos..].find("<Tbl name=\"") {
        let start = pos + t + 11;
        let rest = &xml[start..];
        let name_end = match rest.find('"') {
            Some(e) => e,
            None => break,
        };
        let name = rest[..name_end].to_string();
        let body_start = match xml[start + name_end..].find('>') {
            Some(e) => start + name_end + e + 1,
            None => break,
        };
        let body_end = match xml[body_start..].find("</Tbl>") {
            Some(e) => body_start + e,
            None => break,
        };
        let body = &xml[body_start..body_end];
        let mut rows = Vec::new();
        let mut rpos = 0usize;
        while let Some(r) = body[rpos..].find("<Row No=\"") {
            let rs = rpos + r + 9;
            let rrest = &body[rs..];
            let rq = match rrest.find('"') {
                Some(e) => e,
                None => break,
            };
            let rbody_start = match body[rs + rq..].find('>') {
                Some(e) => rs + rq + e + 1,
                None => break,
            };
            let rbody_end = match body[rbody_start..].find("</Row>") {
                Some(e) => rbody_start + e,
                None => break,
            };
            let rbody = &body[rbody_start..rbody_end];
            let mut row: HashMap<String, String> = HashMap::new();
            let mut dpos = 0usize;
            while let Some(d) = rbody[dpos..].find("<DM name=\"") {
                let ds = dpos + d + 10;
                let drest = &rbody[ds..];
                let nq = match drest.find('"') {
                    Some(e) => e,
                    None => break,
                };
                let fname = drest[..nq].to_string();
                let after = &drest[nq..];
                let val = if let Some(v) = after.find("val=\"") {
                    let vrest = &after[v + 5..];
                    match vrest.find('"') {
                        Some(ve) => vrest[..ve].to_string(),
                        None => String::new(),
                    }
                } else {
                    String::new()
                };
                row.insert(fname, val);
                dpos = ds + nq;
            }
            rows.push(row);
            rpos = rbody_end + 6;
        }
        out.inner.insert(name, rows);
        pos = body_end + 6;
    }
    out
}

impl XmlTables {
    pub fn cell(&self, table: &str, row: usize, field: &str) -> String {
        self.inner
            .get(table)
            .and_then(|r| r.get(row))
            .and_then(|r| r.get(field))
            .cloned()
            .unwrap_or_default()
    }
    pub fn count(&self, table: &str) -> usize {
        self.inner.get(table).map(|r| r.len()).unwrap_or(0)
    }
    pub fn len(&self) -> usize {
        self.inner.len()
    }
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}
