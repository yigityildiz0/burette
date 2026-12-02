//! Servis, CLI ve masaüstü konağının paylaştığı hafif, saf parçalar: servis istemcisinin yanıt
//! tipleri, Named Pipe istemcisi, servis süreci varlık denetimi (mutex), Bağla/`statusLine`
//! yardımcıları.
//!
//! Bu crate yalnız `kadran-depo` (SQLite'sız), `kadran-model`, serde, tokio (pipe) ve `windows`'a
//! dayanır: masaüstü konağı servisin tamamını (axum, bağlayıcılar, TLS/h2'li HTTP istemcisi,
//! SQLite) ikilisine gömmeden servisle aynı sözleşmeyi kullanır.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kadran_depo::{AgyOkumaIzni, Ayarlar, atomik_yaz};
use kadran_model::UtcZaman;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED};
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_ACCESS_RIGHTS};
use windows::core::PCWSTR;

/// `bagla.tara` sonucu (yalnız varlık bilgisi; değer yok).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaramaSonucu {
    pub zaman: UtcZaman,
    pub claude_kurulu: bool,
    pub claude_statusline_tanimli: bool,
    pub claude_statusline_kadran: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kota_bandi_ipucu: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_kopru_yas_sn: Option<u64>,
    pub codex_ikili_var: bool,
    pub codex_auth_var: bool,
    /// `bulundu` · `giris_gerek` · `yok`
    pub codex_durum: String,
    pub agy_ikili_var: bool,
    pub agy_okuma: String,
    pub deepseek_anahtar_var: bool,
    /// OpenCode yerel kayıtları (`opencode.db` ya da eski `storage/`) ya da ikilisi bulundu.
    pub opencode_var: bool,
    /// OpenCode sayacı ayarda açık mı (Bağla'dan).
    #[serde(default)]
    pub opencode_etkin: bool,
    /// DeepSeek Harness oturum klasörü (`~/.dsh/sessions`) ya da ikilisi bulundu.
    #[serde(default)]
    pub dsh_var: bool,
    #[serde(default)]
    pub dsh_etkin: bool,
}

/// "Test et" sonucu (gizli değer içermez).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestSonucu {
    pub platform: String,
    pub basarili: bool,
    pub sure_ms: u64,
    pub ozet_tr: String,
    pub ozet_en: String,
    /// Okuma hız sınırına (havuz başına 1/dk) takıldıysa son bilinen sonuç gösterilir.
    #[serde(default)]
    pub onbellekten: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yas_sn: Option<u64>,
}

impl TestSonucu {
    pub fn basarisiz(platform: &str, sure_ms: u64, tr: &str, en: &str) -> Self {
        Self {
            platform: platform.to_string(),
            basarili: false,
            sure_ms,
            ozet_tr: tr.to_string(),
            ozet_en: en.to_string(),
            onbellekten: false,
            yas_sn: None,
        }
    }
}

/// `POST /v1/yenile` ve pipe `yenile` yanıtı.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YenileYaniti {
    pub istendi: bool,
    pub sira: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub havuz: Option<String>,
    /// Hız sınırına takıldıysa yeniden denemeden önce beklenecek saniye.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bekle_sn: Option<u64>,
}

pub fn agy_izni_metne(izin: AgyOkumaIzni) -> &'static str {
    match izin {
        AgyOkumaIzni::Kapali => "kapali",
        AgyOkumaIzni::IstekUzerine => "istek_uzerine",
        AgyOkumaIzni::Otomatik => "otomatik",
    }
}

pub fn agy_izni_coz(girdi: &str) -> Result<AgyOkumaIzni, String> {
    match girdi.trim().to_ascii_lowercase().as_str() {
        "kapali" => Ok(AgyOkumaIzni::Kapali),
        "istek_uzerine" | "istek-uzerine" => Ok(AgyOkumaIzni::IstekUzerine),
        "otomatik" => Ok(AgyOkumaIzni::Otomatik),
        _ => Err("geçersiz Antigravity okuma kipi".to_string()),
    }
}

pub fn kullanici_ev_dizini() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

