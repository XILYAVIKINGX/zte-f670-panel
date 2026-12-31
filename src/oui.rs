// Определение устройства по MAC-адресу и имени от роутера.
// Таблица производителей — из открытого реестра IEEE (oui_data.txt).

use std::collections::HashMap;
use std::sync::OnceLock;

static TABLE: OnceLock<HashMap<[u8; 3], &'static str>> = OnceLock::new();

fn table() -> &'static HashMap<[u8; 3], &'static str> {
    TABLE.get_or_init(|| {
        let mut m = HashMap::with_capacity(42000);
        for line in include_str!("oui_data.txt").lines() {
            if let Some((p, org)) = line.split_once('\t') {
                if p.len() == 6 {
                    if let (Ok(a), Ok(b), Ok(c)) = (
                        u8::from_str_radix(&p[0..2], 16),
                        u8::from_str_radix(&p[2..4], 16),
                        u8::from_str_radix(&p[4..6], 16),
                    ) {
                        m.insert([a, b, c], org);
                    }
                }
            }
        }
        m
    })
}

/// Разобрать MAC вида "aa:bb:cc:dd:ee:ff" (двоеточия или дефисы).
pub fn parse_mac(mac: &str) -> Option<[u8; 6]> {
    let parts: Vec<&str> = mac.trim().split(|c| c == ':' || c == '-').collect();
    if parts.len() != 6 {
        return None;
    }
    let mut out = [0u8; 6];
    for (i, p) in parts.iter().enumerate() {
        if p.len() != 2 {
            return None;
        }
        out[i] = u8::from_str_radix(p, 16).ok()?;
    }
    Some(out)
}

/// MAC случайный (приватный)? Такой адрес телефон или ноутбук придумывает сам.
pub fn is_random_mac(mac: &str) -> bool {
    match parse_mac(mac) {
        Some(m) => m[0] & 0x02 != 0,
        None => false,
    }
}

/// Производитель по первым трём байтам MAC.
pub fn vendor(mac: &str) -> Option<&'static str> {
    let m = parse_mac(mac)?;
    table().get(&[m[0], m[1], m[2]]).copied()
}

#[derive(Clone, Default)]
pub struct DeviceGuess {
    pub mac: String,
    pub ip: String,
    pub port: String,
    pub hostname: String,
    pub vendor: String,
    pub hypothesis: Vec<String>,
    pub suggested: String,
}

fn host_guess(h: &str) -> Option<(&'static str, &'static str)> {
    let s = h.trim().to_lowercase();
    if s.is_empty() || s == "wlan0" || s == "unknown" || s == "localhost" {
        return None;
    }
    let rules: &[(&[&str], &str, &str)] = &[
        (&["iphone"], "iPhone", "iPhone"),
        (&["ipad"], "iPad", "iPad"),
        (&["ipod"], "iPod", "iPod"),
        (&["macbook", "imac"], "компьютер Apple Mac", "Mac"),
        (&["esp_", "esp-", "esp32", "esp8266", "esp_"], "модуль ESP32/ESP8266 — умное устройство или самоделка (датчик, лампа, розетка)", "Умное устройство"),
        (&["dreame"], "робот-пылесос Dreame", "Робот-пылесос Dreame"),
        (&["roborock"], "робот-пылесос Roborock", "Робот-пылесос Roborock"),
        (&["ecovacs", "deebot"], "робот-пылесос Ecovacs", "Робот-пылесос"),
        (&["yandex", "station"], "умная колонка Яндекс Станция", "Яндекс Станция"),
        (&["alice", "алиса"], "умная колонка Яндекс Станция", "Яндекс Станция"),
        (&["lg_smart", "lg_"], "техника LG (холодильник, телевизор, кондиционер)", "Техника LG"),
        (&["msi"], "компьютер MSI", "Компьютер MSI"),
        (&["desktop-", "laptop-", "win-"], "компьютер с Windows", "Компьютер Windows"),
        (&["galaxy"], "смартфон или планшет Samsung Galaxy", "Samsung Galaxy"),
        (&["redmi", "poco", "xiaomi"], "смартфон Xiaomi Redmi/Poco", "Xiaomi"),
        (&["oneplus"], "смартфон OnePlus", "OnePlus"),
        (&["huawei", "honor"], "смартфон Huawei/Honor", "Смартфон Huawei"),
        (&["android"], "смартфон или планшет Android", "Смартфон Android"),
        (&["tv", "bravia", "webos"], "телевизор", "Телевизор"),
        (&["printer", "epson", "brother", "canon"], "принтер", "Принтер"),
        (&["raspberry", "raspberrypi"], "компьютер Raspberry Pi", "Raspberry Pi"),
        (&["echo", "kindle", "fire"], "устройство Amazon (колонка, Kindle, ТВ-приставка)", "Устройство Amazon"),
        (&["chromecast", "google"], "устройство Google (Chromecast, колонка)", "Устройство Google"),
        (&["xbox"], "игровая приставка Xbox", "Xbox"),
        (&["playstation", "ps4", "ps5"], "игровая приставка PlayStation", "PlayStation"),
    ];
    for (keys, text, name) in rules.iter() {
        if keys.iter().any(|k| s.contains(k)) {
            return Some((text, name));
        }
    }
    None
}

