# Kadran troubleshooting

> Türkçe: [SORUN-GIDERME.md](SORUN-GIDERME.md) · Back to the [README](../README.md) · Install guide: [INSTALL.md](INSTALL.md)

**How to use this page.** Find your symptom in the table. The last column is a sentence you can paste to Claude (or Codex, or any agent that can run PowerShell) and it will do the checking for you. Below the table, every case also has the do-it-yourself steps.

In the prompts, `kadran.exe` means `%LOCALAPPDATA%\Programs\Kadran\kadran.exe`. For the portable zip, use the path of the folder you extracted it to.

Add this safety line to any prompt. It keeps the agent from touching anything it should not:

```text
Never read, print or send tokens, cookies, passwords or API keys, and do not change SmartScreen, antivirus or Claude settings unless I say so.
```

Not in the table? Paste this: *"Read https://github.com/yigityildiz0/kadran/blob/main/docs/TROUBLESHOOTING.md and help me with this Kadran problem: (describe what you see)."*

## Symptom, cause, what to tell your agent

| # | Symptom | Likely cause | Tell Claude (or your agent) |
|---|---|---|---|
| 1 | Windows says "Windows protected your PC" and will not run the installer | The app is not code-signed yet, so SmartScreen does not know it | "Kadran's installer is blocked by SmartScreen. Check the SHA-256 of the file in my Downloads folder against https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt and tell me whether it matches. Do not change any SmartScreen or antivirus setting." |
| 2 | The Kadran window is blank or never opens; the tray icon works | Microsoft WebView2 is missing or broken | "Kadran's window does not open. Check whether the Microsoft Edge WebView2 Runtime is installed (registry key Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}, value pv, under HKLM WOW6432Node, HKLM and HKCU EdgeUpdate). If it is missing, tell me to install the Evergreen installer from Microsoft's WebView2 page, and nothing from any other site." |
| 3 | No Kadran icon in the tray | The icon is hidden under the ^ arrow, or the app is not running | "Kadran's tray icon is missing. Check whether kadran-masaustu.exe is running (Get-Process). If it is not, start it from %LOCALAPPDATA%\Programs\Kadran. If it is running, tell me the icon is probably hidden under the ^ arrow. Change nothing else." |
| 4 | "Service is off" banner, or `kadran durum` exits with 3 | The background service is not registered or was stopped | "Run kadran.exe durum and show me the output. If the exit code is 3, run kadran.exe kur --baslat, wait 5 seconds and run durum again. Then tell me if it runs. Summarise any error in the newest file under %LOCALAPPDATA%\Kadran\gunluk without printing secrets." |
| 5 | Claude card empty or says it was never read | The statusLine bridge is not applied yet, or Claude Code was not restarted | "Kadran shows no Claude numbers. Show me only the statusLine command from my Claude Code settings file, nothing else from it, and tell me whether it starts with Kadran's kopru statusline command. If not, tell me to press the Claude button in Kadran's Connect tab and restart Claude Code. Do not edit the file yourself." |
| 6 | Codex card says it cannot be read | Codex app is not installed, too old, or its app-server did not answer | "Kadran cannot read Codex. Check that codex.exe exists (Get-Command codex and %LOCALAPPDATA%\OpenAI\Codex\bin), run codex --version, then run kadran.exe oku --codex and show me the result. Do not open Codex's auth file." |
| 7 | Antigravity card says "Off" or asks for permission | Reading `agy` is opt-in on purpose | "Kadran says the Antigravity read permission is off. Check whether agy is installed (Get-Command agy, agy --version) and explain how to switch the permission on in Kadran's Connect tab. Do not run agy usage yourself and do not switch it on for me." |
| 8 | A 5-hour window shows although I am on Claude Ultra | An old version (before 0.3.0) guessed a window that Ultra does not have | "Kadran shows a 5-hour window but I am on Claude Ultra. Run kadran.exe --version. If it is lower than 0.3.0, or the install folder is still called Cetvel, update Kadran by following https://github.com/yigityildiz0/kadran/blob/main/AGENT-INSTALL.md." |
| 9 | Cost card empty | The first indexing of your logs is still running, or cost scanning is off | "Kadran's cost card is empty. Check that kadran.exe durum shows the service running, and whether %LOCALAPPDATA%\Kadran\maliyet.json exists and when it last changed. A big log history takes about 10 minutes the first time, so if the file changed recently just tell me to wait." |
| 10 | Kadran uses more CPU than expected | First cost indexing, many busy agent sessions, or the window is open and refreshing | "Kadran seems to use a lot of CPU. Sample the CPU time of kadran.exe and kadran-masaustu.exe twice, 60 seconds apart (Get-Process), and tell me the average percent of one core for each. Normal idle is under 1 percent. Do not kill anything." |
| 11 | I have an ARM64 PC and it will not start, or I am not sure I got the right file | Wrong file (x64 or x86 on ARM64) or a bug in a lightly tested build | "I have an ARM64 Windows PC. Check my architecture with [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture and which Kadran is installed. If it crashes at start, collect the newest file under %LOCALAPPDATA%\Kadran\gunluk and the Application event log entry for kadran-masaustu.exe, and summarise both for a GitHub issue without personal paths." |
| 12 | I upgraded from Cetvel or Burette: old folders, old service, or a broken Claude bridge | Migration did not run to the end, or the old bridge still points at cetvel.exe | "I upgraded from Cetvel to Kadran. Run kadran.exe gecis. Then check that %LOCALAPPDATA%\Cetvel is a junction to %LOCALAPPDATA%\Kadran (Get-Item, LinkType), that the old CetvelServis task is gone (schtasks /Query /TN CetvelServis), and tell me what is left. Do not delete any data." |
| 13 | I uninstalled Kadran but some data is still on my disk | Uninstalling keeps your data unless you tick "Delete application data" | "I uninstalled Kadran and want its data gone. List what is left in %LOCALAPPDATA%\Kadran, %APPDATA%\Kadran, %LOCALAPPDATA%\io.github.yigityildiz0.kadran, any Cetvel folders, and Credential Manager entries named Kadran/ or Cetvel/. Show me the list and wait for my yes before deleting anything. Remove junction folders with rmdir, never with a recursive delete." |
| 14 | Numbers look old ("last read 39 min ago") | The PC was asleep, a platform answered with an error, or the service is stopped | "Kadran shows old numbers. Run kadran.exe durum --json, tell me for each pool the last read time and any error type, and tell me whether the service is running. If it is stopped, start it with kadran.exe kur --baslat." |
| 15 | Port conflict or "service cannot start" in the log | Another program uses port 43117 | "Kadran's service will not start. Check whether something else listens on 127.0.0.1:43117 (Get-NetTCPConnection -LocalPort 43117) and tell me which program. Kadran normally picks a free port by itself and writes it to %LOCALAPPDATA%\Kadran\baglanti.json; show me whether that file exists." |
| 16 | No notifications | Notifications are off in Kadran or in Windows, or it is quiet hours | "Kadran shows no notifications. Tell me where to check that Kadran is allowed in Windows Settings > System > Notifications, and remind me that Kadran has quiet hours in its Settings > Notifications. Do not change my Windows settings." |

