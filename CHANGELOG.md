# Changelog / Değişiklik günlüğü

Format: newest first. The `## 0.3.0` section is also used as the release notes on GitHub, so it carries both languages. Earlier versions are summarised.

## 0.3.0 (2026-12-02)

First release under the name **Kadran** ("dial"). Kadran was called **Cetvel** inside the project and **Burette** on GitHub; the old repository address redirects. Slogan: *Every AI limit on one dial.* / *Tüm yapay zekâ limitlerin tek kadranda.*

### English

**New**

- **Smart plan detection.** Each platform's plan is found automatically (Claude Free, Pro, Max, Ultra; Codex Free, Go, Plus, Pro and others) and only windows that exist are shown. On Ultra the ghost 5-hour window is gone; on Plus and Max it is shown. When Claude reports its limits as a list (`limits[]`), that list is authoritative. A plan that is not certain yet reads "Ultra, waiting for confirmation".
- **Pace and risk.** Every window says *in reserve*, *on pace* or *ahead*, whether quota lasts until the reset, and when it would run out with a risk percentage. Hidden during the first 3% of a window, when there is too little data. Computed in the Rust service, so the tray, window and MCP server agree.
- **Cost as "API equivalent".** An incremental scanner turns your local Claude and Codex logs into token counts and a dollar estimate (today, last 30 days, daily bars, per-model share). Only numeric `usage` fields are read, never message text. On by default, switchable in Settings.
- **A new interface.** Four visual styles (dial, bars, minimal, tiles), four themes (system, light, dark, high contrast), six accent colors, two densities, 11 languages. Rebuilt Connect tab (scan, test, statusLine diff with backup), full Settings with search, editable card layout (keyboard and mouse), context menus, a floating strip, and a live demo mode when no desktop host is present. Text is never clipped: 34 scenarios x 11 languages x 4 styles x 2 themes = 2,992 combinations pass the overflow test with 0 failures.
- **Dynamic tray icon and live menu.** One thick bar for a single quota, two bars for one provider's two windows, dimmed when data is stale, a dot when disconnected, "!" on error. The tray menu lists live numbers, tightest first.
- **Antigravity hardening.** Every `agy` child process runs with auto-update disabled and browser launching disabled.
- **Notifications.** A heads-up 24 hours and 1 hour before a window resets while 25% or more is unused (configurable), early-exhaustion forecasts, quiet hours.
- **Forecasts v2** for day and week windows (history-aware profile), with the earlier method kept for windows of 5 hours or less, where it tested better. `kadran tahmin-sina` back-tests both against your own history.
- **Migration.** `kadran gecis` (run automatically by the installer) moves data to `%LOCALAPPDATA%\Kadran` and `%APPDATA%\Kadran`, leaves the old `Cetvel` folders as junctions, removes the old task, sign-in entry, shortcuts and binaries, and recognises the old Claude bridge. Nothing is deleted. `KADRAN_*` environment variables win over `CETVEL_*`; Credential Manager entries `Kadran/...` win over `Cetvel/...`.
- **Releases for everyone.** Per-user installers (no administrator rights) and portable zips for **x64, ARM64 and x86**, a `SHA256SUMS.txt`, a Scoop bucket, and a draft winget manifest (not published). Permanent links: `https://github.com/yigityildiz0/kadran/releases/latest/download/<file>`.
- **Docs.** README in English and Turkish, install guides, an AI-agent install file, a troubleshooting table with ready-made prompts, and a project website with a live demo.

**Faster and smaller** (measured on one machine)

- Service at idle (agent and cost scanners off): 0.020 to 0.025% of one core, 3.8 MB private memory. With default settings on a machine running many Claude agents: 0.9%, 11.4 MB. Previous version (0.2.2): 0.38%, 11 MB.
- The service now sleeps until an event or timer instead of ticking every 15 seconds, polls by activity (60 to 120 s while a tool is active, 10 to 15 minutes when idle, slower on battery), and runs at below-normal priority with EcoQoS and a trimmed working set.
- Desktop host in the background: 3.4 MB private memory, about 1.2 MB working set after 10 seconds. Executable about 13 MB (it was 19.3 MB), with the service, TLS and HTTP stack out of its dependency tree.
- First cost indexing of an 8 GB log history: about 9.5 minutes at low priority; incremental passes in tens of milliseconds.
- On PCs with less than 8 GB of RAM the window's web view is released a minute after it is hidden.

**Changed**

