//! Background agent: samples the battery every few seconds and records history.

use crate::battery::{self, BatteryInfo, State};
use crate::config::{self, Config};
use crate::db::{Db, HealthRow, Sample, SessionKind};
use crate::usage::{self, Sampler};
use std::fs::File;
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// A state change must be seen this many times in a row before a session switches
/// (drivers sometimes report one odd sample when plugging/unplugging).
const DEBOUNCE: u32 = 2;
/// Sessions shorter than this are dropped as noise.
const MIN_SESSION_S: i64 = 120;
const MAINTAIN_EVERY: Duration = Duration::from_secs(3600);

/// Holds the agent lock for as long as it lives.
pub struct Lock(#[allow(dead_code)] File);

/// `None` when another agent already holds the lock.
pub fn try_lock() -> Option<Lock> {
    let dir = config::data_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("agent.lock"))
        .ok()?;
    file.try_lock().ok()?;
    Some(Lock(file))
}

pub fn is_running() -> bool {
    try_lock().is_none()
}

/// Created by the window to ask the agent to exit.
fn stop_file() -> std::path::PathBuf {
    config::data_dir().join("agent.stop")
}

/// Exists while recording is paused from the tray.
fn paused_file() -> std::path::PathBuf {
    config::data_dir().join("agent.paused")
}

pub fn request_stop() -> std::io::Result<()> {
    std::fs::write(stop_file(), b"")
}

pub fn is_paused() -> bool {
    paused_file().exists()
}

/// Opens the window as a separate process.
fn open_window() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

/// Starts `batkit --agent` as a separate process that outlives the window.
pub fn spawn_detached() -> std::io::Result<()> {
    let _ = std::fs::remove_file(stop_file());
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("--agent")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // don't die with the terminal that opened the window
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn().map(|_| ())
}

pub fn now_ts() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn state_str(s: State) -> &'static str {
    match s {
        State::Charging => "charging",
        State::Discharging => "discharging",
        State::Full => "full",
        State::Empty => "empty",
        State::Unknown => "unknown",
    }
}

/// f32 → f64 without the noise (50.61 instead of 50.610000610).
fn wide(x: f32) -> f64 {
    (f64::from(x) * 1000.0).round() / 1000.0
}

/// Combines every battery into one sample (most laptops have one).
pub fn make_sample(ts: i64, list: &[BatteryInfo]) -> Option<Sample> {
    let first = list.first()?;
    let sum = |f: fn(&BatteryInfo) -> Option<f32>| -> Option<f64> {
        let v: Vec<f64> = list.iter().filter_map(|b| f(b).map(wide)).collect();
        (!v.is_empty()).then(|| v.iter().sum())
    };
    let energy = sum(|b| b.energy_wh);
    let full = sum(|b| b.energy_full_wh);
    let charge = match (energy, full) {
        (Some(e), Some(f)) if f > 0.0 && list.len() > 1 => Some((1000.0 * e / f).round() / 10.0),
        _ => first.charge_percent.map(wide),
    };
    let state = if list.iter().any(|b| b.state == State::Discharging) {
        State::Discharging
    } else if list.iter().any(|b| b.state == State::Charging) {
        State::Charging
    } else {
        first.state
    };
    Some(Sample {
        ts,
        power_w: sum(|b| b.power_w),
        charge,
        energy_wh: energy,
        state: state_str(state).into(),
        on_ac: !matches!(state, State::Discharging | State::Empty),
        brightness: None,
    })
}

fn session_kind(state: &str) -> Option<SessionKind> {
    match state {
        "discharging" => Some(SessionKind::Discharge),
        "charging" => Some(SessionKind::Charge),
        _ => None,
    }
}

fn health_row(list: &[BatteryInfo]) -> Option<HealthRow> {
    let b = list.first()?;
    Some(HealthRow {
        day: chrono::Local::now().format("%Y-%m-%d").to_string(),
        energy_full_wh: b.energy_full_wh.map(wide),
        energy_full_design_wh: b.energy_full_design_wh.map(wide),
        health_percent: b.health_percent.map(wide),
        cycle_count: b.cycle_count.map(i64::from),
    })
}

/// Tracks which session is open and debounces state changes.
pub struct Recorder {
    db: Db,
    open: Option<(i64, SessionKind)>,
    pending: Option<(Option<SessionKind>, u32)>,
    last_maintain: Option<Instant>,
}

