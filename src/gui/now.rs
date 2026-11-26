//! "Now" tab: live battery cards.

use super::widgets::*;
use crate::battery::{BatteryInfo, State};
use crate::i18n::Lang;
use eframe::egui::{self, Align, Color32, Layout, RichText};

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

pub fn show(ui: &mut egui::Ui, data: &Result<Vec<BatteryInfo>, String>, lang: Lang) {
    let t = lang.t();
    match data {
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
        }
    }
}

fn battery_card(ui: &mut egui::Ui, b: &BatteryInfo, lang: Lang) {
    let t = lang.t();
    card(ui, |ui| {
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

        ui.horizontal(|ui| {
            let value = match b.charge_percent {
                Some(c) => format!("{c:.0}%"),
                None => t.na.to_owned(),
            };
            gauge(ui, b.charge_percent.map(|c| c / 100.0), charge_color(b), &value, t.charge);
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
        ui.horizontal(|ui| {
            ui.label(RichText::new(t.health).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match b.health_percent {
                Some(h) => ui.label(RichText::new(lang.num(Some(h), 1, "%")).color(health_color(h)).strong()),
                None => ui.label(RichText::new(t.na).color(WEAK)),
            });
        });
        bar(
            ui,
            b.health_percent.map(|h| (h / 100.0).min(1.0)),
            b.health_percent.map_or(TRACK, health_color),
            10.0,
        );
        ui.add_space(14.0);

        egui::Grid::new(("details", b.index))
            .num_columns(2)
            .spacing([24.0, 8.0])
            .show(ui, |ui| {
                let cycles = match b.cycle_count {
                    Some(c) if b.cycle_count_maybe_unknown => format!("{c} {}", t.cycles_maybe_unknown),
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
