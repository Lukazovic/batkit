use crate::battery::{self, BatteryInfo, State};
use crate::i18n::Lang;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Margin, Pos2, RichText, Rounding, Sense, Stroke,
    Vec2, ViewportCommand,
};
use std::time::{Duration, Instant};

const REFRESH_EVERY: Duration = Duration::from_secs(3);
const LANG_KEY: &str = "lang";

// Palette
const BG: Color32 = Color32::from_rgb(0x0f, 0x11, 0x15);
const CARD: Color32 = Color32::from_rgb(0x18, 0x1b, 0x22);
const BORDER: Color32 = Color32::from_rgb(0x26, 0x2a, 0x33);
const TRACK: Color32 = Color32::from_rgb(0x2a, 0x2f, 0x3a);
const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xee);
const WEAK: Color32 = Color32::from_rgb(0x8b, 0x92, 0xa1);
const GREEN: Color32 = Color32::from_rgb(0x4a, 0xde, 0x80);
const AMBER: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
const RED: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
const BLUE: Color32 = Color32::from_rgb(0x38, 0xbd, 0xf8);

/// `forced_lang` comes from `--lang`; otherwise the saved choice or the OS language is used.
pub fn run(forced_lang: Option<Lang>) -> eframe::Result<()> {
    let title = forced_lang.unwrap_or_else(Lang::detect).t().app_title;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([500.0, 720.0])
            .with_min_inner_size([380.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "batkit",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, forced_lang)))),
    )
}

struct App {
    lang: Lang,
    data: Result<Vec<BatteryInfo>, String>,
    last_refresh: Instant,
    copied_at: Option<Instant>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, forced_lang: Option<Lang>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.override_text_color = Some(TEXT);
        v.widgets.inactive.weak_bg_fill = TRACK;
        v.widgets.inactive.rounding = Rounding::same(8.0);
        v.widgets.hovered.rounding = Rounding::same(8.0);
        v.widgets.active.rounding = Rounding::same(8.0);
        v.widgets.open.rounding = Rounding::same(8.0);
        cc.egui_ctx.set_visuals(v);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(8.0, 8.0);
            s.spacing.button_padding = egui::vec2(12.0, 6.0);
        });

        let saved = cc
            .storage
            .and_then(|s| eframe::get_value::<Lang>(s, LANG_KEY));
        let lang = forced_lang.or(saved).unwrap_or_else(Lang::detect);
        cc.egui_ctx
            .send_viewport_cmd(ViewportCommand::Title(lang.t().app_title.into()));

        Self {
            lang,
            data: battery::read_all(),
            last_refresh: Instant::now(),
            copied_at: None,
        }
    }

    fn refresh(&mut self) {
        self.data = battery::read_all();
        self.last_refresh = Instant::now();
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, LANG_KEY, &self.lang);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= REFRESH_EVERY {
            self.refresh();
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        let panel = egui::Frame::none().fill(BG).inner_margin(Margin::same(20.0));
        egui::CentralPanel::default().frame(panel).show(ctx, |ui| {
            header(ui, self);
            ui.add_space(12.0);

            let lang = self.lang;
            let t = lang.t();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match &self.data {
                    Err(e) => card(ui, |ui| {
                        ui.label(RichText::new(t.read_error).color(RED).strong());
                        ui.label(RichText::new(e).color(WEAK));
                    }),
                    Ok(list) if list.is_empty() => card(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(24.0);
                            ui.label(RichText::new("🔌").size(40.0));
                            ui.label(RichText::new(t.no_battery_title).size(18.0).strong());
                            ui.label(RichText::new(t.no_battery_body).color(WEAK));
                            ui.add_space(24.0);
                        });
                    }),
                    Ok(list) => {
                        for b in list {
                            battery_card(ui, b, lang);
                            ui.add_space(12.0);
                        }
                        ui.label(RichText::new(t.health_note).size(11.5).color(WEAK));
                    }
                });
        });
    }
}

fn header(ui: &mut egui::Ui, app: &mut App) {
    // Row 1: title + language picker
    ui.horizontal(|ui| {
        ui.label(RichText::new(app.lang.t().app_title).size(26.0).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let before = app.lang;
            egui::ComboBox::from_id_salt("lang")
                .selected_text(format!("🌐 {}", app.lang.native_name()))
                .show_ui(ui, |ui| {
                    for l in Lang::ALL {
                        ui.selectable_value(&mut app.lang, l, l.native_name());
                    }
                });
            if app.lang != before {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::Title(app.lang.t().app_title.into()));
            }
        });
    });

    // Row 2: subtitle + actions
    let t = app.lang.t();
    ui.horizontal(|ui| {
        let subtitle = t
            .subtitle
            .replace("{os}", battery::os_name())
            .replace("{n}", &REFRESH_EVERY.as_secs().to_string());
        ui.label(RichText::new(subtitle).size(12.5).color(WEAK));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(t.refresh).clicked() {
                app.refresh();
            }
            let copied = app
                .copied_at
                .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
            if ui.button(if copied { t.copied } else { t.copy_json }).clicked() {
                if let Ok(list) = &app.data {
                    if let Ok(json) = serde_json::to_string_pretty(list) {
                        ui.ctx().output_mut(|o| o.copied_text = json);
                        app.copied_at = Some(Instant::now());
                    }
                }
            }
        });
    });
}

