# Changelog

## [1.0.0] - 2026-11-26

First public release.

### Battery
- Charge, health (current ÷ design capacity), cycle count, power, voltage, temperature and time left on Linux, Windows and macOS.
- Window with Now, History, Sessions, Insights and Settings tabs, plus `--cli` and `--json` modes.

### History
- Background recorder (`batkit --agent`) that samples every 10 s into a local SQLite database.
- Charge and discharge sessions with duration, Wh, average power and %/h.
- Power and charge charts for 24 hours, 7 days and 30 days.

### What's draining
- Estimated power per app, from CPU time and an idle baseline measured from your own history.
- Top consumers live, per session, over your last 5 sessions on battery and per period.
- Detailed mode on Linux using measured CPU power (RAPL) when it's readable.

### Always on
- Start recording at login, a tray icon with the current watts (Linux and Windows), pause and stop.

### Insights
- Battery health trend with a projection of when it reaches 80 %.
- Apps keeping the computer awake (Linux and macOS).
- Notifications for unusual drain and for apps blocking sleep on battery.
- Export to CSV or JSON.

### Interface
- English (US), Português (Brasil) and Español (España).
- Dark and light themes that follow the system, keyboard shortcuts (Ctrl+1…5) and screen reader labels.
- Daily update check against GitHub releases (can be turned off).

### Packages
- `.deb`, AppImage and `.tar.gz` for Linux, a universal `.dmg` for macOS, and an installer and `.zip` for Windows.
