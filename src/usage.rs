//! Estimates which apps are using the battery.
//!
//! No OS reports exact watts per app, so batkit estimates it:
//! battery power − baseline (display, Wi-Fi, idle chips) = "dynamic" power,
//! split between apps in proportion to their CPU time. Numbers are estimates.

use std::collections::HashMap;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, ThreadKind};

/// Name used for the baseline row ("Display & system") in the database.
pub const SYSTEM_ROW: &str = "@system";
/// How many apps are kept per sample.
pub const TOP_N: usize = 15;

#[derive(Debug, Clone)]
pub struct AppUsage {
    pub name: String,
    /// Share of the whole machine's CPU, 0–100 %.
    pub cpu: f32,
    /// Estimated watts; `None` when not on battery.
    pub power_w: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Busiest apps first (at most `TOP_N`), without the baseline row.
    pub apps: Vec<AppUsage>,
    /// Watts given to display & system; `None` when not on battery.
    pub baseline_w: Option<f64>,
}

impl Snapshot {
    /// Rows to store: busy apps with an estimate, plus the display & system row.
    pub fn rows(&self) -> Vec<(String, f32, f64)> {
        let mut rows: Vec<(String, f32, f64)> = self
            .apps
            .iter()
            .filter(|a| a.cpu >= 0.2)
            .take(10)
            .filter_map(|a| Some((a.name.clone(), a.cpu, a.power_w?)))
            .collect();
        if let Some(b) = self.baseline_w {
            rows.push((SYSTEM_ROW.to_owned(), 0.0, b));
        }
        rows
    }
}

pub struct Sampler {
    sys: Option<System>,
    ncpu: usize,
    rapl: Option<crate::insights::Rapl>,
}

impl Sampler {
    pub fn new() -> Sampler {
        let ncpu = std::thread::available_parallelism().map_or(1, |n| n.get());
        let mut s = Sampler {
            sys: System::new().ok(),
            ncpu,
            rapl: None,
        };
        s.refresh(); // CPU usage is measured between two refreshes
        s
    }

    fn refresh(&mut self) {
        if let Some(sys) = &mut self.sys {
            sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().with_cpu().without_tasks(),
            );
        }
    }

    /// CPU per app since the previous call, grouped by app name.
    fn cpu_by_app(&mut self) -> Vec<(String, f32)> {
        self.refresh();
        let Some(sys) = &self.sys else { return Vec::new() };
        let mut by_app: HashMap<String, f32> = HashMap::new();
        for p in sys.processes().values() {
            let cpu = p.cpu_usage();
            if cpu <= 0.0 || p.thread_kind() == Some(ThreadKind::Userland) {
                continue;
            }
            let name = if p.thread_kind() == Some(ThreadKind::Kernel) {
                "Kernel".to_owned()
            } else {
                app_name(&p.name().to_string_lossy())
            };
            *by_app.entry(name).or_default() += cpu / self.ncpu as f32;
        }
        let mut v: Vec<(String, f32)> = by_app.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    /// Turns detailed mode (measured CPU power) on or off.
    pub fn set_detailed(&mut self, on: bool) {
        if on && self.rapl.is_none() {
            self.rapl = crate::insights::Rapl::open(std::path::Path::new(crate::insights::RAPL_DIR));
            if let Some(r) = &mut self.rapl {
                r.power_w(); // first reading only sets the start
            }
        } else if !on {
            self.rapl = None;
        }
    }

    /// `power_w` is the battery's discharge power; only used when `on_battery`.
    pub fn sample(&mut self, power_w: Option<f64>, on_battery: bool, baseline_w: Option<f64>) -> Snapshot {
        let apps = self.cpu_by_app();
        let cpu_w = self.rapl.as_mut().and_then(|r| r.power_w());
        attribute(apps, power_w.filter(|_| on_battery), baseline_w, cpu_w)
    }
}

