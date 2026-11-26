//! Desktop window: tabs for the live view, history and sessions.

mod history;
mod insights;
mod now;
mod sessions;
mod settings;
mod widgets;

use crate::agent;
use crate::battery::{self, BatteryInfo};
use crate::config::{Config, ThemeChoice};
use crate::db::Db;
use crate::i18n::Lang;
use crate::usage::{Sampler, Snapshot};
use eframe::egui::{self, Align, Layout, Margin, RichText, ViewportCommand};
use std::time::{Duration, Instant};
use widgets::*;

const REFRESH_EVERY: Duration = Duration::from_secs(3);
const AGENT_CHECK_EVERY: Duration = Duration::from_secs(5);
/// Readings older than this are flagged as possibly out of date.
const STALE_AFTER: Duration = Duration::from_secs(15);

const TABS: [Tab; 5] = [Tab::Now, Tab::History, Tab::Sessions, Tab::Insights, Tab::Settings];
const TAB_KEYS: [egui::Key; 5] = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5];

pub fn apply_theme(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(match choice {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
        ThemeChoice::Light => egui::ThemePreference::Light,
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Now,
    History,
    Sessions,
    Insights,
    Settings,
}

impl Tab {
    fn parse(s: &str) -> Option<Tab> {
        match s {
            "now" => Some(Tab::Now),
            "history" => Some(Tab::History),
            "sessions" => Some(Tab::Sessions),
            "insights" => Some(Tab::Insights),
            "settings" => Some(Tab::Settings),
            _ => None,
        }
    }
}

/// `forced_lang` comes from `--lang`; otherwise the saved choice or the OS language is used.
pub fn run(forced_lang: Option<Lang>, tab: Option<&str>) -> eframe::Result<()> {
    let tab = tab.and_then(Tab::parse).unwrap_or(Tab::Now);
    let title = forced_lang.unwrap_or_else(Lang::detect).t().app_title;
    let mut viewport = egui::ViewportBuilder::default().with_app_id("batkit");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon-256.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_title(title)
            .with_inner_size([560.0, 780.0])
            .with_min_inner_size([420.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "batkit",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, forced_lang, tab)))),
    )
}

struct App {
    cfg: Config,
    lang: Lang,
    tab: Tab,
    data: Result<Vec<BatteryInfo>, String>,
    sampler: Sampler,
    snapshot: Snapshot,
    baseline: agent::Baseline,
    last_refresh: Instant,
    /// When the battery was last read successfully.
    last_ok: Option<Instant>,
    copied_at: Option<Instant>,
    db: Result<Db, String>,
    agent_running: bool,
    agent_paused: bool,
    agent_checked: Instant,
    agent_error: Option<String>,
    history: history::HistoryTab,
    sessions: sessions::SessionsTab,
    insights: insights::InsightsTab,
    settings: settings::SettingsTab,
    updates: crate::updates::UpdateState,
    update_dismissed: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, forced_lang: Option<Lang>, tab: Tab) -> Self {
        apply_style(&cc.egui_ctx);
        let cfg = Config::load();
        apply_theme(&cc.egui_ctx, cfg.theme);
        let lang = forced_lang.unwrap_or_else(|| cfg.lang());
        cc.egui_ctx
            .send_viewport_cmd(ViewportCommand::Title(lang.t().app_title.into()));
        let mut app = Self {
            cfg,
            lang,
            tab,
            data: Ok(Vec::new()),
            sampler: Sampler::new(),
            snapshot: Snapshot::default(),
            baseline: Default::default(),
            last_refresh: Instant::now(),
            last_ok: None,
            copied_at: None,
            db: Db::open().map_err(|e| e.to_string()),
            agent_running: agent::is_running(),
            agent_paused: agent::is_paused(),
            agent_checked: Instant::now(),
            agent_error: None,
            history: Default::default(),
            sessions: Default::default(),
            insights: Default::default(),
            settings: Default::default(),
            updates: Default::default(),
            update_dismissed: false,
        };
        if app.cfg.update_check && crate::updates::due() {
            app.updates.start();
        }
        app.refresh();
        // CPU use needs two readings: take the second one after 1 s instead of 3 s.
        app.last_refresh = Instant::now()
            .checked_sub(REFRESH_EVERY - Duration::from_secs(1))
            .unwrap_or_else(Instant::now);
        app
    }

    fn refresh(&mut self) {
        self.data = battery::read_all();
        self.last_refresh = Instant::now();
        if self.data.is_ok() {
            self.last_ok = Some(self.last_refresh);
        }
        let sample = self
            .data
            .as_ref()
            .ok()
            .and_then(|list| agent::make_sample(agent::now_ts(), list));
        let (power, on_battery) = sample.map_or((None, false), |s| (s.power_w, s.state == "discharging"));
        let base = match &self.db {
            Ok(db) => self.baseline.get(db),
            Err(_) => None,
        };
        self.sampler.set_detailed(self.cfg.detailed);
        self.snapshot = self.sampler.sample(power, on_battery, base);
    }

    fn set_lang(&mut self, ctx: &egui::Context, lang: Lang) {
        self.lang = lang;
        self.cfg.lang = Some(lang);
        let _ = self.cfg.save();
        ctx.send_viewport_cmd(ViewportCommand::Title(lang.t().app_title.into()));
    }

    fn check_agent(&mut self) {
        self.agent_running = agent::is_running();
        self.agent_paused = self.agent_running && agent::is_paused();
        self.agent_checked = Instant::now();
    }

    fn stop_agent(&mut self) {
        match agent::request_stop() {
            Ok(()) => self.agent_error = None,
            Err(e) => self.agent_error = Some(e.to_string()),
        }
        // the agent notices within a second
        std::thread::sleep(Duration::from_millis(1200));
        self.check_agent();
    }

    fn start_agent(&mut self) {
        match agent::spawn_detached() {
            Ok(()) => {
                self.agent_error = None;
                self.agent_running = true;
                self.history.invalidate();
                self.sessions.invalidate();
            }
            Err(e) => self.agent_error = Some(e.to_string()),
        }
        self.agent_checked = Instant::now();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        set_theme(ctx.theme());
        for (tab, key) in TABS.iter().zip(TAB_KEYS) {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
                self.tab = *tab;
            }
        }
        if self.last_refresh.elapsed() >= REFRESH_EVERY {
            self.refresh();
        }
        if self.agent_checked.elapsed() >= AGENT_CHECK_EVERY {
            self.check_agent();
        }
        self.updates.poll();
        ctx.request_repaint_after(Duration::from_secs(1));

        let panel = egui::Frame::none().fill(pal().bg).inner_margin(Margin::same(SP_L));
        egui::CentralPanel::default().frame(panel).show(ctx, |ui| {
            self.header(ui);
            ui.add_space(SP_M);

            let t = self.lang.t();
            if let Some(r) = self.updates.available().filter(|_| !self.update_dismissed).cloned() {
                if banner(ui, pal().blue, &t.update_available.replace("{v}", &r.version), Some(t.download)) {
                    crate::updates::open_external(&r.url);
                    self.update_dismissed = true;
                }
                ui.add_space(SP_S);
            }
            if matches!(self.tab, Tab::History | Tab::Sessions) && !self.agent_running {
                if banner(ui, pal().amber, t.recording_off, Some(t.start_recording)) {
                    self.start_agent();
                }
                ui.add_space(SP_S);
            }
            if let Some(e) = &self.agent_error {
                banner(ui, pal().red, &format!("{}: {e}", t.start_recording), None);
                ui.add_space(SP_S);
            }

            let lang = self.lang;
            let db = self.db.as_ref().ok();
            let mut action = None;
            let mut refresh_clicked = false;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    Tab::Now => {
                        refresh_clicked = now_toolbar(ui, &self.data, self.last_ok, &mut self.copied_at, lang);
                        now::show(ui, &self.data, &self.snapshot, lang);
                        ui.label(RichText::new(t.health_note).size(SMALL).color(pal().weak));
                    }
                    Tab::History => self.history.show(ui, db, lang),
                    Tab::Sessions => self.sessions.show(ui, db, lang),
                    Tab::Insights => self.insights.show(ui, db, &mut self.cfg, lang),
                    Tab::Settings => {
                        action = self.settings.show(
                            ui,
                            &mut self.cfg,
                            self.agent_running,
                            self.agent_paused,
                            &mut self.updates,
                            lang,
                        );
                        apply_theme(ui.ctx(), self.cfg.theme);
                    }
                });
            if refresh_clicked {
                self.refresh();
            }
            match action {
                Some(settings::Action::StartAgent) => self.start_agent(),
                Some(settings::Action::StopAgent) => self.stop_agent(),
                None => {}
            }
        });
    }
}