- Binary names: `kadran.exe` (service and command line) and `kadran-masaustu.exe` (the app, product name "Kadran"). Service task `KadranServis`.
- First read errors are hidden when earlier data exists; later retries back off 15, 45, 120 and 300 seconds. Opening the window refreshes within a second.
- Codex polling intervals are clamped to 1 to 2 minutes while active and 10 to 15 minutes when idle.

**Fixed**

- The ghost 5-hour window on Claude Ultra, and the stale age shown for carried-over sub-limits.
- Model-name parsing for versions such as `v3.1`, `qwen2.5`, `llama3.1`, `gpt-4-0613`.

**Known limitations**

- Not code-signed: SmartScreen warns on first run. Verify with `SHA256SUMS.txt`.
- ARM64 and x86 builds are compiled and tested in CI but have seen little use on real devices.
- Forecasts are experimental: no stream has passed our own reliability gate yet, and weekly windows have only a couple of closed periods of history.
- Not included yet: a native desktop widget, provider status-page alerts.
- Measurements come from a single machine.

### Türkçe

**Yeni**

- **Akıllı plan algılama.** Her platformun planı kendiliğinden bulunur (Claude Free, Pro, Max, Ultra; Codex Free, Go, Plus, Pro ve diğerleri) ve yalnız var olan pencereler gösterilir. Ultra'daki hayalet 5 saatlik pencere kalktı; Plus ve Max'ta gösterilir. Claude limitleri liste olarak (`limits[]`) bildirirse o liste yetkilidir. Henüz kesin olmayan plan "Ultra · doğrulama bekleniyor" yazar.
- **Tempo ve risk.** Her pencere *yedekte*, *planında* ya da *önde* der; kotanın sıfırlamaya kadar yetip yetmediğini, yetmiyorsa ne zaman biteceğini ve risk yüzdesini söyler. Pencerenin ilk %3'ünde veri az olduğu için gösterilmez. Hesap Rust servisinde yapılır; tepsi, pencere ve MCP sunucusu aynı sonucu gösterir.
- **Maliyet "API eşdeğeri" olarak.** Artımlı bir tarayıcı yerel Claude ve Codex günlüklerini token sayısına ve dolar tahminine çevirir (bugün, son 30 gün, günlük çubuklar, model payı). Yalnız sayısal `usage` alanları okunur, mesaj metni asla. Varsayılan açık, Ayarlar'dan kapatılır.
- **Yeni arayüz.** Dört görsel stil (kadran, çubuk, minimal, karo), dört tema (sistem, açık, koyu, yüksek kontrast), altı vurgu rengi, iki yoğunluk, 11 dil. Yeniden yazılan Bağla sekmesi (tara, test et, yedekli statusLine farkı), aramalı tam Ayarlar, düzenlenebilir kart düzeni (klavye ve fare), bağlam menüleri, yüzen şerit ve masaüstü konağı yokken canlı demo kipi. Metin hiçbir yerde kırpılmaz: 34 senaryo x 11 dil x 4 stil x 2 tema = 2.992 birleşim taşma testinden 0 hatayla geçer.
- **Dinamik tepsi simgesi ve canlı menü.** Tek kota için tek kalın çubuk, aynı sağlayıcının iki penceresi için iki çubuk, veri bayatlayınca soluk, bağlantı koptuysa nokta, hata varsa "!". Tepsi menüsü canlı sayıları, en dar olan üstte, listeler.
- **Antigravity sertleştirmesi.** Her `agy` alt sürecine otomatik güncelleme ve tarayıcı açma kapalı verilir.
- **Bildirimler.** Pencere sıfırlanmadan 24 saat ve 1 saat önce, %25 ya da daha fazlası kullanılmadıysa hatırlatma (ayarlanabilir), erken tükenme tahmini, sessiz saatler.
- **Tahmin v2:** gün ve hafta pencereleri için (geçmişe duyarlı profil); 5 saat ve altındaki pencerelerde, daha iyi sınandığı için, eski yöntem sürer. `kadran tahmin-sina` ikisini de kendi geçmişinle geri test eder.
- **Geçiş.** `kadran gecis` (kurulum kendiliğinden çalıştırır) veriyi `%LOCALAPPDATA%\Kadran` ve `%APPDATA%\Kadran`'a taşır, eski `Cetvel` klasörlerini junction olarak bırakır, eski görevi, oturum açılışı kaydını, kısayolları ve ikilileri kaldırır, eski Claude köprüsünü tanır. Hiçbir şey silinmez. `KADRAN_*` ortam değişkenleri `CETVEL_*`'a, `Kadran/...` Kimlik Bilgileri Yöneticisi girdileri `Cetvel/...`'a göre önceliklidir.
- **Herkes için sürümler.** **x64, ARM64 ve x86** için kullanıcı başına kurulum dosyaları (yönetici yetkisi istemez) ve taşınabilir zip'ler, `SHA256SUMS.txt`, Scoop bucket'ı ve taslak bir winget manifesti (yayında değil). Kalıcı bağlantılar: `https://github.com/yigityildiz0/kadran/releases/latest/download/<dosya>`.
- **Belgeler.** İngilizce ve Türkçe README, kurulum rehberleri, yapay zekâ ajanı için kurulum dosyası, hazır istemlerle sorun giderme tablosu ve canlı demolu bir proje sitesi.

