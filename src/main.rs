// On Windows (release builds), don't open a console window next to the GUI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agent;
mod autostart;
mod battery;
mod cli;
mod config;
mod db;
mod export;
mod gui;
mod i18n;
mod insights;
mod tray;
mod updates;
mod usage;

use i18n::Lang;
use std::process::ExitCode;

const HELP: &str = "\
batkit - battery health, cycles and charge (Linux, Windows, macOS)

Usage:
    batkit                  open the window
    batkit --cli            plain-text output in the terminal
    batkit --json           JSON output
    batkit --agent          record history in the background (keep it running)
    batkit --stop           stop the background recorder
    batkit --autostart on   start recording at login (off to disable, no value to check)
    batkit --history [N]    last N charge/discharge sessions (default 20)
    batkit --export csv     export history (also json; --out DIR, --days N, default 30)
    batkit --tab <name>     open the window on a tab: now, history, sessions, insights, settings
    batkit --lang <code>    language: en-US, pt-BR or es-ES (default: OS language)
    batkit --check-update   check GitHub for a newer release
    batkit --version        print the version
    batkit --help           this help";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);

    // --lang pt-BR  or  --lang=pt-BR
    let lang_arg = args.iter().enumerate().find_map(|(i, a)| {
        a.strip_prefix("--lang=")
            .map(str::to_owned)
            .or_else(|| (a == "--lang").then(|| args.get(i + 1).cloned()).flatten())
    });
    let lang = lang_arg
        .as_deref()
        .and_then(Lang::from_code)
        .or(config::Config::load().lang);

    if has("--version") || has("-V") {
        attach_console();
        println!("batkit {}", updates::VERSION);
        return ExitCode::SUCCESS;
    }
    if has("--check-update") {
        attach_console();
        return match updates::check() {
            Ok(updates::Check::Available(r)) => {
                println!("batkit {} is available: {}", r.version, r.url);
                ExitCode::SUCCESS
            }
            Ok(updates::Check::UpToDate) => {
                println!("batkit {} is up to date.", updates::VERSION);
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    if has("--help") || has("-h") {
        attach_console();
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if let Some(i) = args.iter().position(|a| a == "--autostart") {
        attach_console();
        let on = match args.get(i + 1).map(String::as_str) {
            Some("on") => true,
            Some("off") => false,
            _ => {
                println!("{}", autostart::is_enabled());
                return ExitCode::SUCCESS;
            }
        };
        return match autostart::set(on) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(i) = args.iter().position(|a| a == "--export") {
        attach_console();
        let Some(format) = args.get(i + 1).and_then(|f| export::Format::parse(f)) else {
            eprintln!("--export csv|json [--out DIR] [--days N]");
            return ExitCode::FAILURE;
        };
        let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|j| args.get(j + 1));
        let dir = value("--out").map_or_else(|| std::path::PathBuf::from("."), std::path::PathBuf::from);
        let days = value("--days").and_then(|d| d.parse().ok()).unwrap_or(30);
        let result = db::Db::open()
            .map_err(|e| e.to_string())
            .and_then(|db| export::export(&db, format, &dir, days));
        return match result {
            Ok(files) => {
                for f in files {
                    println!("{}", f.display());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    if has("--stop") {
        attach_console();
        if agent::is_running() {
            if let Err(e) = agent::request_stop() {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
            // the agent checks for the stop request every second
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if !agent::is_running() {
                    break;
                }
            }
        }
        return ExitCode::SUCCESS;
    }
    if has("--agent") {
        attach_console();
        return agent::run();
    }
    if let Some(i) = args.iter().position(|a| a == "--history") {
        attach_console();
        let limit = args.get(i + 1).and_then(|n| n.parse().ok()).unwrap_or(20);
        return cli::history(limit, lang.unwrap_or_else(Lang::detect));
    }
    if has("--json") || has("--cli") {
        attach_console();
        return cli::run(has("--json"), lang.unwrap_or_else(Lang::detect));
    }

    let tab = args
        .iter()
        .position(|a| a == "--tab")
        .and_then(|i| args.get(i + 1))
        .map(String::as_str);
    match gui::run(lang, tab) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            attach_console();
            let t = lang.unwrap_or_else(Lang::detect).t();
            eprintln!("{}: {e}", t.window_error);
            eprintln!("{}", t.window_error_hint);
            ExitCode::FAILURE
        }
    }
}

/// On Windows the executable is a "GUI" app; to print to the terminal that
/// launched it, we have to attach to the parent process's console.
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}
