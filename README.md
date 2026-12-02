<p align="right"><a href="README.tr.md">Türkçe</a> · <b>English</b></p>

<p align="center">
  <img src="docs/gorseller/logo.svg" width="112" height="112" alt="Kadran logo">
</p>

<h1 align="center">Kadran</h1>

<p align="center"><b>Every AI limit on one dial.</b></p>

<p align="center">
  A small Windows tray app that shows how much of your Claude Code, Codex, Antigravity, DeepSeek and OpenCode limits is left, how fast you are using it, and when it resets.
</p>

<p align="center">
  <a href="https://github.com/yigityildiz0/kadran/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/yigityildiz0/kadran?color=c43d2f&label=release"></a>
  <a href="#license"><img alt="License" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-454c5a"></a>
  <a href="https://github.com/yigityildiz0/kadran/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/yigityildiz0/kadran/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="Windows 10 and 11, x64, ARM64, x86" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20%C2%B7%20x64%20%7C%20ARM64%20%7C%20x86-1c66b4">
</p>

<p align="center">
  <a href="https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-setup.exe"><b>Download for x64</b></a> ·
  <a href="https://yigityildiz0.github.io/kadran/demo/">Try the live demo</a> ·
  <a href="https://yigityildiz0.github.io/kadran/">Website</a> ·
  <a href="AGENT-INSTALL.md">Let your AI install it</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/gorseller/acilir-koyu-en.png">
    <img src="docs/gorseller/acilir-acik-en.png" width="300" alt="Kadran popup showing Claude session and weekly limits with pace and cost">
  </picture>
  &nbsp;
  <img src="docs/gorseller/acilir-ultra-en.png" width="300" alt="Kadran on an Ultra plan: only the weekly window is shown, no 5-hour window">
</p>

<p align="center"><sub>Screenshots use the built-in demo data, not a real account.</sub></p>

---

## Download

Not sure which file you need? Open **Settings > System > About** and read *System type*, or run this in PowerShell:

```powershell
[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
```

| Your PC | Installer (recommended) | Portable zip |
|---|---|---|
| **x64** (most PCs and laptops) | [Kadran-x64-setup.exe](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-setup.exe) | [Kadran-x64-portable.zip](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-portable.zip) |
| **ARM64** (Snapdragon X, Surface with Snapdragon) | [Kadran-arm64-setup.exe](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-arm64-setup.exe) | [Kadran-arm64-portable.zip](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-arm64-portable.zip) |
| **x86** (32-bit Windows 10) | [Kadran-x86-setup.exe](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x86-setup.exe) | [Kadran-x86-portable.zip](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x86-portable.zip) |

Checksums: [SHA256SUMS.txt](https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt). Scoop: `scoop bucket add kadran https://github.com/yigityildiz0/kadran`, then `scoop install kadran/kadran`. winget: planned, not published yet.

The installer is per user (no administrator rights), supports silent install with `/S`, and downloads Microsoft's WebView2 only if your PC lacks it.

**The app is not code-signed yet**, so Windows SmartScreen may say "Windows protected your PC". Click **More info**, then **Run anyway**. Check the SHA-256 first if you like; the full walkthrough is in [docs/INSTALL.md](docs/INSTALL.md).

<p align="center">
  <img src="docs/gorseller/hangi-dosya-en.svg" width="760" alt="Which file fits my PC: x64, ARM64 or x86">
</p>

## Why Kadran?

You may pay for several AI tools, each with its own limits and its own way of showing them. Kadran puts them on one dial, reads them locally, and tells you not only how much is left but whether your pace will last until the reset.