/// Claude `settings.json` yolu (`~/.claude/settings.json`).
pub fn claude_settings_yolu() -> Option<PathBuf> {
    kullanici_ev_dizini().map(|ev| ev.join(".claude").join("settings.json"))
}

/// DeepSeek anahtarının ortam değişkeni adını çözer.
pub fn deepseek_env_adi(ayarlar: &Ayarlar) -> String {
    ayarlar
        .deepseek
        .anahtar_env
        .clone()
        .unwrap_or_else(|| "DEEPSEEK_API_KEY".to_string())
}

/// Kadran'in statusLine komutunu tanıyan işaret.
pub const STATUSLINE_ISARETI: &str = "kopru statusline";

/// statusLine değişiklik planı.
#[derive(Debug, Clone, PartialEq)]
pub struct StatuslinePlani {
    pub yeni_settings: Value,
    pub onceki_komut: Option<String>,
    pub zaten_kadran: bool,
    pub fark_metni: String,
}

/// Bayt dizisini küçük harfli onaltılık metne çevirir (komut satırında tırnak sorunu olmaz).
pub fn hex_kodla(metin: &str) -> String {
    metin.bytes().map(|b| format!("{b:02x}")).collect()
}

/// [`hex_kodla`] çıktısını geri çözer.
pub fn hex_coz(hex: &str) -> Option<String> {
    let temiz = hex.trim();
    if !temiz.len().is_multiple_of(2) || temiz.len() > 16_384 {
        return None;
    }
    let baytlar: Option<Vec<u8>> = (0..temiz.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(temiz.get(i..i + 2)?, 16).ok())
        .collect();
    String::from_utf8(baytlar?).ok()
}

/// Git for Windows `bash.exe` yolunu Claude Code ile aynı sırayla arar:
/// `CLAUDE_CODE_GIT_BASH_PATH` → `PATH`'teki `git.exe`'nin kurulum kökü → bilinen kurulum dizinleri.
/// WSL'in `System32\bash.exe`'si bilerek seçilmez.
pub fn git_bash_yolu() -> Option<PathBuf> {
    git_bash_yolu_ortamla(|ad| std::env::var_os(ad))
}

/// Test edilebilir sürüm: ortam değişkenleri verilen okuyucudan alınır.
pub fn git_bash_yolu_ortamla<F>(ortam: F) -> Option<PathBuf>
where
    F: Fn(&str) -> Option<OsString>,
{
    if let Some(yol) = ortam("CLAUDE_CODE_GIT_BASH_PATH")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Some(yol);
    }
    if let Some(path_val) = ortam("PATH") {
        for dizin in std::env::split_paths(&path_val) {
            if !dizin.join("git.exe").is_file() {
                continue;
            }
            // <kök>\cmd\git.exe, <kök>\bin\git.exe, <kök>\mingw64\bin\git.exe
            let mut adaylar = Vec::new();
            if let Some(kok) = dizin.parent() {
                adaylar.push(kok.join("bin").join("bash.exe"));
                if let Some(ust) = kok.parent() {
                    adaylar.push(ust.join("bin").join("bash.exe"));
                }
            }
            if let Some(b) = adaylar.into_iter().find(|b| b.is_file()) {
                return Some(b);
            }
        }
    }
    for (degisken, alt) in [
        ("ProgramFiles", r"Git\bin\bash.exe"),
        ("ProgramW6432", r"Git\bin\bash.exe"),
        ("LOCALAPPDATA", r"Programs\Git\bin\bash.exe"),
    ] {
        if let Some(aday) = ortam(degisken)
            .map(|k| PathBuf::from(k).join(alt))
            .filter(|p| p.is_file())
        {
            return Some(aday);
        }
    }
    None
}

/// Yol hem Git Bash'te hem PowerShell'de (ve cmd'de) tırnaksız tek sözcük olarak çalışır mı?
pub fn kabukta_tirnaksiz_guvenli(yol: &str) -> bool {
    !yol.is_empty()
        && !yol.starts_with(['~', '-'])
        && yol
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '/' | ':' | '.' | '_' | '-' | '~' | '+'))
}