impl Recorder {
    pub fn new(db: Db) -> crate::db::Result<Recorder> {
        // Close a session left open by a previous run if it ended long ago (e.g. the
        // agent was stopped); otherwise keep extending it.
        let mut open = None;
        if let Some(s) = db.open_session()? {
            if now_ts() - s.end_ts > 15 * 60 {
                db.close_session(s.id, MIN_SESSION_S)?;
            } else {
                open = Some((s.id, s.kind));
            }
        }
        Ok(Recorder {
            db,
            open,
            pending: None,
            last_maintain: None,
        })
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    pub fn record(&mut self, sample: &Sample, list: &[BatteryInfo], cfg: &Config) -> crate::db::Result<()> {
        self.db.insert_sample(sample)?;

        let kind = session_kind(&sample.state);
        let current = self.open.map(|(_, k)| k);
        if kind == current {
            self.pending = None;
        } else {
            let seen = match self.pending {
                Some((k, n)) if k == kind => n + 1,
                _ => 1,
            };
            self.pending = Some((kind, seen));
            if seen >= DEBOUNCE {
                if let Some((id, _)) = self.open.take() {
                    self.db.close_session(id, MIN_SESSION_S)?;
                }
                if let Some(k) = kind {
                    self.open = Some((self.db.start_session(k, sample)?, k));
                }
                self.pending = None;
            }
        }
        if let Some((id, _)) = self.open {
            self.db.extend_session(id, sample)?;
        }

        if let Some(h) = health_row(list) {
            self.db.upsert_health(&h)?;
        }

        if self.last_maintain.is_none_or(|t| t.elapsed() >= MAINTAIN_EVERY) {
            self.db.maintain(sample.ts, cfg.raw_days, cfg.keep_days)?;
            self.last_maintain = Some(Instant::now());
        }
        Ok(())
    }
}

/// Idle and average power while on battery, measured from the last 7 days of
/// history and refreshed every 10 minutes.
#[derive(Default)]
pub struct Baseline {
    value: Option<f64>,
    usual: Option<f64>,
    at: Option<Instant>,
}

impl Baseline {
    fn refresh(&mut self, db: &Db) {
        if self.at.is_none_or(|t| t.elapsed() >= Duration::from_secs(600)) {
            let since = now_ts() - 7 * 86_400;
            self.value = db.baseline_power(since).ok().flatten();
            self.usual = db.avg_discharge_power(since).ok().flatten();
            self.at = Some(Instant::now());
        }
    }

    /// Idle power (display & system).
    pub fn get(&mut self, db: &Db) -> Option<f64> {
        self.refresh(db);
        self.value
    }

    /// Usual (average) discharge power.
    pub fn usual(&mut self, db: &Db) -> Option<f64> {
        self.refresh(db);
        self.usual
    }
}

fn notify(summary: &str, body: &str) {
    let _ = notify_rust::Notification::new()
        .appname("batkit")
        .summary(summary)
        .body(body)
        .icon("battery-caution-symbolic")
        .show();
}

/// Warns when the same app blocks sleep for 30 minutes while on battery.
#[derive(Default)]
struct BlockerWatch {
    first_seen: std::collections::HashMap<String, i64>,
    last_alert: std::collections::HashMap<String, i64>,
    checked: Option<Instant>,
}

impl BlockerWatch {
    const AFTER_S: i64 = 30 * 60;
    const COOLDOWN_S: i64 = 2 * 3600;

    fn check(&mut self, ts: i64, on_battery: bool, lang: crate::i18n::Lang) {
        if !on_battery {
            self.first_seen.clear();
            return;
        }
        if self.checked.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            return;
        }
        self.checked = Some(Instant::now());
        let Some(blockers) = crate::insights::sleep_blockers() else { return };
        self.first_seen.retain(|who, _| blockers.iter().any(|b| &b.who == who));
        for b in blockers {
            let since = *self.first_seen.entry(b.who.clone()).or_insert(ts);
            let cooled = self.last_alert.get(&b.who).is_none_or(|t| ts - t >= Self::COOLDOWN_S);
            if ts - since >= Self::AFTER_S && cooled {
                self.last_alert.insert(b.who.clone(), ts);
                let t = lang.t();
                notify(t.alert_awake_title, &format!("{}: {}", b.who, b.why));
            }
        }
    }
}

