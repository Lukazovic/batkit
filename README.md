<p align="center">
  <img src="assets/icon-128.png" width="96" alt="batkit icon">
</p>

<h1 align="center">batkit</h1>

<p align="center"><b>See what drains your battery.</b><br>
Battery health, cycles, history and power per app on Linux, Windows and macOS.</p>

<p align="center">
  <img src="docs/screenshots/history.png" width="45%" alt="History tab: power chart and top consumers">
  <img src="docs/screenshots/sessions.png" width="45%" alt="Sessions tab: top consumers over the last sessions">
</p>

<p align="center"><sub>Screenshots use sample data.</sub></p>

## Features

- **Now**: charge, health (current ÷ design capacity), cycles, power, voltage and time left, plus the apps using power right now.
- **History**: power and charge charts for 24 hours, 7 days or 30 days, with time on battery, energy used, average and peak power.
- **Sessions**: every charge and discharge with duration, Wh, average watts and %/h, and the top consumers of each one and of your last 5 sessions on battery.
- **Insights**: health trend and when it will reach 80 %, apps keeping the computer awake, alerts for unusual drain, and export to CSV or JSON.
- **Always on**: a small background recorder that can start at login, with a tray icon showing the current watts.
- English (US), Português (Brasil) and Español (España); dark and light themes that follow your system; keyboard shortcuts (Ctrl+1…5) and screen reader labels.
- A single native executable with no runtime to install. Everything stays on your computer.

<p align="center">
  <img src="docs/screenshots/now.png" width="30%" alt="Now tab">
  <img src="docs/screenshots/insights.png" width="30%" alt="Insights tab">
  <img src="docs/screenshots/history-light.png" width="30%" alt="History tab in the light theme">
</p>

## Install

Download the latest version from the [Releases page](https://github.com/Lukazovic/batkit/releases/latest).

| System | File | Notes |
|---|---|---|
| Ubuntu, Debian | `batkit_<version>-1_amd64.deb` | `sudo apt install ./batkit_*.deb` |
| Any Linux | `batkit-<version>-x86_64.AppImage` | `chmod +x` and run it |
| Any Linux | `batkit-<version>-linux-x86_64.tar.gz` | Just the binary, icon and desktop file |
| macOS (Apple Silicon and Intel) | `batkit-<version>-macos-universal.dmg` | Drag batkit to Applications |
| Windows 10/11 | `batkit-<version>-windows-setup.exe` | Installs for your user, no admin needed |
| Windows 10/11 | `batkit-<version>-windows-x86_64.zip` | Portable |

**Step-by-step guide for each system:
[lukazovic.github.io/batkit/install.html](https://lukazovic.github.io/batkit/install.html).**

batkit isn't code-signed yet, so Windows and macOS warn you the first time you open it:

- **Windows**: on "Windows protected your PC", click **More info** → **Run anyway**.
- **macOS 15 Sequoia and newer**: open batkit once, close the warning, then go to
  **System Settings → Privacy & Security** and click **Open Anyway**.
- **macOS 14 and older**: right-click batkit in Applications, choose **Open** and confirm.
- **macOS says the app "is damaged"**: run `xattr -dr com.apple.quarantine /Applications/batkit.app` in Terminal.

Each release also includes `SHA256SUMS.txt` so you can verify the files.

## Usage

Open batkit from your app menu, or run it from a terminal:

```sh
batkit                   # open the window
batkit --cli             # plain text in the terminal
batkit --json            # JSON (for scripts)
batkit --agent           # record history in the background (keep it running)
batkit --stop            # stop the background recorder
batkit --autostart on    # start recording at login (off to disable)
batkit --history 10      # last 10 charge/discharge sessions
batkit --export csv      # export the last 30 days (also json; --out DIR, --days N)
batkit --tab history     # open the window on a tab: now, history, sessions, insights, settings
batkit --lang pt-BR      # force a language: en-US, pt-BR or es-ES
batkit --check-update    # check GitHub for a newer release
```

History only exists while the recorder is running. The window can start it for you
(**Start recording**), and **Settings** can make it start at login.

## How the per-app numbers work

No operating system reports exact watts per app, so batkit **estimates** them. It takes the
battery's discharge power and subtracts an idle baseline. The baseline (display, Wi-Fi, idle
chips) is measured from your own history. The rest is split between apps by their CPU time.
GPU, disk and radio use aren't seen per app.

**Detailed mode (Linux).** When batkit can read the CPU's measured power (Intel/AMD RAPL),
apps share that real number instead. The counter is readable only by root by default. To allow it
until the next reboot:

```sh
sudo chmod o+r /sys/class/powercap/intel-rapl:0/energy_uj
```

To make it permanent, add a udev rule, for example in `/etc/udev/rules.d/99-batkit-rapl.rules`:

```
SUBSYSTEM=="powercap", ACTION=="add", RUN+="/bin/chmod o+r /sys/class/powercap/intel-rapl:0/energy_uj"
```

**Tray icon on GNOME.** It needs the *AppIndicator and KStatusNotifierItem Support* extension,
which Ubuntu ships by default. macOS has no tray icon yet.

## Privacy

batkit doesn't collect or send your data. History is a SQLite database on your computer:

- Linux: `~/.local/share/batkit`
- macOS: `~/Library/Application Support/batkit`
- Windows: `%LOCALAPPDATA%\batkit`

The only network request is the daily update check, which asks GitHub for the latest release.
You can turn it off in **Settings**.

## Where the data comes from

- **Linux**: `/sys/class/power_supply/BAT*`, `/proc` for CPU time, RAPL for detailed mode, `systemd-inhibit` for sleep blockers.
- **macOS**: IOKit (`AppleSmartBattery`), corrected with `AppleRawMaxCapacity` on Apple Silicon, and `pmset` for sleep blockers.
- **Windows**: `IOCTL_BATTERY_QUERY_INFORMATION`.

## Build from source

You need a Rust toolchain ([rustup](https://rustup.rs), asdf, etc.).

```sh
cargo run --release            # run it
cargo test                     # run the tests
cargo build --release          # binary at target/release/batkit
cargo install cargo-deb && cargo deb   # Debian package in target/debian/
```

Set `BATKIT_DATA_DIR` to use a different data folder, for example to test without touching
your real history.

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when a `v*` tag is pushed.
That workflow also explains the optional code-signing secrets for macOS and Windows.
See [ROADMAP.md](ROADMAP.md) for what's next and [CHANGELOG.md](CHANGELOG.md) for what changed.

## License

[MIT](LICENSE) © 2026 Lucas Vieira