It is a Windows-first take on the idea behind [CodexBar](https://github.com/steipete/CodexBar), the excellent macOS menu bar app. CodexBar covers many more providers and, for some of them, can read browser cookies or OAuth files. Kadran makes the opposite trade: fewer sources, no secrets read, a tiny footprint. Pick the one that matches your platform and your comfort level.

| | CodexBar | Cetvel 0.2 (Kadran's previous name) | **Kadran 0.3** |
|---|---|---|---|
| Platform | macOS | Windows | **Windows** (x64, ARM64, x86) |
| Written in | Swift | Rust | **Rust** |
| Providers | Very many | Claude, Codex and a few more | Claude Code, Codex, Antigravity, DeepSeek, OpenCode, any OpenAI-compatible `/quota` endpoint |
| Reads tokens or cookies | Some sources do | No | **No, by design** |
| Plan-aware windows | Data-driven | Showed a ghost 5-hour window on Ultra | **Detects the plan, hides windows that do not exist** |
| Pace and risk | Yes | Forecast only | **Yes** |
| Cost view | Yes | No | **Yes, labelled "API equivalent"** |
| Idle footprint | Not measured here | 0.38% of one core, 11 MB | **0.02% to 0.9% of one core, 3.8 to 11.4 MB** |

## Features

- **Smart plan detection.** Kadran works out your plan (Claude Free, Pro, Max, Ultra; Codex Free, Go, Plus, Pro and others) and shows only the windows that exist. On Ultra there is no 5-hour limit, so none is shown. On Plus or Max there is, so it is.
- **Pace and risk.** Each window says whether you are *in reserve*, *on pace* or *ahead*, whether your quota lasts until the reset and, if not, when it will run out and how likely that is.

  <img src="docs/gorseller/tempo-en.svg" width="640" alt="Pace line: in reserve, on pace, ahead">
- **Every platform in one place.** Claude Code, Codex, Antigravity (`agy`), DeepSeek balance, and local usage counters for OpenCode and DeepSeek Harness. Sub-limits such as per-model weekly caps get their own bars.
- **Cost as "API equivalent".** Token counts and a dollar estimate from your local Claude and Codex logs. On a subscription this is not a bill: it shows what the same usage would cost at API prices. Only numeric `usage` fields are read, never message text.
- **Dynamic tray icon and live menu.** The icon redraws itself from your tightest limit, and the tray menu lists live numbers.
- **Four visual styles, six accent colors, a high-contrast mode.** Dial, bars, minimal and tiles, in light, dark, system and contrast themes.
- **11 languages:** English, Türkçe, Deutsch, Français, Español, Português (Brasil), Русский, 日本語, 한국어, 简体中文, 繁體中文.
- **Keyboard and screen reader friendly.** Tabs, switches and menus have proper roles, and forced colors and reduced motion are honored. Text is never clipped: layouts reflow instead (2,992 layout combinations pass the overflow test, 0 failures).
- **For your agents.** A built-in MCP server (`kadran mcp`) and a Claude Code `statusLine` bridge. An agent can ask "which pool still has room?" before it starts a long job.
- **Smart notifications.** Threshold alerts, early-exhaustion forecasts, a heads-up before unused quota expires, and quiet hours.

<p align="center">
  <img src="docs/gorseller/pencere-simdi-en.png" width="860" alt="Kadran main window with all pools">
</p>

## How it works

<p align="center">
  <img src="docs/gorseller/nasil-calisir-en.svg" width="860" alt="Platforms feed the Kadran service, which feeds the tray icon, the window, the MCP server and local files">
</p>

A small background service reads each platform through its own official local interface, keeps a short history in a local database, predicts when each window will end, and publishes one snapshot file. The tray icon, the window and the MCP server all read that same snapshot, so they never disagree.

## The good and the bad

**Good**

- Read only. No OAuth tokens, no cookies, no browser profiles. No model requests, so Kadran never spends your quota to measure it.
- Everything stays on your PC. No account, no telemetry.
- Light. Measured on one machine, the service idles at 0.020 to 0.025% of one CPU core and 3.8 MB of private memory with the agent and cost scanners off. With default settings, on a machine running many Claude agents, it measured 0.9% and 11.4 MB. The desktop host in the background measured 3.4 MB (about 1.2 MB working set after 10 seconds). The first cost indexing of 8 GB of logs took about 9.5 minutes at low priority.
- Honest about uncertainty. Forecasts are labelled, costs are labelled "API equivalent", and a pool that could not be read says so instead of showing old numbers as fresh.

**Bad (better to hear it from us)**

- **Not code-signed.** SmartScreen warns you on the first run. We publish SHA-256 checksums so you can verify the file.
- **Windows only.** There is no macOS or Linux build.
- **ARM64 and x86 are built in CI but have had little testing on real devices.** x64 is the well-trodden path. If something breaks on ARM64 or x86, please open an issue.
- **The numbers above come from a single machine.** Yours will differ.
- **Forecasts are experimental.** On long windows (days, weeks) the predictor has been checked against only a couple of closed periods of real history, and it has not yet passed our own reliability gate. Treat "runs out in about 2 days" as a hint, not a promise.
- **Fewer providers than CodexBar.** Anything that would need a token or a cookie is out of scope on purpose.
- **Antigravity reading is opt-in**, because running `agy usage` may carry third-party policy risk. Kadran asks first.

## Privacy

- Kadran **does not read OAuth tokens, cookies or browser profiles**, and never opens Claude Code's credentials file.
- It **sends no model requests**. Only read-only quota and balance interfaces are queried.
- API keys you choose to enter live in Windows Credential Manager and in memory, and are masked wherever they could be displayed.
- Cost scanning reads numeric token counters only. Prompts and replies are never read, and the scan can be switched off in Settings.
- Data stays under `%LOCALAPPDATA%\Kadran` and `%APPDATA%\Kadran`. The local API listens on `127.0.0.1` only and needs a token. No telemetry.
- The only download Kadran triggers is the Microsoft WebView2 runtime, and only when your PC does not have it yet.

## System requirements

| | Minimum | Recommended |
|---|---|---|
| OS | Windows 10 22H2 (x64 or x86) or Windows 11 (x64 or ARM64) | Windows 11 |
| CPU | 2 cores | 4 cores |
| RAM | 4 GB | 8 GB |
| Disk | about 60 MB | SSD |
| Other | WebView2 (preinstalled on Windows 11; the installer fetches it on Windows 10) | |

On PCs with less than 8 GB of RAM, Kadran releases the window's web view a minute after you close it and keeps only the tray host, so it stays small.

## Quick install

1. Download the file for your PC from the table above.
2. Run it. If SmartScreen appears: **More info**, then **Run anyway**.
3. Open **Connect**, press **Scan**, and connect the platforms you use.

Silent install for scripts: `Kadran-x64-setup.exe /S`. Everything else (which file, checksums, portable zip, Scoop, updating, uninstalling, moving over from Cetvel or Burette) is in **[docs/INSTALL.md](docs/INSTALL.md)**.

## Let your AI install it

Give this to Claude Code, Codex or any agent that can run PowerShell. The linked file has exact, ordered steps including checksum verification, and tells the agent never to ask you for keys or tokens.

```text
Install Kadran on my Windows PC. Follow the instructions at
https://github.com/yigityildiz0/kadran/blob/main/AGENT-INSTALL.md
Use PowerShell, do not ask for administrator rights, and stop and tell me
if any step fails or the checksum does not match.
```

Instructions for the agent: [AGENT-INSTALL.md](AGENT-INSTALL.md).

## Troubleshooting

The full table is in **[docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)**. Each row ends with a sentence you can paste to Claude or another agent. The common ones:

| Symptom | Quick fix |
|---|---|
| SmartScreen blocks the installer | More info, then Run anyway (after checking the SHA-256) |
| No tray icon | Look in the hidden icons (the ^ arrow); open Kadran from the Start menu |
| "Service is off" | Press **Start service** in the app, or run `kadran.exe kur --baslat` |
| Claude numbers never appear | Connect tab, apply the statusLine bridge, restart Claude Code |
| A 5-hour window on Ultra | You are on an old version; update to 0.3.0 |
| Cost is empty | The first indexing is still running; give it a few minutes |

## Command line

```powershell
kadran durum              # status; exit code 0 = service running, 3 = stopped
kadran durum --json       # the same as JSON
kadran oku --codex        # one-shot read of a single connector
kadran servis             # run the background service in this window
kadran kur --baslat       # register the service and start it
kadran durdur             # stop the running service
kadran kaldir             # remove registrations (add --veri-sil to delete data too)
kadran gecis              # migrate an old Cetvel or Burette install
kadran mcp                # MCP server over stdio
kadran dogrula            # validate the snapshot files
```

The command names are Turkish, like the app's origin. Run `kadran --help` for the rest.

## Build from source

```powershell
cargo test --workspace --no-fail-fast
cargo clippy --workspace --all-targets -- -D warnings
node araclar/arayuz/kadran_tasma.mjs      # UI overflow test (needs Edge or Chrome)
pwsh -File paketleme/kurulum-dosyasi-uret.ps1
```

A Rust 2024 workspace with a Tauri 2 desktop host and a dependency-free HTML, CSS and ES-module front end in `apps/arayuz`, which doubles as the live demo.

## Not affiliated

Kadran is independent and is not affiliated with or endorsed by Anthropic, OpenAI, Google, DeepSeek, OpenCode or CodexBar. Product names belong to their owners.

## License

Dual-licensed under **MIT OR Apache-2.0**: see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). Bundled components are listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). Changes: [CHANGELOG.md](CHANGELOG.md).