pub fn run() -> ExitCode {
    let mut cfg = Config::load();
    let t = cfg.lang().t();
    let Some(_lock) = try_lock() else {
        eprintln!("{}", t.agent_already_running);
        return ExitCode::FAILURE;
    };
    let db = match Db::open() {
        Ok(db) => db,
        Err(e) => {
            eprintln!("{}: {e}", t.db_error);
            return ExitCode::FAILURE;
        }
    };
    let mut rec = match Recorder::new(db) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}: {e}", t.db_error);
            return ExitCode::FAILURE;
        }
    };
    eprintln!(
        "{} {} ({}s)",
        t.agent_started,
        config::db_path().display(),
        cfg.interval().as_secs()
    );

    let _ = std::fs::remove_file(stop_file());
    let _ = std::fs::remove_file(paused_file());
    let tray = if cfg.tray { crate::tray::start(cfg.lang()) } else { None };
    let mut paused = false;

    let mut sampler = Sampler::new();
    let mut baseline = Baseline::default();
    let mut drain = crate::insights::DrainAlert::default();
    let mut blockers = BlockerWatch::default();
    let mut last_ts: Option<i64> = None;
    loop {
        let started = Instant::now();
        cfg = Config::load();
        let mut tray_state = crate::tray::TrayState { paused, ..Default::default() };
        match battery::read_all() {
            Ok(list) if !paused => {
                if let Some(mut sample) = make_sample(now_ts(), &list) {
                    sample.brightness = usage::brightness();
                    let on_battery = sample.state == "discharging";
                    let base = baseline.get(rec.db());
                    sampler.set_detailed(cfg.detailed);
                    let snap = sampler.sample(sample.power_w, on_battery, base);
                    if cfg.alerts {
                        let usual = baseline.usual(rec.db());
                        if drain.check(sample.ts, sample.power_w, on_battery, usual) {
                            let t = cfg.lang().t();
                            let lang = cfg.lang();
                            let top = snap.apps.first().map_or(t.na.to_owned(), |a| a.name.clone());
                            let body = t
                                .alert_drain_body
                                .replace("{w}", &lang.num(sample.power_w.map(|w| w as f32), 1, "W"))
                                .replace("{u}", &lang.num(usual.map(|u| u as f32), 1, "W"))
                                .replace("{app}", &top);
                            notify(t.alert_drain_title, &body);
                        }
                        blockers.check(sample.ts, on_battery, cfg.lang());
                    }
                    let dt = last_ts.map_or(0, |t| sample.ts - t).clamp(0, 2 * cfg.interval().as_secs() as i64);
                    last_ts = Some(sample.ts);
                    tray_state.power_w = sample.power_w;
                    tray_state.charge = sample.charge;
                    tray_state.charging = sample.state == "charging";
                    let result = rec.record(&sample, &list, &cfg).and_then(|()| {
                        if on_battery && dt > 0 {
                            rec.db().insert_apps(sample.ts, dt as f64, &snap.rows())
                        } else {
                            Ok(())
                        }
                    });
                    if let Err(e) = result {
                        eprintln!("{}: {e}", cfg.lang().t().db_error);
                    }
                }
            }
            Ok(_) => last_ts = None,
            Err(e) => eprintln!("{}: {e}", cfg.lang().t().read_error),
        }
        if let Some(t) = &tray {
            t.update(tray_state);
        }

        // Wait for the next sample, checking the tray and the stop file every second.
        while started.elapsed() < cfg.interval() {
            if stop_file().exists() {
                let _ = std::fs::remove_file(stop_file());
                let _ = std::fs::remove_file(paused_file());
                return ExitCode::SUCCESS;
            }
            for cmd in tray.as_ref().map(|t| t.commands()).unwrap_or_default() {
                match cmd {
                    crate::tray::TrayCmd::Open => open_window(),
                    crate::tray::TrayCmd::TogglePause => {
                        paused = !paused;
                        let _ = if paused {
                            std::fs::write(paused_file(), b"")
                        } else {
                            std::fs::remove_file(paused_file())
                        };
                    }
                    crate::tray::TrayCmd::Quit => {
                        let _ = std::fs::remove_file(paused_file());
                        return ExitCode::SUCCESS;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(250).min(cfg.interval().saturating_sub(started.elapsed())));
        }
    }
}