/// statusLine'da kadran.exe'yi çağıran metni üretir. Ters bölüler ileri bölüye çevrilir (Git Bash
/// `\` karakterini kaçış sayar). Yol boşluk/özel karakter içeriyorsa 8.3 kısa yol denenir; o da
/// yoksa kabuğa özgü biçim seçilir: Git Bash için `"yol"`, PowerShell için `& "yol"`.
pub fn statusline_exe_metni(kadran_exe: &str, kisa_yol: Option<&str>, bash: bool) -> String {
    let duz = |y: &str| y.replace('\\', "/").replace('"', "");
    let uzun = duz(kadran_exe);
    if kabukta_tirnaksiz_guvenli(&uzun) {
        return uzun;
    }
    if let Some(kisa) = kisa_yol.map(duz).filter(|k| kabukta_tirnaksiz_guvenli(k)) {
        return kisa;
    }
    if bash {
        format!("\"{uzun}\"")
    } else {
        format!("& \"{uzun}\"")
    }
}

/// 8.3 kısa yol (`C:\PROGRA~1\...`); birim kısa adları kapalıysa `None`.
#[cfg(windows)]
pub fn kisa_yol_al(yol: &Path) -> Option<String> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows::Win32::Storage::FileSystem::GetShortPathNameW;
    use windows::core::PCWSTR;

    let genis: Vec<u16> = yol.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut tampon = vec![0u16; 1024];
    // SAFETY: `genis` NUL sonlu geçerli UTF-16 dizgedir; tampon uzunluğu çağrıya verilir.
    let uzunluk = unsafe { GetShortPathNameW(PCWSTR(genis.as_ptr()), Some(&mut tampon)) } as usize;
    if uzunluk == 0 || uzunluk >= tampon.len() {
        return None;
    }
    tampon.truncate(uzunluk);
    Some(OsString::from_wide(&tampon).to_string_lossy().into_owned())
}

#[cfg(not(windows))]
pub fn kisa_yol_al(_yol: &Path) -> Option<String> {
    None
}

/// Bu makinede (kısa yol ve kabuk keşfiyle) statusLine çağrı metnini hazırlar.
pub fn statusline_cagri_metni_hazirla(kadran_exe: &str) -> String {
    let kisa = kisa_yol_al(Path::new(kadran_exe));
    statusline_exe_metni(kadran_exe, kisa.as_deref(), git_bash_yolu().is_some())
}

/// Kadran statusLine komut satırını üretir; varsa önceki komut zincirlenir.
/// `exe_metni` [`statusline_exe_metni`] çıktısıdır (kabuğa uygun çağrı biçimi).
pub fn statusline_komutu(exe_metni: &str, onceki: Option<&str>) -> String {
    let mut komut = format!("{exe_metni} {STATUSLINE_ISARETI}");
    if let Some(o) = onceki.map(str::trim).filter(|o| !o.is_empty()) {
        komut.push_str(" --onceki-hex ");
        komut.push_str(&hex_kodla(o));
    }
    komut
}

/// Kadran statusLine komutundan zincirlenmiş önceki komutu çözer (yoksa `None`).
pub fn statusline_onceki_komutu_coz(komut: &str) -> Option<String> {
    let mut parcalar = komut.split_whitespace();
    while let Some(p) = parcalar.next() {
        if p == "--onceki-hex" {
            return parcalar.next().and_then(hex_coz);
        }
    }
    None
}

/// `settings.json`'u yazar; varsa eski içeriği önce tarihli, üzerine yazılmayan bir yedeğe alır.
/// Dönüş: oluşturulan yedeğin dosya adı.
pub fn settings_yedekle_ve_yaz(
    settings_yolu: &Path,
    eski_ham: Option<&str>,
    yeni: &Value,
    zaman_etiketi: &str,
) -> Result<Option<String>, String> {
    let mut yedek_adi = None;
    if let Some(ham) = eski_ham {
        let klasor = settings_yolu
            .parent()
            .ok_or_else(|| "settings.json klasörü çözülemedi".to_string())?;
        let mut sira = 1u32;
        let hedef: PathBuf = loop {
            let aday = klasor.join(statusline_yedek_adi(zaman_etiketi, sira));
            if !aday.exists() {
                break aday;
            }
            sira += 1;
            if sira > 50 {
                return Err("yedek dosya adı üretilemedi".to_string());
            }
        };
        atomik_yaz(&hedef, ham.as_bytes()).map_err(|e| e.to_string())?;
        yedek_adi = hedef.file_name().map(|a| a.to_string_lossy().into_owned());
    } else if let Some(klasor) = settings_yolu.parent() {
        std::fs::create_dir_all(klasor).map_err(|e| e.to_string())?;
    }
    let metin = serde_json::to_string_pretty(yeni).map_err(|e| e.to_string())?;
    atomik_yaz(settings_yolu, format!("{metin}\n").as_bytes()).map_err(|e| e.to_string())?;
    Ok(yedek_adi)
}

