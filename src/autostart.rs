//! "Start recording when I log in": registers `batkit --agent` with the OS
//! (XDG autostart on Linux, a LaunchAgent on macOS, the Run key on Windows).

use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};

fn entry() -> Result<AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let path = exe.to_str().ok_or("executable path is not valid UTF-8")?;
    AutoLaunchBuilder::new()
        .set_app_name("batkit")
        .set_app_path(path)
        .set_args(&["--agent"])
        .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
        .build()
        .map_err(|e| e.to_string())
}

pub fn is_enabled() -> bool {
    entry().and_then(|e| e.is_enabled().map_err(|e| e.to_string())).unwrap_or(false)
}

pub fn set(enabled: bool) -> Result<(), String> {
    let e = entry()?;
    let r = if enabled { e.enable() } else { e.disable() };
    r.map_err(|e| e.to_string())
}
