#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cfgfile;
mod cfgmodel;
mod clipboard;
mod db;
mod defaults;
mod names;
mod ops;
mod oui;
mod restore;
mod setup;
mod sysinfo;
mod telnet;
mod theme;
mod validate;
mod web;
mod webbackup;
mod webtables;
mod worker;

fn window_icon() -> eframe::egui::IconData {
    const SIZE: u32 = 256;
    eframe::egui::IconData {
        rgba: include_bytes!("../assets/icon256.rgba").to_vec(),
        width: SIZE,
        height: SIZE,
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 840.0])
            .with_min_inner_size([1000.0, 700.0])
            .with_icon(window_icon())
            .with_title("ZTE F670 — панель управления"),
        ..Default::default()
    };
    eframe::run_native(
        "router-gui",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
