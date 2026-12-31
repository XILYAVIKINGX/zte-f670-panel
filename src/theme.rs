// Оформление приложения: палитра, стили, поля ввода с меню по правой кнопке мыши.

use eframe::egui::{self, Align2, Color32, FontId, Margin, Response, RichText, Stroke, Ui};

// Палитра.
pub const BG: Color32 = Color32::from_rgb(10, 14, 24);
pub const BG_SIDE: Color32 = Color32::from_rgb(13, 18, 30);
pub const BG_TOP: Color32 = Color32::from_rgb(14, 19, 32);
pub const CARD: Color32 = Color32::from_rgb(20, 26, 41);
pub const CARD_HI: Color32 = Color32::from_rgb(26, 34, 54);
pub const INPUT: Color32 = Color32::from_rgb(14, 19, 32);
pub const BORDER: Color32 = Color32::from_rgb(32, 42, 64);
pub const BORDER_HI: Color32 = Color32::from_rgb(54, 70, 104);
pub const ACCENT: Color32 = Color32::from_rgb(88, 162, 255);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(52, 108, 190);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(150, 208, 255);
pub const VIOLET: Color32 = Color32::from_rgb(150, 118, 255);
pub const OK: Color32 = Color32::from_rgb(84, 214, 146);
pub const WARN: Color32 = Color32::from_rgb(242, 192, 96);
pub const DANGER: Color32 = Color32::from_rgb(242, 98, 98);
pub const TEXT: Color32 = Color32::from_rgb(226, 233, 246);
pub const TEXT_DIM: Color32 = Color32::from_rgb(152, 165, 190);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(110, 122, 148);

// Общая настройка темы.
pub fn setup(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0, BORDER_HI);
    v.window_rounding = 14.0.into();
    v.window_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 12.0),
        blur: 32.0,
        spread: 0.0,
        color: Color32::from_black_alpha(160),
    };
    v.popup_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 20.0,
        spread: 0.0,
        color: Color32::from_black_alpha(140),
    };
    v.menu_rounding = 10.0.into();
    v.selection.bg_fill = Color32::from_rgb(46, 92, 160);
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = ACCENT;
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = CARD;
    w.noninteractive.weak_bg_fill = CARD;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    w.noninteractive.rounding = 10.0.into();
    w.inactive.bg_fill = Color32::from_rgb(28, 37, 58);
    w.inactive.weak_bg_fill = Color32::from_rgb(28, 37, 58);
    w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.rounding = 8.0.into();
    w.hovered.bg_fill = Color32::from_rgb(40, 54, 84);
    w.hovered.weak_bg_fill = Color32::from_rgb(40, 54, 84);
    w.hovered.bg_stroke = Stroke::new(1.0, BORDER_HI);
    w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.hovered.rounding = 8.0.into();
    w.active.bg_fill = Color32::from_rgb(52, 84, 138);
    w.active.weak_bg_fill = Color32::from_rgb(52, 84, 138);
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.active.rounding = 8.0.into();
    w.open.bg_fill = Color32::from_rgb(40, 54, 84);
    w.open.weak_bg_fill = Color32::from_rgb(40, 54, 84);
    w.open.bg_stroke = Stroke::new(1.0, BORDER_HI);
    w.open.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.open.rounding = 8.0.into();
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.menu_margin = Margin::same(6.0);
    style.spacing.window_margin = Margin::same(16.0);
    style.spacing.combo_width = 140.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;
    ctx.set_style(style);
}

// Карточка раздела.
pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .rounding(14.0)
        .inner_margin(Margin::same(16.0))
        .shadow(egui::Shadow {
            offset: egui::vec2(0.0, 4.0),
            blur: 14.0,
            spread: 0.0,
            color: Color32::from_black_alpha(50),
        })
}

// Заголовок страницы с цветной чертой.
pub fn page_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(4.0, if subtitle.is_empty() { 26.0 } else { 40.0 }), egui::Sense::hover());
        let r = egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height()));
        ui.painter().rect_filled(r, 2.0, ACCENT);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(25.0).strong().color(Color32::WHITE));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(13.0).color(TEXT_DIM));
            }
        });
    });
}

