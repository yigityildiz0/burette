<p align="right"><b>Türkçe</b> · <a href="README.md">English</a></p>

<p align="center">
  <img src="docs/gorseller/logo.svg" width="112" height="112" alt="Kadran logosu">
</p>

<h1 align="center">Kadran</h1>

<p align="center"><b>Tüm yapay zekâ limitlerin tek kadranda.</b></p>

<p align="center">
  Claude Code, Codex, Antigravity, DeepSeek ve OpenCode limitlerinden ne kadarının kaldığını, ne hızla harcadığını ve ne zaman sıfırlanacağını gösteren küçük bir Windows tepsi uygulaması.
</p>

<p align="center">
  <a href="https://github.com/yigityildiz0/kadran/releases/latest"><img alt="Sürüm" src="https://img.shields.io/github/v/release/yigityildiz0/kadran?color=c43d2f&label=s%C3%BCr%C3%BCm"></a>
  <a href="#lisans"><img alt="Lisans" src="https://img.shields.io/badge/lisans-MIT%20OR%20Apache--2.0-454c5a"></a>
  <a href="https://github.com/yigityildiz0/kadran/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/yigityildiz0/kadran/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="Windows 10 ve 11, x64, ARM64, x86" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20%C2%B7%20x64%20%7C%20ARM64%20%7C%20x86-1c66b4">
</p>

<p align="center">
  <a href="https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-setup.exe"><b>x64 için indir</b></a> ·
  <a href="https://yigityildiz0.github.io/kadran/demo/">Canlı demoyu dene</a> ·
  <a href="https://yigityildiz0.github.io/kadran/">Web sitesi</a> ·
  <a href="AGENT-INSTALL.md">Yapay zekân kursun</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/gorseller/acilir-koyu-tr.png">
    <img src="docs/gorseller/acilir-acik-tr.png" width="300" alt="Kadran açılır penceresi: Claude oturum ve haftalık limitleri, tempo ve maliyet">
  </picture>
  &nbsp;
  <img src="docs/gorseller/acilir-ultra-tr.png" width="300" alt="Ultra planda Kadran: yalnız haftalık pencere görünür, 5 saatlik pencere yok">
</p>

<p align="center"><sub>Görüntüler gerçek hesap değil, uygulamanın içindeki demo verisidir.</sub></p>

---

## İndir

Hangi dosyanın sana uyduğunu bilmiyor musun? **Ayarlar > Sistem > Hakkında** sayfasındaki *Sistem türü* satırına bak ya da PowerShell'de şunu çalıştır:

```powershell
[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
```

