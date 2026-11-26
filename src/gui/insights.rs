//! "Insights" tab: health trend, sleep blockers, alerts, detailed mode and export.

use super::widgets::*;
use crate::config::Config;
use crate::db::{Db, HealthRow};
use crate::export::{self, Format};
use crate::i18n::Lang;
use crate::insights::{self, Blocker, Projection, RaplStatus};
use eframe::egui::{self, RichText};
use egui_plot::{GridInput, GridMark, HLine, Line, LineStyle, Plot, PlotPoints};
use std::time::{Duration, Instant};

const RELOAD_EVERY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct InsightsTab {
    health: Vec<HealthRow>,
    blockers: Option<Vec<Blocker>>,
    rapl: Option<RaplStatus>,
    loaded: Option<Instant>,
    export_result: Option<Result<Vec<std::path::PathBuf>, String>>,
}

impl InsightsTab {
    fn reload(&mut self, db: Option<&Db>, force: bool) {
        if !force && self.loaded.is_some_and(|at| at.elapsed() < RELOAD_EVERY) {
            return;
        }
        self.loaded = Some(Instant::now());
        if let Some(db) = db {
            self.health = db.health_history().unwrap_or_default();
        }
        self.blockers = insights::sleep_blockers();
        self.rapl = Some(insights::rapl_status());
    }

    pub fn show(&mut self, ui: &mut egui::Ui, db: Option<&Db>, cfg: &mut Config, lang: Lang) {
        let t = lang.t();
        self.reload(db, false);

        // ---- health trend
        let trend = insights::health_trend(&self.health);
        card(ui, |ui| {
            section_title(ui, t.health_title);
            ui.horizontal(|ui| {
                if let Some(h) = trend.current {
                    ui.label(RichText::new(lang.num(Some(h as f32), 1, "%")).size(28.0).strong().color(health_color(h as f32)));
                }
                ui.vertical(|ui| {
                    if let Some(m) = trend.per_month {
                        ui.label(RichText::new(t.per_month.replace("{x}", &lang.num(Some(m as f32), 2, ""))).color(pal().weak));
                    }
                    if let Some(c) = trend.cycles_per_month {
                        ui.label(RichText::new(t.cycles_per_month.replace("{n}", &lang.num(Some(c as f32), 1, ""))).color(pal().weak));
                    }
                });
            });
            let text = match trend.projection {
                Projection::NotEnoughData => t.projection_wait.to_owned(),
                Projection::Stable => t.projection_stable.to_owned(),
                Projection::Below80 => t.projection_below.to_owned(),
                Projection::Months(m) => t.projection_months.replace("{n}", &lang.num(Some(m as f32), 0, "")),
            };
            ui.add(egui::Label::new(RichText::new(text)).wrap());
            if self.health.len() >= 2 {
                ui.add_space(SP_S);
                health_plot(ui, &self.health, lang);
            }
        });
        ui.add_space(SP_M);

        // ---- sleep blockers
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, t.awake_title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(t.refresh).clicked() {
                        self.reload(db, true);
                    }
                });
            });
            match &self.blockers {
                None => {
                    ui.label(RichText::new(t.awake_unavailable).color(pal().weak));
                }
                Some(b) if b.is_empty() => {
                    ui.label(RichText::new(t.awake_none).color(pal().weak));
                }
                Some(b) => {
                    for x in b {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&x.who).strong());
                            ui.label(RichText::new(&x.why).color(pal().weak));
                        });
                    }
                }
            }
        });
        ui.add_space(SP_M);

        // ---- alerts + detailed mode
        card(ui, |ui| {
            section_title(ui, t.alerts_title);
            if ui.checkbox(&mut cfg.alerts, t.alerts_label).changed() {
                let _ = cfg.save();
            }
            ui.add(egui::Label::new(RichText::new(t.alerts_note).size(SMALL).color(pal().weak)).wrap());
            ui.add_space(SP_M);

            section_title(ui, t.detailed_title);
            if ui.checkbox(&mut cfg.detailed, t.detailed_label).changed() {
                let _ = cfg.save();
            }
            match self.rapl {
                Some(RaplStatus::Available) => {
                    ui.label(RichText::new(t.detailed_available).size(SMALL).color(pal().green));
                }
                Some(RaplStatus::NeedsPermission) => {
                    ui.add(egui::Label::new(RichText::new(t.detailed_needs_perm).size(SMALL).color(pal().weak)).wrap());
                    let cmd = format!("sudo chmod o+r {}/energy_uj", insights::RAPL_DIR);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&cmd).monospace().size(SMALL));
                        if ui.small_button(t.copy).clicked() {
                            ui.ctx().output_mut(|o| o.copied_text = cmd.clone());
                        }
                    });
                }
                _ => {
                    ui.add(egui::Label::new(RichText::new(t.detailed_missing).size(SMALL).color(pal().weak)).wrap());
                }
            }
        });
        ui.add_space(SP_M);

        // ---- export
        card(ui, |ui| {
            section_title(ui, t.export_title);
            ui.add(egui::Label::new(RichText::new(t.export_note).size(SMALL).color(pal().weak)).wrap());
            ui.horizontal(|ui| {
                for (fmt, label) in [(Format::Csv, t.export_csv), (Format::Json, t.export_json)] {
                    if ui.button(label).clicked() {
                        self.export_result = Some(match db {
                            Some(db) => export::export(db, fmt, &export::default_dir(), 30),
                            None => Err(t.db_error.to_owned()),
                        });
                    }
                }
            });
            match &self.export_result {
                Some(Ok(files)) => {
                    ui.label(RichText::new(t.export_done).color(pal().green));
                    for f in files {
                        ui.label(RichText::new(f.display().to_string()).monospace().size(SMALL).color(pal().weak));
                    }
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(pal().red));
                }
                None => {}
            }
        });
    }
}

