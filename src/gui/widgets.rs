//! Shared look: palette, cards, pills, bars and the circular gauge.

use eframe::egui::{self, Align2, Color32, FontId, Margin, Pos2, RichText, Rounding, Sense, Stroke, Vec2};

/// Colours for one theme. Every pair used for text meets WCAG 4.5:1, and bars and
/// tracks meet 3:1 against the card (checked when the palette was chosen).
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub border: Color32,
    /// Background of inactive buttons and tabs.
    pub button: Color32,
    /// Empty part of bars and gauges.
    pub track: Color32,
    pub plot_bg: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub blue: Color32,
    pub violet: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub static DARK: Palette = Palette {
    bg: rgb(0x0f1115),
    card: rgb(0x181b22),
    border: rgb(0x343a47),
    button: rgb(0x2a2f3a),
    track: rgb(0x636a7a),
    plot_bg: rgb(0x14171d),
    text: rgb(0xe6e8ee),
    weak: rgb(0xa3aab8),
    green: rgb(0x4ade80),
    amber: rgb(0xfbbf24),
    red: rgb(0xf87171),
    blue: rgb(0x38bdf8),
    violet: rgb(0xa78bfa),
};

pub static LIGHT: Palette = Palette {
    bg: rgb(0xf3f4f6),
    card: rgb(0xffffff),
    border: rgb(0xd1d5db),
    button: rgb(0xe5e7eb),
    track: rgb(0x8b919c),
    plot_bg: rgb(0xf8f9fb),
    text: rgb(0x111827),
    weak: rgb(0x4b5563),
    green: rgb(0x166534),
    amber: rgb(0x92400e),
    red: rgb(0xb91c1c),
    blue: rgb(0x0369a1),
    violet: rgb(0x6d28d9),
};

static IS_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// The palette of the theme being drawn this frame.
pub fn pal() -> &'static Palette {
    if IS_DARK.load(std::sync::atomic::Ordering::Relaxed) {
        &DARK
    } else {
        &LIGHT
    }
}

/// Called at the start of every frame with the theme egui resolved (system or forced).
pub fn set_theme(theme: egui::Theme) {
    IS_DARK.store(theme == egui::Theme::Dark, std::sync::atomic::Ordering::Relaxed);
}

// Spacing scale: every gap and padding is one of these.
pub const SP_XS: f32 = 4.0;
pub const SP_S: f32 = 8.0;
pub const SP_M: f32 = 12.0;
pub const SP_L: f32 = 16.0;
pub const SP_XL: f32 = 24.0;

/// Smallest text size used anywhere.
pub const SMALL: f32 = 12.5;

fn visuals(p: &Palette, dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.override_text_color = Some(p.text);
    v.widgets.inactive.weak_bg_fill = p.button;
    v.widgets.inactive.bg_fill = p.button;
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::same(8.0);
    }
    v.selection.bg_fill = p.blue.gamma_multiply(if dark { 0.35 } else { 0.2 });
    v.selection.stroke = Stroke::new(1.0_f32, p.text);
    v.extreme_bg_color = p.plot_bg;
    v
}

pub fn apply_style(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(&DARK, true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(&LIGHT, false));
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |s| {
            s.spacing.item_spacing = egui::vec2(SP_S, SP_S);
            s.spacing.button_padding = egui::vec2(SP_M, SP_S);
        });
    }
}

pub fn card(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(pal().card)
        .stroke(Stroke::new(1.0_f32, pal().border))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(SP_L))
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
        pal().green
    } else if p >= 60.0 {
        pal().amber
    } else {
        pal().red
    }
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.18))
        .rounding(Rounding::same(999.0))
        .inner_margin(Margin::symmetric(SP_M, SP_XS))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).size(13.0).strong());
        });
}

/// A horizontal meter. `label` is what screen readers announce, e.g. "Health: 89.6%".
pub fn bar(ui: &mut egui::Ui, fraction: Option<f32>, color: Color32, height: f32, label: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, label));
    let p = ui.painter();
    let r = Rounding::same(height / 2.0);
    p.rect_filled(rect, r, pal().track);
    if let Some(f) = fraction {
        let mut filled = rect;
        filled.set_width(rect.width() * f.clamp(0.0, 1.0));
        p.rect_filled(filled, r, color);
    }
}

/// A small stat block: quiet label over a big value.
pub fn stat(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(SMALL).color(pal().weak));
        ui.label(RichText::new(value).size(20.0).strong());
    });
}

/// 270° circular gauge with the value and a label in the middle.
pub fn gauge(ui: &mut egui::Ui, fraction: Option<f32>, color: Color32, value: &str, label: &str) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(150.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, format!("{label}: {value}")));
    let p = ui.painter();
    let c = rect.center();
    let r = 60.0;
    let start = 135f32.to_radians();
    let sweep = 270f32.to_radians();

    arc(p, c, r, start, sweep, Stroke::new(12.0_f32, pal().track));
    if let Some(f) = fraction {
        let f = f.clamp(0.0, 1.0);
        if f > 0.0 {
            arc(p, c, r, start, sweep * f, Stroke::new(12.0_f32, color));
        }
    }
    p.text(c - egui::vec2(0.0, 6.0), Align2::CENTER_CENTER, value, FontId::proportional(34.0), pal().text);
    p.text(c + egui::vec2(0.0, 24.0), Align2::CENTER_CENTER, label, FontId::proportional(13.0), pal().weak);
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
    segmented_hinted(ui, value, options, &[])
}

/// Like `segmented`, with a tooltip per button (e.g. its keyboard shortcut).
pub fn segmented_hinted<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
    hints: &[String],
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SP_XS;
        for (i, (v, label)) in options.iter().enumerate() {
            let selected = *value == *v;
            let text = RichText::new(*label).color(if selected { pal().text } else { pal().weak });
            let mut button = ui.add(egui::Button::new(text).selected(selected));
            if let Some(h) = hints.get(i) {
                button = button.on_hover_text(h);
            }
            if button.clicked() && !selected {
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
        .inner_margin(Margin::symmetric(SP_L, SP_M))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // A horizontal row keeps the right-to-left layout from taking the full height.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(a) = action {
                        clicked = ui.button(a).clicked();
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(text).color(pal().text)).wrap());
                    });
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
                ui.label(RichText::new(d).size(SMALL).color(pal().weak));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(&r.label).strong());
            });
        });
        let f = if max > 0.0 { (r.value / max) as f32 } else { 0.0 };
        bar(ui, Some(f), r.color, 6.0, &format!("{}: {}", r.name, r.label));
        ui.add_space(SP_XS);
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
                color: if system { pal().violet } else { pal().blue },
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