| Bilgisayarın | Kurulum dosyası (önerilen) | Taşınabilir zip |
|---|---|---|
| **x64** (çoğu bilgisayar ve dizüstü) | [Kadran-x64-setup.exe](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-setup.exe) | [Kadran-x64-portable.zip](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-portable.zip) |
| **ARM64** (Snapdragon X, Snapdragon'lı Surface) | [Kadran-arm64-setup.exe](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-arm64-setup.exe) | [Kadran-arm64-portable.zip](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-arm64-portable.zip) |
| **x86** (32 bit Windows 10) | [Kadran-x86-setup.exe](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x86-setup.exe) | [Kadran-x86-portable.zip](https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x86-portable.zip) |

Sağlama toplamları: [SHA256SUMS.txt](https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt). Scoop: `scoop bucket add kadran https://github.com/yigityildiz0/kadran`, sonra `scoop install kadran/kadran`. winget: planlanıyor, henüz yayında değil.

Kurulum dosyası kullanıcı başınadır (yönetici yetkisi istemez), `/S` ile sessiz kurulur ve WebView2'yi yalnız bilgisayarında yoksa Microsoft'tan indirir.

**Uygulama henüz kod imzalı değil.** Bu yüzden Windows SmartScreen "Windows bilgisayarınızı korudu" diyebilir. **Ek bilgi**'ye, sonra **Yine de çalıştır**'a tıkla. İstersen önce SHA-256 değerini doğrula; adım adım anlatım [docs/KURULUM.md](docs/KURULUM.md) dosyasında.

<p align="center">
  <img src="docs/gorseller/hangi-dosya-tr.svg" width="760" alt="Hangi dosya bilgisayarıma uygun: x64, ARM64 ya da x86">
</p>

## Neden Kadran?

Birkaç yapay zekâ aracına para veriyor olabilirsin. Hepsinin limiti ve limiti gösterme biçimi ayrı. Kadran hepsini tek kadranda toplar, yerelde okur ve yalnız ne kadar kaldığını değil, **bu hızla sıfırlamaya kadar yetip yetmeyeceğini** de söyler.

Fikir, macOS'un güzel menü çubuğu uygulaması [CodexBar](https://github.com/steipete/CodexBar)'dan geliyor; Kadran onun Windows'a odaklı bir yorumu. CodexBar çok daha fazla sağlayıcıyı kapsıyor ve bazılarında tarayıcı çerezini ya da OAuth dosyasını okuyabiliyor. Kadran ters tercihi yapar: daha az kaynak, hiçbir sır okunmaz, çok küçük kaynak tüketimi. Platformuna ve rahatlık seviyene uyanı seç.

| | CodexBar | Cetvel 0.2 (Kadran'ın eski adı) | **Kadran 0.3** |
|---|---|---|---|
| Platform | macOS | Windows | **Windows** (x64, ARM64, x86) |
| Dil | Swift | Rust | **Rust** |
| Sağlayıcılar | Çok sayıda | Claude, Codex ve birkaç tane daha | Claude Code, Codex, Antigravity, DeepSeek, OpenCode, OpenAI uyumlu her `/quota` ucu |
| Token ya da çerez okur mu | Bazı kaynaklarda okur | Hayır | **Hayır, tasarım gereği** |
| Plana duyarlı pencereler | Veri güdümlü | Ultra'da hayalet 5 saatlik pencere gösteriyordu | **Planı algılar, olmayan pencereyi gizler** |
| Tempo ve risk | Var | Yalnız tahmin | **Var** |
| Maliyet görünümü | Var | Yok | **Var, "API eşdeğeri" diye etiketli** |
| Boşta kaynak tüketimi | Burada ölçülmedi | Tek çekirdeğin %0,38'i, 11 MB | **Tek çekirdeğin %0,02-0,9'u, 3,8-11,4 MB** |

## Özellikler

- **Akıllı plan algılama.** Kadran planını kendisi bulur (Claude Free, Pro, Max, Ultra; Codex Free, Go, Plus, Pro ve diğerleri) ve yalnız var olan pencereleri gösterir. Ultra'da 5 saatlik limit yoktur, gösterilmez. Plus ya da Max'ta vardır, gösterilir.
- **Tempo ve risk.** Her pencere için *yedekte*, *planında* ya da *önde* olduğunu, kotanın sıfırlamaya kadar yetip yetmediğini söyler. Yetmiyorsa ne zaman biteceğini ve bunun ne kadar olası olduğunu da yazar.

  <img src="docs/gorseller/tempo-tr.svg" width="640" alt="Tempo satırı: yedekte, planında, önde">
- **Tüm platformlar tek yerde.** Claude Code, Codex, Antigravity (`agy`), DeepSeek bakiyesi, bir de OpenCode ve DeepSeek Harness için yerel kullanım sayaçları. Model başına haftalık tavan gibi alt limitler kendi çubuğunu alır.
- **Maliyet "API eşdeğeri" olarak.** Yerel Claude ve Codex günlüklerinden token sayısı ve dolar tahmini. Abonelikte bu bir fatura değil: aynı kullanımın API fiyatıyla ne tutacağını gösterir. Yalnız sayısal `usage` alanları okunur, mesaj metni asla.
- **Dinamik tepsi simgesi ve canlı menü.** Simge en dar limitine göre kendini çizer, tepsi menüsü canlı sayıları listeler.
- **4 görsel stil, 6 vurgu rengi, yüksek kontrast kipi.** Kadran, çubuk, minimal ve karo; açık, koyu, sistem ve kontrast temalarıyla.
- **11 dil:** Türkçe, English, Deutsch, Français, Español, Português (Brasil), Русский, 日本語, 한국어, 简体中文, 繁體中文.
- **Klavye ve ekran okuyucu erişimi.** Sekmeler, anahtarlar ve menüler doğru rollerle gelir; zorunlu renkler ve azaltılmış hareket desteklenir. Metin hiçbir yerde kırpılmaz, düzen yer değiştirir (taşma testinde 2.992 birleşim, 0 hata).
- **Ajanların için.** Yerleşik MCP sunucusu (`kadran mcp`) ve Claude Code `statusLine` köprüsü. Bir ajan uzun işe girmeden "hangi havuzda yer var?" diye sorabilir.
- **Akıllı bildirimler.** Eşik uyarıları, erken tükenme tahmini, kullanılmayan kota yanmadan önce hatırlatma ve sessiz saatler.

<p align="center">
  <img src="docs/gorseller/pencere-simdi-tr.png" width="860" alt="Kadran ana penceresi, tüm havuzlar">
</p>

## Nasıl çalışır?

<p align="center">
  <img src="docs/gorseller/nasil-calisir-tr.svg" width="860" alt="Platformlar Kadran servisini besler; servis tepsi simgesini, pencereyi, MCP sunucusunu ve yerel dosyaları besler">
</p>

Küçük bir arka plan servisi her platformu kendi resmî yerel arayüzünden okur, yerel veritabanında kısa bir geçmiş tutar, her pencerenin ne zaman biteceğini tahmin eder ve tek bir anlık görüntü dosyası yayınlar. Tepsi simgesi, pencere ve MCP sunucusu aynı dosyayı okur; yani birbirinden farklı sayı göstermez.

## İyi yanlar, kötü yanlar

**İyi yanlar**

- Yalnız okur. OAuth token'ı, çerez ve tarayıcı profili yok. Modele istek gitmez; yani Kadran kotanı ölçmek için harcamaz.
- Her şey bilgisayarında kalır. Hesap yok, telemetri yok.
- Hafif. Tek bir makinede ölçüldü: ajan ve maliyet tarayıcısı kapalıyken servis boşta tek çekirdeğin %0,020-0,025'ini ve 3,8 MB özel bellek kullandı. Varsayılan ayarlarla, çok sayıda Claude ajanının çalıştığı makinede %0,9 ve 11,4 MB ölçüldü. Arka plandaki masaüstü konağı 3,4 MB tuttu (10 saniye sonra çalışma kümesi yaklaşık 1,2 MB). 8 GB'lık günlüğün ilk maliyet dizinlemesi düşük öncelikle yaklaşık 9,5 dakika sürdü.
- Belirsizlik konusunda dürüst. Tahminler etiketli, maliyet "API eşdeğeri" diye etiketli; okunamayan havuz eski sayıyı taze gibi göstermek yerine bunu söyler.

**Kötü yanlar (bizden duymak daha iyi)**

- **Kod imzalı değil.** İlk çalıştırmada SmartScreen uyarır. Dosyayı doğrulayabilmen için SHA-256 değerlerini yayımlıyoruz.
- **Yalnız Windows.** macOS ya da Linux sürümü yok.
- **ARM64 ve x86 CI'da derleniyor ama gerçek cihazlarda az denendi.** Yaygın yol x64. ARM64 ya da x86'da bir şey bozulursa lütfen sorun aç.
- **Yukarıdaki ölçümler tek bir makineden.** Seninkinde farklı çıkabilir.
- **Tahminler deneysel.** Uzun pencerelerde (gün, hafta) tahmin edici gerçek geçmişin yalnız birkaç kapanmış dönemiyle sınandı ve kendi güvenilirlik kapımızı henüz geçemedi. "Yaklaşık 2 gün sonra biter" ifadesini söz değil, ipucu say.
- **CodexBar'dan az sağlayıcı.** Token ya da çerez gerektirecek her şey bilerek kapsam dışı.
- **Antigravity okuması izne bağlı**, çünkü `agy usage` çalıştırmak üçüncü taraf politikası açısından risk taşıyabilir. Kadran önce sorar.

## Gizlilik

- Kadran **OAuth token'ı, çerez ya da tarayıcı profili okumaz**; Claude Code'un kimlik dosyasını hiç açmaz.
- **Modele istek göndermez.** Yalnız salt okunur kota ve bakiye arayüzlerine sorar.
- Girmeyi seçtiğin API anahtarları Windows Kimlik Bilgileri Yöneticisi'nde ve bellekte durur; gösterilebilecek her yerde maskelenir.
- Maliyet taraması yalnız sayısal token sayaçlarını okur. İstem ve yanıtlar asla okunmaz; tarama Ayarlar'dan kapatılabilir.
- Veriler `%LOCALAPPDATA%\Kadran` ve `%APPDATA%\Kadran` altında kalır. Yerel API yalnız `127.0.0.1` üzerinde dinler ve jeton ister. Telemetri yok.
- Kadran'ın tetiklediği tek indirme Microsoft WebView2'dir ve yalnız bilgisayarında henüz yoksa.

## Sistem gereksinimleri

| | En düşük | Önerilen |
|---|---|---|
| İşletim sistemi | Windows 10 22H2 (x64 ya da x86) veya Windows 11 (x64 ya da ARM64) | Windows 11 |
| İşlemci | 2 çekirdek | 4 çekirdek |
| RAM | 4 GB | 8 GB |
| Disk | yaklaşık 60 MB | SSD |
| Diğer | WebView2 (Windows 11'de hazır; Windows 10'da kurulum indirir) | |

RAM'i 8 GB'ın altındaki bilgisayarlarda Kadran, pencereyi kapattıktan bir dakika sonra pencerenin web görünümünü bırakır ve yalnız tepsi konağını tutar; böylece küçük kalır.

## Hızlı kurulum

1. Yukarıdaki tablodan bilgisayarına uygun dosyayı indir.
2. Çalıştır. SmartScreen çıkarsa **Ek bilgi**, sonra **Yine de çalıştır**.
3. **Bağla** sekmesini aç, **Tara**'ya bas ve kullandığın platformları bağla.

Betikler için sessiz kurulum: `Kadran-x64-setup.exe /S`. Gerisi (hangi dosya, sağlama toplamı, taşınabilir zip, Scoop, güncelleme, kaldırma, Cetvel ya da Burette'ten geçiş) **[docs/KURULUM.md](docs/KURULUM.md)** dosyasında.

## Yapay zekânla kur

Bunu Claude Code'a, Codex'e ya da PowerShell çalıştırabilen herhangi bir ajana ver. Bağlantıdaki dosyada sağlama toplamı doğrulaması dahil kesin, sıralı adımlar var; ajana senden anahtar ya da token istememesini de söyler.

```text
Windows bilgisayarıma Kadran'ı kur. Şu dosyadaki yönergeleri izle:
https://github.com/yigityildiz0/kadran/blob/main/AGENT-INSTALL.md
PowerShell kullan, yönetici yetkisi isteme; bir adım başarısız olursa
ya da sağlama toplamı uyuşmazsa dur ve bana söyle.
```

Ajan için yönergeler: [AGENT-INSTALL.md](AGENT-INSTALL.md) (İngilizce, altında Türkçe bölümü var).

## Sorun giderme

Tam tablo **[docs/SORUN-GIDERME.md](docs/SORUN-GIDERME.md)** dosyasında. Her satır, Claude'una ya da başka bir ajana yapıştırabileceğin bir cümleyle biter. Sık görülenler:

| Belirti | Hızlı çözüm |
|---|---|
| SmartScreen kurulum dosyasını engelliyor | Ek bilgi, sonra Yine de çalıştır (SHA-256'yı denetledikten sonra) |
| Tepside simge yok | Gizli simgelere (^ oku) bak; Kadran'ı Başlat menüsünden aç |
| "Servis kapalı" | Uygulamada **Servisi başlat**'a bas ya da `kadran.exe kur --baslat` çalıştır |
| Claude sayıları hiç gelmiyor | Bağla sekmesinde statusLine köprüsünü uygula, Claude Code'u yeniden başlat |
| Ultra'da 5 saatlik pencere görünüyor | Eski sürümdesin; 0.3.0'a güncelle |
| Maliyet boş | İlk dizinleme sürüyor; birkaç dakika ver |

## Komut satırı

```powershell
kadran durum              # durum; çıkış kodu 0 = servis çalışıyor, 3 = durmuş
kadran durum --json       # aynısı JSON olarak
kadran oku --codex        # tek bir bağlayıcıyı bir kez oku
kadran servis             # arka plan servisini bu pencerede çalıştır
kadran kur --baslat       # servisi kaydet ve başlat
kadran durdur             # çalışan servisi durdur
kadran kaldir             # kayıtları kaldır (veriyi de silmek için --veri-sil)
kadran gecis              # eski Cetvel ya da Burette kurulumunu geçir
kadran mcp                # stdio üzerinden MCP sunucusu
kadran dogrula            # anlık görüntü dosyalarını doğrula
```

Gerisi için `kadran --help`.

## Kaynaktan derleme

```powershell
cargo test --workspace --no-fail-fast
cargo clippy --workspace --all-targets -- -D warnings
node araclar/arayuz/kadran_tasma.mjs      # arayüz taşma testi (Edge ya da Chrome gerekir)
pwsh -File paketleme/kurulum-dosyasi-uret.ps1
```

Rust 2024 çalışma alanı, Tauri 2 masaüstü konağı ve `apps/arayuz` içinde bağımlılıksız HTML, CSS ve ES modüllü bir ön yüz. Aynı ön yüz canlı demo olarak da çalışır.

## Resmî bir bağı yok

Kadran bağımsız bir projedir. Anthropic, OpenAI, Google, DeepSeek, OpenCode ya da CodexBar ile bağlantılı değildir, onlar tarafından onaylanmamıştır. Ürün adları sahiplerine aittir.

## Lisans

**MIT OR Apache-2.0** çift lisanslı: [LICENSE-MIT](LICENSE-MIT) ve [LICENSE-APACHE](LICENSE-APACHE). Paketlenen bileşenler [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) dosyasında. Değişiklikler: [CHANGELOG.md](CHANGELOG.md).
