# Kadran Kurulumu (Windows)

> English: [INSTALL.md](INSTALL.md) · [README](../README.tr.md) sayfasına dön · Takıldın mı? [SORUN-GIDERME.md](SORUN-GIDERME.md)

Bunu yapay zekâ ajanının yapmasını mı istiyorsun? [AGENT-INSTALL.md](../AGENT-INSTALL.md) dosyasını ver, altında Türkçe bölümü de var.

Kadran, normal bir Windows uygulaması gibi kurulur. Yönetici yetkisi, hesap ya da anahtar gerekmez.

**İçindekiler:** [1. Hangi dosya bana uygun?](#1-hangi-dosya-bana-uygun) · [2. Kurulum dosyası mı, zip mi, Scoop mu?](#2-kurulum-dosyası-mı-taşınabilir-zip-mi-scoop-mu) · [3. Kurulum](#3-kurulum) · [4. SmartScreen uyarısı](#4-smartscreen-uyarısı) · [5. İndirmeyi doğrula](#5-doğrulama-indirmeyi-sha-256-ile-doğrula) · [6. Kurulumdan sonra ilk adımlar](#6-kurulumdan-sonra-ilk-adımlar) · [7. Güncelleme, kaldırma, veri](#7-güncelleme-kaldırma-ve-verinin-yeri) · [8. Cetvel ya da Burette'ten geçiş](#8-cetvel-ya-da-buretteten-geçiş) · [9. WebView2](#9-webview2) · [10. Sessiz kurulum](#10-sessiz-kurulum-ve-kurulum-seçenekleri)

| | |
|---|---|
| Sistem | Windows 10 22H2 (x64 ya da x86) veya Windows 11 (x64 ya da ARM64) |
| Donanım | En az 2 çekirdek ve 4 GB RAM; önerilen 4 çekirdek, 8 GB ve SSD; yaklaşık 60 MB disk |
| Yetki | Yönetici gerekmez; yalnız geçerli kullanıcı için kurulur |
| Kurulum yeri | `%LOCALAPPDATA%\Programs\Kadran` |
| Dil | Kurulum başında Türkçe ya da English seçilir |
| Bileşen | Microsoft WebView2 (Windows 11'de hazır; Windows 10'da yoksa kurulum indirir) |

---

## 1. Hangi dosya bana uygun?

<p align="center"><img src="gorseller/hangi-dosya-tr.svg" width="760" alt="Hangi dosya bilgisayarıma uygun: x64, ARM64 ya da x86"></p>

Dosyayı bilgisayarın yaşına göre değil, **işlemci mimarisine** göre seç.

**Yol A: Ayarlar.** **Ayarlar > Sistem > Hakkında** sayfasını aç, *Cihaz belirtimleri* altındaki **Sistem türü** satırını oku:

| Sistem türü şunu diyorsa | İhtiyacın olan |
|---|---|
| "64 bit işletim sistemi, **x64 tabanlı** işlemci" | **x64** |
| "64 bit işletim sistemi, **ARM tabanlı** işlemci" | **ARM64** |
| "**32 bit** işletim sistemi" (genelde x86 tabanlı işlemci) | **x86** |

**Yol B: tek PowerShell komutu.** Windows tuşuna bas, `powershell` yaz, Enter'a bas, şunu yapıştır ve Enter'a bas:

```powershell
[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
```

| Yazdığı | İhtiyacın olan |
|---|---|
| `X64` | `Kadran-x64-setup.exe` |
| `Arm64` | `Kadran-arm64-setup.exe` |
| `X86` | `Kadran-x86-setup.exe` |

Bilmekte fayda var:

- İşlemcin 64 bit ama **Windows'un 32 bit** ise **x86** gerekir. (64 bit Windows'a geçebilirsin ama bu Windows'u yeniden kurmak demek; Kadran bunun için yeterli sebep değil.)
- Çoğu dizüstü ve masaüstü **x64**'tür. **ARM64**, Snapdragon tabanlı Windows bilgisayar demek; örneğin Snapdragon X'li bir Copilot+ PC ya da Snapdragon işlemcili Surface. ARM64 bilgisayar x64 dosyasını emülasyonla da çalıştırır, ama ARM64 dosyası daha hızlı ve daha hafiftir.
- ARM64 ve x86 sürümleri CI'da derleniyor ve deneniyor, ama gerçek cihazlarda az kullanıldı. Çalışmaları gerekir; çalışmazsa lütfen [sorun aç](https://github.com/yigityildiz0/kadran/issues).

Tüm dosyalar [son sürüm sayfasında](https://github.com/yigityildiz0/kadran/releases/latest). Aşağıdaki bağlantılar her zaman en yeni sürüme gider:

| Dosya | Bağlantı |
|---|---|
| x64 kurulum dosyası | <https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x64-setup.exe> |
| ARM64 kurulum dosyası | <https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-arm64-setup.exe> |
| x86 kurulum dosyası | <https://github.com/yigityildiz0/kadran/releases/latest/download/Kadran-x86-setup.exe> |
| x64 / ARM64 / x86 taşınabilir zip | `.../Kadran-x64-portable.zip`, `.../Kadran-arm64-portable.zip`, `.../Kadran-x86-portable.zip` |
| Sağlama toplamları | <https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt> |

## 2. Kurulum dosyası mı, taşınabilir zip mi, Scoop mu?

| | Kurulum dosyası (`setup.exe`) | Taşınabilir zip | Scoop |
|---|---|---|---|
| Kime uygun | Hemen herkese | Kısıtlı bilgisayarlar, USB bellek, deneme | Zaten Scoop kullananlar |
| Başlat menüsü girdisi, bildirimlerde Kadran adı | Var | `kadran.exe kur` çalıştırınca oluşur | Zip ile aynı |
| Arka plan servisi senin yerine kaydolur | Evet | Tek komut, aşağıda | Tek komut, aşağıda |
| Güncelleme | Yeni kurulum dosyasını çalıştır | Klasörün içeriğini değiştir | `scoop update kadran` |
| Kaldırma | Ayarlar > Uygulamalar | `kadran.exe kaldir`, sonra klasörü sil | `kadran kaldir`, sonra `scoop uninstall kadran` |

Emin değilsen **kurulum dosyasını** kullan.

## 3. Kurulum

### Kurulum dosyası

1. Bilgisayarına uygun dosyayı indir (bölüm 1).
2. İsteğe bağlı ama önerilir: [SHA-256'yı doğrula](#5-doğrulama-indirmeyi-sha-256-ile-doğrula).
3. Dosyaya çift tıkla. Mavi **"Windows bilgisayarınızı korudu"** kutusu çıkarsa [bölüm 4](#4-smartscreen-uyarısı)'e bak.
4. Dili seç, **İleri**, klasörü onayla, **Yükle**.
5. Son sayfada **Kadran'ı çalıştır** işaretli kalsın ve bitir. Tepside (saatin yanındaki alan; **^** okunun arkasında olabilir) Kadran simgesi görünür.

Kurulum dosyasının yaptıkları:

| Adım | Ayrıntı |
|---|---|
| Dosyaları kopyalar | `kadran-masaustu.exe` (uygulama), `kadran.exe` (arka plan servisi ve komut satırı), lisans belgeleri, `uninstall.exe` |
| Başlat menüsü kısayolu | "Kadran": Windows aramasında çıkar ve bildirimlerin Kadran adıyla görünmesini sağlar |
| Kaldırma girdisi | Ayarlar > Uygulamalar ve Denetim Masası > Programlar ve Özellikler |
| Arka plan servisi | Görev Zamanlayıcı'da `KadranServis` görevi: sen oturum açınca `kadran.exe servis --gizli` komutunu çalıştırır (yönetici olarak değil, senin yetkinle) ve çökerse yeniden başlatır. Görev oluşturulamazsa yedek olarak `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` altına bir kayıt yazılır ve servis oturum açılışında başlar. Servis hemen başlatılır. |

**Yapmadıkları:** yönetici yetkisi istemez, `PATH`'i değiştirmez, API anahtarı istemez, Claude Code'un `settings.json` dosyasına dokunmaz. Claude bağlantısı yalnız uygulamanın **Bağla** sekmesinden, sen onaylayınca yapılır.

### Taşınabilir zip

1. Mimarine uygun zip'i indir ve kalıcı tutacağın bir klasöre çıkar, örneğin `%LOCALAPPDATA%\Programs\Kadran-portable`. Klasörde `kadran-masaustu.exe` (uygulama), `kadran.exe` (servis ve komut satırı), lisans belgeleri ve kısa bir `KULLANIM.txt` (Türkçe ve İngilizce) bulunur.
2. O klasörde PowerShell aç ve servisi ve Başlat menüsü kısayolunu bir kez kaydet:

   ```powershell
   .\kadran.exe kur --baslat
   ```

3. `kadran-masaustu.exe` dosyasını çalıştır. Tepsi simgesi görünür.

Sonra klasörü taşıma; servis kaydı oraya işaret eder. Taşırsan yeni yerinde `.\kadran.exe kur --baslat` komutunu yeniden çalıştır. Kaldırmak için önce `.\kadran.exe kaldir`, sonra klasörü sil.

### Scoop

```powershell
scoop bucket add kadran https://github.com/yigityildiz0/kadran
scoop install kadran/kadran
```

Uygulama servisin kapalı olduğunu söylerse bir kez `kadran kur --baslat` çalıştır. Kaldırırken önce `kadran kaldir` (servis kaydını siler), sonra `scoop uninstall kadran`.

### winget

Planlanıyor. Henüz winget paketi yok; bu yüzden verebileceğim bir komut da yok.

## 4. SmartScreen uyarısı

Kadran şu an **kod imzalı değil**. Kod imzalama sertifikası her yıl para ister; bu da ücretsiz ve bağımsız bir proje. Bu yüzden Windows SmartScreen ilk çalıştırmada mavi bir kutu gösterebilir: **"Windows bilgisayarınızı korudu"**.

1. **Ek bilgi**'ye tıkla. (Mesajın altındaki metin bağlantısıdır, kolay gözden kaçar.)
2. **Yine de çalıştır**'a tıkla.

Dosyanın gerçek olduğunu nasıl anlarsın: SHA-256 değerini bir sonraki bölümde yayımladığımız değerle karşılaştır. Değerler tutuyorsa dosya, bakım yapanların derlediğinin birebir aynısıdır ve sana gelirken kimse değiştirmemiştir. Tutmuyorsa dosyayı sil ve yeniden indir.

SmartScreen'i ya da antivirüsü kapatma, dışlama ekleme. Bir antivirüs dosyayı işaretlerse bu yanlış pozitiftir: antivirüs üreticisine bildir ve bize de haber ver.

## 5. Doğrulama: indirmeyi SHA-256 ile doğrula

Her sürümde bir `SHA256SUMS.txt` bulunur. Her satırda hash, iki boşluk ve dosya adı vardır. Aşağıdaki blok o dosyayı indirir, kurulum dosyanın satırını bulur ve indirdiğin dosyayla karşılaştırır. Dosyan x64 kurulum dosyası değilse ilk satırı değiştir.

```powershell
$ad = "Kadran-x64-setup.exe"
$dosya = Join-Path $env:USERPROFILE "Downloads\$ad"
$gecici = Join-Path $env:TEMP "kadran-sums.txt"
Invoke-WebRequest "https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt" -OutFile $gecici
$beklenen = ((Select-String -Path $gecici -Pattern ([regex]::Escape($ad)) | Select-Object -First 1).Line -split "\s+")[0]
$gercek = (Get-FileHash $dosya -Algorithm SHA256).Hash
if ($gercek -ieq $beklenen) { "ESLESTI: dosya gercek" } else { "UYUSMUYOR: calistirma"; "beklenen $beklenen"; "bulunan  $gercek" }
```

**UYUSMUYOR** yazarsa dosyayı çalıştırma. Sil, yeniden indir; yine tutmazsa [bize bildir](https://github.com/yigityildiz0/kadran/issues).

## 6. Kurulumdan sonra ilk adımlar

1. **Tepsi simgesi.** Saatin yanında küçük bir kadran belirir. En dar limitine göre kendini çizer. Göremiyorsan **^** okuna tıkla ve simgeyi dışarı sürükle. Sol tık açılır pencereyi, sağ tık canlı sayılarla bir menüyü açar.
2. **Bağla sekmesi.** Pencereyi aç (açılır penceredeki genişlet düğmesi ya da tepsi menüsü), **Bağla**'ya git ve **Tara**'ya bas. Kadran bilgisayarında nelerin kurulu olduğuna bakar.
3. **Platformlarını bağla.** Her platformun kendi kartı var:
   - **Claude (Claude Code):** Kadran, Claude Code'un `settings.json` dosyasındaki `statusLine` ayarında yapacağı değişikliğin farkını gösterir. Mevcut komutun değiştirilmez, zincire eklenir ve tarihli bir yedek alınır. Onay düğmesine bas, sonra Claude Code'u yeniden başlat. O zamana kadar Claude sayıları boş kalır.
   - **Codex:** Codex uygulaması kuruluysa kendiliğinden bulunur. Yapacak bir şey yok.
   - **Antigravity (`agy`):** varsayılan kapalı. İzne bağlı, çünkü `agy usage` çalıştırmak üçüncü taraf politikası açısından risk taşıyabilir; kart bunu açıklar.
   - **DeepSeek:** bakiye API anahtarını yapıştır. Windows Kimlik Bilgileri Yöneticisi'nde saklanır.
   - **OpenCode ve DeepSeek Harness:** tek bir **Bağla** düğmesi yerel kullanım sayacını açar (okunacak bir kota yoktur). Yalnız oturum ve token sayıları okunur.
4. Sayılar bir dakika içinde gelir. Maliyet kartı ilk dizinlemeden sonra dolar; büyük bir günlük geçmişinde bu birkaç dakika sürebilir.

Kullanışlı tuşlar: `R` yenile, `Esc` kapat, `Ctrl+F` ayarlarda ara, ok tuşları sekmeler ve kartlar arasında gezdirir.

## 7. Güncelleme, kaldırma ve verinin yeri

### Güncelleme

Yeni sürümün kurulum dosyasını çalıştır. Eski bir kurulum bulunursa kurulum iki seçenek sunar ve ilkini, "yüklemeden önce kaldır"ı, önceden seçer. Ayarlarının ve bağlantılarının olduğu gibi kalması için **kaldırma işlemini gerçekleştirme** seçeneğini seçip devam et. Servis durdurulur, dosyaların üzerine yazılır, servis yeniden başlar. Sessiz kurulumda (`/S`) kurulum her zaman üzerine yazar.

Taşınabilir sürümde: klasörün içeriğini değiştir (dosyalar kullanımda olmasın diye önce `.\kadran.exe durdur`). Scoop'ta: `scoop update kadran`.

### Kaldırma

**Ayarlar > Uygulamalar > Yüklü uygulamalar > Kadran > Kaldır.** Kaldırıcıda **Uygulama verilerini sil** kutusu bulunur; **varsayılan olarak işaretsizdir.**

| | Kutu işaretsiz (varsayılan) | Kutu işaretli |
|---|---|---|
| Program dosyaları, Başlat menüsü kısayolu, kaldırma girdisi | silinir | silinir |
| Servis (`KadranServis` görevi, `Run` yedeği), çalışan servis | durdurulur ve silinir | durdurulur ve silinir |
| Claude Code `statusLine` bağlantısı | özgün komutuna geri alınır (tarihli yedekle) | geri alınır |
| Ayarlar (`%APPDATA%\Kadran`) ve geçmiş (`%LOCALAPPDATA%\Kadran`) | **korunur** | silinir |
| Kimlik Bilgileri Yöneticisi'ndeki API anahtarları (`Kadran/*`) | **korunur** | silinir |

Sessiz kaldırma:

```powershell
$u = Join-Path $env:LOCALAPPDATA "Programs\Kadran\uninstall.exe"
Start-Process $u -ArgumentList "/S" -Wait            # verini korur
Start-Process $u -ArgumentList "/S /VERISIL" -Wait   # veriyi ve anahtarları da siler
```

### Verinin yeri

| Ne | Nerede |
|---|---|
| Anlık görüntü dosyaları (`anlik.json`, `ajanlar.json`, `maliyet.json`), geçmiş veritabanı, günlükler | `%LOCALAPPDATA%\Kadran` |
| Ayarlar (`ayarlar.toml`) | `%APPDATA%\Kadran` |
| Girdiğin API anahtarları | Windows Kimlik Bilgileri Yöneticisi, `Kadran/...` adlı girdiler |
| Web görünümü önbelleği | `%LOCALAPPDATA%\io.github.yigityildiz0.kadran` |

İçine bakmak için `%LOCALAPPDATA%\Kadran` yolunu Dosya Gezgini adres çubuğuna yapıştır. Oradaki hiçbir şey bilgisayarından çıkmaz.

## 8. Cetvel ya da Burette'ten geçiş

Kadran, **Cetvel**'in (ve GitHub'daki **Burette** projesinin) yeni adı; eski depo adresi yeni adrese yönlenir. Elle yapman gereken bir şey yok:

- Kadran kurulumunu çalıştırman yeter. Kurulum senin yerine `kadran gecis` komutunu çalıştırır.
- Verin **kendiliğinden taşınır**: `%LOCALAPPDATA%\Kadran` ve `%APPDATA%\Kadran`. Eski `Cetvel` klasörleri yeni yere işaret eden bağlantı klasörleri (junction) olarak kalır; böylece eski araçlar çalışmayı sürdürür. Hiçbir şey silinmez.
- Eski servis görevi, eski oturum açılışı kaydı, eski kısayollar ve eski program dosyaları kaldırılır. "Windows ile başlat" açıksa aynı tercih yeni uygulamaya aktarılır.
- Önceden kaydettiğin anahtarlar okunmaya devam eder; yenileri `Kadran/...` adıyla kaydedilir.
- **Güncelledikten sonra şunu yap:** **Bağla** sekmesini aç ve Claude köprüsünü yeniden uygula. Eski köprü artık var olmayan `cetvel.exe`'ye işaret ediyordu; Bağla onu tanır ve özgün komutunu koruyarak yeni yola çevirir. Bir MCP istemcisine `cetvel mcp` kaydettiysen `kadran mcp` olarak değiştir.
- Eski web görünümünde saklanan görünüm tercihlerin (tema, vurgu) bir kez sıfırlanır; `ayarlar.toml` içindeki gerçek ayarlar korunur. `%LOCALAPPDATA%\dev.cetvel.masaustu` altındaki eski web görünümü önbelleği kendiliğinden silinmez, istersen elle silebilirsin.

Geçişi istediğin zaman kendin de çalıştırabilirsin: `kadran gecis`. İki kez çalıştırmak güvenlidir.

## 9. WebView2

Uygulama penceresini Microsoft Edge WebView2 çizer. Windows 11'de hazırdır. Windows 10'da yoksa kurulum Microsoft'un küçük önyükleyicisini indirir; bunun için bir kez internet gerekir. Çevrimdışıysan önce Microsoft'un WebView2 sayfasından **Evergreen Standalone** kurulum dosyasını kur, sonra Kadran kurulumunu çalıştır. Kadran'ın tepsi simgesi ve menüsü yerel olarak çizilir ve WebView2 istemez; yalnız pencere ister.

## 10. Sessiz kurulum ve kurulum seçenekleri

| Seçenek | Anlamı |
|---|---|
| `/S` | Sessiz: pencere yok, soru yok, dil sistem diline göre seçilir |
| `/P` | Pasif: yalnız ilerleme çubuğu |
| `/D=<klasör>` | Kurulum klasörü. **En sonda** ve tırnaksız yazılır: `Kadran-x64-setup.exe /S /D=C:\Araclar\Kadran` |
| `/R` | `/S` ya da `/P` ile: kurulum bitince uygulamayı başlat |

```powershell
Start-Process .\Kadran-x64-setup.exe -ArgumentList "/S" -Wait
& "$env:LOCALAPPDATA\Programs\Kadran\kadran.exe" durum; "cikis kodu: $LASTEXITCODE"   # 0 = servis calisiyor
```

Kurulum dosyasını yükseltilmiş (yönetici) terminalden değil, oturum açmış normal kullanıcı olarak çalıştır; yoksa servis görevi o başka hesap için kaydolabilir.
