//! "Settings" tab: recording, start at login, tray and data retention.

use super::widgets::*;
use crate::config::{self, Config, ThemeChoice};
use crate::i18n::Lang;
use eframe::egui::{self, RichText};

/// What the settings tab asks the app to do.
pub enum Action {
    StartAgent,
    StopAgent,
}

pub struct SettingsTab {
    autostart: Option<bool>,
    error: Option<String>,
}

impl Default for SettingsTab {
    fn default() -> Self {
        Self {
            autostart: None,
            error: None,
        }
    }
}

impl SettingsTab {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        cfg: &mut Config,
        running: bool,
        paused: bool,
        updates: &mut crate::updates::UpdateState,
        lang: Lang,
    ) -> Option<Action> {
        let t = lang.t();
        let mut action = None;
        let autostart = *self.autostart.get_or_insert_with(crate::autostart::is_enabled);

        card(ui, |ui| {
            section_title(ui, t.settings_recording);
            ui.add_space(SP_XS);
            ui.horizontal(|ui| {
                let (color, label) = match (running, paused) {
                    (true, false) => (pal().green, t.recording_on),
                    (true, true) => (pal().amber, t.recording_paused_tray),
                    _ => (pal().weak, t.recording_paused),
                };
                pill(ui, label, color);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if running {
                        if ui.button(t.tray_quit).clicked() {
                            action = Some(Action::StopAgent);
                        }
                    } else if ui.button(t.start_recording).clicked() {
                        action = Some(Action::StartAgent);
                    }
                });
            });
            ui.add_space(SP_S);

            let mut on = autostart;
            if ui.checkbox(&mut on, t.autostart_label).changed() {
                match crate::autostart::set(on) {
                    Ok(()) => {
                        self.autostart = Some(on);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            let mut tray = cfg.tray;
            if ui.checkbox(&mut tray, t.tray_label).changed() {
                cfg.tray = tray;
                let _ = cfg.save();
            }
            ui.label(RichText::new(t.tray_note).size(SMALL).color(pal().weak));
            if let Some(e) = &self.error {
                ui.label(RichText::new(e).color(pal().red));
            }
        });
        ui.add_space(SP_M);

        card(ui, |ui| {
            section_title(ui, t.appearance_title);
            ui.add_space(SP_XS);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.theme_label).color(pal().weak));
                let options = [
                    (ThemeChoice::System, t.theme_system),
                    (ThemeChoice::Dark, t.theme_dark),
                    (ThemeChoice::Light, t.theme_light),
                ];
                if segmented(ui, &mut cfg.theme, &options) {
                    let _ = cfg.save();
                }
            });
        });
        ui.add_space(SP_M);

        card(ui, |ui| {
            section_title(ui, t.data_title);
            ui.add_space(SP_XS);
            let mut changed = false;
            egui::Grid::new("data-settings")
                .num_columns(2)
                .spacing([SP_L, SP_M])
                .show(ui, |ui| {
                    ui.label(RichText::new(t.interval_label).color(pal().weak));
                    changed |= ui
                        .add(egui::Slider::new(&mut cfg.interval_s, 5..=60).suffix(" s"))
                        .changed();
                    ui.end_row();
                    ui.label(RichText::new(t.raw_days_label).color(pal().weak));
                    changed |= ui
                        .add(egui::Slider::new(&mut cfg.raw_days, 1..=30).suffix(format!(" {}", t.days_unit)))
                        .changed();
                    ui.end_row();
                    ui.label(RichText::new(t.keep_days_label).color(pal().weak));
                    changed |= ui
                        .add(egui::Slider::new(&mut cfg.keep_days, 30..=365).suffix(format!(" {}", t.days_unit)))
                        .changed();
                    ui.end_row();
                });
            if changed {
                cfg.keep_days = cfg.keep_days.max(cfg.raw_days);
                let _ = cfg.save();
            }
            ui.add_space(SP_S);
            ui.label(RichText::new(t.data_folder).color(pal().weak));
            ui.horizontal(|ui| {
                let dir = config::data_dir();
                ui.add(egui::Label::new(RichText::new(dir.display().to_string()).monospace().size(SMALL)).truncate());
                if ui.button(t.open_folder).clicked() {
                    let _ = std::fs::create_dir_all(&dir);
                    crate::updates::open_external(&dir);
                }
            });
        });
        ui.add_space(SP_M);

        card(ui, |ui| {
            section_title(ui, t.updates_title);
            ui.add_space(SP_XS);
            ui.label(
                RichText::new(format!("{} {}", t.version_label, crate::updates::VERSION))
                    .color(pal().weak),
            );
            if ui.checkbox(&mut cfg.update_check, t.update_check_label).changed() {
                let _ = cfg.save();
            }
            ui.add(egui::Label::new(RichText::new(t.update_note).size(SMALL).color(pal().weak)).wrap());
            ui.horizontal(|ui| {
                if ui.add_enabled(!updates.checking(), egui::Button::new(t.check_now)).clicked() {
                    updates.start();
                }
                use crate::updates::Check;
                match (&updates.result, updates.checking()) {
                    (_, true) => {
                        ui.label(RichText::new(t.checking).color(pal().weak));
                    }
                    (Some(Ok(Check::UpToDate)), _) => {
                        ui.label(RichText::new(t.up_to_date).color(pal().green));
                    }
                    (Some(Ok(Check::Available(r))), _) => {
                        ui.label(RichText::new(t.update_available.replace("{v}", &r.version)).color(pal().blue));
                        if ui.button(t.download).clicked() {
                            crate::updates::open_external(&r.url);
                        }
                    }
                    (Some(Err(e)), _) => {
                        ui.label(RichText::new(format!("{}: {e}", t.update_error)).color(pal().red));
                    }
                    (None, false) => {}
                }
            });
        });
        action
    }
}
