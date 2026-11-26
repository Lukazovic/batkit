//! Insights: health trend, sleep blockers, unusual-drain alerts and RAPL power.

use crate::db::HealthRow;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------ health trend --

/// Fewer days than this are too noisy for a projection.
pub const MIN_TREND_DAYS: f64 = 14.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Projection {
    /// Not enough history yet.
    NotEnoughData,
    /// Health isn't going down.
    Stable,
    /// Already at or below 80 %.
    Below80,
    /// Months until health reaches 80 % at the current pace.
    Months(f64),
}

#[derive(Debug, Clone)]
pub struct HealthTrend {
    pub current: Option<f64>,
    /// Change per 30 days, in percentage points.
    pub per_month: Option<f64>,
    pub cycles_per_month: Option<f64>,
    pub projection: Projection,
}

fn day_number(day: &str) -> Option<f64> {
    let d = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?;
    Some(d.signed_duration_since(chrono::NaiveDate::default()).num_days() as f64)
}

/// Least-squares line through the daily health values.
pub fn health_trend(rows: &[HealthRow]) -> HealthTrend {
    let pts: Vec<(f64, f64)> = rows
        .iter()
        .filter_map(|r| Some((day_number(&r.day)?, r.health_percent?)))
        .collect();
    let current = pts.last().map(|p| p.1);
    let span = match (pts.first(), pts.last()) {
        (Some(a), Some(b)) => b.0 - a.0,
        _ => 0.0,
    };
    let cycles: Vec<(f64, f64)> = rows
        .iter()
        .filter_map(|r| Some((day_number(&r.day)?, r.cycle_count? as f64)))
        .collect();
    let cycles_per_month = match (cycles.first(), cycles.last()) {
        (Some(a), Some(b)) if b.0 - a.0 >= MIN_TREND_DAYS => Some((b.1 - a.1) / (b.0 - a.0) * 30.0),
        _ => None,
    };
    if pts.len() < 3 || span < MIN_TREND_DAYS {
        let projection = if current.is_some_and(|c| c <= 80.0) {
            Projection::Below80
        } else {
            Projection::NotEnoughData
        };
        return HealthTrend { current, per_month: None, cycles_per_month, projection };
    }
    let n = pts.len() as f64;
    let (mx, my) = (pts.iter().map(|p| p.0).sum::<f64>() / n, pts.iter().map(|p| p.1).sum::<f64>() / n);
    let sxx: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 }; // points per day
    let now = current.unwrap_or(my);
    let projection = if now <= 80.0 {
        Projection::Below80
    } else if slope >= -1e-4 {
        Projection::Stable
    } else {
        Projection::Months((now - 80.0) / -slope / 30.0)
    };
    HealthTrend { current, per_month: Some(slope * 30.0), cycles_per_month, projection }
}

// --------------------------------------------------------- sleep blockers --

/// A process that keeps the computer from sleeping or idling.
#[derive(Debug, Clone, PartialEq)]
pub struct Blocker {
    pub who: String,
    pub why: String,
}

/// Apps currently blocking sleep/idle. `None` when the OS gives no way to ask.
pub fn sleep_blockers() -> Option<Vec<Blocker>> {
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("systemd-inhibit")
            .args(["--list", "--no-pager", "--no-legend"])
            .output()
            .ok()?;
        Some(parse_systemd_inhibit(&String::from_utf8_lossy(&out.stdout)))
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("pmset").args(["-g", "assertions"]).output().ok()?;
        Some(parse_pmset(&String::from_utf8_lossy(&out.stdout)))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

/// `systemd-inhibit --list --no-legend` columns: WHO UID USER PID COMM WHAT WHY MODE.
/// Only "block" locks on idle/sleep count; "delay" locks just postpone sleep briefly.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_systemd_inhibit(text: &str) -> Vec<Blocker> {
    text.lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            let mode = *cols.last()?;
            // WHO may contain spaces; the 4 columns after it are UID USER PID COMM.
            let uid_at = cols.iter().position(|c| c.parse::<u32>().is_ok())?;
            let what = *cols.get(uid_at + 4)?;
            if mode != "block" || !(what.contains("idle") || what.contains("sleep")) {
                return None;
            }
            Some(Blocker {
                who: cols[..uid_at].join(" "),
                why: cols[uid_at + 5..cols.len() - 1].join(" "),
            })
        })
        .collect()
}

/// `pmset -g assertions` lines like:
/// `pid 123(Safari): [0x...] 00:10:00 PreventUserIdleSystemSleep named: "Playing audio"`
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_pmset(text: &str) -> Vec<Blocker> {
    text.lines()
        .filter(|l| l.trim_start().starts_with("pid ") && (l.contains("PreventUserIdleSystemSleep") || l.contains("PreventSystemSleep")))
        .filter_map(|l| {
            let who = l.split_once('(')?.1.split_once(')')?.0.to_owned();
            let why = l.split_once("named: ").map_or("", |x| x.1).trim_matches('"').to_owned();
            Some(Blocker { who, why })
        })
        .collect()
}

// ------------------------------------------------------- unusual drain --

/// Fires when the battery drains much faster than usual for a few minutes.
#[derive(Default)]
pub struct DrainAlert {
    above_since: Option<i64>,
    last_alert: Option<i64>,
}

pub const DRAIN_FACTOR: f64 = 2.0;
pub const DRAIN_MIN_W: f64 = 10.0;
pub const DRAIN_SUSTAIN_S: i64 = 120;
pub const DRAIN_COOLDOWN_S: i64 = 30 * 60;

