// Скачивание и расшифровка пользовательского конфига роутера.
// Формат файла /userconfig/cfg/db_user_cfg.xml:
//   60 байт заголовок (big-endian), в нём длина полезной части и длина файла;
//   затем AES-128-ECB (ключ = 16 нулевых байт);
//   внутри 60-байтный заголовок, затем zlib-чанки.

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::Aes128;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::{Compression, Crc};
use std::io::{Read, Write};

use crate::telnet::TelnetConn;

pub const CFG_PATH: &str = "/userconfig/cfg/db_user_cfg.xml";

fn be32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Расшифровать конфиг. Возвращает текст XML.
pub fn decrypt_cfg(raw: &[u8]) -> Result<String, String> {
    if raw.len() < 72 || raw[0..4] != [1, 2, 3, 4] {
        return Err("Файл конфига не похож на конфиг ZTE".into());
    }
    // После 60-байтного заголовка идёт внешний блок:
    // [длина открытых данных, длина шифртекста, следующий блок].
    // Данные блока зашифрованы AES-128-ECB с нулевым ключом.
    let key = Aes128::new(&[0u8; 16].into());
    let mut inner = Vec::new();
    let mut pos = 60usize;
    let mut guard = 0;
    loop {
        guard += 1;
        if guard > 1000 || pos + 12 > raw.len() {
            break;
        }
        let plain_len = be32(raw, pos) as usize;
        let stored_len = be32(raw, pos + 4) as usize;
        let next = be32(raw, pos + 8) as usize;
        let start = pos + 12;
        let stop = start.saturating_add(stored_len).min(raw.len());
        if plain_len == 0
            || plain_len > 16_000_000
            || stored_len == 0
            || stored_len % 16 != 0
            || stop <= start
        {
            return Err("Повреждён внешний блок конфига".into());
        }
        let mut block = [0u8; 16];
        let mut dec = Vec::with_capacity(stored_len);
        for chunk in raw[start..stop].chunks_exact(16) {
            block.copy_from_slice(chunk);
            key.decrypt_block((&mut block).into());
            dec.extend_from_slice(&block);
        }
        let take = plain_len.min(dec.len());
        inner.extend_from_slice(&dec[..take]);
        if next == 0 {
            break;
        }
        if next >= raw.len() || next == pos {
            pos = stop;
            if pos >= raw.len() {
                break;
            }
        } else {
            pos = next;
        }
    }
    if inner.len() < 72 || inner[0..4] != [1, 2, 3, 4] {
        return Err("Расшифрованный конфиг не похож на контейнер ZTE".into());
    }
    let xml_len = be32(&inner, 8) as usize;
    if xml_len == 0 || xml_len > 50_000_000 {
        return Err("Неверная длина XML в конфиге".into());
    }
    let mut out = Vec::with_capacity(xml_len);
    let mut pos = 60usize;
    let mut guard = 0;
    while pos != 0 && pos + 12 <= inner.len() && out.len() < xml_len && guard < 100000 {
        guard += 1;
        let clen = be32(&inner, pos + 4) as usize;
        let next = be32(&inner, pos + 8) as usize;
        let start = pos + 12;
        let stop = start.saturating_add(clen).min(inner.len());
        if stop <= start {
            break;
        }
        let mut z = ZlibDecoder::new(&inner[start..stop]);
        let mut part = Vec::new();
        z.read_to_end(&mut part).map_err(|e| format!("Ошибка распаковки конфига: {e}"))?;
        out.extend_from_slice(&part);
        if next == 0 {
            break;
        }
        pos = next as usize;
    }
    if out.len() < xml_len / 2 {
        return Err(format!("Расшифровано {} байт из {}", out.len(), xml_len));
    }
    String::from_utf8(out).map_err(|e| format!("Конфиг не в UTF-8: {e}"))
}

/// Расшифровать копию, сохранённую в родном веб-интерфейсе роутера.
/// Формат файла: 88 байт заголовок (сигнатура 04 03 02 01, имя модели F670),
/// затем AES-128-ECB (ключ = 16 нулевых байт); после расшифровки 60-байтный заголовок
/// и zlib-чанки, как в конфиге из telnet.
pub fn decrypt_web_backup(raw: &[u8]) -> Result<String, String> {
    const HDR: usize = 88;
    if raw.len() < HDR + 16 || raw[0..4] != [4, 3, 2, 1] {
        return Err("Файл не похож на копию из веб-интерфейса роутера".into());
    }
    let body = &raw[HDR..];
    let n = body.len() / 16 * 16;
    if n < 16 {
        return Err("Файл копии слишком короткий".into());
    }
    let key = Aes128::new(&[0u8; 16].into());
    let mut inner = Vec::with_capacity(n);
    let mut block = [0u8; 16];
    for chunk in body[..n].chunks_exact(16) {
        block.copy_from_slice(chunk);
        key.decrypt_block((&mut block).into());
        inner.extend_from_slice(&block);
    }
    if inner.len() < 72 || inner[0..4] != [1, 2, 3, 4] {
        return Err("Расшифрованная копия не похожа на контейнер ZTE".into());
    }
    let xml_len = be32(&inner, 8) as usize;
    if xml_len == 0 || xml_len > 50_000_000 {
        return Err("Неверная длина XML в копии".into());
    }
    let mut out = Vec::with_capacity(xml_len);
    let mut pos = 60usize;
    let mut guard = 0;
    while pos != 0 && pos + 12 <= inner.len() && out.len() < xml_len && guard < 100000 {
        guard += 1;
        let clen = be32(&inner, pos + 4) as usize;
        let next = be32(&inner, pos + 8) as usize;
        let start = pos + 12;
        let stop = start.saturating_add(clen).min(inner.len());
        if stop <= start {
            break;
        }
        let mut z = ZlibDecoder::new(&inner[start..stop]);
        let mut part = Vec::new();
        z.read_to_end(&mut part).map_err(|e| format!("Ошибка распаковки копии: {e}"))?;
        out.extend_from_slice(&part);
        if next == 0 {
            break;
        }
        pos = next as usize;
    }
    if out.len() < xml_len / 2 {
        return Err(format!("Расшифровано {} байт из {}", out.len(), xml_len));
    }
    String::from_utf8(out).map_err(|e| format!("Копия не в UTF-8: {e}"))
}