fn vendor_guess(v: &str) -> Option<(&'static str, &'static str)> {
    let s = v.to_lowercase();
    let rules: &[(&[&str], &str, &str)] = &[
        (&["espressif"], "Wi-Fi модуль ESP32/ESP8266: умное устройство или самоделка", "Умное устройство"),
        (&["tuya", "itead", "sonoff"], "умное устройство (Tuya/Sonoff: розетка, лампа, датчик, выключатель)", "Умное устройство"),
        (&["apple"], "устройство Apple (iPhone, iPad, Mac)", "Устройство Apple"),
        (&["samsung"], "устройство Samsung (телефон, планшет, телевизор)", "Устройство Samsung"),
        (&["xiaomi"], "устройство Xiaomi (телефон, робот-пылесос, умный дом)", "Устройство Xiaomi"),
        (&["huawei"], "устройство Huawei/Honor", "Устройство Huawei"),
        (&["intel"], "компьютер с Wi-Fi Intel (ноутбук или ПК)", "Компьютер"),
        (&["realtek"], "Wi-Fi модуль Realtek (ноутбук, ТВ-приставка, телевизор)", "Устройство с Wi-Fi"),
        (&["mediatek", "liteon", "hon hai", "foxconn"], "модуль Wi-Fi (ноутбук, телевизор, приставка)", "Устройство с Wi-Fi"),
        (&["lg innotek", "lg electronics"], "устройство LG (телевизор, бытовая техника, телефон)", "Устройство LG"),
        (&["sony"], "устройство Sony (телевизор, приставка, телефон)", "Устройство Sony"),
        (&["panasonic"], "устройство Panasonic", "Устройство Panasonic"),
        (&["philips", "signify"], "лампа или устройство Philips (часто умный свет)", "Устройство Philips"),
        (&["ikea"], "умный дом IKEA (лампа, розетка, датчик)", "Устройство IKEA"),
        (&["tp-link", "mercury"], "устройство TP-Link (камера, умная розетка, роутер)", "Устройство TP-Link"),
        (&["d-link"], "устройство D-Link (камера, роутер)", "Устройство D-Link"),
        (&["netgear"], "устройство Netgear", "Устройство Netgear"),
        (&["google"], "устройство Google (Chromecast, колонка, телефон Pixel)", "Устройство Google"),
        (&["amazon"], "устройство Amazon (колонка Echo, Kindle, Fire TV)", "Устройство Amazon"),
        (&["microsoft"], "устройство Microsoft (Xbox, Surface)", "Устройство Microsoft"),
        (&["raspberry"], "компьютер Raspberry Pi", "Raspberry Pi"),
        (&["brother", "canon", "seiko epson", "epson", "hewlett", "hp inc", "kyocera"], "принтер", "Принтер"),
        (&["roborock", "dreame", "ecovacs"], "робот-пылесос", "Робот-пылесос"),
        (&["dyson"], "техника Dyson", "Dyson"),
        (&["tesla"], "устройство Tesla", "Tesla"),
        (&["nintendo"], "игровая приставка Nintendo Switch", "Nintendo Switch"),
        (&["murata", "azurewave", "wistron", "quanta", "compal", "inventec", "pegatron"], "компьютер или ноутбук (Wi-Fi модуль для сборщиков)", "Компьютер или ноутбук"),
        (&["qualcomm", "broadcom", "qualcomm"], "Wi-Fi модуль (телефон, планшет, ноутбук)", "Устройство с Wi-Fi"),
        (&["zte", "huawei", "sercomm", "arcadyan", "technicolor"], "устройство оператора связи (роутер, ТВ-приставка, телефон)", "Устройство связи"),
    ];
    for (keys, text, name) in rules.iter() {
        if keys.iter().any(|k| s.contains(k)) {
            return Some((text, name));
        }
    }
    None
}

