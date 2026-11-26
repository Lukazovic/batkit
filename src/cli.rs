use crate::battery;
use crate::i18n::Lang;
use std::process::ExitCode;

pub fn run(json: bool, lang: Lang) -> ExitCode {
    let t = lang.t();
    let batteries = match battery::read_all() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{}: {e}", t.read_error);
            return ExitCode::FAILURE;
        }
    };

    if json {
        return match serde_json::to_string_pretty(&batteries) {
            Ok(s) => {
                println!("{s}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{}: {e}", t.json_error);
                ExitCode::FAILURE
            }
        };
    }

    let os = battery::os_name();
    if batteries.is_empty() {
        println!("{} ({os}).", t.no_battery_title);
        return ExitCode::SUCCESS;
    }

    for b in &batteries {
        let mut rows: Vec<(&str, String)> = Vec::new();
        if b.vendor.is_some() || b.model.is_some() {
            rows.push((
                t.vendor_model,
                format!(
                    "{} / {}",
                    b.vendor.as_deref().unwrap_or(t.na),
                    b.model.as_deref().unwrap_or(t.na)
                ),
            ));
        }
        let mut cycles = b.cycle_count.map_or(t.na.to_owned(), |c| c.to_string());
        if b.cycle_count_maybe_unknown {
            cycles = format!("{cycles}  [{}]", t.cycles_zero_note);
        }
        rows.push((t.cycles, cycles));
        rows.push((t.capacity_now, lang.num(b.energy_full_wh, 2, "Wh")));
        rows.push((t.capacity_design, lang.num(b.energy_full_design_wh, 2, "Wh")));
        rows.push((t.health, lang.num(b.health_percent, 1, "%")));
        rows.push((t.charge, lang.num(b.charge_percent, 0, "%")));
        rows.push((t.state, lang.state(b.state).to_owned()));
        rows.push((t.power, lang.num(b.power_w, 1, "W")));
        rows.push((t.voltage, lang.num(b.voltage_v, 2, "V")));
        if b.temperature_c.is_some() {
            rows.push((t.temperature, lang.num(b.temperature_c, 1, "°C")));
        }
        if b.time_to_empty_s.is_some() {
            rows.push((t.time_left, lang.duration(b.time_to_empty_s)));
        }
        if b.time_to_full_s.is_some() {
            rows.push((t.time_to_full, lang.duration(b.time_to_full_s)));
        }

        let title = t.battery_n.replace("{n}", &b.index.to_string());
        println!("=== {title} ({os}) ===");
        let width = rows.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
        for (key, value) in rows {
            let label = capitalize_first(key);
            println!("{label:<width$} : {value}");
        }
        println!();
    }
    println!("{}", t.health_note);
    ExitCode::SUCCESS
}

fn capitalize_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}
