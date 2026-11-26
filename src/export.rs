//! Export history to CSV or JSON.

use crate::db::{Db, Session};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Json,
}

impl Format {
    pub fn parse(s: &str) -> Option<Format> {
        match s.to_ascii_lowercase().as_str() {
            "csv" => Some(Format::Csv),
            "json" => Some(Format::Json),
            _ => None,
        }
    }
}

fn iso(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.with_timezone(&chrono::Local).to_rfc3339())
        .unwrap_or_default()
}

fn opt<T: ToString>(v: Option<T>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

/// Quotes a CSV field when it needs it.
fn field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

#[derive(Serialize)]
struct SessionOut<'a> {
    #[serde(flatten)]
    session: &'a Session,
    duration_s: i64,
    energy_wh: Option<f64>,
    avg_power_w: Option<f64>,
}

/// Writes the last `days` of history into `dir`; returns the files written.
pub fn export(db: &Db, format: Format, dir: &Path, days: u32) -> Result<Vec<PathBuf>, String> {
    let since = crate::agent::now_ts() - i64::from(days) * 86_400;
    let err = |e: rusqlite::Error| e.to_string();
    let samples = db.samples_since(since).map_err(err)?;
    let sessions: Vec<Session> = db
        .sessions(100_000)
        .map_err(err)?
        .into_iter()
        .filter(|s| s.end_ts >= since)
        .collect();
    let apps = db.top_apps_since(since, 100).map_err(err)?;
    let health = db.health_history().map_err(err)?;

    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M");
    let write = |name: String, body: String| -> Result<PathBuf, String> {
        let path = dir.join(name);
        std::fs::write(&path, body).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    };

    match format {
        Format::Json => {
            let out = serde_json::json!({
                "exported_at": iso(crate::agent::now_ts()),
                "days": days,
                "samples": samples,
                "sessions": sessions.iter().map(|s| SessionOut {
                    session: s,
                    duration_s: s.duration_s(),
                    energy_wh: s.energy_wh(),
                    avg_power_w: s.avg_power_w(),
                }).collect::<Vec<_>>(),
                "top_apps": apps,
                "health": health,
            });
            let body = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
            Ok(vec![write(format!("batkit-{stamp}.json"), body)?])
        }
        Format::Csv => {
            let mut s = String::from("time,ts,power_w,charge_percent,energy_wh,state,on_ac,brightness_percent\n");
            for x in &samples {
                s += &format!(
                    "{},{},{},{},{},{},{},{}\n",
                    iso(x.ts), x.ts, opt(x.power_w), opt(x.charge), opt(x.energy_wh), x.state, x.on_ac, opt(x.brightness)
                );
            }
            let mut ss = String::from("start,end,type,duration_s,start_charge,end_charge,energy_wh,avg_power_w\n");
            for x in &sessions {
                ss += &format!(
                    "{},{},{},{},{},{},{},{}\n",
                    iso(x.start_ts),
                    iso(x.end_ts),
                    if x.kind == crate::db::SessionKind::Charge { "charge" } else { "discharge" },
                    x.duration_s(),
                    opt(x.start_charge),
                    opt(x.end_charge),
                    opt(x.energy_wh()),
                    opt(x.avg_power_w())
                );
            }
            let mut a = String::from("app,energy_wh\n");
            for x in &apps {
                a += &format!("{},{}\n", field(&x.name), x.energy_wh);
            }
            Ok(vec![
                write(format!("batkit-{stamp}-samples.csv"), s)?,
                write(format!("batkit-{stamp}-sessions.csv"), ss)?,
                write(format!("batkit-{stamp}-apps.csv"), a)?,
            ])
        }
    }
}

/// Where the window saves exports: Downloads, or home as a fallback.
pub fn default_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_csv_fields() {
        assert_eq!(field("firefox"), "firefox");
        assert_eq!(field("a, b"), "\"a, b\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
    }
}
