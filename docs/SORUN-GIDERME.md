# Kadran sorun giderme

> English: [TROUBLESHOOTING.md](TROUBLESHOOTING.md) · [README](../README.tr.md) sayfasına dön · Kurulum rehberi: [KURULUM.md](KURULUM.md)

**Bu sayfa nasıl kullanılır.** Belirtiyi tabloda bul. Son sütun, Claude'una (ya da Codex'e, ya da PowerShell çalıştırabilen herhangi bir ajana) yapıştırabileceğin bir cümledir; kontrolü o yapar. Tablonun altında her durum için kendin yapabileceğin adımlar da var.

İstemlerde `kadran.exe`, `%LOCALAPPDATA%\Programs\Kadran\kadran.exe` demektir. Taşınabilir zip kullanıyorsan zip'i çıkardığın klasörün yolunu ver.

Aşağıdaki güvenlik cümlesini her istemin sonuna ekle. Ajanın dokunmaması gereken şeylere dokunmasını önler:

```text
Token, çerez, parola ya da API anahtarı okuma, yazdırma veya gönderme; ben söylemedikçe SmartScreen, antivirüs ya da Claude ayarlarını değiştirme.
```

Tabloda yok mu? Şunu yapıştır: *"https://github.com/yigityildiz0/kadran/blob/main/docs/SORUN-GIDERME.md dosyasını oku ve bu Kadran sorunumda bana yardım et: (gördüğünü anlat)."*

## Belirti, neden, ajanına ne söyleyeceksin