impl DrainAlert {
    /// Returns true when an alert should be shown now.
    pub fn check(&mut self, ts: i64, power_w: Option<f64>, on_battery: bool, usual_w: Option<f64>) -> bool {
        let high = match (power_w, usual_w) {
            (Some(p), Some(u)) if on_battery => p >= DRAIN_MIN_W && p >= DRAIN_FACTOR * u,
            _ => false,
        };
        if !high {
            self.above_since = None;
            return false;
        }
        let since = *self.above_since.get_or_insert(ts);
        let cooled = self.last_alert.is_none_or(|t| ts - t >= DRAIN_COOLDOWN_S);
        if ts - since >= DRAIN_SUSTAIN_S && cooled {
            self.last_alert = Some(ts);
            return true;
        }
        false
    }
}

// ------------------------------------------------------------------ RAPL --

/// CPU package energy counter (Intel/AMD RAPL on Linux). Usually readable only by
/// root; batkit uses it for "detailed mode" when it can read it.
pub struct Rapl {
    file: PathBuf,
    max: u64,
    last: Option<(u64, std::time::Instant)>,
}

pub const RAPL_DIR: &str = "/sys/class/powercap/intel-rapl:0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaplStatus {
    Available,
    NeedsPermission,
    Missing,
}

pub fn rapl_status() -> RaplStatus {
    let f = Path::new(RAPL_DIR).join("energy_uj");
    if !f.exists() {
        RaplStatus::Missing
    } else if std::fs::read_to_string(&f).is_ok() {
        RaplStatus::Available
    } else {
        RaplStatus::NeedsPermission
    }
}

impl Rapl {
    pub fn open(dir: &Path) -> Option<Rapl> {
        let read = |f: &str| -> Option<u64> { std::fs::read_to_string(dir.join(f)).ok()?.trim().parse().ok() };
        read("energy_uj")?;
        Some(Rapl {
            file: dir.join("energy_uj"),
            max: read("max_energy_range_uj").unwrap_or(u64::MAX),
            last: None,
        })
    }

    /// Average CPU package power since the previous call, in watts.
    pub fn power_w(&mut self) -> Option<f64> {
        let now = std::time::Instant::now();
        let e: u64 = std::fs::read_to_string(&self.file).ok()?.trim().parse().ok()?;
        let prev = self.last.replace((e, now));
        let (pe, pt) = prev?;
        let de = if e >= pe { e - pe } else { self.max - pe + e }; // counter wrapped
        let dt = now.duration_since(pt).as_secs_f64();
        (dt > 0.0).then(|| de as f64 / 1e6 / dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(day: &str, health: f64, cycles: i64) -> HealthRow {
        HealthRow {
            day: day.into(),
            energy_full_wh: None,
            energy_full_design_wh: None,
            health_percent: Some(health),
            cycle_count: Some(cycles),
        }
    }

    #[test]
    fn projects_months_to_80() {
        // −1 point every 10 days → −3 per month; 90 → 80 takes ~3.3 months
        let rows: Vec<HealthRow> = (0..=30)
            .map(|d| {
                let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap() + chrono::Duration::days(d);
                h(&day.format("%Y-%m-%d").to_string(), 93.0 - d as f64 / 10.0, 100 + d)
            })
            .collect();
        let t = health_trend(&rows);
        assert!((t.per_month.unwrap() + 3.0).abs() < 1e-9);
        assert!(matches!(t.projection, Projection::Months(m) if (m - 10.0 / 3.0).abs() < 1e-6));
        assert!((t.cycles_per_month.unwrap() - 30.0).abs() < 1e-9);
        assert_eq!(health_trend(&rows[..5]).projection, Projection::NotEnoughData);
    }

    #[test]
    fn parses_blockers() {
        let linux = "GNOME Shell 1000 lucas 2345 gnome-shell sleep:idle Inhibited by Firefox block\n\
                     NetworkManager 0 root 1410 NetworkManager sleep NetworkManager needs to turn off networks delay\n";
        assert_eq!(
            parse_systemd_inhibit(linux),
            vec![Blocker { who: "GNOME Shell".into(), why: "Inhibited by Firefox".into() }]
        );
        let mac = "   pid 123(Safari): [0x0001] 00:10:00 PreventUserIdleSystemSleep named: \"Playing audio\"\n   pid 9(bluetoothd): [0x2] 00:00:01 Other named: \"x\"";
        assert_eq!(parse_pmset(mac), vec![Blocker { who: "Safari".into(), why: "Playing audio".into() }]);
    }

    #[test]
    fn drain_alert_needs_sustained_high_power_and_cools_down() {
        let mut a = DrainAlert::default();
        assert!(!a.check(0, Some(25.0), true, Some(8.0)));
        assert!(!a.check(60, Some(25.0), true, Some(8.0)));
        assert!(a.check(120, Some(25.0), true, Some(8.0)));
        assert!(!a.check(180, Some(25.0), true, Some(8.0))); // cooldown
        assert!(!a.check(200, Some(9.0), true, Some(4.0))); // under the 10 W floor
        assert!(!a.check(400, Some(30.0), false, Some(8.0))); // on AC
    }

    #[test]
    fn rapl_reads_power_and_handles_wrap() {
        let dir = std::env::temp_dir().join(format!("batkit-rapl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("energy_uj"), "999000000").unwrap();
        std::fs::write(dir.join("max_energy_range_uj"), "1000000000").unwrap();
        let mut r = Rapl::open(&dir).unwrap();
        assert_eq!(r.power_w(), None); // first reading only sets the start
        std::thread::sleep(std::time::Duration::from_millis(100));
        std::fs::write(dir.join("energy_uj"), "1000000").unwrap(); // wrapped: +2 J
        let w = r.power_w().unwrap();
        assert!(w > 5.0 && w < 25.0, "{w}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