/// Построить гипотезу: что это за устройство.
/// hostname — имя из DHCP-списка роутера, port — «LAN2» или «SSID1», ip — адрес.
pub fn guess(mac: &str, hostname: &str, ip: &str, port: &str) -> DeviceGuess {
    let mut g = DeviceGuess {
        mac: mac.to_string(),
        ip: ip.to_string(),
        port: port.to_string(),
        hostname: hostname.to_string(),
        ..Default::default()
    };

    let random_mac = is_random_mac(mac);
    let raw_vendor = if random_mac { None } else { vendor(mac) };
    let ieee_only = raw_vendor
        .map(|v| v.to_lowercase().contains("ieee registration authority"))
        .unwrap_or(false);
    let vendor = if ieee_only { None } else { raw_vendor };
    g.vendor = match vendor {
        Some(v) => v.to_string(),
        None if random_mac => "не определить: MAC случайный (приватный)".into(),
        None if ieee_only => "не определить: префикс выдан через IEEE (мелкий производитель)".into(),
        None => "неизвестно".into(),
    };

    // 1. Имя от самого устройства — самый точный признак.
    let host = host_guess(hostname);
    // 2. Иначе — производитель по MAC.
    let vend = if random_mac { None } else { vendor.and_then(vendor_guess) };
    // 3. Если ничего не знаем — остаётся случайный MAC или тип сети.
    let base = host.or(vend);
    if let Some((text, name)) = base {
        g.hypothesis.push(text.to_string());
        g.suggested = name.to_string();
    }

    if ieee_only {
        g.hypothesis.push(
            "Первые три байта MAC не указывают прямо на фирму: блок выдан через IEEE для небольшой компании. Точнее можно понять по имени устройства.".into(),
        );
    }
    if random_mac {
        g.hypothesis.push(
            "У MAC-адреса включён признак случайного (приватного). Так делают телефоны и ноутбуки, чтобы скрыть производителя. Скорее всего это телефон, планшет или ноутбук.".into(),
        );
        if g.suggested.is_empty() {
            g.suggested = "Телефон или ноутбук".into();
        }
    } else if let Some(v) = vendor {
        if g.suggested.is_empty() {
            g.suggested = format!("Устройство {}", short_vendor(v));
        }
    }

    if g.suggested.is_empty() {
        g.suggested = "Устройство в сети".into();
    }

    // Дополнительные подсказки.
    if !hostname.trim().is_empty() && hostname.trim().eq_ignore_ascii_case("wlan0") {
        g.hypothesis.push("Роутер сообщает только имя «wlan0». Понятное имя устройство не передало.".into());
    }
    let p = port.to_uppercase();
    if p.starts_with("SSID") {
        g.hypothesis.push(format!("Подключено по Wi-Fi (сеть роутера {}).", port));
    } else if p.starts_with("LAN") {
        g.hypothesis.push(format!("Подключено кабелем в порт {} роутера.", port));
    }
    if !hostname.trim().is_empty() && !hostname.trim().eq_ignore_ascii_case("wlan0") {
        g.hypothesis.push(format!("Устройство сообщило роутеру имя «{}».", hostname.trim()));
    }
    g
}

/// Короткая подсказка для найденной Wi-Fi сети: что это может быть за устройство.
/// Смотрит название сети и MAC-адрес (производителя по первым байтам).
/// Это только предположение, а не точные данные.
pub fn scan_hint(mac: &str, ssid: &str) -> String {
    let s = ssid.trim().to_lowercase();
    let by_ssid: Option<&'static str> = if s.is_empty() {
        None
    } else if s.contains("direct-") {
        Some("Принтер, ТВ или телефон (Wi-Fi Direct)")
    } else if s.contains("iphone") || s.contains("ipad") || s.contains("ipod") {
        Some("Раздача с телефона Apple (iPhone/iPad)")
    } else if s.contains("androidap") || s.contains("android") {
        Some("Раздача с телефона Android")
    } else if s.contains("redmi") || s.contains("poco") || s.contains("xiaomi") {
        Some("Телефон Xiaomi или роутер Xiaomi")
    } else if s.contains("galaxy") || s.contains("samsung") {
        Some("Телефон Samsung или роутер")
    } else if s.contains("printer") || s.contains("epson") || s.contains("canon") || s.contains("brother") || s.contains("hp-") {
        Some("Принтер")
    } else if s.contains("tv") || s.contains("bravia") || s.contains("webos") {
        Some("Телевизор")
    } else if s.contains("mgts") || s.contains("mts_") || s.contains("rt-") || s.contains("keenetic") || s.contains("beeline") || s.contains("rostelecom") {
        Some("Роутер или точка доступа")
    } else if s.contains("esp") {
        Some("Умное устройство (модуль ESP)")
    } else if s.contains("tuya") || s.contains("sonoff") {
        Some("Умное устройство (розетка, лампа)")
    } else {
        None
    };

    let random_mac = is_random_mac(mac);
    let by_mac: Option<String> = if random_mac {
        Some("Телефон/ноутбук или раздача (MAC случайный)".into())
    } else {
        match vendor(mac) {
            None => None,
            Some(v) if v.to_lowercase().contains("ieee registration authority") => None,
            Some(v) => match vendor_guess(v) {
                Some((_, name)) => Some(name.to_string()),
                None => Some(format!("Устройство {}", short_vendor(v))),
            },
        }
    };

    let mut out = match (by_ssid, by_mac) {
        (Some(a), Some(b)) if !s.is_empty() => format!("{a}; {b}"),
        (Some(a), _) => a.to_string(),
        (None, Some(b)) => b,
        (None, None) => "Не определить по MAC".to_string(),
    };
    if s.is_empty() {
        out.push_str(", имя скрыто");
    }
    out
}

fn short_vendor(v: &str) -> String {
    let first = v.split(',').next().unwrap_or(v).trim();
    let first = first.split('(').next().unwrap_or(first).trim();
    let mut out = String::new();
    for (i, w) in first.split_whitespace().take(3).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(w);
    }
    if out.is_empty() {
        first.to_string()
    } else {
        out
    }
}
