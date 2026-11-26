//! Battery readings, the same on all three operating systems.
//!
//! The app only READS what the battery chip reports to the OS. Values depend
//! on the hardware/driver; missing fields are `None` (shown as "n/a").

use serde::Serialize;
use starship_battery::units::{
    electric_potential::volt, energy::watt_hour, power::watt, ratio::percent,
    thermodynamic_temperature::degree_celsius, time::second,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Charging,
    Discharging,
    Full,
    Empty,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatteryInfo {
    /// 1-based position of the battery in the system.
    pub index: usize,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub serial_number: Option<String>,
    pub technology: Option<String>,
    pub state: State,
    pub cycle_count: Option<u32>,
    /// Some drivers report 0 when they don't know the real value.
    pub cycle_count_maybe_unknown: bool,
    pub charge_percent: Option<f32>,
    /// Current full capacity / design capacity.
    pub health_percent: Option<f32>,
    pub energy_wh: Option<f32>,
    pub energy_full_wh: Option<f32>,
    pub energy_full_design_wh: Option<f32>,
    pub power_w: Option<f32>,
    pub voltage_v: Option<f32>,
    pub temperature_c: Option<f32>,
    pub time_to_full_s: Option<f32>,
    pub time_to_empty_s: Option<f32>,
}

/// Returns `Some(x)` only for finite values greater than zero.
fn positive(x: f32) -> Option<f32> {
    (x.is_finite() && x > 0.0).then_some(x)
}

/// Rounds to `decimals` places (keeps the JSON readable).
fn round(x: f32, decimals: i32) -> f32 {
    let f = 10f32.powi(decimals);
    (x * f).round() / f
}

fn non_empty(s: Option<&str>) -> Option<String> {
    s.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

fn technology_short(t: starship_battery::Technology) -> Option<String> {
    let s = match t.to_string().as_str() {
        "lithium-ion" => "Li-ion",
        "lithium-polymer" => "Li-Po",
        "lithium-iron-phosphate" => "LiFePO4",
        "lead-acid" => "Lead-acid",
        "nickel-metal-hydride" => "NiMH",
        "nickel-cadmium" => "NiCd",
        "nickel-zinc" => "NiZn",
        "rechargeable-alkaline-manganese" => "RAM",
        _ => return None,
    };
    Some(s.to_owned())
}

pub fn read_all() -> Result<Vec<BatteryInfo>, String> {
    let manager = starship_battery::Manager::new().map_err(|e| e.to_string())?;
    let mut list = Vec::new();

    for (i, item) in manager.batteries().map_err(|e| e.to_string())?.enumerate() {
        let b = item.map_err(|e| e.to_string())?;

        let full = positive(b.energy_full().get::<watt_hour>());
        let design = positive(b.energy_full_design().get::<watt_hour>());
        let health = match (full, design) {
            (Some(f), Some(d)) => Some(round(100.0 * f / d, 1)),
            _ => None,
        };

        let cycle_count = b.cycle_count();
        let charge = b.state_of_charge().get::<percent>();
        let state = match b.state() {
            starship_battery::State::Charging => State::Charging,
            starship_battery::State::Discharging => State::Discharging,
            starship_battery::State::Full => State::Full,
            starship_battery::State::Empty => State::Empty,
            _ => State::Unknown,
        };

        list.push(BatteryInfo {
            index: i + 1,
            vendor: non_empty(b.vendor()),
            model: non_empty(b.model()),
            serial_number: non_empty(b.serial_number()),
            technology: technology_short(b.technology()),
            state,
            cycle_count,
            cycle_count_maybe_unknown: cycle_count == Some(0),
            charge_percent: charge.is_finite().then(|| round(charge.clamp(0.0, 100.0), 1)),
            health_percent: health,
            energy_wh: positive(b.energy().get::<watt_hour>()).map(|e| round(e, 2)),
            energy_full_wh: full.map(|e| round(e, 2)),
            energy_full_design_wh: design.map(|e| round(e, 2)),
            power_w: positive(b.energy_rate().get::<watt>()).map(|w| round(w, 2)),
            voltage_v: positive(b.voltage().get::<volt>()).map(|v| round(v, 2)),
            temperature_c: b
                .temperature()
                .map(|t| round(t.get::<degree_celsius>(), 1))
                .filter(|t| t.is_finite()),
            time_to_full_s: b.time_to_full().and_then(|t| positive(t.get::<second>().round())),
            time_to_empty_s: b.time_to_empty().and_then(|t| positive(t.get::<second>().round())),
        });
    }

    #[cfg(target_os = "macos")]
    macos_fix(&mut list);

    Ok(list)
}

/// On Apple Silicon Macs "MaxCapacity" is usually fixed at 100 (a percentage);
/// the real value in mAh lives in "AppleRawMaxCapacity".
#[cfg(target_os = "macos")]
fn macos_fix(list: &mut [BatteryInfo]) {
    let Some(b) = list.first_mut() else { return };
    let Ok(output) = std::process::Command::new("ioreg")
        .args(["-r", "-c", "AppleSmartBattery"])
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let field = |name: &str| -> Option<f32> {
        let key = format!("\"{name}\" = ");
        let start = text.find(&key)? + key.len();
        let digits: String = text[start..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        digits.parse().ok()
    };

    if let (Some(raw), Some(design)) = (field("AppleRawMaxCapacity"), field("DesignCapacity")) {
        if raw > 0.0 && design > 0.0 {
            let ratio = raw / design;
            b.health_percent = Some(round(100.0 * ratio, 1));
            if let Some(d) = b.energy_full_design_wh {
                b.energy_full_wh = Some(round(d * ratio, 2));
            }
        }
    }
    if b.cycle_count.is_none() {
        b.cycle_count = field("CycleCount").map(|c| c as u32);
    }
}

pub fn os_name() -> &'static str {
    match std::env::consts::OS {
        "linux" => "Linux",
        "macos" => "macOS",
        "windows" => "Windows",
        "freebsd" => "FreeBSD",
        other => other,
    }
}
