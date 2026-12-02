# Kadran: install instructions for AI agents

> Türkçe bölüm için aşağı kaydır: [Türkçe](#türkçe-yapay-zekâ-ajanları-için-kurulum-yönergesi)

**Human:** you do not need to read this file. Give your agent (Claude Code, Codex or any agent that can run PowerShell) this link and say "install Kadran". Suggested message:

```text
Install Kadran on my Windows PC. Follow the instructions at
https://github.com/yigityildiz0/kadran/blob/main/AGENT-INSTALL.md
Use PowerShell, do not ask for administrator rights, and stop and tell me
if any step fails or the checksum does not match.
```

---

## Instructions for the agent

You are installing **Kadran**, a Windows tray app that shows AI usage limits. Follow the steps in order. Run them in **Windows PowerShell or PowerShell 7**, as the normal signed-in user.

### Rules (read first)

1. Download **only** from `https://github.com/yigityildiz0/kadran/`. Never use another host, mirror or short link.
2. **No administrator rights are needed.** Do not elevate and do not open an elevated terminal. If the session is already elevated, stop and tell the user (step 0).
3. **Never ask the user for, read, or write any API key, token, password, cookie or credential.** Do not touch Credential Manager. Do not read or edit `~/.claude/settings.json`, `~/.claude/.credentials.json`, or any other tool's config.
4. **If the SHA-256 check fails, STOP.** Do not run the installer, do not retry with another source. Report the mismatch to the user.
5. Do not change SmartScreen, Defender or antivirus settings and do not add exclusions.
6. If any step fails, stop, show the user the exact error, and say what you suggest. Do not improvise workarounds that weaken the rules above.

### Step 0: Preflight

```powershell
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}
$yonetici = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if ($yonetici) { throw "This terminal is elevated. Ask the user to open a normal (non-administrator) terminal and start again." }
"Preflight OK. Windows build: " + [Environment]::OSVersion.Version
```

### Step 1: Find the right file for this PC

```powershell
$arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
$ad = switch ($arch) {
  "X64"   { "Kadran-x64-setup.exe" }
  "Arm64" { "Kadran-arm64-setup.exe" }
  "X86"   { "Kadran-x86-setup.exe" }
  default { throw "Unsupported architecture: $arch (Kadran supports X64, Arm64, X86 on Windows 10 22H2 or Windows 11)" }
}
"Architecture: $arch -> $ad"
```

### Step 2: Download the installer and the checksum list

```powershell
$taban = "https://github.com/yigityildiz0/kadran/releases/latest/download"
$klasor = Join-Path $env:TEMP ("kadran-kurulum-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $klasor | Out-Null
$dosya = Join-Path $klasor $ad
$sums  = Join-Path $klasor "SHA256SUMS.txt"
Invoke-WebRequest "$taban/$ad" -OutFile $dosya -UseBasicParsing
Invoke-WebRequest "$taban/SHA256SUMS.txt" -OutFile $sums -UseBasicParsing
"Downloaded to $klasor"
```

If this fails with 404, the release is not published yet. Stop and tell the user.

### Step 3: Verify SHA-256 (mandatory)

```powershell
$satir = Select-String -Path $sums -Pattern ([regex]::Escape($ad)) | Select-Object -First 1
if (-not $satir) { throw "No checksum line for $ad in SHA256SUMS.txt. Do not install. Tell the user." }
$beklenen = ($satir.Line -split "\s+")[0]
$gercek = (Get-FileHash $dosya -Algorithm SHA256).Hash
if ($gercek -ine $beklenen) {
  throw "CHECKSUM MISMATCH for $ad. expected=$beklenen actual=$gercek. STOP. Do not run the file. Tell the user."
}
"Checksum OK: $gercek"
```

If this throws, **stop here** and tell the user: "The downloaded file does not match the published SHA-256. I did not run it."

### Step 4: Install silently (per user, no administrator rights)

```powershell
$p = Start-Process -FilePath $dosya -ArgumentList "/S" -Wait -PassThru
"Installer exit code: " + $p.ExitCode
if ($p.ExitCode -ne 0) { throw "Installer returned exit code $($p.ExitCode). Show this to the user." }
```

The installer copies Kadran to `%LOCALAPPDATA%\Programs\Kadran`, registers a per-user background service (Task Scheduler task `KadranServis`, or a sign-in entry under `HKCU\...\Run` if the task is refused) and starts it. If an old Cetvel or Burette install exists, the installer migrates it by itself and keeps the data.

If Windows SmartScreen shows a dialog during this, do not try to bypass it: tell the user the app is not code-signed yet and ask them to click **More info**, then **Run anyway**. The checksum in step 3 is what proves the file is genuine.

### Step 5: Verify the install

```powershell
$kadran = Join-Path $env:LOCALAPPDATA "Programs\Kadran\kadran.exe"
if (-not (Test-Path $kadran)) { throw "kadran.exe not found at $kadran. Install did not complete." }
& $kadran --version
$ok = $false
for ($i = 0; $i -lt 15; $i++) {
  & $kadran durum *> $null
  if ($LASTEXITCODE -eq 0) { $ok = $true; break }
  Start-Sleep -Seconds 2
}
if (-not $ok) {
  "Service not answering yet; registering and starting it."
  & $kadran kur --baslat
  Start-Sleep -Seconds 5
  & $kadran durum *> $null
  $ok = ($LASTEXITCODE -eq 0)
}
& $kadran durum
"durum exit code: $LASTEXITCODE   (0 = service running, 3 = stopped)"
if (-not $ok) { throw "The Kadran service is not running. Show the output above to the user." }
```

`kadran durum` prints `Kadran servisi çalışıyor` ("the Kadran service is running") and a table of pools when all is well. An empty table right after install is normal: platforms are connected by the user in step 7.

### Step 6: Clean up

```powershell
Remove-Item -LiteralPath $klasor -Recurse -Force
```

### Step 7: Tell the user (short summary)

Report, in a few lines:

- the file you installed (`$ad`) and that its SHA-256 matched;
- the install folder (`%LOCALAPPDATA%\Programs\Kadran`) and the `kadran --version` output;
- the `kadran durum` exit code (0 = service running);
- and this **next step for them**: *"Click the Kadran icon in the tray (it may be behind the ^ arrow), open the Connect tab, press Scan, and connect Claude Code, Codex and the others. I did not touch your Claude settings."*

Do not connect platforms yourself. The Claude Code `statusLine` change is made from the app's Connect tab, with a diff and a backup, after the user confirms.

### Optional: uninstall (only if the user asks)

```powershell
$u = Join-Path $env:LOCALAPPDATA "Programs\Kadran\uninstall.exe"
Start-Process $u -ArgumentList "/S" -Wait            # keeps the user's data
# Start-Process $u -ArgumentList "/S /VERISIL" -Wait  # also deletes data and saved keys: ask first
```

### If something goes wrong

Point the user to [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md); every row has a sentence they can paste to you.

---

## Türkçe: yapay zekâ ajanları için kurulum yönergesi

**Kullanıcı:** bu dosyayı okuman gerekmez. Ajanına (Claude Code, Codex ya da PowerShell çalıştırabilen herhangi bir ajan) bu bağlantıyı ver ve "Kadran'ı kur" de. Önerilen mesaj:

```text
Windows bilgisayarıma Kadran'ı kur. Şu dosyadaki yönergeleri izle:
https://github.com/yigityildiz0/kadran/blob/main/AGENT-INSTALL.md
PowerShell kullan, yönetici yetkisi isteme; bir adım başarısız olursa
ya da sağlama toplamı uyuşmazsa dur ve bana söyle.
```

### Ajan için yönerge

**Kadran**'ı kuruyorsun: yapay zekâ kullanım limitlerini gösteren bir Windows tepsi uygulaması. Adımları sırayla uygula. **Windows PowerShell ya da PowerShell 7** kullan, oturum açmış normal kullanıcı olarak çalış. Komut blokları yukarıdaki İngilizce bölümle birebir aynıdır; onları kopyalayıp çalıştır.

**Kurallar (önce oku)**

1. Yalnız `https://github.com/yigityildiz0/kadran/` adresinden indir. Başka sunucu, yansı ya da kısaltılmış bağlantı kullanma.
2. **Yönetici yetkisi gerekmez.** Yükseltme yapma, yükseltilmiş terminal açma. Oturum zaten yükseltilmişse dur ve kullanıcıya söyle (adım 0).
3. **Kullanıcıdan hiçbir API anahtarı, token, parola, çerez ya da kimlik bilgisi isteme, okuma, yazma.** Kimlik Bilgileri Yöneticisi'ne dokunma. `~/.claude/settings.json` ya da `~/.claude/.credentials.json` dosyalarını, başka bir aracın ayarını okuma ve değiştirme.
4. **SHA-256 denetimi tutmazsa DUR.** Kurulum dosyasını çalıştırma, başka kaynakla yeniden deneme. Uyuşmazlığı kullanıcıya bildir.
5. SmartScreen, Defender ya da antivirüs ayarlarını değiştirme, dışlama ekleme.
6. Bir adım başarısız olursa dur, kesin hatayı kullanıcıya göster ve önerini söyle. Yukarıdaki kuralları zayıflatan geçici çözümler uydurma.

**Adımlar** (komutlar İngilizce bölümde)

- **Adım 0, ön kontrol:** terminal yükseltilmişse dur.
- **Adım 1, doğru dosyayı bul:** `OSArchitecture` değerine göre `Kadran-x64-setup.exe`, `Kadran-arm64-setup.exe` ya da `Kadran-x86-setup.exe`.
- **Adım 2, indir:** kurulum dosyasını ve `SHA256SUMS.txt` dosyasını `releases/latest/download` adresinden geçici bir klasöre indir. 404 gelirse sürüm henüz yayımlanmamıştır; dur ve kullanıcıya söyle.
- **Adım 3, SHA-256 doğrula (zorunlu):** hash `SHA256SUMS.txt` içindeki satırla aynı olmalı. Uyuşmazsa **burada dur** ve kullanıcıya şunu söyle: "İndirilen dosya yayımlanan SHA-256 ile uyuşmuyor. Dosyayı çalıştırmadım."
- **Adım 4, sessiz kur:** `Start-Process ... -ArgumentList "/S" -Wait -PassThru`. Çıkış kodu 0 olmalı. Kurulum `%LOCALAPPDATA%\Programs\Kadran` altına kopyalar, kullanıcı başına arka plan servisini kaydeder ve başlatır. Eski bir Cetvel ya da Burette kurulumu varsa kendiliğinden geçirir ve veriyi korur. SmartScreen penceresi çıkarsa aşmaya çalışma: uygulamanın henüz kod imzalı olmadığını söyle ve kullanıcıdan **Ek bilgi**, sonra **Yine de çalıştır**'a tıklamasını iste. Dosyanın gerçekliğini adım 3'teki sağlama toplamı kanıtlar.
- **Adım 5, doğrula:** `kadran.exe --version` ve `kadran.exe durum` çalıştır. Çıkış kodu 0 = servis çalışıyor, 3 = durmuş. Cevap vermiyorsa `kadran.exe kur --baslat` çalıştır ve tekrar dene. Her şey yolundaysa `durum` "Kadran servisi çalışıyor" yazar. Kurulumdan hemen sonra tablonun boş olması normaldir: platformları kullanıcı bağlar.
- **Adım 6, temizle:** geçici klasörü sil.
- **Adım 7, kullanıcıya kısa özet ver:** kurulan dosya ve SHA-256'nın tuttuğu; kurulum klasörü ve `--version` çıktısı; `durum` çıkış kodu; ve kullanıcının **sonraki adımı**: *"Tepsideki Kadran simgesine tıkla (^ okunun arkasında olabilir), Bağla sekmesini aç, Tara'ya bas ve Claude Code, Codex ve diğerlerini bağla. Claude ayarlarına dokunmadım."*

Platformları kendin bağlama. Claude Code `statusLine` değişikliği, kullanıcı onayladıktan sonra, uygulamanın Bağla sekmesinden, fark gösterimi ve yedekle yapılır.

**İsteğe bağlı kaldırma (yalnız kullanıcı isterse):** `%LOCALAPPDATA%\Programs\Kadran\uninstall.exe` dosyasını `/S` ile çalıştır; kullanıcının verisi kalır. Veri ve kayıtlı anahtarlar da silinecekse `/S /VERISIL` kullan, ama önce sor.

**Bir şey ters giderse:** kullanıcıyı [docs/SORUN-GIDERME.md](docs/SORUN-GIDERME.md) dosyasına yönlendir; her satırda sana yapıştırabileceği bir cümle var.
