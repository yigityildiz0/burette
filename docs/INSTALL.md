# Installing Kadran (Windows)

> Türkçe: [KURULUM.md](KURULUM.md) · Back to the [README](../README.md) · Having trouble? [TROUBLESHOOTING.md](TROUBLESHOOTING.md)

Want your AI agent to do this for you? Hand it [AGENT-INSTALL.md](../AGENT-INSTALL.md).

Kadran installs like a normal Windows app. No administrator rights, no account, no keys.

**Contents:** [1. Which file fits my PC?](#1-which-file-fits-my-pc) · [2. Installer, portable zip or Scoop?](#2-installer-portable-zip-or-scoop) · [3. Install](#3-install) · [4. SmartScreen warning](#4-smartscreen-warning) · [5. Verify the download](#5-verify-the-download-sha-256) · [6. First launch](#6-first-launch) · [7. Update, uninstall, data](#7-updating-uninstalling-and-where-your-data-lives) · [8. Coming from Cetvel or Burette](#8-coming-from-cetvel-or-burette) · [9. WebView2](#9-webview2) · [10. Silent install](#10-silent-install-and-installer-options)

| | |
|---|---|
| System | Windows 10 22H2 (x64 or x86) or Windows 11 (x64 or ARM64) |
| Hardware | 2 cores and 4 GB RAM at least; 4 cores, 8 GB and an SSD recommended; about 60 MB of disk |
| Permission | No administrator rights; installs for the current user only |
| Install folder | `%LOCALAPPDATA%\Programs\Kadran` |
| Language | The setup asks: Türkçe or English |
| Component | Microsoft WebView2 (ready on Windows 11; on Windows 10 the setup downloads it if missing) |

---

## 1. Which file fits my PC?

<p align="center"><img src="gorseller/hangi-dosya-en.svg" width="760" alt="Which file fits my PC: x64, ARM64 or x86"></p>

Pick by processor architecture, not by how old or new the PC is.

**Way A: Settings.** Open **Settings > System > About**, then read **System type** under *Device specifications*:

| System type says | You need |
|---|---|
| "64-bit operating system, **x64-based** processor" | **x64** |
| "64-bit operating system, **ARM-based** processor" | **ARM64** |
| "**32-bit** operating system" (usually x86-based processor) | **x86** |

**Way B: one PowerShell command.** Press the Windows key, type `powershell`, press Enter, paste this and press Enter:

```powershell
[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
```

| It prints | You need |
|---|---|
| `X64` | `Kadran-x64-setup.exe` |
| `Arm64` | `Kadran-arm64-setup.exe` |
| `X86` | `Kadran-x86-setup.exe` |

Good to know:

- If you have a 64-bit processor but a **32-bit Windows**, you need **x86**. (You can also move to 64-bit Windows, but that means reinstalling Windows; Kadran is not a reason to.)
- Most laptops and desktops are **x64**. **ARM64** means a Snapdragon-based Windows PC, for example a Copilot+ PC with Snapdragon X or a Surface with a Snapdragon chip. An ARM64 PC can also run the x64 file through emulation, but the ARM64 file is faster and lighter.
- ARM64 and x86 builds are compiled and tested in CI but have seen little use on real devices. They should work; if they do not, please [open an issue](https://github.com/yigityildiz0/kadran/issues).

All files are on the [latest release page](https://github.com/yigityildiz0/kadran/releases/latest). The links below always point to the newest version:

| File | Link |
|---|---|
| x64 installer | <https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-setup.exe> |
| ARM64 installer | <https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-arm64-setup.exe> |
| x86 installer | <https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x86-setup.exe> |
| x64 / ARM64 / x86 portable zip | `.../Kadran-x64-portable.zip`, `.../Kadran-arm64-portable.zip`, `.../Kadran-x86-portable.zip` |
| Checksums | <https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt> |

## 2. Installer, portable zip or Scoop?

| | Installer (`setup.exe`) | Portable zip | Scoop |
|---|---|---|---|
| Best for | Almost everyone | Locked-down PCs, USB sticks, trying it out | People who already use Scoop |
| Start menu entry, notifications under the Kadran name | Yes | Created when you run `kadran.exe kur` | Same as portable |
| Background service registered for you | Yes | One command, see below | One command, see below |
| Update | Run the newer setup | Replace the folder | `scoop update kadran` |
| Uninstall | Settings > Apps | `kadran.exe kaldir`, then delete the folder | `kadran kaldir`, then `scoop uninstall kadran` |

If you are not sure, use the **installer**.

## 3. Install

### Installer

1. Download the file for your PC (section 1).
2. Optional but recommended: [verify the SHA-256](#5-verify-the-download-sha-256).
3. Double-click the file. If a blue **"Windows protected your PC"** box appears, see [section 4](#4-smartscreen-warning).
4. Pick your language, then **Next**, confirm the folder, then **Install**.
5. On the last page leave **Run Kadran** ticked and finish. A Kadran icon appears in the tray (the area near the clock; it may hide behind the **^** arrow).

What the installer does:

| Step | Detail |
|---|---|
| Copies files | `kadran-masaustu.exe` (the app), `kadran.exe` (background service and command line), license files, `uninstall.exe` |
| Start menu shortcut | "Kadran": appears in Windows search and lets notifications carry the Kadran name |
| Uninstall entry | Settings > Apps and Control Panel > Programs and Features |
| Background service | A Task Scheduler task `KadranServis` that runs `kadran.exe servis --gizli` when you sign in (as you, not as administrator) and restarts it if it crashes. If the task cannot be created, a fallback entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` starts it at sign-in instead. The service is started immediately. |

What it does **not** do: ask for administrator rights, change `PATH`, ask for an API key, or touch Claude Code's `settings.json`. The Claude connection is made only from the app's **Connect** tab, after you confirm.

### Portable zip

1. Download the zip for your architecture and extract it to a folder you will keep, for example `%LOCALAPPDATA%\Programs\Kadran-portable`. The folder holds `kadran-masaustu.exe` (the app), `kadran.exe` (service and command line), license files and a short `KULLANIM.txt` (Turkish and English).
2. Open PowerShell in that folder and register the service and Start menu shortcut once:

   ```powershell
   .\kadran.exe kur --baslat
   ```

3. Start `kadran-masaustu.exe`. The tray icon appears.

Do not move the folder afterwards; the service registration points at it. If you do move it, run `.\kadran.exe kur --baslat` again from the new place. To remove it, run `.\kadran.exe kaldir` first, then delete the folder.

### Scoop

```powershell
scoop bucket add kadran https://github.com/yigityildiz0/kadran
scoop install kadran/kadran
```

If the app says the service is off, run `kadran kur --baslat` once. To uninstall, run `kadran kaldir` first (it removes the service registration), then `scoop uninstall kadran`.

### winget

Planned. There is no winget package yet, so there is no command to give you.

## 4. SmartScreen warning

Kadran is **not code-signed yet**. A code-signing certificate costs money every year, and this is a free, independent project. Because of that, Windows SmartScreen may show a blue box on the first run: **"Windows protected your PC"**.

1. Click **More info**. (The text link is easy to miss, under the message.)
2. Click **Run anyway**.

How to know the file is the real one: check its SHA-256 against the value we publish, in the next section. If the values match, the file is exactly what the maintainers built and nobody changed it on the way to you. If they do not match, delete the file and download it again.

Do not turn SmartScreen or your antivirus off, and do not add exclusions. If an antivirus flags the file, that is a false positive: report it to the antivirus vendor and tell us.

## 5. Verify the download (SHA-256)

Every release ships a `SHA256SUMS.txt` with one line per file: the hash, two spaces, the file name. This block downloads that file, finds the line for your installer, and compares it with the file you downloaded. Change the first line if your file is not the x64 installer.

```powershell
$ad = "Kadran-x64-setup.exe"
$dosya = Join-Path $env:USERPROFILE "Downloads\$ad"
$gecici = Join-Path $env:TEMP "kadran-sums.txt"
Invoke-WebRequest "https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt" -OutFile $gecici
$beklenen = ((Select-String -Path $gecici -Pattern ([regex]::Escape($ad)) | Select-Object -First 1).Line -split "\s+")[0]
$gercek = (Get-FileHash $dosya -Algorithm SHA256).Hash
if ($gercek -ieq $beklenen) { "MATCH: the file is genuine" } else { "MISMATCH: do not run it"; "expected $beklenen"; "got      $gercek" }
```

If it says **MISMATCH**, do not run the file. Delete it, download it again, and if it still does not match, [tell us](https://github.com/yigityildiz0/kadran/issues).

## 6. First launch

1. **Tray icon.** A small dial appears near the clock. It redraws itself from your tightest limit. If you cannot see it, click the **^** arrow and drag it out. Left-click opens the popup, right-click opens a menu with live numbers.
2. **Connect tab.** Open the window (the expand button in the popup, or the tray menu), go to **Connect**, and press **Scan**. Kadran checks what is installed on your PC.
3. **Connect your platforms.** Each platform has its own card:
   - **Claude (Claude Code):** Kadran shows a diff of the change it would make to the `statusLine` setting in Claude Code's `settings.json`. Your existing command is chained, not replaced, and a timestamped backup is written. Press the confirm button, then restart Claude Code. Until then Claude numbers stay empty.
   - **Codex:** detected automatically if the Codex app is installed. Nothing to do.
   - **Antigravity (`agy`):** off by default. It is opt-in because running `agy usage` may carry third-party policy risk; the card explains it.
   - **DeepSeek:** paste your balance API key. It is stored in Windows Credential Manager.
   - **OpenCode and DeepSeek Harness:** a single **Connect** button turns on a local usage counter (no quota exists to read). Only session and token counts are read.
4. Numbers appear within a minute. The cost card fills in after the first indexing, which can take a few minutes on a big log history.

Handy keys: `R` refresh, `Esc` close, `Ctrl+F` search settings, arrow keys move between tabs and cards.

## 7. Updating, uninstalling and where your data lives

### Update

Run the newer setup. When an older install is found, the setup offers two choices and pre-selects the first, "uninstall before installing". To keep your settings and connections exactly as they are, choose **do not uninstall** and continue. The service is stopped, files are overwritten and the service starts again. With a silent install (`/S`) the setup always overwrites in place.

Portable: replace the folder contents (run `.\kadran.exe durdur` first so the files are not in use). Scoop: `scoop update kadran`.

### Uninstall

**Settings > Apps > Installed apps > Kadran > Uninstall.** The uninstaller has an **Delete application data** box, **unticked by default**.

| | Box unticked (default) | Box ticked |
|---|---|---|
| Program files, Start menu shortcut, uninstall entry | removed | removed |
| Service (the `KadranServis` task, the `Run` fallback), running service | stopped and removed | stopped and removed |
| Claude Code `statusLine` connection | restored to your original command (timestamped backup) | restored |
| Settings (`%APPDATA%\Kadran`) and history (`%LOCALAPPDATA%\Kadran`) | **kept** | deleted |
| API keys in Credential Manager (`Kadran/*`) | **kept** | deleted |

Silent uninstall:

```powershell
$u = Join-Path $env:LOCALAPPDATA "Programs\Kadran\uninstall.exe"
Start-Process $u -ArgumentList "/S" -Wait            # keeps your data
Start-Process $u -ArgumentList "/S /VERISIL" -Wait   # also deletes data and keys
```

### Where your data lives

| What | Where |
|---|---|
| Snapshot files (`anlik.json`, `ajanlar.json`, `maliyet.json`), history database, logs | `%LOCALAPPDATA%\Kadran` |
| Settings (`ayarlar.toml`) | `%APPDATA%\Kadran` |
| API keys you entered | Windows Credential Manager, entries named `Kadran/...` |
| Web view cache | `%LOCALAPPDATA%\io.github.yigityildiz0.kadran` |

Paste `%LOCALAPPDATA%\Kadran` into the File Explorer address bar to look inside. Nothing there leaves your PC.

## 8. Coming from Cetvel or Burette

Kadran is the new name of **Cetvel** (and of the GitHub project **Burette**; the old repository address redirects). You do not need to do anything by hand:

- Just run the Kadran setup. It runs `kadran gecis` for you.
- Your data **moves automatically** to `%LOCALAPPDATA%\Kadran` and `%APPDATA%\Kadran`. The old `Cetvel` folders stay behind as junctions (shortcut folders) that point to the new place, so older tools keep working. Nothing is deleted.
- The old service task, the old sign-in entry, the old shortcuts and the old program files are removed. If you had "start with Windows" on, the same choice is carried over.
- Keys you saved earlier stay readable; new ones are saved as `Kadran/...`.
- **Do this after upgrading:** open the **Connect** tab and apply the Claude bridge again. The old bridge pointed at `cetvel.exe`, which is gone; Connect recognises it and rewrites it to the new path while keeping your original command. If you registered `cetvel mcp` with an MCP client, change it to `kadran mcp`.
- Your appearance choices stored in the old web view (theme, accent) reset once; real settings in `ayarlar.toml` are kept. The old web view cache at `%LOCALAPPDATA%\dev.cetvel.masaustu` is not removed automatically and can be deleted by hand.

You can also run the migration yourself at any time: `kadran gecis`. It is safe to run twice.

## 9. WebView2

The app window is drawn by Microsoft Edge WebView2. Windows 11 has it. On Windows 10 the installer downloads Microsoft's small bootstrapper if it is missing, which needs internet access once. If you are offline, install the **Evergreen Standalone Installer** from Microsoft's WebView2 page first, then run the Kadran setup. Kadran's tray icon and menu are drawn natively and do not need WebView2; only the window does.

## 10. Silent install and installer options

| Option | Meaning |
|---|---|
| `/S` | Silent: no window, no questions, language follows the system |
| `/P` | Passive: progress bar only |
| `/D=<folder>` | Install folder. Must be **last** and unquoted: `Kadran-x64-setup.exe /S /D=C:\Tools\Kadran` |
| `/R` | With `/S` or `/P`: start the app when the install ends |

```powershell
Start-Process .\Kadran-x64-setup.exe -ArgumentList "/S" -Wait
& "$env:LOCALAPPDATA\Programs\Kadran\kadran.exe" durum; "exit code: $LASTEXITCODE"   # 0 = service running
```

Run the installer as your normal signed-in user, not from an elevated (administrator) terminal; otherwise the service task may be registered for that other account.
