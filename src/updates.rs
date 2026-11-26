//! Update check: asks GitHub for the latest release, at most once a day.
//! Only the request itself is sent (no data about the user or the battery).

use serde::{Deserialize, Serialize};
use std::sync::mpsc;
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "Lukazovic/batkit";
pub const RELEASES_URL: &str = "https://github.com/Lukazovic/batkit/releases";
const CHECK_EVERY_S: i64 = 24 * 3600;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    UpToDate,
    Available(Release),
}

/// "v1.2.3" or "1.2.3-beta" → (1, 2, 3).
fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse(candidate), parse(current)), (Some(a), Some(b)) if a > b)
}

/// Blocking request to the GitHub API (10 s timeout).
pub fn check() -> Result<Check, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut resp = agent
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("User-Agent", concat!("batkit/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    match resp.status().as_u16() {
        200 => {}
        404 => return Ok(Check::UpToDate), // no release published yet
        s => return Err(format!("HTTP {s}")),
    }
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let tag = json["tag_name"].as_str().ok_or("release without a tag")?;
    let url = json["html_url"].as_str().unwrap_or(RELEASES_URL);
    Ok(if is_newer(tag, VERSION) {
        Check::Available(Release {
            version: tag.trim_start_matches('v').to_owned(),
            url: url.to_owned(),
        })
    } else {
        Check::UpToDate
    })
}

/// Remembers when the last check happened, so the window checks once a day.
#[derive(Default, Serialize, Deserialize)]
struct Stamp {
    last_ts: i64,
}

fn stamp_path() -> std::path::PathBuf {
    crate::config::data_dir().join("update-check.json")
}

pub fn due() -> bool {
    let last = std::fs::read_to_string(stamp_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Stamp>(&s).ok())
        .map_or(0, |s| s.last_ts);
    crate::agent::now_ts() - last >= CHECK_EVERY_S
}

fn record_check() {
    let _ = std::fs::create_dir_all(crate::config::data_dir());
    let stamp = Stamp { last_ts: crate::agent::now_ts() };
    if let Ok(s) = serde_json::to_string(&stamp) {
        let _ = std::fs::write(stamp_path(), s);
    }
}

/// A check running in the background, polled by the window every frame.
#[derive(Default)]
pub struct UpdateState {
    rx: Option<mpsc::Receiver<Result<Check, String>>>,
    pub result: Option<Result<Check, String>>,
}

impl UpdateState {
    pub fn start(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(check());
        });
        self.rx = Some(rx);
    }

    pub fn checking(&self) -> bool {
        self.rx.is_some()
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        if let Ok(r) = rx.try_recv() {
            if r.is_ok() {
                record_check();
            }
            self.result = Some(r);
            self.rx = None;
        }
    }

    pub fn available(&self) -> Option<&Release> {
        match &self.result {
            Some(Ok(Check::Available(r))) => Some(r),
            _ => None,
        }
    }
}

/// Opens a URL or folder with the system's default app.
pub fn open_external(target: impl AsRef<std::ffi::OsStr>) {
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(not(any(target_os = "macos", windows)))]
    let cmd = "xdg-open";
    let _ = std::process::Command::new(cmd).arg(target).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(is_newer("v1.10.0", "1.9.0"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("1.0.0-beta", "1.0.0"));
        assert!(!is_newer("garbage", "1.0.0"));
    }
}