| # | Belirti | Olası neden | Claude'una (ya da ajanına) şunu söyle |
|---|---|---|---|
| 1 | Windows "Windows bilgisayarınızı korudu" diyor ve kurulum dosyasını çalıştırmıyor | Uygulama henüz kod imzalı değil; SmartScreen tanımıyor | "Kadran kurulum dosyası SmartScreen'e takıldı. İndirilenler klasöründeki dosyanın SHA-256 değerini https://github.com/yigityildiz0/kadran/releases/latest/download/SHA256SUMS.txt ile karşılaştır ve tutup tutmadığını söyle. SmartScreen ya da antivirüs ayarlarını değiştirme." |
| 2 | Kadran penceresi boş ya da hiç açılmıyor; tepsi simgesi çalışıyor | Microsoft WebView2 eksik ya da bozuk | "Kadran penceresi açılmıyor. Microsoft Edge WebView2 Runtime kurulu mu bak (HKLM WOW6432Node, HKLM ve HKCU altındaki EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5} anahtarı, pv değeri). Yoksa Microsoft'un WebView2 sayfasındaki Evergreen kurulum dosyasını kurmamı söyle, başka hiçbir siteden bir şey kurdurma." |
| 3 | Tepside Kadran simgesi yok | Simge ^ okunun arkasında gizli ya da uygulama çalışmıyor | "Kadran'ın tepsi simgesi görünmüyor. kadran-masaustu.exe çalışıyor mu bak (Get-Process). Çalışmıyorsa %LOCALAPPDATA%\Programs\Kadran içinden başlat. Çalışıyorsa simgenin büyük olasılıkla ^ okunun arkasında olduğunu söyle. Başka bir şeyi değiştirme." |
| 4 | "Servis kapalı" şeridi ya da `kadran durum` 3 koduyla çıkıyor | Arka plan servisi kayıtlı değil ya da durmuş | "kadran.exe durum çalıştır ve çıktıyı göster. Çıkış kodu 3 ise kadran.exe kur --baslat çalıştır, 5 saniye bekle, durum komutunu tekrar çalıştır ve servisin çalışıp çalışmadığını söyle. %LOCALAPPDATA%\Kadran\gunluk altındaki en yeni dosyada hata varsa sır yazdırmadan özetle." |
| 5 | Claude kartı boş ya da hiç okunmadığını söylüyor | statusLine köprüsü henüz uygulanmadı ya da Claude Code yeniden başlatılmadı | "Kadran'da Claude sayıları gelmiyor. Claude Code ayar dosyamdan yalnız statusLine komutunu göster, dosyanın başka hiçbir yerini gösterme, ve komutun Kadran'ın kopru statusline komutuyla başlayıp başlamadığını söyle. Başlamıyorsa Kadran'ın Bağla sekmesinde Claude düğmesine basıp Claude Code'u yeniden başlatmamı söyle. Dosyayı kendin düzenleme." |
| 6 | Codex kartı okunamadığını söylüyor | Codex uygulaması kurulu değil, eski ya da app-server cevap vermedi | "Kadran Codex'i okuyamıyor. codex.exe var mı bak (Get-Command codex ve %LOCALAPPDATA%\OpenAI\Codex\bin), codex --version çalıştır, sonra kadran.exe oku --codex çalıştırıp sonucu göster. Codex'in kimlik dosyasını açma." |
| 7 | Antigravity kartı "Kapalı" diyor ya da izin istiyor | `agy` okuması bilerek izne bağlı | "Kadran Antigravity okuma izninin kapalı olduğunu söylüyor. agy kurulu mu bak (Get-Command agy, agy --version) ve izni Kadran'ın Bağla sekmesinde nasıl açacağımı anlat. agy usage komutunu kendin çalıştırma, izni benim yerime açma." |
| 8 | Ultra'dayım ama 5 saatlik pencere görünüyor | Eski sürüm (0.3.0 öncesi) Ultra'da olmayan bir pencere tahmin ediyordu | "Kadran'da 5 saatlik pencere görünüyor ama Claude Ultra kullanıyorum. kadran.exe --version çalıştır. Sürüm 0.3.0'dan düşükse ya da kurulum klasörünün adı hâlâ Cetvel ise https://github.com/yigityildiz0/kadran/blob/main/AGENT-INSTALL.md yönergelerini izleyerek Kadran'ı güncelle." |
| 9 | Maliyet kartı boş | Günlüklerin ilk dizinlemesi sürüyor ya da maliyet taraması kapalı | "Kadran'ın maliyet kartı boş. kadran.exe durum servisi çalışıyor gösteriyor mu bak; %LOCALAPPDATA%\Kadran\maliyet.json var mı ve en son ne zaman değişti? Büyük günlük geçmişi ilk seferde yaklaşık 10 dakika sürer; dosya yakın zamanda değiştiyse sadece beklememi söyle." |
| 10 | Kadran beklediğimden fazla işlemci kullanıyor | İlk maliyet dizinlemesi, çok sayıda meşgul ajan oturumu ya da açık pencerenin yenilenmesi | "Kadran çok işlemci kullanıyor gibi. kadran.exe ve kadran-masaustu.exe için CPU süresini 60 saniye arayla iki kez ölç (Get-Process) ve her biri için tek çekirdeğin ortalama yüzdesini söyle. Boşta normal değer %1'in altı. Hiçbir şeyi sonlandırma." |
| 11 | ARM64 bilgisayarım var, açılmıyor ya da doğru dosyayı aldığımdan emin değilim | Yanlış dosya (ARM64'te x64 ya da x86) ya da az denenmiş bir derlemede hata | "ARM64 Windows bilgisayarım var. Mimarimi [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture ile ve hangi Kadran'ın kurulu olduğunu kontrol et. Açılışta çöküyorsa %LOCALAPPDATA%\Kadran\gunluk altındaki en yeni dosyayı ve kadran-masaustu.exe için Uygulama olay günlüğü kaydını topla, ikisini kişisel yol içermeyecek biçimde bir GitHub sorunu için özetle." |
| 12 | Cetvel ya da Burette'ten güncelledim: eski klasörler, eski servis ya da bozuk Claude köprüsü | Geçiş sonuna kadar çalışmadı ya da eski köprü hâlâ cetvel.exe'yi gösteriyor | "Cetvel'den Kadran'a güncelledim. kadran.exe gecis çalıştır. Sonra %LOCALAPPDATA%\Cetvel klasörünün %LOCALAPPDATA%\Kadran'a giden bir junction olduğunu (Get-Item, LinkType), eski CetvelServis görevinin gittiğini (schtasks /Query /TN CetvelServis) kontrol et ve geriye ne kaldığını söyle. Hiçbir veriyi silme." |
| 13 | Kadran'ı kaldırdım ama diskte hâlâ veri var | Kaldırırken "Uygulama verilerini sil" işaretlenmezse veri korunur | "Kadran'ı kaldırdım ve verisi de gitsin istiyorum. %LOCALAPPDATA%\Kadran, %APPDATA%\Kadran, %LOCALAPPDATA%\io.github.yigityildiz0.kadran, Cetvel klasörleri ve Kimlik Bilgileri Yöneticisi'ndeki Kadran/ ile Cetvel/ girdilerinde ne kaldığını listele. Listeyi göster, silmeden önce onayımı bekle. Junction klasörlerini rmdir ile kaldır, özyinelemeli silmeyle asla." |
| 14 | Sayılar eski görünüyor ("son okuma 39 dk önce") | Bilgisayar uykudaydı, bir platform hata verdi ya da servis durmuş | "Kadran eski sayılar gösteriyor. kadran.exe durum --json çalıştır; her havuz için son okuma zamanını ve varsa hata türünü söyle, servisin çalışıp çalışmadığını da. Durmuşsa kadran.exe kur --baslat ile başlat." |
| 15 | Port çakışması ya da günlükte "servis başlatılamıyor" | Başka bir program 43117 portunu kullanıyor | "Kadran servisi başlamıyor. 127.0.0.1:43117 üzerinde başka bir şey dinliyor mu bak (Get-NetTCPConnection -LocalPort 43117) ve hangi program olduğunu söyle. Kadran normalde boş bir portu kendisi seçip %LOCALAPPDATA%\Kadran\baglanti.json dosyasına yazar; bu dosya var mı göster." |
| 16 | Bildirim gelmiyor | Bildirimler Kadran'da ya da Windows'ta kapalı, ya da sessiz saat | "Kadran bildirim göstermiyor. Windows Ayarlar > Sistem > Bildirimler'de Kadran'a izin verilip verilmediğini nereden kontrol edeceğimi söyle ve Kadran'ın Ayarlar > Bildirimler bölümünde sessiz saatler olduğunu hatırlat. Windows ayarlarımı değiştirme." |

## Her durum için kendin yapabileceklerin

### 1. SmartScreen

[SHA-256'yı doğruladıktan](KURULUM.md#5-doğrulama-indirmeyi-sha-256-ile-doğrula) sonra **Ek bilgi**'ye, sonra **Yine de çalıştır**'a tıkla. SmartScreen'i kapatma. Değerler tutmuyorsa dosyayı sil ve yeniden indir.

### 2. WebView2 eksik

Windows 11'de hazır gelir. Windows 10'da kurulum, yoksa indirir; çevrimdışı bilgisayarlarda Microsoft'un WebView2 sayfasındaki **Evergreen Standalone** kurulum dosyası gerekir. Tepsi simgesi ve menüsü WebView2 istemez; yalnız pencere ister. Windows 10'dasın ve pencere boş kalıyorsa WebView2'yi kur ya da onar, sonra Kadran'ı yeniden aç.

### 3. Tepside simge yok

Saatin yanındaki **^** okuna tıkla; Kadran kadranını görev çubuğuna sürükle. Orada yoksa Başlat menüsünden **Kadran**'ı aç. Windows 11'de **Ayarlar > Kişiselleştirme > Görev çubuğu > Diğer sistem tepsisi simgeleri** de bakılacak yer.

### 4. Servis kapalı

Uygulamadaki (tepsi menüsünde de var) **Servisi başlat** düğmesine bas ya da:

```powershell
$k = Join-Path $env:LOCALAPPDATA "Programs\Kadran\kadran.exe"
& $k kur --baslat       # servisi kaydeder (Görev Zamanlayıcı, olmazsa oturum açılışı kaydı) ve başlatır
& $k durum; "cikis kodu: $LASTEXITCODE"   # 0 = çalışıyor, 3 = durmuş
```

Günlükler `%LOCALAPPDATA%\Kadran\gunluk` altında. Servis yükseltilmiş terminalden başlatılmışsa normal kullanıcı onu durduramaz: yükseltilmiş terminalde `kadran.exe durdur`, sonra normal terminalde `kadran.exe kur --baslat` çalıştır.

### 5. Claude sayıları gelmiyor

Claude'un sayıları Claude Code'un `statusLine` özelliğinden gelir; bu yüzden Kadran'ın orada küçük bir köprüye ihtiyacı var.

1. Kadran'ı aç, **Bağla**'ya git, Claude kartını bul.
2. Gösterdiği farkı oku. Mevcut komutun değiştirilmez, zincire eklenir. Onay düğmesine bas; tarihli bir yedek alınır.
3. Claude Code'u yeniden başlat ve bir mesaj gönder. Claude Code limit bilgisini ancak ilk yanıttan sonra verir ve yalnız Claude aboneliğinde (Pro, Max, Ultra); API anahtarıyla kullanımda vermez.

### 6. Codex okunamıyor

Kadran, Codex uygulamasının yerel `app-server`'ıyla konuşur. Codex uygulamasının kurulu ve güncel olduğundan ve bir kez oturum açtığından emin ol. Elle dene:

```powershell
& (Join-Path $env:LOCALAPPDATA "Programs\Kadran\kadran.exe") oku --codex
```

### 7. Antigravity izni

`agy` okuması bilerek **izne bağlıdır**, çünkü `agy usage` çalıştırmak üçüncü taraf politikası açısından risk taşıyabilir. Bunu kabul ediyorsan **Bağla** sekmesinde **Antigravity (agy) okuma izni**'ni aç. Kadran önce sorar ve `hub_*.json` dosyalarını hiç açmaz.

### 8. Ultra'da 5 saatlik pencere

Claude Ultra'da 5 saatlik limit yoktur. 0.3.0 öncesi sürümler hayalet bir pencere gösterebiliyordu. 0.3.0 ya da üstüne güncelle ([KURULUM.md](KURULUM.md)). Kadran 0.3.0 planını algılar ve olmayan pencereyi gizler. Plan henüz kesinleşmediyse "Ultra · doğrulama bekleniyor" yazabilir.

### 9. Maliyet boş

İlk çalıştırmada Claude ve Codex günlüklerin düşük öncelikle dizinlenir. Çok büyük geçmişte (testimizde 8 GB yaklaşık 9,5 dakika sürdü) bu biraz zaman alır; kart kendiliğinden dolar. Ayarlar'da **maliyet taramasını** kapattıysan kart bilerek boş kalır. Maliyet "API eşdeğeri" diye etiketlidir: abonelikte bu senin faturan değildir.

### 10. Yüksek işlemci kullanımı

Boşta normal değer, kaç ajanın meşgul olduğuna göre tek çekirdeğin %0,02'si ile yaklaşık %1'i arasıdır. İlk maliyet dizinlemesi ve açık pencere kısa süre yükseltir. Yüksek kalıyorsa kaç Claude ya da Codex oturumunun açık olduğuna bak, sonra 10. satırdaki istemin çıktısıyla bir sorun aç.

### 11. ARM64 ve x86

Mimarini kontrol et: `[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture`. Eşleşen dosyayı kullan ([KURULUM.md](KURULUM.md#1-hangi-dosya-bana-uygun)). ARM64 ve x86 CI'da derleniyor ve deneniyor ama gerçek cihazlarda az kullanıldı; sorun görürsen lütfen bildir.

### 12. Cetvel ya da Burette'ten geçiş

`kadran gecis` çalıştır (iki kez çalıştırmak güvenli). Sonra **Bağla**'yı aç ve Claude köprüsünü yeniden uygula; çünkü eskisi `cetvel.exe`'yi gösteriyordu. Bir MCP istemcisine `cetvel mcp` kaydettiysen `kadran mcp` olarak değiştir. Ayrıntılar: [KURULUM.md bölüm 8](KURULUM.md#8-cetvel-ya-da-buretteten-geçiş).

### 13. Kaldırdıktan sonra kalan veri

Kaldırırken **Uygulama verilerini sil** işaretlenmezse ayarların, geçmişin ve kayıtlı anahtarların kalır. Kendin silmek için:

```powershell
$k = Join-Path $env:LOCALAPPDATA "Programs\Kadran\kadran.exe"
if (Test-Path $k) { & $k kaldir --veri-sil }   # yalnız Kadran hâlâ kuruluysa
# değilse elle sil (önce Kadran'ı kapat):
#   %LOCALAPPDATA%\Kadran   %APPDATA%\Kadran   %LOCALAPPDATA%\io.github.yigityildiz0.kadran
#   Kimlik Bilgileri Yöneticisi'nde Kadran/... ya da Cetvel/... adlı girdiler
```

Eski `Cetvel` klasörleri **junction** (bağlantı klasörü) olabilir. Junction'ı `cmd /c rmdir "%LOCALAPPDATA%\Cetvel"` ile kaldır; PowerShell'de özyinelemeli silmeyle asla silme.

### 14. Eski sayılar

Bir platform okunamayınca Kadran kartı soluklaştırır ve "son okuma X dk önce" yazar. Uykudan ya da ağ kopmasından sonra kendiliğinden toparlanır; zorlamak için yenile düğmesine (ya da `R`'ye) bas. İlk başarısız okuma bilerek gizlenir, hata ancak tekrarlayan başarısızlıkta görünür.

### 15. Port çakışması

Yerel API yalnız `127.0.0.1:43117` üzerinde dinler. Port doluysa servis boş bir port seçer ve `%LOCALAPPDATA%\Kadran\baglanti.json` dosyasına yazar. Sabit port için `%APPDATA%\Kadran\ayarlar.toml` içine yaz:

```toml
[http]
port = 43117
otomatik_port = true   # false: port doluysa servis başlamaz
```

Sonra `kadran durdur` ve `kadran kur --baslat` çalıştır.

### 16. Bildirim yok

Bildirimler Başlat menüsündeki Kadran kısayoluna bağlıdır; kısayol silindiyse `kadran kur` yeniden oluşturur. **Windows Ayarlar > Sistem > Bildirimler > Kadran**'a, Odak yardımı ya da Rahatsız etme kipine ve Kadran'ın kendi **Ayarlar > Bildirimler** bölümüne bak (anahtar, eşikler, sessiz saatler: sessiz saatte tutulan uyarılar saatler bitince gelir).

## Hâlâ çözülmediyse

[Sorun aç](https://github.com/yigityildiz0/kadran/issues). Kadran sürümünü (`kadran.exe --version`), Windows sürümünü ve mimarini, en yeni günlük dosyasının ilgili satırlarını ekle. Önce kişisel bilgileri sil; Kadran günlüğe anahtar ya da token yazmaz, ama yine de kontrol et.