**Daha hızlı ve daha küçük** (tek makinede ölçüldü)

- Servis boşta (ajan ve maliyet tarayıcısı kapalı): tek çekirdeğin %0,020-0,025'i, 3,8 MB özel bellek. Çok sayıda Claude ajanının çalıştığı makinede varsayılan ayarlarla: %0,9 ve 11,4 MB. Önceki sürüm (0.2.2): %0,38 ve 11 MB.
- Servis artık 15 saniyede bir tik atmak yerine bir olaya ya da zamanlayıcıya kadar uyur, etkinliğe göre yoklar (araç etkinken 60-120 sn, boştayken 10-15 dk, pilde daha seyrek) ve normalin altı öncelik, EcoQoS ve kırpılmış çalışma kümesiyle çalışır.
- Arka plandaki masaüstü konağı: 3,4 MB özel bellek, 10 saniye sonra yaklaşık 1,2 MB çalışma kümesi. Çalıştırılabilir dosya yaklaşık 13 MB (önceden 19,3 MB); servis, TLS ve HTTP yığını bağımlılık ağacından çıktı.
- 8 GB'lık günlük geçmişinin ilk maliyet dizinlemesi: düşük öncelikle yaklaşık 9,5 dakika; artımlı turlar onlarca milisaniye.
- RAM'i 8 GB'ın altındaki bilgisayarlarda pencerenin web görünümü gizlendikten bir dakika sonra bırakılır.

**Değişenler**

- İkili adları: `kadran.exe` (servis ve komut satırı) ve `kadran-masaustu.exe` (uygulama, ürün adı "Kadran"). Servis görevi `KadranServis`.
- Önceki veri varsa ilk okuma hatası gizlenir; sonraki denemeler 15, 45, 120 ve 300 saniye geri çekilir. Pencere açılınca bir saniye içinde yenilenir.
- Codex yoklama aralıkları, etkinken 1-2 dakika, boştayken 10-15 dakikaya kıstırılır.

**Düzeltilenler**

- Claude Ultra'da hayalet 5 saatlik pencere ve taşınan alt limitlerde yanlış yaş gösterimi.
- `v3.1`, `qwen2.5`, `llama3.1`, `gpt-4-0613` gibi sürümlerde model adı ayrıştırma.

**Bilinen sınırlar**

- Kod imzalı değil: SmartScreen ilk çalıştırmada uyarır. `SHA256SUMS.txt` ile doğrula.
- ARM64 ve x86 CI'da derleniyor ve deneniyor ama gerçek cihazlarda az kullanıldı.
- Tahminler deneysel: hiçbir akış kendi güvenilirlik kapımızı henüz geçmedi; haftalık pencerelerde geçmişte yalnız birkaç kapanmış dönem var.
- Henüz yok: yerel masaüstü widget'ı, sağlayıcı durum sayfası uyarıları.
- Ölçümler tek bir makineden.

## 0.2.2 and earlier (Cetvel, 2026-11-15 to 2026-11-22)

- **0.2.2 (2026-11-22):** the window opens when you launch the app by hand; smaller WebView2 cache and components.
- **0.2.x:** an agent-event reader for Codex, Antigravity and orchestrated agents (`GET /v1/ajanlar`); smart early-exhaustion alerts; local usage counters for OpenCode and DeepSeek Harness; open-licensed bundled fonts and a new logo; a service task that registers for standard (non-administrator) users, with a sign-in fallback; uninstall with an optional "delete application data" choice; windows created on demand (tray memory from about 450 MB down to about 10 MB).
- **0.1.0 (2026-11-16):** the first installer (Tauri NSIS, per user), built on the first Rust core: atomic snapshot files, Codex and OpenAI-compatible connectors, background service, tray app, local HTTP API and named pipe, MCP server, Antigravity and DeepSeek connectors, SQLite history and forecasting, toast notifications, a Claude Code `statusLine` bridge and 11 interface languages.
