//! "Sessions" tab: every charge/discharge session, newest first.

use super::widgets::*;
use crate::db::{AppEnergy, Db, Session, SessionKind};
use crate::i18n::Lang;
use eframe::egui::{self, Align, Layout, RichText};
use std::time::{Duration, Instant};

const RELOAD_EVERY: Duration = Duration::from_secs(30);
const LIMIT: usize = 100;
/// Sessions summed in the "top consumers" card.
const LAST_N: usize = 5;

#[derive(Default)]
pub struct SessionsTab {
    sessions: Vec<(Session, Vec<AppEnergy>)>,
    top: Vec<AppEnergy>,
    loaded: Option<Instant>,
    error: Option<String>,
}

impl SessionsTab {
    pub fn invalidate(&mut self) {
        self.loaded = None;
    }

    fn reload(&mut self, db: Option<&Db>) {
        if self.loaded.is_some_and(|at| at.elapsed() < RELOAD_EVERY) {
            return;
        }
        self.loaded = Some(Instant::now());
        let Some(db) = db else { return };
        let load = || -> crate::db::Result<_> {
            let mut out = Vec::new();
            for s in db.sessions(LIMIT)? {
                let apps = if s.kind == SessionKind::Discharge { db.session_apps(&s, 3)? } else { Vec::new() };
                out.push((s, apps));
            }
            Ok((out, db.top_apps_last_sessions(LAST_N, 8)?))
        };
        match load() {
            Ok((s, top)) => {
                self.sessions = s;
                self.top = top;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, db: Option<&Db>, lang: Lang) {
        let t = lang.t();
        self.reload(db);
        if let Some(e) = &self.error {
            card(ui, |ui| {
                ui.label(RichText::new(t.db_error).color(RED).strong());
                ui.label(RichText::new(e).color(WEAK));
            });
            return;
        }
        if self.sessions.is_empty() {
            card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new(t.no_sessions).color(WEAK));
                    ui.add_space(16.0);
                });
            });
            return;
        }
        if !self.top.is_empty() {
            card(ui, |ui| {
                section_title(ui, &t.top_last_sessions.replace("{n}", &LAST_N.to_string()));
                ui.add_space(4.0);
                usage_rows(ui, &energy_rows(&self.top, lang));
            });
            ui.add_space(12.0);
        }
        for (s, apps) in &self.sessions {
            session_card(ui, s, apps, lang);
            ui.add_space(8.0);
        }
    }
}

fn session_card(ui: &mut egui::Ui, s: &Session, apps: &[AppEnergy], lang: Lang) {
    let t = lang.t();
    let (color, kind) = match s.kind {
        SessionKind::Discharge => (GREEN, t.kind_discharge),
        SessionKind::Charge => (BLUE, t.kind_charge),
    };
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.relative_datetime(s.start_ts)).size(15.0).strong());
            let mut duration = lang.duration(Some(s.duration_s() as f32));
            if s.open {
                duration = format!("{duration} · {}", t.ongoing);
            }
            ui.label(RichText::new(duration).color(WEAK));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| pill(ui, kind, color));
        });
        ui.add_space(4.0);
        let pct = |v: Option<f64>| lang.num(v.map(|v| v as f32), 0, "%");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} – {}", pct(s.start_charge), pct(s.end_charge))).strong());
            ui.label(RichText::new("·").color(WEAK));
            ui.label(lang.num(s.energy_wh().map(|v| v as f32), 1, "Wh"));
            ui.label(RichText::new("·").color(WEAK));
            ui.label(format!("{} {}", lang.num(s.avg_power_w().map(|v| v as f32), 1, "W"), t.average_short));
            ui.label(RichText::new("·").color(WEAK));
            ui.label(lang.num(s.rate_percent_h().map(|v| v as f32), 1, "%/h"));
        });
        if !apps.is_empty() {
            let top: Vec<String> = apps
                .iter()
                .map(|a| format!("{} {}", display_name(&a.name, lang), lang.num(Some(a.energy_wh as f32), 1, "Wh")))
                .collect();
            ui.label(RichText::new(format!("{}: {}", t.top_short, top.join(" · "))).size(12.0).color(WEAK));
        }
    });
}
