# AGENTS.md

Guidance for AI coding agents and contributors working in this repository.

Kadran is a Windows-only AI usage-limit monitor: a Rust 2024 workspace with a local service and CLI (`kadran.exe`), a Tauri 2 desktop app (`kadran-masaustu.exe`, product name "Kadran") and a plain HTML/CSS/JS UI. The name reads the same in Turkish and English. Older releases were called Burette (GitHub) and Cetvel (inside the code); compatibility with their data is kept on purpose (see Rules).

## Layout

| Path | Contents |
|---|---|
| `crates/kadran-model` | Data model (`AnlikV2`, `HavuzAnlik`), effective-remaining logic, v1 compatibility output, JSON Schema generation |
| `crates/kadran-tahmin` | Consumption rate, depletion forecast (`profil_v2`, `ewma_v1`), pressure labels |
| `crates/kadran-baglayici` | Quota connectors: Codex (`app-server`), Antigravity (`agy -p /usage`), DeepSeek balance, OpenCode / DeepSeek Harness usage counters; Job Object helper |
| `crates/kadran-ajan` | Read-only agent event reader (Codex sessions, Antigravity summary DB, Claude Code sessions) for `/v1/ajanlar` |
| `crates/kadran-maliyet` | Token and API-equivalent cost summary from local Claude Code and Codex logs (numeric `usage` fields only) |
| `crates/kadran-depo` | Settings (`ayarlar.toml`), paths, atomic writes, user-only DACL, Credential Manager, data migration, optional SQLite history |
| `crates/kadran-ortak` | Light helpers shared by the service, CLI and desktop app (Connect scan types, statusLine plan, paths) |
| `crates/kadran-servis` | Service loop, per-pool state machine, HTTP API (`127.0.0.1`), named pipe, notifications, Claude statusLine bridge, Connect (`bagla`) flow |
| `crates/kadran-mcp` | MCP stdio server |
| `crates/kadran` | CLI `kadran.exe` (`durum`, `oku`, `servis`, `mcp`, `kur`, `kaldir`, `durdur`, `gecis`, `dogrula`, `kopru`, `tahmin-sina`) |
| `crates/kadran-masaustu` | Tauri 2 desktop app: tray icon, popover, window, strip; serves `apps/arayuz` |
| `apps/arayuz` | UI: `index.html`, `js/`, `stil/`, `diller/*.json` (11 locales), demo data `ornek-anlik.json`, `ornek-maliyet.json` |
| `araclar/arayuz` | `dil_denetle.py` (locale check), `kadran_tasma.mjs` (overflow test), `kadran_ekran.mjs` (screenshots); both `.mjs` need Edge or Chrome |
| `fixtures/` | Sample connector outputs used by tests |
| `schema/` | Generated JSON Schemas for `anlik.json` (v2) and `orkestra-uyum.json` (v1) |
| `paketleme/` | Installer build script, NSIS hooks, third-party notice generator |
| `docs/` | Install guides (`INSTALL.md`, `KURULUM.md`) and UI design notes (`tasarim/TASARIM.md`) |

## Build and check

Set `CARGO_TARGET_DIR` outside the repository if you work in a copy that must stay clean.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast -- --skip codex_ve_job --skip servis_istemci_http
python araclar/arayuz/dil_denetle.py
```

All four must pass before a change is done. The two skipped tests need a real Codex install or a running service. If the UI changed, also run:

```powershell
node araclar/arayuz/kadran_tasma.mjs          # 11 languages x styles x themes x surfaces; any clipping or overlap fails
```

Optional:

```powershell
python paketleme/ucuncu_taraf_bildirimleri_uret.py --denetle  # THIRD-PARTY-NOTICES.txt up to date
cargo run -p kadran -- dogrula --sema-yaz schema               # regenerate schema/ after model changes
pwsh -File paketleme/kurulum-dosyasi-uret.ps1                  # installer (needs Tauri CLI 2)
cargo tree -p kadran-masaustu -e normal                        # desktop app must not pull in the service, TLS, h2 or rusqlite
```

Open `apps/arayuz/index.html?demo=1` from a local static server to see the UI with demo data.

## Rules

- **Language:** identifiers, comments and log text are Turkish. Keep that style in existing code.
- **UI strings:** every key exists in all 11 files under `apps/arayuz/diller/` with the same structure and `{placeholder}` tokens; `tr.json` is the reference. Run `dil_denetle.py` after any change.
- **Layout:** no text may be clipped or overlap at any supported width, language or scale.
- **Percentages:** the model stores `kalan` (remaining) and `kullanilan` (used) as 0..1 fractions; `etkin_kalan` is the lowest remaining across a pool's windows. The UI defaults to remaining and can switch to used.
- **Privacy:** never read or store prompt/response text, command lines, file paths, OAuth tokens, cookies or browser profiles. Codex `auth.json` is checked for existence only; Antigravity `hub_*.json` is never touched. Antigravity reading stays off unless the user allows it. No model inference requests: only read-only quota endpoints.
- **Secrets:** no hardcoded URLs, keys or user paths. Keys come from environment variables or Windows Credential Manager, are held in `GizliDeger` and never logged.
- **Network:** the HTTP API binds to loopback only and requires the Bearer token. Do not add outbound calls beyond the existing connectors.
- **Files:** output goes only under `%LOCALAPPDATA%\Kadran` and `%APPDATA%\Kadran`. Write data with the atomic helpers in `kadran-depo`; settings changes must not overwrite an unreadable `ayarlar.toml`.
- **Compatibility (do not break):** `yazan` values (`"cetvel"` in `anlik.json` and HTTP, `"rust-servis"` in the compatibility file), `sema`/`surum` fields, pool ids, `ajanlar.json` version 1 and file names. Environment variables: `KADRAN_*` first, `CETVEL_*` as fallback. Credential Manager: `Kadran/<name>` first, `Cetvel/<name>` as fallback. Old `%LOCALAPPDATA%\Cetvel` / `%APPDATA%\Cetvel` folders are migrated by `kadran gecis` and kept as junctions.
- **Claude settings:** `~/.claude/settings.json` is changed only after a preview, a dated backup and explicit user approval.
- **Dependencies:** if `Cargo.lock` changes, regenerate `THIRD-PARTY-NOTICES.txt`.
- **Tests:** add or update tests with every behaviour change; tests must not touch the real user profile, Credential Manager or registry values outside test names.