/// Mevcut `settings.json` içeriğinden (yoksa `None`) statusLine planını üretir.
/// Mevcut komut korunur ve zincirlenir; diğer statusLine alanları (ör. `padding`) olduğu gibi kalır.
/// `exe_metni` kabuğa uygun çağrı metnidir ([`statusline_cagri_metni_hazirla`]).
pub fn statusline_plani(
    mevcut: Option<&Value>,
    exe_metni: &str,
) -> Result<StatuslinePlani, String> {
    let kok = mevcut.cloned().unwrap_or_else(|| Value::Object(Map::new()));
    let Value::Object(mut nesne) = kok else {
        return Err("Claude settings.json kökü JSON nesnesi değil".to_string());
    };

    let eski = nesne.get("statusLine").cloned();
    let (onceki_komut, mut yeni_sl) = match &eski {
        None | Some(Value::Null) => (None, Map::new()),
        Some(Value::Object(sl)) => {
            let tur = sl.get("type").and_then(Value::as_str).unwrap_or("command");
            if tur != "command" {
                return Err(format!(
                    "desteklenmeyen statusLine türü ({tur}); settings.json elle düzenlenmeli"
                ));
            }
            let komut = sl
                .get("command")
                .and_then(Value::as_str)
                .map(str::to_string);
            if let Some(k) = komut.as_deref().filter(|k| k.contains(STATUSLINE_ISARETI)) {
                // Zaten Kadran: zincirdeki özgün komut korunur. Çağrı biçimi güncelse değişiklik
                // yok; eski biçimse (ör. PowerShell'de çalışmayan `"C:\...\kadran.exe" ...`)
                // aynı özgün komutla yeniden yazılır.
                let ozgun = statusline_onceki_komutu_coz(k);
                if statusline_komutu(exe_metni, ozgun.as_deref()) == k {
                    return Ok(StatuslinePlani {
                        yeni_settings: Value::Object(nesne),
                        onceki_komut: None,
                        zaten_kadran: true,
                        fark_metni: "statusLine zaten Kadran köprüsünü kullanıyor; değişiklik yok."
                            .to_string(),
                    });
                }
                (ozgun, sl.clone())
            } else {
                (komut, sl.clone())
            }
        }
        Some(_) => {
            return Err(
                "statusLine alanı beklenmeyen biçimde; settings.json elle düzenlenmeli".to_string(),
            );
        }
    };

    yeni_sl.insert("type".to_string(), json!("command"));
    yeni_sl.insert(
        "command".to_string(),
        json!(statusline_komutu(exe_metni, onceki_komut.as_deref())),
    );
    let yeni_deger = Value::Object(yeni_sl);
    let eski_metin = eski
        .as_ref()
        .map(|e| format!("- \"statusLine\": {e}\n"))
        .unwrap_or_default();
    let fark_metni = format!("{eski_metin}+ \"statusLine\": {yeni_deger}");
    nesne.insert("statusLine".to_string(), yeni_deger);

    Ok(StatuslinePlani {
        yeni_settings: Value::Object(nesne),
        onceki_komut,
        zaten_kadran: false,
        fark_metni,
    })
}

/// Tarihli, üzerine yazılmayan yedek adı (`settings.kadran-yedek 2026-11-16 14.30.05.json`).
pub fn statusline_yedek_adi(zaman_etiketi: &str, sira: u32) -> String {
    let temiz: String = zaman_etiketi
        .chars()
        .map(|c| {
            if matches!(c, ':' | '/' | '\\') {
                '.'
            } else {
                c
            }
        })
        .collect();
    if sira <= 1 {
        format!("settings.kadran-yedek {}.json", temiz.trim())
    } else {
        format!("settings.kadran-yedek {} ({sira}).json", temiz.trim())
    }
}

