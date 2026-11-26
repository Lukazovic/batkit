# batkit

A Rust app that shows your battery's **cycle count, health, charge, power, voltage and time left**
on **Linux, Windows and macOS**. It is a single executable with a native GUI
([egui](https://github.com/emilk/egui)), plus plain-text and JSON modes.

The window has three tabs: **Now** (live battery status), **History** (power and charge
charts for 24 h, 7 or 30 days) and **Sessions** (every charge/discharge with Wh, average W
and %/h). History is collected by a small background agent that the window can start for you.

**What's draining your battery?** batkit estimates the power used by each app: the
battery's discharge power, minus an idle baseline (display, Wi-Fi, idle chips, measured
from your own history), split between apps by CPU time. It's an estimate, not a
measurement: GPU, disk and radio use aren't seen per app. You get the live list on the
**Now** tab, the top consumers of each session, of your last 5 sessions on battery, and
of any period on the **History** tab.

**Always on.** In **Settings** you can start recording at login, pause or stop it, choose
how often to sample and how long to keep history. While recording, the agent shows a tray
icon with the current watts and charge (Linux and Windows; on GNOME it needs the
*AppIndicator and KStatusNotifierItem Support* extension, which Ubuntu ships by default).

**Insights.** The **Insights** tab shows battery health over time and projects when it
will reach 80 %. It lists apps that are keeping the computer awake (Linux and macOS) and
lets you export everything to CSV or JSON. While recording, batkit sends a desktop
notification when the battery drains more than twice as fast as usual for 2 minutes,
or when an app blocks sleep for 30 minutes on battery.

**Detailed mode (Linux).** When batkit can read the CPU's measured power (Intel/AMD
RAPL), apps share that real number instead of an estimate. The counter is readable only
by root by default. To allow it until the next reboot:

```sh
sudo chmod o+r /sys/class/powercap/intel-rapl:0/energy_uj
```

To make it permanent, add a udev rule, for example in
`/etc/udev/rules.d/99-batkit-rapl.rules`:

```
SUBSYSTEM=="powercap", ACTION=="add", RUN+="/bin/chmod o+r /sys/class/powercap/intel-rapl:0/energy_uj"
```

The interface is available in **English (US)**, **Português (Brasil)** and **Español (España)**,
in a dark or light theme that follows your system (or pick one in **Settings**). Switch tabs
with Ctrl+1…5 (⌘1…5 on macOS); screen readers can read the charge and health meters.
It starts in your OS language, and you can switch it from the picker in the top-right corner (the choice is remembered).

## Usage

```sh
batkit                   # open the window
batkit --cli             # plain text in the terminal
batkit --json            # JSON (for scripts)
batkit --lang pt-BR      # force a language: en-US, pt-BR or es-ES
batkit --agent           # record history in the background (keep it running)
batkit --history 10      # last 10 charge/discharge sessions
batkit --autostart on    # start recording at login (off to disable)
batkit --export csv      # export the last 30 days (also json; --out DIR, --days N)
batkit --tab history     # open the window on a tab: now, history, sessions, insights, settings
```

History is stored in a SQLite database in your user data folder
(`~/.local/share/batkit` on Linux, `~/Library/Application Support/batkit` on macOS,
`%LOCALAPPDATA%\batkit` on Windows).

## Build

You need a Rust toolchain ([rustup](https://rustup.rs), asdf, etc.).

```sh
cargo run --release            # run it
cargo build --release          # binary at target/release/batkit
```

Cross-compiling every target from a single machine needs extra setup:

| From → To | How |
|---|---|
| Linux → Linux | `cargo build --release` |
| Linux → Windows | `cargo install cargo-xwin && rustup target add x86_64-pc-windows-msvc && cargo xwin build --release --target x86_64-pc-windows-msvc` |
| any → macOS | needs a Mac (or the CI below) |
| **any → all** | **GitHub Actions**: `.github/workflows/build.yml` builds Linux, Windows and macOS (Intel and Apple Silicon) when you push a `v*` tag or run the workflow manually |

### Native packages (optional)

```sh
cargo install cargo-bundle
cargo bundle --release     # .app on macOS, .deb on Linux
```

## Where the data comes from

- **Linux**: `/sys/class/power_supply/BAT*`
- **macOS**: IOKit (`AppleSmartBattery`), corrected with `AppleRawMaxCapacity` on Apple Silicon Macs
- **Windows**: `IOCTL_BATTERY_QUERY_INFORMATION`

Estimated health = current full capacity ÷ design capacity. Fields the driver doesn't report show as "n/a".
