//! Shared look: palette, cards, pills, bars and the circular gauge.

use eframe::egui::{self, Align2, Color32, FontId, Margin, Pos2, RichText, Rounding, Sense, Stroke, Vec2};

pub const BG: Color32 = Color32::from_rgb(0x0f, 0x11, 0x15);
pub const CARD: Color32 = Color32::from_rgb(0x18, 0x1b, 0x22);
pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x2a, 0x33);
pub const TRACK: Color32 = Color32::from_rgb(0x2a, 0x2f, 0x3a);
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xee);
pub const WEAK: Color32 = Color32::from_rgb(0x8b, 0x92, 0xa1);
pub const GREEN: Color32 = Color32::from_rgb(0x4a, 0xde, 0x80);
pub const AMBER: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
pub const RED: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
pub const BLUE: Color32 = Color32::from_rgb(0x38, 0xbd, 0xf8);
pub const VIOLET: Color32 = Color32::from_rgb(0xa7, 0x8b, 0xfa);

pub fn apply_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.override_text_color = Some(TEXT);
    v.widgets.inactive.weak_bg_fill = TRACK;
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::same(8.0);
    }
    v.selection.bg_fill = BLUE.gamma_multiply(0.35);
    v.extreme_bg_color = Color32::from_rgb(0x14, 0x17, 0x1d); // plot background
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
    });
}

pub fn card(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}

pub fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(15.0).strong());
}

pub fn health_color(p: f32) -> Color32 {
    if p >= 80.0 {
        GREEN
    } else if p >= 60.0 {
        AMBER
    } else {
        RED
    }
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.18))
        .rounding(Rounding::same(999.0))
        .inner_margin(Margin::symmetric(10.0, 4.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).size(13.0).strong());
        });
}

pub fn bar(ui: &mut egui::Ui, fraction: Option<f32>, color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    let r = Rounding::same(height / 2.0);
    p.rect_filled(rect, r, TRACK);
    if let Some(f) = fraction {
        let mut filled = rect;
        filled.set_width(rect.width() * f.clamp(0.0, 1.0));
        p.rect_filled(filled, r, color);
    }
}

/// A small stat block: quiet label over a big value.
pub fn stat(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(12.0).color(WEAK));
        ui.label(RichText::new(value).size(20.0).strong());
    });
}

/// 270° circular gauge with the value and a label in the middle.
pub fn gauge(ui: &mut egui::Ui, fraction: Option<f32>, color: Color32, value: &str, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(150.0), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = 60.0;
    let start = 135f32.to_radians();
    let sweep = 270f32.to_radians();

    arc(p, c, r, start, sweep, Stroke::new(12.0_f32, TRACK));
    if let Some(f) = fraction {
        let f = f.clamp(0.0, 1.0);
        if f > 0.0 {
            arc(p, c, r, start, sweep * f, Stroke::new(12.0_f32, color));
        }
    }
    p.text(c - egui::vec2(0.0, 6.0), Align2::CENTER_CENTER, value, FontId::proportional(34.0), TEXT);
    p.text(c + egui::vec2(0.0, 24.0), Align2::CENTER_CENTER, label, FontId::proportional(13.0), WEAK);
}

fn arc(p: &egui::Painter, c: Pos2, r: f32, start: f32, sweep: f32, stroke: Stroke) {
    let n = ((sweep / std::f32::consts::TAU) * 120.0).ceil().max(2.0) as usize;
    let points: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = start + sweep * i as f32 / n as f32;
            c + r * egui::vec2(a.cos(), a.sin())
        })
        .collect();
    p.add(egui::Shape::line(points, stroke));
    for &a in &[start, start + sweep] {
        p.circle_filled(c + r * egui::vec2(a.cos(), a.sin()), stroke.width / 2.0, stroke.color);
    }
}

/// A row of segmented buttons; returns true when the selection changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (v, label) in options {
            let selected = *value == *v;
            let text = RichText::new(*label).color(if selected { TEXT } else { WEAK });
            if ui.add(egui::Button::new(text).selected(selected)).clicked() && !selected {
                *value = *v;
                changed = true;
            }
        }
    });
    changed
}

/// A banner with a message and an optional action button; returns true when clicked.
pub fn banner(ui: &mut egui::Ui, color: Color32, text: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    egui::Frame::none()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.5)))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(a) = action {
                    clicked = ui.button(a).clicked();
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
                });
            });
        });
    clicked
}

/// One line of a "who used what" list.
pub struct UsageRow {
    pub name: String,
    pub value: f64,
    pub label: String,
    pub detail: Option<String>,
    pub color: Color32,
}

/// Name + value, with a thin bar scaled to the biggest row.
pub fn usage_rows(ui: &mut egui::Ui, rows: &[UsageRow]) {
    let max = rows.iter().map(|r| r.value).fold(0.0_f64, f64::max);
    for r in rows {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(&r.name).strong()).truncate());
            if let Some(d) = &r.detail {
                ui.label(RichText::new(d).size(12.0).color(WEAK));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(&r.label).strong());
            });
        });
        let f = if max > 0.0 { (r.value / max) as f32 } else { 0.0 };
        bar(ui, Some(f), r.color, 6.0);
        ui.add_space(4.0);
    }
}

/// Rows for a list of apps with energy in Wh, each with its share of the total.
pub fn energy_rows(apps: &[crate::db::AppEnergy], lang: crate::i18n::Lang) -> Vec<UsageRow> {
    let total: f64 = apps.iter().map(|a| a.energy_wh).sum();
    apps.iter()
        .map(|a| {
            let system = a.name == crate::usage::SYSTEM_ROW;
            UsageRow {
                name: display_name(&a.name, lang),
                value: a.energy_wh,
                label: lang.num(Some(a.energy_wh as f32), 1, "Wh"),
                detail: (total > 0.0).then(|| lang.num(Some((100.0 * a.energy_wh / total) as f32), 0, "%")),
                color: if system { VIOLET } else { BLUE },
            }
        })
        .collect()
}

pub fn display_name(name: &str, lang: crate::i18n::Lang) -> String {
    if name == crate::usage::SYSTEM_ROW {
        lang.t().display_system.to_owned()
    } else {
        name.to_owned()
    }
}
