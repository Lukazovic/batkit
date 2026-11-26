//! "Sessions" tab: every charge/discharge session, newest first.

use super::widgets::*;
use crate::db::{Db, Session, SessionKind};
use crate::i18n::Lang;
use eframe::egui::{self, Align, Layout, RichText};
use std::time::{Duration, Instant};

const RELOAD_EVERY: Duration = Duration::from_secs(30);
const LIMIT: usize = 100;

#[derive(Default)]
pub struct SessionsTab {
    sessions: Vec<Session>,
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
        match db.sessions(LIMIT) {
            Ok(s) => {
                self.sessions = s;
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
        for s in &self.sessions {
            session_card(ui, s, lang);
            ui.add_space(8.0);
        }
    }
}

fn session_card(ui: &mut egui::Ui, s: &Session, lang: Lang) {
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
    });
}