/// Splits battery power between apps: `power − baseline`, in proportion to CPU.
/// `apps` = (name, CPU %), busiest first. `power` = `None` when not on battery.
/// With `cpu_w` (measured CPU package power), apps share that instead and the rest
/// of the battery power is display & system.
pub fn attribute(apps: Vec<(String, f32)>, power: Option<f64>, baseline_w: Option<f64>, cpu_w: Option<f64>) -> Snapshot {
    let cpu_sum: f32 = apps.iter().map(|a| a.1).sum();
    let power = power.filter(|p| *p > 0.0);
    let (baseline, dynamic) = match power {
        // Nothing busy → everything is display & system.
        Some(p) if cpu_sum < 0.5 => (Some(p), 0.0),
        Some(p) if cpu_w.is_some() => {
            let c = cpu_w.unwrap_or(0.0).clamp(0.0, p);
            (Some(p - c), c)
        }
        Some(p) => {
            let base = baseline_w.unwrap_or(p * DEFAULT_BASELINE_SHARE).min(p);
            (Some(base), p - base)
        }
        None => (None, 0.0),
    };
    let apps = apps
        .into_iter()
        .take(TOP_N)
        .map(|(name, cpu)| AppUsage {
            power_w: power.map(|_| if cpu_sum > 0.0 { dynamic * f64::from(cpu / cpu_sum) } else { 0.0 }),
            name,
            cpu,
        })
        .collect();
    Snapshot { apps, baseline_w: baseline }
}

/// Used until there is enough history to measure the real idle power.
pub const DEFAULT_BASELINE_SHARE: f64 = 0.5;

/// Groups helper processes under their app: "Google Chrome Helper (Renderer)" → "Google Chrome",
/// "Code.exe" → "Code", "kworker/2:1" → "kworker".
pub fn app_name(raw: &str) -> String {
    let mut n = raw.trim();
    if n.len() > 4 && n[n.len() - 4..].eq_ignore_ascii_case(".exe") {
        n = &n[..n.len() - 4];
    }
    if let Some(i) = n.find(" Helper") {
        n = &n[..i];
    }
    if !n.contains(' ') {
        if let Some(i) = n.find('/') {
            n = &n[..i];
        }
    }
    if n.is_empty() {
        "?".to_owned()
    } else {
        n.to_owned()
    }
}

/// Display backlight level in %, when the OS exposes it (Linux sysfs).
pub fn brightness() -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        let dir = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().next()?.path();
        let read = |f: &str| -> Option<f64> { std::fs::read_to_string(dir.join(f)).ok()?.trim().parse().ok() };
        let (now, max) = (read("brightness")?, read("max_brightness")?);
        (max > 0.0).then(|| (1000.0 * now / max).round() / 10.0)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_dynamic_power_by_cpu() {
        let apps = vec![("a".to_owned(), 30.0), ("b".to_owned(), 10.0)];
        let s = attribute(apps.clone(), Some(20.0), Some(8.0), None);
        assert_eq!(s.baseline_w, Some(8.0));
        assert_eq!(s.apps[0].power_w, Some(9.0)); // 12 W × 30/40
        assert_eq!(s.apps[1].power_w, Some(3.0));

        // no history yet → half is baseline
        assert_eq!(attribute(apps.clone(), Some(20.0), None, None).baseline_w, Some(10.0));
        // baseline above the current draw → all of it is baseline
        assert_eq!(attribute(apps.clone(), Some(5.0), Some(8.0), None).apps[0].power_w, Some(0.0));
        // detailed mode: measured 4 W of CPU → apps share 4 W, the rest is baseline
        let d = attribute(apps.clone(), Some(20.0), Some(8.0), Some(4.0));
        assert_eq!((d.baseline_w, d.apps[0].power_w), (Some(16.0), Some(3.0)));
        // on AC → CPU only
        let ac = attribute(apps, None, Some(8.0), None);
        assert_eq!((ac.baseline_w, ac.apps[0].power_w), (None, None));
    }

    #[test]
    fn groups_helpers() {
        assert_eq!(app_name("Google Chrome Helper (Renderer)"), "Google Chrome");
        assert_eq!(app_name("Code.exe"), "Code");
        assert_eq!(app_name("kworker/2:1-events"), "kworker");
        assert_eq!(app_name("firefox"), "firefox");
    }
}

#[cfg(test)]
mod live {
    /// `cargo test -- --ignored --nocapture live_cpu` prints what the sampler sees.
    #[test]
    #[ignore]
    fn live_cpu() {
        let mut s = super::Sampler::new();
        for _ in 0..2 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let apps = s.cpu_by_app();
            println!("{} apps, top: {:?}", apps.len(), apps.iter().take(5).collect::<Vec<_>>());
        }
    }
}