// Кнопка основного действия.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(14.0).strong().color(Color32::WHITE))
            .fill(ACCENT_DIM)
            .stroke(Stroke::new(1.0, ACCENT))
            .rounding(9.0),
    )
}

// Крупная кнопка основного действия.
pub fn hero_button(ui: &mut Ui, text: &str, width: f32) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(18.0).strong().color(Color32::WHITE))
            .fill(ACCENT_DIM)
            .stroke(Stroke::new(1.0, ACCENT))
            .rounding(12.0)
            .min_size(egui::vec2(width, 54.0)),
    )
}

// Опасная кнопка.
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(14.0).strong().color(Color32::from_rgb(255, 232, 232)))
            .fill(Color32::from_rgb(120, 32, 36))
            .stroke(Stroke::new(1.0, Color32::from_rgb(224, 78, 78)))
            .rounding(9.0),
    )
}

// Мягкая кнопка (второстепенное действие).
pub fn soft_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(TEXT))
            .fill(Color32::from_rgb(26, 34, 54))
            .stroke(Stroke::new(1.0, BORDER))
            .rounding(9.0),
    )
}

// ---------------------------------------------------------------
// Поля ввода
// ---------------------------------------------------------------

pub fn field(ui: &mut Ui, value: &mut String, width: f32) -> Response {
    field_impl(ui, value, width, false, "", true)
}

pub fn field_ro(ui: &mut Ui, value: &mut String, width: f32) -> Response {
    field_impl(ui, value, width, false, "", false)
}

pub fn field_pw(ui: &mut Ui, value: &mut String, width: f32) -> Response {
    field_impl(ui, value, width, true, "", true)
}

pub fn field_hint(ui: &mut Ui, value: &mut String, width: f32, hint: &str) -> Response {
    field_impl(ui, value, width, false, hint, true)
}

fn field_impl(ui: &mut Ui, value: &mut String, width: f32, password: bool, hint: &str, interactive: bool) -> Response {
    let frame = egui::Frame::none()
        .fill(INPUT)
        .stroke(Stroke::new(1.0, BORDER))
        .rounding(9.0)
        .inner_margin(Margin::symmetric(10.0, 6.0));
    let mut edit = egui::TextEdit::singleline(value)
        .frame(false)
        .desired_width(width)
        .text_color(if interactive { TEXT } else { TEXT_DIM })
        .password(password)
        .interactive(interactive)
        .font(FontId::proportional(14.0));
    if !hint.is_empty() {
        edit = edit.hint_text(RichText::new(hint).color(TEXT_MUTED));
    }
    let inner = frame.show(ui, |ui| ui.add(edit));
    let resp = inner.inner;
    let rect = inner.response.rect;
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, 9.0, Stroke::new(1.5, ACCENT));
    } else if resp.hovered() && interactive {
        ui.painter().rect_stroke(rect, 9.0, Stroke::new(1.0, BORDER_HI));
    }
    if interactive {
        if resp.clicked() {
            ui.ctx().memory_mut(|m| m.data.insert_temp(resp.id.with("sel"), (0usize, 0usize)));
        }
        remember_selection(ui, resp.id);
        context_menu(ui, &resp, value);
    }
    resp
}

// Запоминает выделенный диапазон, чтобы меню работало даже после потери фокуса полем.
fn remember_selection(ui: &Ui, id: egui::Id) {
    let state = egui::text_edit::TextEditState::load(ui.ctx(), id);
    if let Some(r) = state.and_then(|s| s.cursor.char_range()) {
        let a = r.primary.index.min(r.secondary.index);
        let b = r.primary.index.max(r.secondary.index);
        if b > a {
            ui.ctx().memory_mut(|m| m.data.insert_temp(id.with("sel"), (a, b)));
        }
    }
}

fn byte_of_char(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

fn menu_item(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let color = if enabled { TEXT } else { TEXT_MUTED };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(format!("  {text}")).size(13.5).color(color))
            .frame(false)
            .min_size(egui::vec2(190.0, 28.0)),
    )
}

