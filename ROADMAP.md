# Roadmap

_Last updated: 2026-11-26 (v1.0.0)_

**Goal:** turn the app from a one-shot battery reader into a lightweight background monitor. It should answer three questions:

1. **What is draining my battery right now?** Live power draw (W) and the top processes.
2. **What drained it in my last cycles?** Per discharge session: how long it lasted, average W, and the top consumers.
3. **How is the battery aging?** Capacity and health over weeks and months.

## Status

| Version | State |
|---|---|
| v0.1 Battery reader | Done |
| v0.2 Logger | Done |
| v0.3 History UI | Done |
| v0.4 What's draining | Done |
| v0.5 Always on | Done (tray: Linux and Windows; macOS pending) |
| v0.6 Insights | Done (detailed mode: Linux RAPL; macOS and Windows pending) |
| v1.0 Release | Done (signing ready, needs certificates) |

Linux is tested on real hardware. The Windows and macOS code paths are built by CI but
haven't been run on those systems yet.

## After 1.0

- Run and test on real Windows and macOS machines.
- Code-signing certificates (Apple Developer ID, a Windows code-signing certificate) so installers open without warnings.
- macOS tray icon (needs a main-thread run loop in the agent).
- Detailed mode on macOS (`powermetrics`) and Windows (Energy Estimation Engine).
- Sleep blockers on Windows (`powercfg /requests`, needs admin).
- Package repositories: Homebrew cask, winget, Flathub or AUR.

## Where we started (v0.1)

- Reads charge, health, cycles, capacity, power, voltage and time left on Linux, Windows and macOS.
- Native GUI (egui) with 3 languages, plus `--cli` and `--json`.
- CI builds for Linux, Windows and macOS (Intel and Apple Silicon).
- Nothing is stored: every run starts from zero.

## Architecture

```mermaid
flowchart LR
    subgraph Agent["Background agent (always on)"]
        S[Sampler<br/>every 5–10 s] --> A[Attribution<br/>W per process]
    end
    OS[(OS APIs<br/>battery + processes)] --> S
    A --> DB[(SQLite<br/>history)]
    DB --> GUI[GUI<br/>charts, sessions, top apps]
    DB --> CLI[CLI<br/>history, export]
    Agent -.-> Tray[Tray icon<br/>current W]
```

- **Agent**: a small headless process (`batkit --agent`) that starts at login and only samples and writes. Target: under 1% CPU and about 20 MB RAM.
- **GUI and CLI**: only read the database. Closing the window doesn't stop data collection.
- **One binary**: agent, GUI and CLI stay in the same executable, selected by flags.

## How per-process energy can be measured

No OS gives an exact "watts per app" number for free, so the app has to **estimate**. The plan has two layers:

**Layer 1 (all OSes, no admin): CPU-time share.** Every sample, read the battery discharge power (W) and each process's CPU time delta. Subtract an idle baseline (screen, Wi-Fi, etc.), then split the rest in proportion to CPU time. This is roughly what `powertop` does. It's simple and portable, but it ignores GPU, disk and network.

**Layer 2 (per OS, more accurate where available):**

| OS | Battery power | Per-process data | Needs admin? |
|---|---|---|---|
| Linux | `/sys/class/power_supply/BAT*/power_now` (or `current_now × voltage_now`) | `/proc/<pid>/stat` CPU time; RAPL (`/sys/class/powercap/intel-rapl`) for CPU package energy | RAPL: root on most distros |
| macOS | IOKit `AppleSmartBattery` (`InstantAmperage × Voltage`) | `proc_pid_rusage` (`rusage_info_v4+`, energy fields on recent macOS); `powermetrics` is more detailed | `powermetrics`: yes |
| Windows | `IOCTL_BATTERY_QUERY_STATUS` (rate in mW) | `GetProcessTimes`; the Energy Estimation Engine data in SRUM (`powercfg /srumutil`) | SRUM: yes |

Ship layer 1 first. Add layer 2 per OS behind a "detailed mode" that asks for permission. Always label numbers as **estimates** in the UI.

## Data model (SQLite)

| Table | Content | Granularity |
|---|---|---|
| `samples` | timestamp, power W, charge %, energy Wh, state, on AC | every 5–10 s |
| `process_samples` | timestamp, process name (+ exe path), CPU ms, estimated Wh | every sample, top N only |
| `sessions` | start, end, start/end %, Wh used, average W, unplugged or charging | one row per plug/unplug |
| `health` | date, full capacity Wh, design Wh, cycles | one row per day |

**Retention:** keep raw samples for 7 days, then roll them up to 1-minute averages for 90 days, and keep `sessions` and `health` forever.

**Size:** 10 s samples are about 8.6k rows a day, so a few MB a month.

Group processes by **app name**, not PID, so "Chrome" adds up all its helper processes.

## Milestones

### 1. Logger (`v0.2`)

- `--agent` mode: sample every N seconds and write to SQLite in the OS data directory.
- Detect sessions from plug and unplug events.
- `--history` CLI: last sessions with duration, Wh and average W.
- **Done when:** a full day of use produces a correct sessions list, and the agent stays under 1% CPU.

### 2. History UI (`v0.3`)

- Tabs: **Now** (current screen) · **History** · **Sessions**.
- Charts of W and charge % over time (egui_plot), with a 24 h / 7 d / 30 d range.
- A sessions list with duration, Wh, average W and how fast it drained (%/h).
- **Done when:** you can answer "how long did my battery last yesterday and why did it drop at 15:00?"

### 3. What's draining (`v0.4`)

- Layer 1 attribution: "Top apps now" with estimated W, updated live.
- Top consumers per session and for the last N cycles.
- Count the screen as its own row (backlight level from sysfs/IOKit/WMI), since it's often the biggest consumer.
- **Done when:** the top 5 apps look plausible compared with `powertop`, Activity Monitor and Windows Battery usage.

### 4. Always on (`v0.5`)

- Autostart: systemd user service (Linux), LaunchAgent (macOS), Task Scheduler or the Run key (Windows).
- Tray icon showing the current W, with a menu to open the window and pause.
- Settings: sample interval, retention, launch at login, language.
- **Done when:** after a reboot it collects data with no action from you.

### 5. Insights (`v0.6`)

- Health trend: full capacity and cycles over months, with a projection ("80% health in ~N months").
- Alerts: unusual drain ("Discharging at 25 W, 2× your average; top app: X"), and an app keeping the system awake.
- Export to CSV or JSON.
- Layer 2 "detailed mode" per OS.

### 6. Release (`v1.0`)

- Installers: `.deb`/AppImage, `.dmg` (signed and notarized), `.msi` (signed).
- Auto-update or a GitHub release check.
- Public website and README screenshots.

## Risks and open questions

- **Accuracy:** CPU share misses GPU, disk, radios and display. Show it as an estimate and compare against OS tools before trusting it.
- **Low-quality battery data:** some laptops update `power_now` only every 30–60 s, or report 0. The app needs smoothing and a `current × voltage` fallback.
- **Permissions:** RAPL, `powermetrics` and SRUM need admin. Is it worth a privileged helper, or should we stay unprivileged?
- **macOS sandbox and notarization:** reading other processes' rusage may need entitlements in a signed app. This has to be verified.
- **Windows "Battery usage" already exists:** the differentiators are cross-platform, history, W per app, and being open source.
- **Overhead:** reading every process every few seconds costs CPU. Sample at most the top N and back off on battery.
- **Open:** should desktops (no battery) be supported with RAPL only, as a "power monitor"?

## Name

The project is called **batkit** (CLI: `batkit`): a battery toolkit that reads, records and explains your battery's power use.