## Do-it-yourself steps for each case

### 1. SmartScreen

Click **More info**, then **Run anyway**, after you have [verified the SHA-256](INSTALL.md#5-verify-the-download-sha-256). Do not turn SmartScreen off. If the hashes do not match, delete the file and download it again.

### 2. WebView2 missing

Windows 11 includes it. On Windows 10 the installer downloads it when missing; offline machines need the **Evergreen Standalone Installer** from Microsoft's WebView2 page. The tray icon and its menu do not need WebView2; only the window does. If you are on Windows 10 and the window stays blank, install or repair WebView2, then reopen Kadran.

### 3. No tray icon

Click the **^** arrow near the clock; drag the Kadran dial out onto the taskbar. If it is not there, open **Kadran** from the Start menu. In Windows 11 you can also check **Settings > Personalization > Taskbar > Other system tray icons**.

### 4. Service is off

Press **Start service** in the app (also in the tray menu), or:

```powershell
$k = Join-Path $env:LOCALAPPDATA "Programs\Kadran\kadran.exe"
& $k kur --baslat       # registers the service (Task Scheduler, or a sign-in entry as a fallback) and starts it
& $k durum; "exit code: $LASTEXITCODE"   # 0 = running, 3 = stopped
```

Logs are in `%LOCALAPPDATA%\Kadran\gunluk`. If the service was started from an elevated terminal, a normal user cannot stop it: run `kadran.exe durdur` in an elevated terminal, then `kadran.exe kur --baslat` in a normal one.

### 5. Claude numbers do not arrive

Claude's numbers come through Claude Code's `statusLine`, so Kadran needs a small bridge there.

1. Open Kadran, go to **Connect**, find the Claude card.
2. Read the diff it shows. Your existing command is chained, not replaced. Press the confirm button; a timestamped backup is written.
3. Restart Claude Code and send one message. Claude Code only starts reporting rate limits after its first reply, and only for Claude subscriptions (Pro, Max, Ultra), not API-key use.

### 6. Codex cannot be read

Kadran talks to the Codex app's local `app-server`. Make sure the Codex app is installed and up to date and that you have signed in once. Test it by hand:

```powershell
& (Join-Path $env:LOCALAPPDATA "Programs\Kadran\kadran.exe") oku --codex
```

### 7. Antigravity permission

Reading `agy` is **opt-in**, because running `agy usage` may carry third-party policy risk. If you accept that, switch **Antigravity (agy) read permission** on in the **Connect** tab. Kadran asks first and never opens `hub_*.json` files.

### 8. A 5-hour window on Ultra

Claude Ultra has no 5-hour limit. Versions before 0.3.0 could show a ghost one. Update to 0.3.0 or later ([INSTALL.md](INSTALL.md)). Kadran 0.3.0 detects your plan and hides windows that do not exist. While the plan is not certain yet it may say "Ultra, waiting for confirmation".

### 9. Cost is empty

The first run indexes your Claude and Codex logs at low priority. With a very large history (8 GB took about 9.5 minutes in our test) this takes a while. The card fills in by itself. If you switched **cost scanning** off in Settings, the card stays empty on purpose. Cost is labelled "API equivalent": on a subscription it is not your bill.

### 10. High CPU

Normal idle is 0.02% to about 1% of one core, depending on how many agents are busy. The first cost indexing and an open window raise it briefly. If it stays high, check how many Claude or Codex sessions are running, then open an issue with the output of the prompt in row 10.

### 11. ARM64 and x86

Check your architecture: `[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture`. Use the matching file ([INSTALL.md](INSTALL.md#1-which-file-fits-my-pc)). ARM64 and x86 are built and tested in CI but have seen little use on real devices, so please report problems.

### 12. Migrating from Cetvel or Burette

Run `kadran gecis` (safe to run twice). Then open **Connect** and apply the Claude bridge again, because the old one pointed at `cetvel.exe`. If you registered `cetvel mcp` with an MCP client, change it to `kadran mcp`. Details: [INSTALL.md section 8](INSTALL.md#8-coming-from-cetvel-or-burette).

### 13. Data left after uninstall

Uninstalling keeps your settings, history and saved keys unless you tick **Delete application data**. To remove them yourself:

```powershell
$k = Join-Path $env:LOCALAPPDATA "Programs\Kadran\kadran.exe"
if (Test-Path $k) { & $k kaldir --veri-sil }   # only if Kadran is still installed
# otherwise delete by hand (close Kadran first):
#   %LOCALAPPDATA%\Kadran   %APPDATA%\Kadran   %LOCALAPPDATA%\io.github.yigityildiz0.kadran
#   Credential Manager entries named Kadran/... or Cetvel/...
```

Old `Cetvel` folders may be **junctions** (shortcut folders). Remove a junction with `cmd /c rmdir "%LOCALAPPDATA%\Cetvel"`; never delete one with a recursive delete in PowerShell.

### 14. Old numbers

Kadran dims a card and writes "last read X min ago" when a platform could not be read. After sleep or a network drop it recovers by itself; press the refresh button (or `R`) to force it. The first failed read is hidden on purpose and only repeated failures show an error.

### 15. Port conflict

The local API listens on `127.0.0.1:43117` only. If the port is taken, the service picks a free one and writes it to `%LOCALAPPDATA%\Kadran\baglanti.json`. For a fixed port, set it in `%APPDATA%\Kadran\ayarlar.toml`:

```toml
[http]
port = 43117
otomatik_port = true   # false: the service refuses to start if the port is taken
```

Then run `kadran durdur` and `kadran kur --baslat`.

### 16. No notifications

Notifications are tied to the Start menu shortcut named Kadran; `kadran kur` recreates it if it was deleted. Check **Windows Settings > System > Notifications > Kadran**, Focus assist or Do not disturb, and Kadran's own **Settings > Notifications** (switch, thresholds, quiet hours: alerts held back during quiet hours arrive when they end).

## Still stuck?

[Open an issue](https://github.com/yigityildiz0/kadran/issues). Include the Kadran version (`kadran.exe --version`), your Windows version and architecture, and the relevant lines of the newest log file. Remove anything personal first; Kadran never writes keys or tokens to logs, but check anyway.