/// Собрать резервную копию в родном формате роутера (как файл из веб-интерфейса).
/// 16 байт: сигнатура 04 03 02 01, длина 4 и имя модели F670;
/// затем 60-байтный заголовок блока (тип 2 = AES-128-ECB с нулевым ключом),
/// 12-байтный заголовок данных и шифр. Внутри — контейнер ZTE (60-байтный
/// заголовок и zlib-блоки XML), такой же, как в родной копии.
pub fn encrypt_web_backup(xml: &str) -> Vec<u8> {
    const CHUNK: usize = 65536;
    let data = xml.as_bytes();
    let mut chunks: Vec<(usize, Vec<u8>)> = Vec::new();
    if data.is_empty() {
        let z = zlib_best(&[]);
        chunks.push((0, z));
    } else {
        for part in data.chunks(CHUNK) {
            chunks.push((part.len(), zlib_best(part)));
        }
    }
    let total: usize = chunks.iter().map(|(n, _)| *n).sum();
    let mut crc = Crc::new();
    for (_, z) in &chunks {
        crc.update(z);
    }
    let mut cum = 60usize;
    for (i, (_, z)) in chunks.iter().enumerate() {
        if i + 1 < chunks.len() {
            cum += 12 + z.len();
        }
    }
    let mut inner: Vec<u8> = Vec::new();
    inner.extend_from_slice(&0x0102_0304u32.to_be_bytes());
    inner.extend_from_slice(&0u32.to_be_bytes());
    inner.extend_from_slice(&(total as u32).to_be_bytes());
    inner.extend_from_slice(&(cum as u32).to_be_bytes());
    inner.extend_from_slice(&(CHUNK as u32).to_be_bytes());
    inner.extend_from_slice(&crc.sum().to_be_bytes());
    let mut hcrc = Crc::new();
    hcrc.update(&inner[..24]);
    inner.extend_from_slice(&hcrc.sum().to_be_bytes());
    for _ in 0..8 {
        inner.extend_from_slice(&0u32.to_be_bytes());
    }
    let mut pos = 60usize;
    for (i, (n, z)) in chunks.iter().enumerate() {
        inner.extend_from_slice(&(*n as u32).to_be_bytes());
        inner.extend_from_slice(&(z.len() as u32).to_be_bytes());
        if i + 1 < chunks.len() {
            pos += 12 + z.len();
            inner.extend_from_slice(&(pos as u32).to_be_bytes());
        } else {
            inner.extend_from_slice(&0u32.to_be_bytes());
        }
        inner.extend_from_slice(z);
    }
    while inner.len() % 16 != 0 {
        inner.push(0);
    }
    let key = Aes128::new(&[0u8; 16].into());
    let mut cipher: Vec<u8> = Vec::with_capacity(inner.len());
    let mut block = [0u8; 16];
    for chunk in inner.chunks_exact(16) {
        block.copy_from_slice(chunk);
        key.encrypt_block((&mut block).into());
        cipher.extend_from_slice(&block);
    }
    let enc_len = cipher.len() as u32;
    let mut out: Vec<u8> = Vec::with_capacity(88 + cipher.len());
    out.extend_from_slice(&0x0403_0201u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&4u32.to_be_bytes());
    out.extend_from_slice(b"F670");
    out.extend_from_slice(&0x0102_0304u32.to_be_bytes());
    out.extend_from_slice(&2u32.to_be_bytes());
    out.extend_from_slice(&enc_len.to_be_bytes());
    out.extend_from_slice(&(enc_len + 72).to_be_bytes());
    out.extend_from_slice(&(CHUNK as u32).to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    for _ in 0..9 {
        out.extend_from_slice(&0u32.to_be_bytes());
    }
    out.extend_from_slice(&enc_len.to_be_bytes());
    out.extend_from_slice(&enc_len.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&cipher);
    out
}

fn zlib_best(data: &[u8]) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
    let _ = enc.write_all(data);
    enc.finish().unwrap_or_default()
}

/// Скачать и расшифровать конфиг с роутера.
pub fn fetch_cfg(conn: &mut TelnetConn) -> Result<String, String> {
    // Сначала узнаём размер файла.
    let ls = conn.cmd(&format!("ls -l {}", CFG_PATH))?;
    let size = ls
        .split_whitespace()
        .find_map(|w| w.parse::<usize>().ok().filter(|&n| n > 1000 && n < 1_000_000))
        .ok_or_else(|| format!("Не удалось узнать размер конфига: {}", ls))?;
    let raw = conn.download_hex(CFG_PATH, size, 22000)?;
    decrypt_cfg(&raw)
}
