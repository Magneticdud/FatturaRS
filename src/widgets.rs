//! Piccoli componenti riutilizzati: campi numerici con la virgola, etichette, colori.

use egui::{Color32, RichText, Ui};

pub const BLU: Color32 = Color32::from_rgb(0x1d, 0x4f, 0x91);

pub const ARANCIO: Color32 = Color32::from_rgb(0xe8, 0x7a, 0x1c);
pub const VERDE: Color32 = Color32::from_rgb(0x2e, 0x8b, 0x3e);
pub const ROSSO: Color32 = Color32::from_rgb(0xc0, 0x39, 0x2b);
pub const GRIGIO: Color32 = Color32::from_rgb(0x70, 0x70, 0x70);
pub const NAV_BG: Color32 = Color32::from_rgb(0x24, 0x3b, 0x5e);

pub fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim().replace(['€', ' '], "");
    let t = if t.contains(',') {
        t.replace('.', "").replace(',', ".")
    } else {
        t
    };
    t.parse().ok()
}

pub fn fmt_num(v: f64, dec: usize) -> String {
    format!("{:.*}", dec, v).replace('.', ",")
}

/// Campo importo (2 decimali, virgola)
pub fn importo(ui: &mut Ui, v: &mut f64) -> egui::Response {
    ui.add(
        egui::DragValue::new(v)
            .speed(0.0)
            .custom_formatter(|v, _| fmt_num(v, 2))
            .custom_parser(parse_num),
    )
}

/// Campo prezzo (fino a 4 decimali)
pub fn prezzo(ui: &mut Ui, v: &mut f64) -> egui::Response {
    ui.add(
        egui::DragValue::new(v)
            .speed(0.0)
            .custom_formatter(|v, _| {
                let s = format!("{:.4}", v);
                let s = s.trim_end_matches('0');
                let s = if s.ends_with('.') {
                    format!("{s}00")
                } else if s.split('.').nth(1).map(|d| d.len() < 2).unwrap_or(false) {
                    format!("{s}0")
                } else {
                    s.to_string()
                };
                s.replace('.', ",")
            })
            .custom_parser(parse_num),
    )
}

/// Campo quantità
pub fn quantita(ui: &mut Ui, v: &mut f64) -> egui::Response {
    ui.add(
        egui::DragValue::new(v)
            .speed(0.0)
            .custom_formatter(|v, _| fattura_core::stampa::qta(v))
            .custom_parser(parse_num),
    )
}

pub fn percentuale(ui: &mut Ui, v: &mut f64) -> egui::Response {
    ui.add(
        egui::DragValue::new(v)
            .speed(0.0)
            .range(0.0..=100.0)
            .custom_formatter(|v, _| fattura_core::stampa::qta(v))
            .custom_parser(parse_num)
            .suffix(" %"),
    )
}

pub fn testo(ui: &mut Ui, s: &mut String, w: f32) -> egui::Response {
    ui.add_sized([w, 22.0], egui::TextEdit::singleline(s))
}

pub fn titolo_sezione(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(20.0).strong().color(BLU));
}

pub fn euro(v: f64) -> String {
    format!("€ {}", fattura_core::stampa::euro(v))
}

pub fn data_it(d: chrono::NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

/// Campo data gg/mm/aaaa con testo modificabile
pub fn data(ui: &mut Ui, id: egui::Id, d: &mut chrono::NaiveDate) -> egui::Response {
    let mut buf = ui.data_mut(|m| m.get_temp::<String>(id)).unwrap_or_else(|| data_it(*d));
    let r = ui.add_sized(
        [96.0, 22.0],
        egui::TextEdit::singleline(&mut buf).desired_width(92.0).id(id),
    );
    if r.changed() {
        if let Ok(nd) = chrono::NaiveDate::parse_from_str(buf.trim(), "%d/%m/%Y") {
            *d = nd;
        }
    }
    if r.has_focus() {
        ui.data_mut(|m| m.insert_temp(id, buf));
    } else {
        ui.data_mut(|m| m.remove::<String>(id));
    }
    r
}

/// Campo data facoltativa gg/mm/aaaa: vuoto = nessuna data
pub fn data_facoltativa(ui: &mut Ui, id: egui::Id, d: &mut Option<chrono::NaiveDate>) -> egui::Response {
    let mut buf = ui
        .data_mut(|m| m.get_temp::<String>(id))
        .unwrap_or_else(|| d.map(data_it).unwrap_or_default());
    let valida = buf.trim().is_empty() || chrono::NaiveDate::parse_from_str(buf.trim(), "%d/%m/%Y").is_ok();
    let r = ui
        .add_sized(
            [96.0, 22.0],
            egui::TextEdit::singleline(&mut buf)
                .desired_width(92.0)
                .hint_text("gg/mm/aaaa")
                .text_color(if valida { Color32::BLACK } else { ROSSO })
                .id(id),
        )
        .on_hover_text("Lascia vuoto se non c'è");
    if r.changed() {
        if buf.trim().is_empty() {
            *d = None;
        } else if let Ok(nd) = chrono::NaiveDate::parse_from_str(buf.trim(), "%d/%m/%Y") {
            *d = Some(nd);
        }
    }
    if r.has_focus() {
        ui.data_mut(|m| m.insert_temp(id, buf));
    } else {
        ui.data_mut(|m| m.remove::<String>(id));
    }
    r
}

/// Riquadro "scheda" bianco con bordo
pub fn scheda<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0xc8, 0xd3, 0xe0)))
        .corner_radius(4)
        .inner_margin(10)
        .show(ui, |ui| ui.vertical(add).inner)
        .inner
}

pub fn pulsante(ui: &mut Ui, testo: &str) -> bool {
    ui.add(egui::Button::new(testo).min_size(egui::vec2(0.0, 26.0)))
        .clicked()
}

pub fn pulsante_primario(ui: &mut Ui, testo: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(testo).color(Color32::WHITE).strong())
            .fill(BLU)
            .min_size(egui::vec2(0.0, 26.0)),
    )
    .clicked()
}

pub fn contiene(hay: &str, needle: &str) -> bool {
    needle.is_empty() || hay.to_lowercase().contains(&needle.to_lowercase())
}