/// Eski sürümlerin (SID'siz) mutex adı: çalışan eski servis de "çalışıyor" sayılır.
pub const ESKI_SERVIS_MUTEX_ADI: &str = r"Local\Kadran-Servis";

pub const SYNCHRONIZE_FLAG: SYNCHRONIZATION_ACCESS_RIGHTS =
    SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000);

/// Kullanıcıya özgü servis mutex adı (`Local\Kadran-Servis-<SID>`): aynı oturumda başka bir
/// Windows kullanıcısıyla (`runas`) çalışan servis bu kullanıcının servisini engellemez.
pub fn servis_mutex_adi_uret(sid: &str) -> String {
    let temiz: String = sid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(96)
        .collect();
    if temiz.is_empty() {
        ESKI_SERVIS_MUTEX_ADI.to_string()
    } else {
        format!("{ESKI_SERVIS_MUTEX_ADI}-{temiz}")
    }
}

pub fn servis_mutex_adi() -> String {
    let ad = kadran_depo::gecerli_kullanici_sid()
        .map(|sid| servis_mutex_adi_uret(&sid))
        .unwrap_or_else(|_| ESKI_SERVIS_MUTEX_ADI.to_string());
    olcum_eki_uygula(ad)
}

/// Ölçüm/deneme örneği kimliği (`KADRAN_OLCUM_KIMLIGI`, eski adı `CETVEL_OLCUM_KIMLIGI`; `[a-z0-9]{1,16}`). Verilirse servis
/// mutex'i ve pipe adı bu ekle ayrışır: çalışan asıl servisle çakışmadan ayrı veri klasörüyle
/// (`LOCALAPPDATA`/`APPDATA` yönlendirilerek) ikinci bir örnek kaynak ölçümü için başlatılabilir.
pub fn olcum_kimligi() -> Option<String> {
    let deger = kadran_depo::ortam_degiskeni("KADRAN_OLCUM_KIMLIGI")?;
    let deger = deger.trim();
    let gecerli = (1..=16).contains(&deger.len())
        && deger
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    gecerli.then(|| deger.to_string())
}

/// Ölçüm kimliği varsa ada `-olcum-<kimlik>` ekler.
pub fn olcum_eki_uygula(ad: String) -> String {
    match olcum_kimligi() {
        Some(k) => format!("{ad}-olcum-{k}"),
        None => ad,
    }
}