// Меню по правой кнопке мыши: вырезать, копировать, вставить, удалить, выделить всё, очистить.
fn context_menu(ui: &mut Ui, resp: &Response, value: &mut String) {
    let id = resp.id;
    let cur = value.clone();
    let chars_len = cur.chars().count();
    let state_range = {
        let state = egui::text_edit::TextEditState::load(ui.ctx(), id);
        state
            .and_then(|s| s.cursor.char_range())
            .map(|r| {
                let a = r.primary.index.min(r.secondary.index).min(chars_len);
                let b = r.primary.index.max(r.secondary.index).min(chars_len);
                (a, b)
            })
            .unwrap_or((chars_len, chars_len))
    };
    let (sel_a, sel_b) = if state_range.1 > state_range.0 {
        state_range
    } else {
        let saved: Option<(usize, usize)> = ui.ctx().memory(|m| m.data.get_temp(id.with("sel")));
        match saved {
            Some((a, b)) if b > a && b <= chars_len => (a, b),
            _ => state_range,
        }
    };
    let has_sel = sel_b > sel_a;

    let mut do_copy: Option<String> = None;
    let mut do_cut = false;
    let mut do_paste: Option<String> = None;
    let mut do_all = false;
    let mut do_clear = false;

    resp.context_menu(|ui| {
        ui.set_min_width(200.0);
        let selected: String = if has_sel { cur.chars().skip(sel_a).take(sel_b - sel_a).collect() } else { String::new() };
        if menu_item(ui, "Вырезать", has_sel).clicked() {
            do_cut = true;
            do_copy = Some(selected.clone());
            ui.close_menu();
        }
        if menu_item(ui, "Копировать", has_sel).clicked() {
            do_copy = Some(selected.clone());
            ui.close_menu();
        }
        ui.separator();
        let clip = crate::clipboard::read();
        if menu_item(ui, "Вставить", clip.is_some()).clicked() {
            do_paste = clip;
            ui.close_menu();
        }
        if menu_item(ui, "Удалить", has_sel).clicked() {
            do_cut = true;
            ui.close_menu();
        }
        ui.separator();
        if menu_item(ui, "Выделить всё", chars_len > 0).clicked() {
            do_all = true;
            ui.close_menu();
        }
        if menu_item(ui, "Очистить поле", chars_len > 0).clicked() {
            do_clear = true;
            ui.close_menu();
        }
    });

    if let Some(t) = do_copy {
        ui.output_mut(|o| o.copied_text = t);
    }

    let mut changed = false;
    let mut cursor_pos: Option<usize> = None;

    if do_cut && has_sel {
        let i = byte_of_char(value, sel_a);
        let j = byte_of_char(value, sel_b);
        value.replace_range(i..j, "");
        cursor_pos = Some(sel_a);
        changed = true;
    }
    if let Some(p) = do_paste {
        let clean: String = p.replace("\r\n", "\n").chars().filter(|c| *c != '\r' && *c != '\n').collect();
        let i = byte_of_char(value, sel_a);
        let j = byte_of_char(value, sel_b);
        value.replace_range(i..j, &clean);
        cursor_pos = Some(sel_a + clean.chars().count());
        changed = true;
    }
    if do_clear {
        value.clear();
        cursor_pos = Some(0);
        changed = true;
    }
    if changed {
        ui.ctx().memory_mut(|m| m.data.insert_temp(id.with("sel"), (0usize, 0usize)));
    }

    if do_all {
        let new_range = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(chars_len),
        );
        match egui::text_edit::TextEditState::load(ui.ctx(), id) {
            Some(mut st) => {
                st.cursor.set_char_range(Some(new_range));
                st.store(ui.ctx(), id);
            }
            None => {
                let mut st = egui::text_edit::TextEditState::default();
                st.cursor.set_char_range(Some(new_range));
                st.store(ui.ctx(), id);
            }
        }
        ui.ctx().memory_mut(|m| m.data.insert_temp(id.with("sel"), (0usize, chars_len)));
        ui.memory_mut(|m| m.request_focus(id));
    } else if changed || cursor_pos.is_some() {
        let len = value.chars().count();
        let pos = cursor_pos.unwrap_or(len).min(len);
        match egui::text_edit::TextEditState::load(ui.ctx(), id) {
            Some(mut st) => {
                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(pos))));
                st.store(ui.ctx(), id);
            }
            None => {
                let mut st = egui::text_edit::TextEditState::default();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(pos))));
                st.store(ui.ctx(), id);
            }
        }
        ui.memory_mut(|m| m.request_focus(id));
    }
}

