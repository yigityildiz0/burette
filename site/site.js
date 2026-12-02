/* Kadran tanıtım sitesi: bağımlılıksız, dış istek yok. Dil, tema, akıllı indirme ve iki etkileşimli oyuncak. */
(() => {
  "use strict";
  const TR = {
 "skip": "İçeriğe geç",
 "nav_features": "Özellikler",
 "nav_try": "Dene",
 "nav_compare": "Kıyas",
 "nav_install": "Kurulum",
 "nav_faq": "SSS",
 "nav_demo": "Canlı demo",
 "eyebrow": "Windows · ücretsiz · açık kaynak",
 "h1": "Tüm yapay zekâ limitlerin tek kadranda.",
 "lead": "Kadran tepside durur; Claude Code, Codex, Antigravity, DeepSeek ve OpenCode limitlerinden ne kadarının kaldığını, ne hızla harcadığını ve sıfırlamaya kadar yetip yetmeyeceğini gösterir.",
 "try_demo": "Canlı demoyu dene",
 "other_dl": "Diğer indirmeler ve hangisi bana uygun",
 "dl_caption": "Tüm Kadran indirmeleri",
 "c_arch": "Mimari",
 "c_files": "Dosyalar",
 "t_setup": "kurulum",
 "t_zip": "taşınabilir zip",
 "d_x64": "Çoğu bilgisayar ve dizüstü",
 "t_setup2": "kurulum",
 "t_zip2": "taşınabilir zip",
 "d_arm": "Snapdragon X, Snapdragon'lı Surface",
 "t_setup3": "kurulum",
 "t_zip3": "taşınabilir zip",
 "d_x86": "32 bit Windows 10",
 "which_hint": "Emin değil misin? Ayarlar, Sistem, Hakkında sayfasında Sistem türü satırına bak ya da PowerShell'de şunu çalıştır:",
 "which_map": "X64, Arm64 ya da X86 yazar. Sağlama toplamları: ",
 "demo_data": "Uygulamanın içindeki demo verisi, gerçek hesap değil.",
 "f_eyebrow": "Ne yapar",
 "f_h2": "Limitini, o seni bulmadan bil.",
 "f_lead": "Beş ayrı panel yerine sessiz tek uygulama. Yalnız okur, yerelde çalışır, küçüktür.",
 "f1_t": "Akıllı plan algılama",
 "f1_p": "Planını kendisi bulur ve yalnız var olan pencereleri gösterir. Ultra'da 5 saatlik limit yoktur, gösterilmez. Plus ve Max'ta vardır, gösterilir.",
 "f2_t": "Tempo ve risk",
 "f2_p": "Yedekte mi, planında mı, önde mi? Sıfırlamaya kadar yeter mi; yetmiyorsa ne zaman biter, bunun olasılığı ne?",
 "f3_t": "Tüm platformlar tek yerde",
 "f3_p": "Claude Code, Codex, Antigravity, DeepSeek bakiyesi, bir de OpenCode ve DeepSeek Harness için yerel sayaçlar. Model başına alt limitler kendi çubuğunu alır.",
 "f4_t": "Dürüst etiketli maliyet",
 "f4_p": "Yerel günlüklerinden token sayısı ve dolar tahmini; \"API eşdeğeri\" diye etiketli: aynı kullanımın API fiyatıyla ne tutacağı, senin faturan değil.",
 "f5_t": "Canlı tepsi simgesi ve menü",
 "f5_p": "Simge en dar limitine göre kendini çizer. Tepsi menüsü canlı sayıları, en dar olan üstte, listeler.",
 "f6_t": "Senin tarzında",
 "f6_p": "4 görsel stil, 6 vurgu rengi, açık, koyu ve yüksek kontrast temalar, 11 dil. Hiçbir şey kırpılmaz: düzen yer değiştirir.",
 "f7_t": "Klavye ve ekran okuyucu dostu",
 "f7_p": "Doğru roller, odak yönetimi, zorunlu renkler ve azaltılmış hareket. Durum yalnız renkle gösterilmez.",
 "f8_t": "Ajanların için",
 "f8_p": "Yerleşik MCP sunucusu ve Claude Code statusLine köprüsü. Bir ajan uzun işe girmeden \"hangi havuzda yer var?\" diye sorabilir.",
 "f9_t": "Tasarım gereği gizli",
 "f9_p": "OAuth token'ı, çerez ya da tarayıcı profili okunmaz. Modele istek gitmez. Hesap yok, telemetri yok. Her şey bilgisayarında kalır.",
 "f10_t": "Bilgisayarına hafif",
 "f10_p": "Tek makinede ölçüldü: servis boşta tek çekirdeğin %0,02'sini ve 3,8 MB kullanır (tüm tarayıcılar açıkken 11 MB). Tepsi konağı 3,4 MB tutar.",
 "p_eyebrow": "Dene",
 "p_h2": "Kadran'ın nasıl düşündüğünü gör.",
 "p_lead": "Bu iki oyuncak, uygulamayla aynı kuralları kullanır. Sürükle, değiştir, kadrana bak.",
 "pace_t": "7 günlük pencerede tempo",
 "pace_used": "Şimdiye kadar kullanılan",
 "pace_elapsed": "Pencerenin geçen süresi",
 "pace_note": "Kadrandaki çentik, eşit hızla gitseydin olacağın yerdir. 2 puan içinde \"planında\" sayılır. Pencerenin ilk %3'ünde tempo gösterilmez: veri az.",
 "plan_t": "Yalnız var olan pencereler",
 "s_eyebrow": "Ekranlar",
 "s_h2": "Sakin, yoğun, okunaklı.",
 "s_lead": "Tüm görüntüler uygulamanın içindeki demodur; kişisel hiçbir şey yok. Gerçeğiyle canlı demoda oynayabilirsin.",
 "tab_now": "Ana pencere",
 "tab_popup": "Açılır pencere",
 "tab_ultra": "Ultra plan",
 "tab_connect": "Bağla",
 "tab_settings": "Ayarlar",
 "h_eyebrow": "Nasıl çalışır",
 "h_h2": "Küçük bir servis, çok görünüm.",
 "h_lead": "Arka plan servisi her platformu kendi resmî yerel arayüzünden okur, her pencerenin ne zaman biteceğini tahmin eder ve tek bir anlık görüntü yayınlar. Tepsi, pencere ve MCP sunucusu aynı görüntüyü okur; yani birbirinden farklı sayı göstermez.",
 "src1": "statusLine köprüsü",
 "src3": "usage, izinle",
 "src4": "bakiye API, kendi anahtarın",
 "src5": "yerel sayaç",
 "svc": "Kadran servisi",
 "svc_a": "okur, tahmin eder, tempoyu yorumlar",
 "svc_b": "plan algılama · tempo ve risk · maliyet",
 "svc_c": "sessiz: olaylar arasında uyur",
 "out1": "Tepsi simgesi + canlı menü",
 "out2": "Açılır pencere ve ana pencere",
 "out3": "Ajanlar için MCP sunucusu",
 "out4": "Yerel JSON dosyaları",
 "flow_foot": "Token ya da çerez okunmaz. Modele istek gönderilmez. Telemetri yok.",
 "g_eyebrow": "Dürüst özet",
 "g_h2": "İyi yanlar, kötü yanlar.",
 "g_lead": "Kötü yanları kendin bulmaktansa bizden duymak daha iyi.",
 "good_t": "İyi",
 "good1": "<b>Yalnız okur.</b> Token, çerez ve tarayıcı profili yok; modele istek de yok, yani ölçmek kotanı harcamaz.",
 "good2": "<b>Yerel.</b> Hesap yok, telemetri yok. Veriler kullanıcı klasörlerinde kalır.",
 "good3": "<b>Hafif.</b> Ajan ve maliyet tarayıcısı kapalıyken boşta tek çekirdeğin %0,020-0,025'i ve 3,8 MB; yoğun makinede varsayılanlarla %0,9 ve 11,4 MB (önceki sürüm: %0,38 ve 11 MB).",
 "good4": "<b>Belirsizlik konusunda dürüst.</b> Tahminler etiketli, maliyet \"API eşdeğeri\" der, okunamayan havuz bunu söyler.",
 "bad_t": "Kötü",
 "bad1": "<b>Kod imzalı değil.</b> SmartScreen ilk çalıştırmada uyarır. SHA-256 değerlerini yayımlıyoruz.",
 "bad2": "<b>Yalnız Windows.</b> macOS ya da Linux sürümü yok.",
 "bad3": "<b>ARM64 ve x86</b> CI'da derleniyor ama gerçek cihazlarda az denendi.",
 "bad4": "<b>Ölçümler tek makineden.</b> Seninkinde farklı çıkabilir.",
 "bad5": "<b>Tahminler deneysel.</b> Kendi güvenilirlik kapımızı henüz geçmedi; ipucu say.",
 "bad6": "<b>CodexBar'dan az sağlayıcı:</b> token ya da çerez gerektiren her şey bilerek kapsam dışı.",
 "k_eyebrow": "Kıyas",
 "k_h2": "Kadran ve CodexBar.",
 "k_lead": "Kadran, macOS'un güzel menü çubuğu uygulaması CodexBar'ın arkasındaki fikrin Windows'a odaklı bir yorumu. CodexBar çok daha fazla sağlayıcıyı kapsıyor ve bazılarında tarayıcı çerezini ya da OAuth dosyasını okuyabiliyor. Kadran ters tercih yapar: daha az kaynak, hiçbir sır okunmaz.",
 "k_caption": "Kadran'ın CodexBar ve Cetvel 0.2 ile kıyası",
 "r1": "Platform",
 "r2": "Yazıldığı dil",
 "r3": "Sağlayıcılar",
 "r3a": "Çok sayıda",
 "r3b": "Claude, Codex ve birkaç tane daha",
 "r3c": "Claude Code, Codex, Antigravity, DeepSeek, OpenCode, OpenAI uyumlu her /quota ucu",
 "r4": "Token ya da çerez okur mu",
 "r4a": "Bazı kaynaklarda okur",
 "r4b": "Hayır",
 "r4c": "Hayır, tasarım gereği",
 "r5": "Plana duyarlı pencereler",
 "r5a": "Veri güdümlü",
 "r5b": "Ultra'da hayalet 5 saatlik pencere gösteriyordu",
 "r5c": "Planı algılar, olmayan pencereyi gizler",
 "r6": "Tempo ve risk",
 "yes": "Var",
 "r6b": "Yalnız tahmin",
 "yes2": "Var",
 "r7": "Maliyet görünümü",
 "yes3": "Var",
 "no1": "Yok",
 "r7c": "Var, \"API eşdeğeri\" diye etiketli",
 "r8": "Boşta kaynak tüketimi",
 "r8a": "Burada ölçülmedi",
 "r8b": "Tek çekirdeğin %0,38'i, 11 MB",
 "r8c": "Tek çekirdeğin %0,02-0,9'u, 3,8-11,4 MB",
 "i_eyebrow": "Kurulum",
 "i_h2": "Üç adım, yönetici yok.",
 "i_lead": "Kullanıcı başına kurulum, /S ile sessiz kurulum; WebView2'yi yalnız bilgisayarında yoksa Microsoft'tan indirir.",
 "st1_t": "Doğru dosyayı indir",
 "st1_p": "Yukarıdaki düğme x64, ARM64 ya da x86'yı senin için seçer. Ya da ilk bölümdeki tabloyu kullan.",
 "st2_t": "Çalıştır",
 "st2_p": "Uygulama henüz kod imzalı olmadığı için SmartScreen \"Windows bilgisayarınızı korudu\" diyebilir. Ek bilgi'ye, sonra Yine de çalıştır'a tıkla. İstersen önce SHA-256'yı doğrula.",
 "st3_t": "Araçlarını bağla",
 "st3_p": "Bağla sekmesini aç, Tara'ya bas ve Claude Code, Codex ve diğerlerini bağla. Sayılar bir dakika içinde gelir.",
 "ai_t": "Ya da yapay zekân kursun",
 "ai_p": "Bunu Claude Code'a, Codex'e ya da PowerShell çalıştırabilen herhangi bir ajana yapıştır. Bağlantıdaki dosyada kesin adımlar var, sağlama toplamını doğrular ve senden hiç anahtar istemez.",
 "copy": "İstemi kopyala",
 "req_t": "Sistem gereksinimleri",
 "req_caption": "Sistem gereksinimleri",
 "req_min": "En düşük",
 "req_rec": "Önerilen",
 "req_os": "İşletim sistemi",
 "req_os_min": "Windows 10 22H2 (x64 ya da x86) veya Windows 11 (x64 ya da ARM64)",
 "req_cpu": "İşlemci",
 "req_cpu_min": "2 çekirdek",
 "req_cpu_rec": "4 çekirdek",
 "req_disk": "Disk",
 "req_disk_min": "yaklaşık 60 MB",
 "req_other": "Diğer",
 "req_webview": "WebView2 (Windows 11'de hazır; Windows 10'da kurulum indirir)",
 "req_note": "Tam rehber: ",
 "ts_link": "Sorun giderme",
 "q_h2": "Aklına gelebilecek sorular.",
 "q1": "Kadran güvenli mi?",
 "a1": "Yalnız okur. OAuth token'ı, çerez ya da tarayıcı profili okumaz, modele istek göndermez. Her şey bilgisayarında kalır ve kod açıktır (MIT veya Apache-2.0). Kurulum dosyası henüz kod imzalı değil; SHA-256 değerini SHA256SUMS.txt ile karşılaştır.",
 "q2": "Kotamı harcar mı?",
 "a2": "Hayır. Modele hiç istem göndermez. Araçlarının zaten yerelde sunduğu limit bilgisini okur.",
 "q3": "Windows neden uyarıyor?",
 "a3": "Uygulama henüz kod imzalı olmadığı için; SmartScreen bilinmeyen yayıncıları uyarır. Ek bilgi'ye, sonra Yine de çalıştır'a tıkla. Dosyanın bizim derlediğimiz olduğunu kanıtlamak istersen SHA-256 değerini karşılaştır.",
 "q4": "Hangi plan ve araçları destekliyor?",
 "a4": "Claude Code üzerinden Claude (Free, Pro, Max, Ultra), Codex (Free, Go, Plus, Pro ve diğerleri), Antigravity, DeepSeek bakiyesi, bir de OpenCode ve DeepSeek Harness için yerel kullanım sayaçları. Planlar kendiliğinden algılanır.",
 "q5": "Maliyet rakamı benim faturam mı?",
 "a5": "Hayır. Abonelikte bu bir \"API eşdeğeri\": aynı token kullanımının API fiyatıyla ne tutacağı.",
 "q6": "Mac ya da Linux sürümü var mı?",
 "a6": "Hayır, Kadran yalnız Windows. macOS'ta fikre ilham veren CodexBar projesine bak.",
 "q7": "ARM64'te ya da 32 bit Windows'ta çalışır mı?",
 "a7": "x64, ARM64 ve x86 için sürüm var. ARM64 ve x86 CI'da derleniyor ve deneniyor ama gerçek cihazlarda az kullanıldı; sorun görürsen lütfen bildir.",
 "q8": "Nasıl kaldırırım?",
 "a8": "Ayarlar, Uygulamalar, Yüklü uygulamalar, Kadran, Kaldır. \"Uygulama verilerini sil\"i işaretlemedikçe ayarların ve geçmişin korunur.",
 "q9": "Cetvel ya da Burette kullanıyordum, ne yapacağım?",
 "a9": "Kadran'ı kurman yeter. Verin kendiliğinden taşınır, hiçbir şey silinmez. Sonra Bağla sekmesini aç ve Claude köprüsünü yeniden uygula.",
 "q10": "Ne kadar?",
 "a10": "Hiçbir şey. Ücretsiz ve MIT ya da Apache-2.0 lisanslı açık kaynak.",
 "ft_rel": "Sürümler",
 "ft_chg": "Değişiklik günlüğü",
 "ft_inst": "Kurulum rehberi",
 "ft_ts": "Sorun giderme",
 "ft_demo": "Canlı demo",
 "ft_legal": "Kadran bağımsız bir projedir; Anthropic, OpenAI, Google, DeepSeek, OpenCode ya da CodexBar ile bağlantılı değildir, onlar tarafından onaylanmamıştır. Ürün adları sahiplerine aittir. MIT OR Apache-2.0 lisanslıdır."
};
  const TRATTR = {
 "navlabel": {
  "a": "aria-label",
  "v": "Ana"
 },
 "langlabel": {
  "a": "aria-label",
  "v": "Dil"
 },
 "hero_alt": {
  "a": "alt",
  "v": "Kadran açılır penceresi: Claude oturum ve haftalık limitleri, tempo ve maliyet"
 },
 "hero_alt2": {
  "a": "alt",
  "v": "Kadran açılır penceresi: Claude oturum ve haftalık limitleri, tempo ve maliyet"
 },
 "planlabel": {
  "a": "aria-label",
  "v": "Plan"
 },
 "tablabel": {
  "a": "aria-label",
  "v": "Ekranlar"
 }
};
  const REL = "https://github.com/yigityildiz0/kadran/releases/latest/download";
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const depo = {
    al(k) { try { return localStorage.getItem(k); } catch { return null; } },
    yaz(k, v) { try { localStorage.setItem(k, v); } catch { /* özel pencere, engelli depolama */ } },
  };
  const kok = document.documentElement;
  let dil = "en";
  let tema = "auto";
  let algi = { os: "windows", arch: "x64", kesin: false, osAd: "", bekle: true };

  /* ---------- dinamik metinler (iki dil) ---------- */
  const D = {
    en: {
      tema: { auto: "Auto", light: "Light", dark: "Dark" },
      temaEtiket: (t) => `Theme: ${t}. Click to change.`,
      dlBekle: "Version 0.3.0 · Windows 10 and 11 · no administrator rights · free",
      dlFor: (a) => `Download for Windows ${a}`,
      dlSub: (f) => `${f} · installer (recommended)`,
      dlWin: (a) => `Detected Windows ${a}. Not right? Open "Other downloads" below. Version 0.3.0, no administrator rights, free.`,
      dlGuess: "We could not read your processor type, so we picked x64 (most PCs). If you have an ARM or 32-bit PC, open \"Other downloads\" below.",
      dlOther: (os) => `You are on ${os}. Kadran runs on Windows 10 and 11 only. You can still download it for a Windows PC.`,
      dlOtherBtn: "Kadran is for Windows",
      dlOtherSub: "Download the x64 installer for a Windows PC",
      kopyalandi: "Copied",
      kopyalanamadi: "Could not copy. Select the text and copy it by hand.",
      baslik: "Kadran: every AI limit on one dial",
      kal: "left", yedekte: (n) => `${n}% in reserve`, planinda: "On pace", onde: (n) => `${n}% ahead`,
      yeter: "Lasts until reset", biter: (t) => `Runs out in ~${t}`, bitti: "Used up", erken: "Too early to judge", erkenAlt: "The first 3% of a window shows no pace.",
      g: "d", s: "h", dk: "m", bosluk: " ",
      pencere: "Weekly (7 days)",
      oturum: "Session (5 hours)", haftalik: "Weekly", sifirlama: (t) => `Resets in ${t}`,
      planNot: {
        max: "Max has a 5-hour session window and a weekly window, so Kadran shows both.",
        ultra: "Ultra has no 5-hour limit, so Kadran shows no 5-hour window. Some tools guess one; Kadran does not.",
        plus: "Codex Plus has a 5-hour window and a weekly window, so both are shown.",
      },
      sekme: {
        simdi: "The main window: every pool at a glance, tightest first.",
        acilir: "The popup from the tray, with pace, risk and cost.",
        ultra: "On Ultra only the weekly window appears; sub-limits get their own bars.",
        bagla: "Connect: scan, test, and see where every number comes from.",
        ayarlar: "Settings: notifications, quiet hours, thresholds and more.",
      },
    },
    tr: {
      tema: { auto: "Otomatik", light: "Açık", dark: "Koyu" },
      temaEtiket: (t) => `Tema: ${t}. Değiştirmek için tıkla.`,
      dlBekle: "Sürüm 0.3.0 · Windows 10 ve 11 · yönetici yetkisi gerekmez · ücretsiz",
      dlFor: (a) => `Windows ${a} için indir`,
      dlSub: (f) => `${f} · kurulum dosyası (önerilen)`,
      dlWin: (a) => `Windows ${a} algılandı. Yanlışsa aşağıdaki "Diğer indirmeler"i aç. Sürüm 0.3.0, yönetici yetkisi gerekmez, ücretsiz.`,
      dlGuess: "İşlemci türünü okuyamadık, çoğu bilgisayara uyduğu için x64'ü seçtik. ARM'li ya da 32 bit bir bilgisayarın varsa aşağıdaki \"Diğer indirmeler\"i aç.",
      dlOther: (os) => `${os} kullanıyorsun. Kadran yalnız Windows 10 ve 11'de çalışır. Yine de bir Windows bilgisayar için indirebilirsin.`,
      dlOtherBtn: "Kadran Windows içindir",
      dlOtherSub: "Windows bilgisayar için x64 kurulum dosyasını indir",
      kopyalandi: "Kopyalandı",
      kopyalanamadi: "Kopyalanamadı. Metni seçip elle kopyala.",
      baslik: "Kadran: tüm yapay zekâ limitlerin tek kadranda",
      kal: "kalan", yedekte: (n) => `%${n} yedekte`, planinda: "Planında", onde: (n) => `%${n} önde`,
      yeter: "Sıfırlamaya kadar yeter", biter: (t) => `~${t} sonra biter`, bitti: "Bitti", erken: "Yargılamak için erken", erkenAlt: "Pencerenin ilk %3'ünde tempo gösterilmez.",
      g: " g", s: " sa", dk: " dk", bosluk: " ",
      pencere: "Haftalık (7 gün)",
      oturum: "Oturum (5 saat)", haftalik: "Haftalık", sifirlama: (t) => `${t} sonra sıfırlanır`,
      planNot: {
        max: "Max'ta 5 saatlik oturum penceresi ve haftalık pencere var; Kadran ikisini de gösterir.",
        ultra: "Ultra'da 5 saatlik limit yok; Kadran 5 saatlik pencere göstermez. Bazı araçlar uydurma bir tane gösterir, Kadran göstermez.",
        plus: "Codex Plus'ta 5 saatlik pencere ve haftalık pencere var; ikisi de gösterilir.",
      },
      sekme: {
        simdi: "Ana pencere: tüm havuzlar bir bakışta, en dar olan başta.",
        acilir: "Tepsiden açılan pencere: tempo, risk ve maliyetle.",
        ultra: "Ultra'da yalnız haftalık pencere görünür; alt limitler kendi çubuğunu alır.",
        bagla: "Bağla: tara, test et ve her sayının nereden geldiğini gör.",
        ayarlar: "Ayarlar: bildirimler, sessiz saatler, eşikler ve daha fazlası.",
      },
    },
  };
  const d = () => D[dil];

  /* ---------- dil ---------- */
  const orijinal = new WeakMap();
  const attrOrj = new WeakMap();
  function dilUygula(yeni) {
    dil = yeni;
    kok.lang = dil;
    $$("[data-k]").forEach((el) => {
      if (!orijinal.has(el)) orijinal.set(el, el.innerHTML);
      const k = el.dataset.k;
      el.innerHTML = dil === "tr" && TR[k] != null ? TR[k] : orijinal.get(el);
    });
    Object.entries(TRATTR).forEach(([k, { a, v }]) => {
      $$(`[data-ka-${a}="${k}"]`).forEach((el) => {
        let o = attrOrj.get(el);
        if (!o) { o = {}; attrOrj.set(el, o); }
        if (o[a] == null) o[a] = el.getAttribute(a) || "";
        el.setAttribute(a, dil === "tr" ? v : o[a]);
      });
    });
    $$("[data-tr-href]").forEach((el) => {
      if (!el.dataset.enHref) el.dataset.enHref = el.getAttribute("href");
      el.setAttribute("href", dil === "tr" ? el.dataset.trHref : el.dataset.enHref);
    });
    $$("[data-dil]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.dil === dil)));
    document.title = d().baslik;
    const yz = $("#yzMetin");
    if (yz) yz.textContent = yz.dataset[dil];
    temaYaz();
    indirmeYaz();
    heroGorselleri();
    tempoGuncelle();
    planCiz();
    sekmeCiz(aktifSekme);
  }

  /* ---------- tema ---------- */
  const SIRA_TEMA = ["auto", "light", "dark"];
  function temaUygula(t) {
    tema = t;
    if (t === "auto") kok.removeAttribute("data-theme");
    else kok.setAttribute("data-theme", t);
    temaYaz();
    heroGorselleri();
    sekmeCiz(aktifSekme);
  }
  function temaYaz() {
    const b = $("#temaDugme");
    if (!b) return;
    const ad = d().tema[tema];
    b.textContent = ad;
    b.setAttribute("aria-label", d().temaEtiket(ad));
  }
  const koyuMu = () => tema === "dark" || (tema === "auto" && matchMedia("(prefers-color-scheme: dark)").matches);

  /* ---------- akıllı indirme ---------- */
  async function algila() {
    const uad = navigator.userAgentData;
    const ua = navigator.userAgent || "";
    let platform = (uad && uad.platform) || "";
    let os = "other";
    if (/windows/i.test(platform) || (!platform && /Windows/i.test(ua))) os = "windows";
    let osAd = platform || (/Android/i.test(ua) ? "Android" : /iPhone|iPad|iPod/i.test(ua) ? "iOS" : /Mac/i.test(ua) ? "macOS" : /Linux|X11/i.test(ua) ? "Linux" : "");
    if (/Android/i.test(ua)) { os = "other"; osAd = "Android"; }
    let arch = "x64";
    let kesin = false;
    if (os === "windows" && uad && typeof uad.getHighEntropyValues === "function") {
      try {
        const h = await uad.getHighEntropyValues(["architecture", "bitness"]);
        if (h.architecture === "arm") { arch = "arm64"; kesin = true; }
        else if (h.architecture === "x86") { arch = h.bitness === "32" ? "x86" : "x64"; kesin = true; }
      } catch { /* desteklenmiyor: x64 öner */ }
    }
    return { os, arch, kesin, osAd: osAd || "this system" };
  }
  const ADLAR = { x64: "x64", arm64: "ARM64", x86: "x86" };
  function indirmeYaz() {
    const dl = $("#dl");
    if (!dl) return;
    const ad = $("#dlAd"), alt = $("#dlAlt"), not = $("#dlNot");
    $$("#digerleri tr[data-mimari]").forEach((tr) => tr.classList.toggle("onerilen", algi.os === "windows" && tr.dataset.mimari === algi.arch));
    if (algi.os !== "windows") {
      dl.href = `${REL}/Kadran-x64-setup.exe`;
      dl.classList.add("pasif");
      ad.textContent = d().dlOtherBtn;
      alt.textContent = d().dlOtherSub;
      not.textContent = d().dlOther(algi.osAd);
      return;
    }
    dl.classList.remove("pasif");
    const dosya = `Kadran-${algi.arch}-setup.exe`;
    dl.href = `${REL}/${dosya}`;
    ad.textContent = d().dlFor(ADLAR[algi.arch]);
    alt.textContent = d().dlSub(dosya);
    not.textContent = algi.bekle ? d().dlBekle : algi.kesin ? d().dlWin(ADLAR[algi.arch]) : d().dlGuess;
  }

  /* ---------- hero görselleri ve ekran sekmeleri ---------- */
  function heroGorselleri() {
    $$("[data-gorsel]").forEach((img) => { img.src = `gorsel/${img.dataset.gorsel}-${dil}.png`; });
  }
  let aktifSekme = "simdi";
  const SEKMELER = {
    simdi: { ad: () => "pencere-simdi", w: 1920, h: 1200 },
    acilir: { ad: () => (koyuMu() ? "acilir-koyu" : "acilir-acik"), w: 510, h: 810, dar: true },
    ultra: { ad: () => "acilir-ultra", w: 510, h: 810, dar: true },
    bagla: { ad: () => "pencere-bagla", w: 1920, h: 1200 },
    ayarlar: { ad: () => "pencere-ayarlar", w: 1920, h: 1200 },
  };
  function sekmeCiz(k) {
    aktifSekme = k;
    const s = SEKMELER[k];
    const img = $("#sekmeResim");
    if (!img || !s) return;
    img.src = `gorsel/${s.ad()}-${dil}.png`;
    img.width = s.w; img.height = s.h;
    img.alt = d().sekme[k];
    $("#cerceve").classList.toggle("dar", !!s.dar);
    $("#sekmeYazi").textContent = d().sekme[k];
    $$("[data-sekme]").forEach((b) => {
      const sec = b.dataset.sekme === k;
      b.setAttribute("aria-selected", String(sec));
      b.tabIndex = sec ? 0 : -1;
    });
    $("#panel").setAttribute("aria-labelledby", "tab-" + k);
  }

  /* ---------- kadran (SVG) ---------- */
  const NS = "http://www.w3.org/2000/svg";
  function kadranYap(kap, { boyut = 124, yazi = true } = {}) {
    const cx = 60, cy = 60, r = 44, bas = 135, aci = 270;
    const nokta = (p, yar = r) => { const a = ((bas + (aci * p) / 100) * Math.PI) / 180; return [cx + yar * Math.cos(a), cy + yar * Math.sin(a)]; };
    const [x0, y0] = nokta(0), [x1, y1] = nokta(100);
    const yol = `M${x0.toFixed(2)} ${y0.toFixed(2)} A${r} ${r} 0 1 1 ${x1.toFixed(2)} ${y1.toFixed(2)}`;
    const uzun = (r * aci * Math.PI) / 180;
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("viewBox", "0 0 120 120");
    svg.setAttribute("class", "dial");
    svg.setAttribute("role", "img");
    svg.setAttribute("width", String(boyut));
    svg.setAttribute("height", String(boyut));
    svg.innerHTML = `<path class="iz" d="${yol}" fill="none" stroke-width="11" stroke-linecap="round"/><path class="dolgu" d="${yol}" fill="none" stroke-width="11" stroke-linecap="round" stroke-dasharray="${uzun.toFixed(2)}" stroke-dashoffset="${uzun.toFixed(2)}"/><line class="centik" stroke-width="3" stroke-linecap="round" visibility="hidden"/>${yazi ? '<text class="yuz" x="60" y="66" text-anchor="middle" font-size="25"></text><text class="alt" x="60" y="86" text-anchor="middle" font-size="11"></text>' : '<text class="yuz" x="60" y="68" text-anchor="middle" font-size="26"></text>'}`;
    kap.replaceChildren(svg);
    const dolgu = $(".dolgu", svg), centik = $(".centik", svg), yuz = $(".yuz", svg), alt = $(".alt", svg);
    return function guncelle({ kalan, beklenen = null, renk, etiket, aria }) {
      dolgu.setAttribute("stroke", `var(--${renk})`);
      dolgu.setAttribute("stroke-dashoffset", (uzun * (1 - Math.max(0, Math.min(100, kalan)) / 100)).toFixed(2));
      if (beklenen == null) centik.setAttribute("visibility", "hidden");
      else {
        const [ax, ay] = nokta(beklenen, r - 10), [bx, by] = nokta(beklenen, r + 10);
        centik.setAttribute("x1", ax.toFixed(2)); centik.setAttribute("y1", ay.toFixed(2));
        centik.setAttribute("x2", bx.toFixed(2)); centik.setAttribute("y2", by.toFixed(2));
        centik.setAttribute("visibility", "visible");
      }
      yuz.textContent = `${Math.round(kalan)}%`;
      if (alt) alt.textContent = etiket || "";
      svg.setAttribute("aria-label", aria || `${Math.round(kalan)}% ${etiket || ""}`.trim());
    };
  }

  /* ---------- tempo oyuncağı ---------- */
  let tempoDial = null;
  function sureYaz(saat) {
    const t = d();
    if (saat >= 24) { const g = Math.floor(saat / 24); const s = Math.round(saat - g * 24); return `${g}${t.g}${t.bosluk}${s}${t.s}`; }
    if (saat >= 1) { const s = Math.floor(saat); const dk = Math.round((saat - s) * 60); return `${s}${t.s}${t.bosluk}${dk}${t.dk}`; }
    return `${Math.max(1, Math.round(saat * 60))}${t.dk}`;
  }
  function tempoGuncelle() {
    const kulEl = $("#kul"), gecEl = $("#gec");
    if (!kulEl || !gecEl) return;
    const kul = +kulEl.value, gec = +gecEl.value;
    $("#kulCikti").textContent = `${kul}%`;
    $("#gecCikti").textContent = `${gec}%`;
    kulEl.setAttribute("aria-valuetext", `${kul}%`);
    gecEl.setAttribute("aria-valuetext", `${gec}%`);
    if (!tempoDial) tempoDial = kadranYap($("#tempoDial"));
    const t = d();
    const kalan = 100 - kul;
    const ad = $("#tempoAd"), buyuk = $("#tempoBuyuk"), alt = $("#tempoAlt");
    ad.textContent = t.pencere;
    buyuk.className = "sonuc-buyuk";
    if (gec < 3) {
      tempoDial({ kalan, beklenen: null, renk: "rahat-b", etiket: t.kal });
      buyuk.textContent = t.erken;
      alt.textContent = t.erkenAlt;
      return;
    }
    const fark = kul - gec, mut = Math.abs(fark);
    let ton, metin;
    if (mut <= 2) { ton = "rahat"; metin = t.planinda; }
    else if (fark < 0) { ton = "rahat"; metin = t.yedekte(Math.round(mut)); }
    else { ton = mut <= 12 ? "dikkat" : "risk"; metin = t.onde(Math.round(mut)); }
    let yeter = true, saat = 0;
    if (kul >= 100) { yeter = false; }
    else if (kul > 0 && (kul / gec) * 100 > 100) { yeter = false; saat = ((gec * 100) / kul - gec) / 100 * 7 * 24; }
    tempoDial({ kalan, beklenen: 100 - gec, renk: `${ton}-b`, etiket: t.kal, aria: `${Math.round(kalan)}% ${t.kal}. ${metin}` });
    buyuk.classList.add(ton);
    buyuk.textContent = metin;
    if (kul >= 100) alt.textContent = t.bitti;
    else alt.textContent = yeter ? t.yeter : t.biter(sureYaz(saat));
  }

  /* ---------- plan oyuncağı ---------- */
  let aktifPlan = "ultra";
  const PLANLAR = {
    max: [{ k: "oturum", sol: 66, ton: "rahat", rst: 2 * 60 + 50 }, { k: "haftalik", sol: 61, ton: "dikkat", rst: 4 * 1440 + 11 * 60 }],
    ultra: [{ k: "haftalik", sol: 61, ton: "dikkat", rst: 4 * 1440 + 11 * 60 }],
    plus: [{ k: "oturum", sol: 58, ton: "rahat", rst: 3 * 60 + 20 }, { k: "haftalik", sol: 80, ton: "rahat", rst: 2 * 1440 + 14 * 60 }],
  };
  function dakikaYaz(dk) { return sureYaz(dk / 60); }
  function planCiz() {
    const kap = $("#planKartlar");
    if (!kap) return;
    const t = d();
    kap.replaceChildren();
    PLANLAR[aktifPlan].forEach((p) => {
      const kutu = document.createElement("div");
      kutu.className = "mini";
      const dkap = document.createElement("div");
      const b = document.createElement("b");
      b.textContent = t[p.k];
      const s = document.createElement("span");
      s.textContent = t.sifirlama(dakikaYaz(p.rst));
      kutu.append(dkap, b, s);
      kap.append(kutu);
      kadranYap(dkap, { boyut: 88, yazi: false })({ kalan: p.sol, renk: `${p.ton === "rahat" ? "rahat" : "dikkat"}-b`, etiket: t.kal, aria: `${t[p.k]}: ${p.sol}% ${t.kal}` });
    });
    $("#planNot").textContent = t.planNot[aktifPlan];
    $$("[data-plan]").forEach((b) => b.setAttribute("aria-checked", String(b.dataset.plan === aktifPlan)));
  }

  /* ---------- kopyala ---------- */
  async function kopyala() {
    const metin = $("#yzMetin").textContent;
    const durum = $("#kopyaDurum");
    try {
      await navigator.clipboard.writeText(metin);
      durum.textContent = d().kopyalandi;
    } catch {
      try {
        const r = document.createRange();
        r.selectNodeContents($("#yzMetin"));
        const sec = getSelection();
        sec.removeAllRanges(); sec.addRange(r);
        durum.textContent = document.execCommand("copy") ? d().kopyalandi : d().kopyalanamadi;
      } catch { durum.textContent = d().kopyalanamadi; }
    }
    setTimeout(() => { durum.textContent = ""; }, 3500);
  }

  /* ---------- bağlama ---------- */
  function baslat() {
    const kayitliDil = depo.al("kadran.site.dil");
    const tarayici = (navigator.languages && navigator.languages[0]) || navigator.language || "en";
    const ilkDil = kayitliDil === "tr" || kayitliDil === "en" ? kayitliDil : /^tr\b/i.test(tarayici) ? "tr" : "en";
    const kayitliTema = depo.al("kadran.site.tema");
    if (SIRA_TEMA.includes(kayitliTema)) tema = kayitliTema;
    if (tema !== "auto") kok.setAttribute("data-theme", tema);

    $$("[data-dil]").forEach((b) => b.addEventListener("click", () => { depo.yaz("kadran.site.dil", b.dataset.dil); dilUygula(b.dataset.dil); }));
    $("#temaDugme").addEventListener("click", () => {
      const yeni = SIRA_TEMA[(SIRA_TEMA.indexOf(tema) + 1) % SIRA_TEMA.length];
      depo.yaz("kadran.site.tema", yeni);
      temaUygula(yeni);
    });
    matchMedia("(prefers-color-scheme: dark)").addEventListener?.("change", () => { if (tema === "auto") { heroGorselleri(); sekmeCiz(aktifSekme); } });

    $("#kul").addEventListener("input", tempoGuncelle);
    $("#gec").addEventListener("input", tempoGuncelle);
    $$("[data-plan]").forEach((b) => b.addEventListener("click", () => { aktifPlan = b.dataset.plan; planCiz(); }));
    const planlar = $$("[data-plan]");
    planlar.forEach((b, i) => b.addEventListener("keydown", (e) => {
      if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
      e.preventDefault();
      const j = (i + (e.key === "ArrowRight" ? 1 : planlar.length - 1)) % planlar.length;
      planlar[j].focus(); planlar[j].click();
    }));
    const sekmeler = $$("[data-sekme]");
    sekmeler.forEach((b, i) => {
      b.addEventListener("click", () => sekmeCiz(b.dataset.sekme));
      b.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        e.preventDefault();
        const j = (i + (e.key === "ArrowRight" ? 1 : sekmeler.length - 1)) % sekmeler.length;
        sekmeler[j].focus(); sekmeler[j].click();
      });
    });
    $("#kopyala").addEventListener("click", kopyala);

    dilUygula(ilkDil);
    algila().then((a) => { algi = a; indirmeYaz(); }).catch(() => { indirmeYaz(); });
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", baslat);
  else baslat();
})();
