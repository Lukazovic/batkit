//! System tray icon for the agent: current watts and charge, plus a small menu.
//!
//! Linux uses StatusNotifierItem over D-Bus (KDE, and GNOME with the AppIndicator
//! extension that Ubuntu ships). Windows uses the notification area. macOS needs the
//! main-thread run loop, which the headless agent doesn't have, so it has no tray yet.

use crate::i18n::Lang;
use std::sync::mpsc;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrayState {
    pub power_w: Option<f64>,
    pub charge: Option<f64>,
    pub charging: bool,
    pub paused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCmd {
    Open,
    TogglePause,
    Quit,
}

pub struct TrayHandle {
    rx: mpsc::Receiver<TrayCmd>,
    #[cfg(target_os = "linux")]
    handle: ksni::blocking::Handle<linux::KTray>,
    #[cfg(windows)]
    state_tx: mpsc::Sender<TrayState>,
}

impl TrayHandle {
    pub fn update(&self, state: TrayState) {
        #[cfg(target_os = "linux")]
        self.handle.update(|t| t.state = state);
        #[cfg(windows)]
        let _ = self.state_tx.send(state);
        #[cfg(not(any(target_os = "linux", windows)))]
        let _ = state;
    }

    pub fn commands(&self) -> Vec<TrayCmd> {
        self.rx.try_iter().collect()
    }
}

/// One-line status, e.g. "12.3 W · 80 %".
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
fn status_line(s: &TrayState, lang: Lang) -> String {
    let t = lang.t();
    if s.paused {
        return t.recording_paused.to_owned();
    }
    let charge = lang.num(s.charge.map(|c| c as f32), 0, "%");
    match s.power_w {
        Some(w) => format!("{} · {charge}", lang.num(Some(w as f32), 1, "W")),
        None => charge,
    }
}

/// `None` when the platform has no tray or it couldn't be created.
pub fn start(lang: Lang) -> Option<TrayHandle> {
    // Typed explicitly: on systems without a tray the channel is never used.
    let (tx, rx) = mpsc::channel::<TrayCmd>();
    #[cfg(target_os = "linux")]
    {
        use ksni::blocking::TrayMethods;
        let tray = linux::KTray {
            state: TrayState::default(),
            lang,
            tx,
        };
        let handle = tray.spawn().ok()?;
        Some(TrayHandle { rx, handle })
    }
    #[cfg(windows)]
    {
        let state_tx = windows::spawn(lang, tx)?;
        Some(TrayHandle { rx, state_tx })
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (lang, tx, rx);
        None
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use ksni::menu::StandardItem;

    pub struct KTray {
        pub state: TrayState,
        pub lang: Lang,
        pub tx: mpsc::Sender<TrayCmd>,
    }

    fn item(label: &str, cmd: TrayCmd) -> ksni::MenuItem<KTray> {
        StandardItem {
            label: label.to_owned(),
            activate: Box::new(move |t: &mut KTray| {
                let _ = t.tx.send(cmd);
            }),
            ..Default::default()
        }
        .into()
    }

    impl ksni::Tray for KTray {
        fn id(&self) -> String {
            "batkit".into()
        }

        fn title(&self) -> String {
            format!("batkit · {}", status_line(&self.state, self.lang))
        }

        /// Freedesktop battery icons: "battery-level-80-charging-symbolic".
        fn icon_name(&self) -> String {
            let level = self.state.charge.map_or(50, |c| ((c / 10.0).round() as i64 * 10).clamp(0, 100));
            let charging = if self.state.charging { "-charging" } else { "" };
            format!("battery-level-{level}{charging}-symbolic")
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: "batkit".into(),
                description: status_line(&self.state, self.lang),
                ..Default::default()
            }
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            let _ = self.tx.send(TrayCmd::Open);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            let t = self.lang.t();
            vec![
                StandardItem {
                    label: status_line(&self.state, self.lang),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                item(t.tray_open, TrayCmd::Open),
                item(
                    if self.state.paused { t.tray_resume } else { t.tray_pause },
                    TrayCmd::TogglePause,
                ),
                item(t.tray_quit, TrayCmd::Quit),
            ]
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    /// A 32×32 battery drawn in code, so no image file is needed.
    fn icon() -> Option<Icon> {
        let (w, h) = (32u32, 32u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let body = (3..27).contains(&x) && (8..24).contains(&y);
                let tip = (27..30).contains(&x) && (12..20).contains(&y);
                let inner = (6..24).contains(&x) && (11..21).contains(&y);
                let px = if inner {
                    [0x4a, 0xde, 0x80, 0xff]
                } else if body || tip {
                    [0xe6, 0xe8, 0xee, 0xff]
                } else {
                    [0, 0, 0, 0]
                };
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&px);
            }
        }
        Icon::from_rgba(rgba, w, h).ok()
    }

    /// Runs the tray on its own thread with a Win32 message loop.
    pub fn spawn(lang: Lang, tx: mpsc::Sender<TrayCmd>) -> Option<mpsc::Sender<TrayState>> {
        let (state_tx, state_rx) = mpsc::channel::<TrayState>();
        let (ready_tx, ready_rx) = mpsc::channel::<bool>();
        std::thread::spawn(move || {
            let t = lang.t();
            let menu = Menu::new();
            let status = MenuItem::new(t.recording_on, false, None);
            let open = MenuItem::new(t.tray_open, true, None);
            let pause = MenuItem::new(t.tray_pause, true, None);
            let quit = MenuItem::new(t.tray_quit, true, None);
            let ok = menu.append(&status).is_ok()
                && menu.append(&PredefinedMenuItem::separator()).is_ok()
                && menu.append(&open).is_ok()
                && menu.append(&pause).is_ok()
                && menu.append(&quit).is_ok();
            let tray = icon().filter(|_| ok).and_then(|i| {
                TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("batkit")
                    .with_icon(i)
                    .build()
                    .ok()
            });
            let _ = ready_tx.send(tray.is_some());
            let Some(tray) = tray else { return };

            loop {
                pump_messages();
                while let Ok(ev) = MenuEvent::receiver().try_recv() {
                    let cmd = if ev.id == *open.id() {
                        Some(TrayCmd::Open)
                    } else if ev.id == *pause.id() {
                        Some(TrayCmd::TogglePause)
                    } else if ev.id == *quit.id() {
                        Some(TrayCmd::Quit)
                    } else {
                        None
                    };
                    if let Some(c) = cmd {
                        let _ = tx.send(c);
                    }
                }
                if let Some(s) = state_rx.try_iter().last() {
                    let line = status_line(&s, lang);
                    let _ = tray.set_tooltip(Some(format!("batkit · {line}")));
                    status.set_text(line);
                    pause.set_text(if s.paused { t.tray_resume } else { t.tray_pause });
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        });
        ready_rx.recv().ok().filter(|ok| *ok).map(|_| state_tx)
    }

    fn pump_messages() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE};
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