fn card(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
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

fn health_color(p: f32) -> Color32 {
    if p >= 80.0 {
        GREEN
    } else if p >= 60.0 {
        AMBER
    } else {
        RED
    }
}

fn charge_color(b: &BatteryInfo) -> Color32 {
    if b.state == State::Charging {
        return BLUE;
    }
    match b.charge_percent {
        Some(c) if c < 20.0 => RED,
        Some(c) if c < 40.0 => AMBER,
        _ => GREEN,
    }
}

fn battery_card(ui: &mut egui::Ui, b: &BatteryInfo, lang: Lang) {
    let t = lang.t();
    card(ui, |ui| {
        // Title
        ui.horizontal(|ui| {
            let title = t.battery_n.replace("{n}", &b.index.to_string());
            ui.label(RichText::new(title).size(17.0).strong());
            let sub = [b.vendor.as_deref(), b.model.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            if !sub.is_empty() {
                ui.label(RichText::new(sub).color(WEAK));
            }
        });
        ui.add_space(8.0);

        // Charge gauge + summary
        ui.horizontal(|ui| {
            gauge(ui, b.charge_percent.map(|c| c / 100.0), charge_color(b), t.charge, lang);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.add_space(10.0);
                pill(ui, lang.state(b.state), charge_color(b));
                ui.add_space(6.0);

                let time = match b.state {
                    State::Charging if b.time_to_full_s.is_some() => {
                        Some(t.to_full.replace("{t}", &lang.duration(b.time_to_full_s)))
                    }
                    State::Discharging if b.time_to_empty_s.is_some() => {
                        Some(t.remaining.replace("{t}", &lang.duration(b.time_to_empty_s)))
                    }
                    _ => None,
                };
                if let Some(time) = time {
                    ui.label(RichText::new(time).size(15.0));
                }
                if b.power_w.is_some() {
                    ui.label(RichText::new(lang.num(b.power_w, 1, "W")).color(WEAK));
                }
            });
        });

        ui.add_space(10.0);

        // Health
        ui.horizontal(|ui| {
            ui.label(RichText::new(t.health).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match b.health_percent {
                Some(h) => ui.label(
                    RichText::new(lang.num(Some(h), 1, "%"))
                        .color(health_color(h))
                        .strong(),
                ),
                None => ui.label(RichText::new(t.na).color(WEAK)),
            });
        });
        bar(
            ui,
            b.health_percent.map(|h| (h / 100.0).min(1.0)),
            b.health_percent.map_or(TRACK, health_color),
        );

        ui.add_space(14.0);

        // Details
        egui::Grid::new(("details", b.index))
            .num_columns(2)
            .spacing([24.0, 8.0])
            .show(ui, |ui| {
                let cycles = match b.cycle_count {
                    Some(c) if b.cycle_count_maybe_unknown => {
                        format!("{c} {}", t.cycles_maybe_unknown)
                    }
                    Some(c) => c.to_string(),
                    None => t.na.to_owned(),
                };
                row(ui, t.cycles, cycles);
                row(ui, t.capacity_now, lang.num(b.energy_full_wh, 2, "Wh"));
                row(ui, t.capacity_design, lang.num(b.energy_full_design_wh, 2, "Wh"));
                row(ui, t.energy_now, lang.num(b.energy_wh, 2, "Wh"));
                row(ui, t.voltage, lang.num(b.voltage_v, 2, "V"));
                if b.temperature_c.is_some() {
                    row(ui, t.temperature, lang.num(b.temperature_c, 1, "°C"));
                }
                if let Some(tech) = &b.technology {
                    row(ui, t.technology, tech.clone());
                }
                if let Some(s) = &b.serial_number {
                    row(ui, t.serial_number, s.clone());
                }
            });
    });
}

fn row(ui: &mut egui::Ui, key: &str, value: String) {
    ui.label(RichText::new(key).color(WEAK));
    ui.label(RichText::new(value).strong());
    ui.end_row();
}

fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.18))
        .rounding(Rounding::same(999.0))
        .inner_margin(Margin::symmetric(10.0, 4.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).size(13.0).strong());
        });
}

fn bar(ui: &mut egui::Ui, fraction: Option<f32>, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(5.0), TRACK);
    if let Some(f) = fraction {
        let mut filled = rect;
        filled.set_width(rect.width() * f.clamp(0.0, 1.0));
        p.rect_filled(filled, Rounding::same(5.0), color);
    }
}

/// 270° circular gauge.
fn gauge(ui: &mut egui::Ui, fraction: Option<f32>, color: Color32, label: &str, lang: Lang) {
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

    let value = match fraction {
        Some(f) => format!("{:.0}%", f * 100.0),
        None => lang.t().na.to_owned(),
    };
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
    // rounded ends
    for &a in &[start, start + sweep] {
        p.circle_filled(c + r * egui::vec2(a.cos(), a.sin()), stroke.width / 2.0, stroke.color);
    }
}