fn day_x(day: &str) -> Option<f64> {
    let d = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?;
    Some(d.and_hms_opt(12, 0, 0)?.and_utc().timestamp() as f64 / 86_400.0)
}

/// Grid marks every 1, 2, 7, 14 or 30 days, so the date labels never crowd.
fn day_spacer(input: GridInput) -> Vec<GridMark> {
    let (lo, hi) = input.bounds;
    let step = [1.0, 2.0, 7.0, 14.0, 30.0, 60.0, 90.0]
        .into_iter()
        .find(|s| (hi - lo) / s <= 6.0)
        .unwrap_or(180.0);
    let mut marks = Vec::new();
    let mut v = (lo / step).ceil() * step;
    while v <= hi {
        marks.push(GridMark { value: v, step_size: step });
        v += step;
    }
    marks
}

fn health_plot(ui: &mut egui::Ui, rows: &[HealthRow], lang: Lang) {
    let pts: Vec<[f64; 2]> = rows
        .iter()
        .filter_map(|r| Some([day_x(&r.day)?, r.health_percent?]))
        .collect();
    let lo = pts.iter().map(|p| p[1]).fold(100.0_f64, f64::min).min(80.0);
    Plot::new("health")
        .height(150.0)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .include_y(lo - 2.0)
        .include_y(100.0)
        .y_axis_min_width(44.0)
        .x_grid_spacer(day_spacer)
        .y_axis_formatter(|m, _| format!("{} %", m.value))
        .x_axis_formatter(move |m, _| lang.day_month((m.value * 86_400.0) as i64))
        .label_formatter(move |_, p| {
            format!("{}\n{}", lang.day_month((p.x * 86_400.0) as i64), lang.num(Some(p.y as f32), 1, "%"))
        })
        .show(ui, |p| {
            p.hline(HLine::new(80.0).color(pal().amber).style(LineStyle::dashed_loose()).width(1.0_f32));
            p.line(Line::new(PlotPoints::from(pts)).color(pal().green).width(2.0_f32));
        });
}