impl App {
    fn header(&mut self, ui: &mut egui::Ui) {
        let t = self.lang.t();
        ui.horizontal(|ui| {
            ui.label(RichText::new(t.app_title).size(26.0).strong());
            let status = match (self.agent_running, self.agent_paused) {
                (true, false) => (pal().green, t.recording_on),
                (true, true) => (pal().amber, t.recording_paused_tray),
                _ => (pal().weak, t.recording_paused),
            };
            ui.add_space(SP_XS);
            let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, status.0);
            ui.label(RichText::new(status.1).size(SMALL).color(pal().weak));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut lang = self.lang;
                egui::ComboBox::from_id_salt("lang")
                    .selected_text(lang.native_name())
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut lang, l, l.native_name());
                        }
                    });
                if lang != self.lang {
                    self.set_lang(ui.ctx(), lang);
                }
            });
        });
        ui.add_space(SP_S);

        ui.horizontal(|ui| {
            let labels = [t.tab_now, t.tab_history, t.tab_sessions, t.tab_insights, t.tab_settings];
            let hints: Vec<String> = TAB_KEYS
                .iter()
                .map(|k| ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, *k)))
                .collect();
            let options: Vec<(Tab, &str)> = TABS.iter().copied().zip(labels).collect();
            segmented_hinted(ui, &mut self.tab, &options, &hints);
        });
    }
}

/// Copy JSON / Refresh, above the battery cards. Returns true when Refresh was clicked.
fn now_toolbar(
    ui: &mut egui::Ui,
    data: &Result<Vec<BatteryInfo>, String>,
    last_ok: Option<Instant>,
    copied_at: &mut Option<Instant>,
    lang: Lang,
) -> bool {
    let t = lang.t();
    let mut refresh = false;
    ui.horizontal(|ui| {
        // When the numbers below were read, and a warning if that was too long ago.
        match last_ok {
            Some(at) if data.is_ok() && at.elapsed() < STALE_AFTER => {
                let n = at.elapsed().as_secs().to_string();
                ui.label(RichText::new(t.updated_ago.replace("{n}", &n)).size(SMALL).color(pal().weak));
            }
            _ => pill(ui, t.stale, pal().amber),
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            refresh = ui.button(t.refresh).clicked();
            let copied = copied_at.is_some_and(|at| at.elapsed() < Duration::from_secs(2));
            if ui.button(if copied { t.copied } else { t.copy_json }).clicked() {
                if let Ok(Ok(json)) = data.as_ref().map(serde_json::to_string_pretty) {
                    ui.ctx().output_mut(|o| o.copied_text = json);
                    *copied_at = Some(Instant::now());
                }
            }
        });
    });
    ui.add_space(SP_XS);
    refresh
}