// Пункт левого меню.
pub fn nav_item(ui: &mut Ui, icon: &str, name: &str, selected: bool) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 36.0), egui::Sense::click());
    let hovered = resp.hovered();
    if selected {
        ui.painter().rect_filled(rect, 10.0, Color32::from_rgb(28, 46, 86));
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.min.x, rect.min.y + 8.0),
            egui::vec2(3.0, rect.height() - 16.0),
        );
        ui.painter().rect_filled(bar, 2.0, ACCENT);
    } else if hovered {
        ui.painter().rect_filled(rect, 10.0, Color32::from_rgb(23, 31, 52));
    }
    let color = if selected {
        Color32::WHITE
    } else if hovered {
        TEXT
    } else {
        Color32::from_rgb(180, 193, 218)
    };
    ui.painter().text(
        egui::pos2(rect.min.x + 14.0, rect.center().y),
        Align2::LEFT_CENTER,
        icon,
        FontId::proportional(15.0),
        color,
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(14.0),
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// Круглая точка-индикатор (рисуется, а не берётся из шрифта).
pub fn dot(ui: &mut Ui, color: Color32, diameter: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(diameter, diameter), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), diameter / 2.0, color);
    resp
}

// Плашка-статус, на которую можно нажать (например, для меню по правой кнопке).
pub fn chip_click(ui: &mut Ui, color: Color32, text: &str) -> Response {
    egui::Frame::none()
        .fill(Color32::from_rgb(20, 27, 44))
        .stroke(Stroke::new(1.0, BORDER))
        .rounding(18.0)
        .inner_margin(Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, color, 8.0);
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(TEXT)).sense(egui::Sense::click()))
            })
            .inner
        })
        .inner
}

// Плашка-статус.
pub fn chip(ui: &mut Ui, color: Color32, text: &str) {
    egui::Frame::none()
        .fill(Color32::from_rgb(20, 27, 44))
        .stroke(Stroke::new(1.0, BORDER))
        .rounding(18.0)
        .inner_margin(Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, color, 8.0);
                ui.add_space(2.0);
                ui.label(RichText::new(text).size(12.5).color(TEXT));
            });
        });
}

// Переключатель-тумблер «включено/выключено».
pub fn switch(ui: &mut Ui, value: &mut bool) -> Response {
    let desired = egui::vec2(42.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(resp.id, *value);
        let bg = Color32::from_rgb(
            (BORDER_HI.r() as f32 + (ACCENT.r() as f32 - BORDER_HI.r() as f32) * t) as u8,
            (BORDER_HI.g() as f32 + (ACCENT.g() as f32 - BORDER_HI.g() as f32) * t) as u8,
            (BORDER_HI.b() as f32 + (ACCENT.b() as f32 - BORDER_HI.b() as f32) * t) as u8,
        );
        ui.painter().rect_filled(rect, rect.height() / 2.0, bg);
        if resp.hovered() {
            ui.painter().rect_stroke(rect.expand(1.0), rect.height() / 2.0, Stroke::new(1.0, ACCENT_SOFT));
        }
        let r = rect.height() / 2.0 - 2.5;
        let x = if *value { rect.right() - rect.height() / 2.0 } else { rect.left() + rect.height() / 2.0 };
        ui.painter().circle_filled(egui::pos2(x, rect.center().y), r, Color32::from_rgb(240, 245, 255));
    }
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