pub fn genis(metin: &str) -> Vec<u16> {
    metin.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Erişim reddi bir varlık kanıtıdır: ad var ama açamıyoruz. Kullanıcıya özgü (SID'li) adda bu,
/// aynı kullanıcının yükseltilmiş (yönetici) başlattığı servistir: varsayılan DACL'i yalnız
/// Administrators/SYSTEM'e izin verir. Eski ortak adda ise başka kullanıcı olabilir, "yok" sayılır.
pub fn mutex_var_mi(ad: &str, erisim_reddi_var_sayilir: bool) -> bool {
    let ad = genis(ad);
    // SAFETY: Yalnız mevcut adlandırılmış mutex varlığını salt-okuma sorgular.
    unsafe {
        match OpenMutexW(SYNCHRONIZE_FLAG, false, PCWSTR(ad.as_ptr())) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(e) => erisim_reddi_var_sayilir && erisim_reddi_mi(e.code()),
        }
    }
}

pub fn erisim_reddi_mi(kod: windows::core::HRESULT) -> bool {
    kod == ERROR_ACCESS_DENIED.to_hresult()
}

/// Bu kullanıcının servisinin (yeni ya da eski sürüm) çalışıp çalışmadığını kilit oluşturmadan
/// kontrol eder.
pub fn servis_calisiyor_mu() -> bool {
    mutex_var_mi(&servis_mutex_adi(), true) || mutex_var_mi(ESKI_SERVIS_MUTEX_ADI, false)
}

/// Dosya adlarında kullanılacak yerel tarih-saat etiketi (`2026-11-16 14.30.05`).
pub fn zaman_etiketi_bicimle(
    yil: u16,
    ay: u16,
    gun: u16,
    saat: u16,
    dakika: u16,
    saniye: u16,
) -> String {
    format!("{yil:04}-{ay:02}-{gun:02} {saat:02}.{dakika:02}.{saniye:02}")
}

/// Şu anki yerel duvar saatiyle (yaz saati dahil) dosya adı etiketi üretir.
pub fn yerel_zaman_etiketi() -> String {
    // SAFETY: `GetLocalTime` salt okuma ile yerel duvar saatini döndürür.
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    zaman_etiketi_bicimle(
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond,
    )
}

/// SID çözülemezse kullanılan yedek boru yolu.
pub const VARSAYILAN_PIPE_ADI: &str = r"\\.\pipe\kadran";

/// Oturum kullanıcısına özgü boru adı (`plan.md §5.4`: `\\.\pipe\kadran-<SID>`); iki Windows
/// kullanıcısının servisleri çakışmaz.
pub fn kullanici_pipe_adi() -> String {
    let ad = kadran_depo::gecerli_kullanici_sid()
        .ok()
        .map(|sid| pipe_adi_uret(&sid))
        .unwrap_or_else(|| VARSAYILAN_PIPE_ADI.to_string());
    olcum_eki_uygula(ad)
}

/// SID'den boru adı üretir (yalnız güvenli karakterler).
pub fn pipe_adi_uret(sid: &str) -> String {
    let temiz: String = sid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(96)
        .collect();
    if temiz.is_empty() {
        VARSAYILAN_PIPE_ADI.to_string()
    } else {
        format!(r"\\.\pipe\kadran-{temiz}")
    }
}

/// İstemci tarafı istek zaman aşımı: `bagla.test` bağlayıcıyı çalıştırabildiği için 95 sn,
/// diğerleri 5 sn. Canlı ama yanıtsız servis istemciyi (masaüstü izleyici, `kadran durum`, MCP)
/// sonsuza dek bekletmez.
pub fn pipe_zaman_asimi(yontem: &str) -> Duration {
    match yontem {
        "bagla.test" => Duration::from_secs(95),
        _ => Duration::from_secs(5),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PipeHata {
    pub kod: String,
    pub mesaj: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PipeYanit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sonuc: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hata: Option<PipeHata>,
}

/// İstemci keşif sırası (`plan.md §5.4`): önce `baglanti.json`'daki ad (servisin yazdığı, yalnız
/// kullanıcı DACL'li dosya), sonra oturum SID'li ad, en son eski sürümlerin sabit adı
/// (`\\.\pipe\kadran`, geriye uyum). Yalnız `\\.\pipe\kadran` önekli adlar kabul edilir.
pub fn pipe_adaylari(baglanti_pipe: Option<&str>) -> Vec<String> {
    pipe_adaylari_ile(baglanti_pipe, &kullanici_pipe_adi())
}

pub fn pipe_adaylari_ile(baglanti_pipe: Option<&str>, sidli: &str) -> Vec<String> {
    let mut adaylar: Vec<String> = Vec::new();
    for aday in [
        baglanti_pipe.map(str::trim),
        Some(sidli),
        Some(VARSAYILAN_PIPE_ADI),
    ]
    .into_iter()
    .flatten()
    {
        let gecerli = aday == VARSAYILAN_PIPE_ADI
            || aday
                .strip_prefix(VARSAYILAN_PIPE_ADI)
                .is_some_and(|ek| ek.starts_with('-') && ek.len() > 1);
        if gecerli && !adaylar.iter().any(|a| a.eq_ignore_ascii_case(aday)) {
            adaylar.push(aday.to_string());
        }
    }
    adaylar
}

/// Pipe istemci hatası: yalnız "pipe yok" durumunda bir sonraki aday denenir (canlı ama yavaş
/// servis başka bir ada düşülerek atlanmaz).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeIstemciHatasi {
    Yok(String),
    Diger(String),
}

impl PipeIstemciHatasi {
    pub fn metin(self) -> String {
        match self {
            Self::Yok(m) | Self::Diger(m) => m,
        }
    }
}

pub async fn pipe_istek_turlu(
    pipe_adi: &str,
    yontem: &str,
    params: Option<Value>,
    sure: Duration,
) -> Result<Value, PipeIstemciHatasi> {
    match tokio::time::timeout(sure, pipe_istek_gonder_ic(pipe_adi, yontem, params)).await {
        Ok(sonuc) => sonuc,
        Err(_) => Err(PipeIstemciHatasi::Diger(format!(
            "Pipe zaman aşımı ({} ms, {yontem}): servis yanıt vermiyor",
            sure.as_millis()
        ))),
    }
}

/// Adayları sırayla dener ([`pipe_adaylari`]); yalnız var olmayan pipe'ta sonrakine geçer.
/// Başarıda yanıtı veren pipe adını da döner.
pub async fn pipe_istek_kesifle(
    adaylar: &[String],
    yontem: &str,
    params: Option<Value>,
) -> Result<(String, Value), String> {
    let mut yoklar = Vec::new();
    for aday in adaylar {
        match pipe_istek_turlu(aday, yontem, params.clone(), pipe_zaman_asimi(yontem)).await {
            Ok(deger) => return Ok((aday.clone(), deger)),
            Err(PipeIstemciHatasi::Yok(_)) => yoklar.push(aday.as_str()),
            Err(PipeIstemciHatasi::Diger(m)) => return Err(m),
        }
    }
    Err(format!(
        "Kadran pipe'ı bulunamadı (denenen: {})",
        yoklar.join(", ")
    ))
}

/// Pipe sunucusunun sahibi bu kullanıcı mı (saf karşılaştırma; SID'ler büyük/küçük harf duyarsız).
/// Adaylar: sunucu sürecinin belirteç kullanıcısı ve pipe nesnesinin sahibi. Yükseltilmiş sunucunun
/// belirteci yükseltilmemiş istemciden açılamaz; o zaman pipe sahibi belirleyicidir. Başka bir
/// kullanıcı sahibi bizim SID'imize ayarlayamaz (SeRestorePrivilege gerekir).
pub fn sunucu_sahibi_uygun_mu(sunucu_sidleri: &[Option<&str>], kendi_sid: Option<&str>) -> bool {
    let Some(kendi) = kendi_sid else {
        return false;
    };
    sunucu_sidleri
        .iter()
        .flatten()
        .any(|s| s.eq_ignore_ascii_case(kendi))
}

#[cfg(windows)]
pub fn sunucu_sahibini_dogrula(
    istemci: &tokio::net::windows::named_pipe::NamedPipeClient,
    pipe_adi: &str,
) -> Result<(), PipeIstemciHatasi> {
    use std::os::windows::io::AsRawHandle;
    let mut pid = 0u32;
    // SAFETY: Açık istemci tutamacı ödünç alınır; çağrı yalnız PID yazar.
    let ok = unsafe {
        windows::Win32::System::Pipes::GetNamedPipeServerProcessId(
            windows::Win32::Foundation::HANDLE(istemci.as_raw_handle()),
            &mut pid,
        )
    };
    let surec_sahibi = ok
        .ok()
        .and_then(|_| kadran_depo::surec_kullanici_sid(pid).ok());
    let pipe_sahibi =
        kadran_depo::nesne_sahibi_sid(windows::Win32::Foundation::HANDLE(istemci.as_raw_handle()))
            .ok();
    let kendi = kadran_depo::gecerli_kullanici_sid().ok();
    if sunucu_sahibi_uygun_mu(
        &[surec_sahibi.as_deref(), pipe_sahibi.as_deref()],
        kendi.as_deref(),
    ) {
        Ok(())
    } else {
        Err(PipeIstemciHatasi::Diger(format!(
            "Pipe sunucusu bu kullanıcıya ait değil ({pipe_adi}); istek gönderilmedi"
        )))
    }
}

#[cfg(windows)]
pub async fn pipe_istek_gonder_ic(
    pipe_adi: &str,
    yontem: &str,
    params: Option<Value>,
) -> Result<Value, PipeIstemciHatasi> {
    use tokio::net::windows::named_pipe::ClientOptions;

    const ERROR_FILE_NOT_FOUND: i32 = 2;
    const ERROR_PIPE_BUSY: i32 = 231;
    let mut deneme = 0;
    let istemci = loop {
        match ClientOptions::new().open(pipe_adi) {
            Ok(c) => break c,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && deneme < 10 => {
                deneme += 1;
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
            Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND) => {
                return Err(PipeIstemciHatasi::Yok(format!(
                    "Pipe açılamadı ({pipe_adi}): {e}"
                )));
            }
            Err(e) => {
                return Err(PipeIstemciHatasi::Diger(format!(
                    "Pipe açılamadı ({pipe_adi}): {e}"
                )));
            }
        }
    };
    sunucu_sahibini_dogrula(&istemci, pipe_adi)?;
    let diger = PipeIstemciHatasi::Diger;

    let (okuyucu, mut yazici) = tokio::io::split(istemci);
    let mut istek = json!({ "id": 1, "yontem": yontem });
    if let Some(p) = params {
        istek["params"] = p;
    }
    let mut satir = serde_json::to_string(&istek).map_err(|e| diger(e.to_string()))?;
    satir.push('\n');
    yazici
        .write_all(satir.as_bytes())
        .await
        .map_err(|e| diger(format!("Pipe yazma hatası: {e}")))?;
    yazici
        .flush()
        .await
        .map_err(|e| diger(format!("Pipe flush hatası: {e}")))?;

    let mut satir_okuyucu = BufReader::new(okuyucu);
    let mut yanit_satir = String::new();
    satir_okuyucu
        .read_line(&mut yanit_satir)
        .await
        .map_err(|e| diger(format!("Pipe okuma hatası: {e}")))?;
    let yanit: PipeYanit = serde_json::from_str(yanit_satir.trim())
        .map_err(|e| diger(format!("Pipe JSON hatası: {e}")))?;
    if let Some(hata) = yanit.hata {
        return Err(diger(format!("{}: {}", hata.kod, hata.mesaj)));
    }
    yanit
        .sonuc
        .ok_or_else(|| diger("Pipe yanıtında sonuç yok".to_string()))
}

#[cfg(not(windows))]
pub async fn pipe_istek_gonder_ic(
    _pipe_adi: &str,
    _yontem: &str,
    _params: Option<Value>,
) -> Result<Value, PipeIstemciHatasi> {
    Err(PipeIstemciHatasi::Diger(
        "Named pipe yalnız Windows üzerinde desteklenir".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eski_cetvel_koprusu_yeni_exe_ile_ozgun_komut_korunarak_yeniden_yazilir() {
        let ozgun = "echo merhaba";
        let eski = format!(
            "C:/Users/a/AppData/Local/Programs/Cetvel/cetvel.exe kopru statusline --onceki-hex {}",
            hex_kodla(ozgun)
        );
        let ayar = json!({"statusLine": {"type": "command", "command": eski}});
        let exe = "C:/Users/a/AppData/Local/Programs/Kadran/kadran.exe";
        let plan = statusline_plani(Some(&ayar), exe).expect("plan");
        assert!(!plan.zaten_kadran);
        assert_eq!(plan.onceki_komut.as_deref(), Some(ozgun));
        let yeni = plan.yeni_settings["statusLine"]["command"]
            .as_str()
            .unwrap();
        assert!(yeni.starts_with(exe), "{yeni}");
        assert_eq!(statusline_onceki_komutu_coz(yeni).as_deref(), Some(ozgun));
        // Yeniden uygulamak değişiklik üretmez.
        let ikinci = statusline_plani(Some(&plan.yeni_settings), exe).expect("plan");
        assert!(ikinci.zaten_kadran);
    }

    #[test]
    fn olcum_eki_yalniz_gecerli_kimlikle_eklenir() {
        // Ortam değişkeni bu testte ayarlanmaz (paralel testleri etkilemesin): kimlik yoksa ad aynı.
        if olcum_kimligi().is_none() {
            assert_eq!(olcum_eki_uygula("a".to_string()), "a");
        }
        assert_eq!(
            kadran_depo::eski_ortam_adi("KADRAN_OLCUM_KIMLIGI").as_deref(),
            Some("CETVEL_OLCUM_KIMLIGI")
        );
    }
}
