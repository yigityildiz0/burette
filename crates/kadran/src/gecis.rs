//! `kadran gecis`: eski Cetvel kurulumunun izlerini Kadran'a geçirir. Kadran kurulum kancası
//! (NSIS `POSTINSTALL`) `kadran kur`dan önce çağırır; elle de çalıştırılabilir.
//!
//! Sıra: eski servisi ve masaüstü uygulamasını durdur → veri klasörlerini geçir (taşı + junction,
//! bkz. `kadran_depo::gecis`) → eski zamanlanmış görevleri, HKCU `Run` kayıtlarını, Başlat ve
//! masaüstü kısayollarını kaldır → eski NSIS kurulumunun yalnız ikililerini ve kaldırma kaydını
//! temizle. Veri hiçbir adımda silinmez; eski kaldırıcı çalıştırılmaz (veri silme seçeneği
//! yanlışlıkla tetiklenmesin). Her adım yoksa atlanır: komut güvenle yinelenebilir.

use std::path::{Path, PathBuf};

use crate::kurulum::{ESKI_GOREV_ADLARI, ESKI_GOREV_KLASORU};

/// Eski servisin HKCU `Run` yedek değeri ve masaüstü otomatik başlatma değeri.
pub const ESKI_RUN_DEGERLERI: &[&str] = &["CetvelServis", "Cetvel"];
/// Eski NSIS kurulumunun kaldırma kaydı (`HKCU\...\Uninstall\Cetvel`).
pub const ESKI_KALDIRMA_ANAHTARI: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Cetvel";
/// Eski NSIS kurulumunun üretici anahtarı (Tauri: `Software\<yayıncı>\<ürün>`).
pub const ESKI_URETICI_ANAHTARI: &str = r"Software\Cetvel";
/// Eski masaüstü otomatik başlatma değeri ve Kadran'ın karşılığı (`tauri-plugin-autostart`).
pub const ESKI_MASAUSTU_RUN: &str = "Cetvel";
pub const MASAUSTU_RUN: &str = "Kadran";
/// Masaüstü uygulamasının oturum açılışında yalnız tepside başlama bayrağı.
pub const ARKA_PLAN_BAYRAGI: &str = "--arka-plan";
/// Eski kurulum klasöründe silinecek dosyalar (yalnız bunlar; başka dosyaya dokunulmaz).
pub const ESKI_KURULUM_DOSYALARI: &[&str] = &[
    "cetvel.exe",
    "cetvel-masaustu.exe",
    "uninstall.exe",
    "LICENSE-MIT.txt",
    "LICENSE-APACHE.txt",
    "THIRD-PARTY-NOTICES.txt",
];
/// Eski kısayol dosyasının adı.
pub const ESKI_KISAYOL_ADI: &str = "Cetvel.lnk";

/// Geçiş işlemlerinin soyutlaması (gerçek: `schtasks`, kayıt defteri, dosya sistemi; testte sahte).
pub(crate) trait GecisIslemleri {
    fn gorev_var_mi(&mut self, ad: &str) -> bool;
    /// Çalışan görev örneğini sonlandırır (`schtasks /End`).
    fn gorev_bitir(&mut self, ad: &str) -> Result<(), String>;
    fn gorev_sil(&mut self, ad: &str) -> Result<(), String>;
    /// Boş görev klasörünü siler: `Ok(true)` silindi, `Ok(false)` yok ya da boş değil.
    fn gorev_klasoru_sil(&mut self, ad: &str) -> Result<bool, String>;
    fn run_var_mi(&mut self, deger: &str) -> bool;
    /// `Run` ve `StartupApproved\Run` altındaki değeri siler.
    fn run_sil(&mut self, deger: &str) -> Result<(), String>;
    /// HKCU `Run` altına değer yazar.
    fn run_yaz(&mut self, deger: &str, komut: &str) -> Result<(), String>;
    /// Bu `kadran.exe`'nin yanındaki masaüstü uygulaması (yoksa `None`).
    fn masaustu_exe(&mut self) -> Option<PathBuf>;
    /// Eski kaldırma kaydı varsa kurulum klasörü (`InstallLocation`, yoksa kaldırıcının klasörü).
    fn eski_kurulum_dizini(&mut self) -> Option<PathBuf>;
    fn kaldirma_kaydi_var_mi(&mut self) -> bool;
    /// Kaldırma kaydını ve eski üretici anahtarını siler.
    fn kaldirma_kaydini_sil(&mut self) -> Result<(), String>;
    /// Eski servisi kendi ikilisiyle durdurur (`cetvel.exe durdur`).
    fn eski_servisi_durdur(&mut self, exe: &Path) -> Result<(), String>;
    /// Bu kullanıcının çalışan eski masaüstü uygulamasını kapatır; kapatılan varsa `Ok(true)`.
    fn eski_masaustunu_kapat(&mut self) -> Result<bool, String>;
    /// Silinmeye aday eski kısayollar (Başlat menüsü ve masaüstü).
    fn kisayol_adaylari(&mut self) -> Vec<PathBuf>;
    fn dosya_var_mi(&mut self, yol: &Path) -> bool;
    /// Dosyayı siler; kilitliyse kenara alıp (aynı klasörde) silmeyi dener.
    fn dosya_sil(&mut self, yol: &Path) -> Result<(), String>;
    /// Klasördeki `cetvel-eski-*.exe` kopyaları (önceki yükseltmelerden kalan).
    fn eski_kopyalar(&mut self, dizin: &Path) -> Vec<PathBuf>;
    fn klasor_bossa_sil(&mut self, dizin: &Path) -> Result<bool, String>;
    /// Veri klasörü geçişi (`kadran_depo::veri_gecisi_yap`); yapılanların satırları.
    fn veri_gecisi(&mut self) -> Vec<String>;
}

/// Geçiş raporu.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GecisRaporu {
    pub yapilan: Vec<String>,
    pub uyarilar: Vec<String>,
}

/// Eski kurulumu geçirir (bkz. modül belgesi). Hiçbir adımın hatası diğerlerini durdurmaz.
pub(crate) fn eski_kurulumu_gecir(k: &mut impl GecisIslemleri) -> GecisRaporu {
    let mut r = GecisRaporu::default();
    let dizin = k.eski_kurulum_dizini();

    // 1. Eski süreçler: veri klasörü kilitli kalmasın.
    if let Some(d) = &dizin {
        let exe = d.join("cetvel.exe");
        if k.dosya_var_mi(&exe) {
            match k.eski_servisi_durdur(&exe) {
                Ok(()) => r
                    .yapilan
                    .push("Eski Cetvel servisi durduruldu.".to_string()),
                Err(e) => r.uyarilar.push(format!("Eski servis durdurulamadı: {e}")),
            }
        }
    }
    for ad in ESKI_GOREV_ADLARI {
        if k.gorev_var_mi(ad) {
            // Çalışmıyorsa `/End` hata döner; zararsız.
            let _ = k.gorev_bitir(ad);
        }
    }
    match k.eski_masaustunu_kapat() {
        Ok(true) => r
            .yapilan
            .push("Eski Cetvel masaüstü uygulaması kapatıldı.".to_string()),
        Ok(false) => {}
        Err(e) => r
            .uyarilar
            .push(format!("Eski masaüstü uygulaması kapatılamadı: {e}")),
    }

    // 2. Veri.
    r.yapilan.extend(k.veri_gecisi());

    // 3. Görevler ve oturum açılışı kayıtları.
    for ad in ESKI_GOREV_ADLARI {
        if !k.gorev_var_mi(ad) {
            continue;
        }
        match k.gorev_sil(ad) {
            Ok(()) => r.yapilan.push(format!("Eski görev '{ad}' silindi.")),
            Err(e) => r
                .uyarilar
                .push(format!("Eski görev '{ad}' silinemedi: {e}")),
        }
    }
    if let Err(e) = k.gorev_klasoru_sil(ESKI_GOREV_KLASORU) {
        r.uyarilar.push(format!(
            "Görev Zamanlayıcı'daki boş '{ESKI_GOREV_KLASORU}' klasörü silinemedi: {e}"
        ));
    }
    // Eski masaüstü otomatik başlıyorduysa Kadran da öyle başlasın (masaüstü açılışta ayarı
    // `Run` kaydına eşitlediği için kayıt eski adla silinirse tercih kaybolurdu).
    if k.run_var_mi(ESKI_MASAUSTU_RUN)
        && !k.run_var_mi(MASAUSTU_RUN)
        && let Some(exe) = k.masaustu_exe()
    {
        let komut = format!("\"{}\" {ARKA_PLAN_BAYRAGI}", exe.display());
        match k.run_yaz(MASAUSTU_RUN, &komut) {
            Ok(()) => r
                .yapilan
                .push("Masaüstü otomatik başlatma Kadran'a aktarıldı.".to_string()),
            Err(e) => r
                .uyarilar
                .push(format!("Masaüstü otomatik başlatma aktarılamadı: {e}")),
        }
    }
    for deger in ESKI_RUN_DEGERLERI {
        if !k.run_var_mi(deger) {
            continue;
        }
        match k.run_sil(deger) {
            Ok(()) => r
                .yapilan
                .push(format!("Oturum açılışı kaydı '{deger}' silindi.")),
            Err(e) => r
                .uyarilar
                .push(format!("Oturum açılışı kaydı '{deger}' silinemedi: {e}")),
        }
    }

    // 4. Kısayollar.
    for yol in k.kisayol_adaylari() {
        if !k.dosya_var_mi(&yol) {
            continue;
        }
        match k.dosya_sil(&yol) {
            Ok(()) => r
                .yapilan
                .push(format!("Eski kısayol silindi: {}", yol.display())),
            Err(e) => r
                .uyarilar
                .push(format!("Eski kısayol silinemedi ({}): {e}", yol.display())),
        }
    }

    // 5. Eski kurulum ikilileri ve kaldırma kaydı (veri klasörlerine dokunulmaz). Silinemeyen
    // dosya kalırsa kaldırma kaydı korunur: sonraki çalıştırma klasörü yine bulur.
    let mut kalan = false;
    if let Some(d) = &dizin {
        let mut adaylar: Vec<PathBuf> = ESKI_KURULUM_DOSYALARI.iter().map(|a| d.join(a)).collect();
        adaylar.extend(k.eski_kopyalar(d));
        let mut silinen = 0;
        for yol in adaylar {
            if !k.dosya_var_mi(&yol) {
                continue;
            }
            match k.dosya_sil(&yol) {
                Ok(()) => silinen += 1,
                Err(e) => {
                    kalan = true;
                    r.uyarilar
                        .push(format!("Eski dosya silinemedi ({}): {e}", yol.display()));
                }
            }
        }
        if silinen > 0 {
            r.yapilan.push(format!(
                "Eski kurulumdan {silinen} dosya silindi ({}).",
                d.display()
            ));
        }
        if let Ok(true) = k.klasor_bossa_sil(d) {
            r.yapilan
                .push(format!("Boş eski kurulum klasörü silindi: {}", d.display()));
        }
    }
    if !kalan && k.kaldirma_kaydi_var_mi() {
        match k.kaldirma_kaydini_sil() {
            Ok(()) => r
                .yapilan
                .push("Eski Cetvel kaldırma kaydı silindi (veriler korunur).".to_string()),
            Err(e) => r
                .uyarilar
                .push(format!("Eski kaldırma kaydı silinemedi: {e}")),
        }
    }
    r
}

/// `InstallLocation`/`UninstallString` değerinden kurulum klasörünü çıkarır (saf).
pub fn kurulum_dizini_coz(konum: Option<&str>, kaldirici: Option<&str>) -> Option<PathBuf> {
    let temiz = |s: &str| s.trim().trim_matches('"').trim().to_string();
    if let Some(k) = konum.map(temiz).filter(|k| !k.is_empty()) {
        return Some(PathBuf::from(k));
    }
    let k = kaldirici.map(temiz).filter(|k| !k.is_empty())?;
    Path::new(&k).parent().map(Path::to_path_buf)
}

/// Gerçek sistem işlemleri.
pub(crate) struct GercekGecis {
    pub yollar: kadran_depo::KadranYollar,
}

const RUN_ANAHTARI: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_ONAY_ANAHTARI: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn gizli_komut(program: &str) -> std::process::Command {
    let mut komut = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        komut.creation_flags(crate::kurulum::CREATE_NO_WINDOW);
    }
    komut
}

impl GecisIslemleri for GercekGecis {
    fn gorev_var_mi(&mut self, ad: &str) -> bool {
        crate::kurulum::GercekKayit::schtasks(&["/Query", "/TN", ad]).is_ok()
    }

    fn gorev_bitir(&mut self, ad: &str) -> Result<(), String> {
        crate::kurulum::GercekKayit::schtasks(&["/End", "/TN", ad])
    }

    fn gorev_sil(&mut self, ad: &str) -> Result<(), String> {
        crate::kurulum::GercekKayit::schtasks(&["/Delete", "/TN", ad, "/F"])
    }

    fn gorev_klasoru_sil(&mut self, ad: &str) -> Result<bool, String> {
        crate::kurulum::gorev_klasorunu_sil(ad)
    }

    fn run_var_mi(&mut self, deger: &str) -> bool {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        [RUN_ANAHTARI, RUN_ONAY_ANAHTARI].iter().any(|a| {
            hkcu.open_subkey(a)
                .ok()
                .and_then(|k| k.get_raw_value(deger).ok())
                .is_some()
        })
    }

    fn run_sil(&mut self, deger: &str) -> Result<(), String> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut hata = None;
        for anahtar in [RUN_ANAHTARI, RUN_ONAY_ANAHTARI] {
            if let Ok(k) = hkcu.open_subkey_with_flags(anahtar, KEY_SET_VALUE)
                && let Err(e) = k.delete_value(deger)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                hata = Some(e.to_string());
            }
        }
        hata.map_or(Ok(()), Err)
    }

    fn run_yaz(&mut self, deger: &str, komut: &str) -> Result<(), String> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let (anahtar, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(RUN_ANAHTARI)
            .map_err(|e| e.to_string())?;
        anahtar.set_value(deger, &komut).map_err(|e| e.to_string())
    }

    fn masaustu_exe(&mut self) -> Option<PathBuf> {
        let exe = std::env::current_exe()
            .ok()?
            .with_file_name(crate::kurulum::MASAUSTU_EXE_ADI);
        exe.is_file().then_some(exe)
    }

    fn eski_kurulum_dizini(&mut self) -> Option<PathBuf> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let k = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(ESKI_KALDIRMA_ANAHTARI)
            .ok()?;
        let konum: Option<String> = k.get_value("InstallLocation").ok();
        let kaldirici: Option<String> = k.get_value("UninstallString").ok();
        kurulum_dizini_coz(konum.as_deref(), kaldirici.as_deref())
    }

    fn kaldirma_kaydi_var_mi(&mut self) -> bool {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(ESKI_KALDIRMA_ANAHTARI)
            .is_ok()
    }

    fn kaldirma_kaydini_sil(&mut self) -> Result<(), String> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        hkcu.delete_subkey_all(ESKI_KALDIRMA_ANAHTARI)
            .map_err(|e| e.to_string())?;
        // Tauri NSIS üretici anahtarı (`Software\Cetvel\Cetvel`): yalnız kurulum durumu tutar.
        let _ = hkcu.delete_subkey_all(format!(r"{ESKI_URETICI_ANAHTARI}\Cetvel"));
        if let Ok(ust) = hkcu.open_subkey(ESKI_URETICI_ANAHTARI)
            && ust.enum_keys().next().is_none()
            && ust.enum_values().next().is_none()
        {
            let _ = hkcu.delete_subkey(ESKI_URETICI_ANAHTARI);
        }
        Ok(())
    }

    fn eski_servisi_durdur(&mut self, exe: &Path) -> Result<(), String> {
        let c = gizli_komut(&exe.to_string_lossy())
            .arg("durdur")
            .output()
            .map_err(|e| e.to_string())?;
        if c.status.success() {
            Ok(())
        } else {
            Err(crate::kurulum::konsol_metni(&c.stderr))
        }
    }

    fn eski_masaustunu_kapat(&mut self) -> Result<bool, String> {
        let kullanici = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
            (Ok(a), Ok(b)) => format!("{a}\\{b}"),
            (_, Ok(b)) => b,
            _ => return Ok(false),
        };
        let c = gizli_komut("taskkill.exe")
            .args([
                "/F",
                "/IM",
                "cetvel-masaustu.exe",
                "/FI",
                &format!("USERNAME eq {kullanici}"),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        // Eşleşen süreç yoksa taskkill başarılı döner ama "INFO" yazar; başarı + çıktıda PID.
        let cikti = crate::kurulum::konsol_metni(&c.stdout);
        Ok(c.status.success() && cikti.contains("PID"))
    }

    fn kisayol_adaylari(&mut self) -> Vec<PathBuf> {
        let mut v = vec![self.yollar.baslat_kisayolu.with_file_name(ESKI_KISAYOL_ADI)];
        if let Some(masaustu) = masaustu_klasoru() {
            v.push(masaustu.join(ESKI_KISAYOL_ADI));
        }
        v
    }

    fn dosya_var_mi(&mut self, yol: &Path) -> bool {
        yol.is_file()
    }

    fn dosya_sil(&mut self, yol: &Path) -> Result<(), String> {
        match std::fs::remove_file(yol) {
            Ok(()) => Ok(()),
            Err(e) => {
                // Çalışan exe silinemez ama yeniden adlandırılabilir; kopya sonraki geçişte silinir.
                let kenar = yol.with_file_name(format!(
                    "cetvel-eski-{}.exe",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or_default()
                ));
                let exe = yol
                    .extension()
                    .is_some_and(|u| u.eq_ignore_ascii_case("exe"));
                if exe && std::fs::rename(yol, &kenar).is_ok() {
                    // Çalışan süreç kapanınca sonraki geçişte `eski_kopyalar` ile silinir.
                    std::fs::remove_file(&kenar).map_err(|_| {
                        "kullanımda; kenara alındı, sonraki çalıştırmada silinecek".to_string()
                    })
                } else {
                    Err(e.to_string())
                }
            }
        }
    }

    fn eski_kopyalar(&mut self, dizin: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dizin)
            .map(|o| {
                o.flatten()
                    .map(|g| g.path())
                    .filter(|p| {
                        p.file_name().and_then(|a| a.to_str()).is_some_and(|a| {
                            let a = a.to_ascii_lowercase();
                            a.starts_with("cetvel-eski-") && a.ends_with(".exe")
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn klasor_bossa_sil(&mut self, dizin: &Path) -> Result<bool, String> {
        // Bağlantı (junction) olan eski veri yolu ya da dolu klasör silinmez.
        if kadran_depo::baglanti_mi(dizin) {
            return Ok(false);
        }
        let bos = std::fs::read_dir(dizin)
            .map(|mut o| o.next().is_none())
            .unwrap_or(false);
        if !bos {
            return Ok(false);
        }
        std::fs::remove_dir(dizin)
            .map(|()| true)
            .map_err(|e| e.to_string())
    }

    fn veri_gecisi(&mut self) -> Vec<String> {
        kadran_depo::veri_gecisi_yap(&self.yollar)
            .into_iter()
            .filter(|(_, s)| !matches!(s, kadran_depo::GecisSonucu::EskiYok))
            .map(|(eski, s)| format!("Veri klasörü {}: {}.", eski.display(), s.metin()))
            .collect()
    }
}

/// Kullanıcının masaüstü klasörü (OneDrive yönlendirmesi dahil; `FOLDERID_Desktop`).
fn masaustu_klasoru() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{FOLDERID_Desktop, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
        // SAFETY: Dönen geniş dizgi kopyalandıktan sonra `CoTaskMemFree` ile bırakılır.
        unsafe {
            let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
            let yol = p.to_string().ok();
            CoTaskMemFree(Some(p.0.cast()));
            yol.map(PathBuf::from)
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Bellekte sistem: görevler, Run değerleri, dosyalar, kaldırma kaydı.
    #[derive(Default)]
    struct SahteGecis {
        gorevler: BTreeSet<String>,
        bitirilen: Vec<String>,
        klasor: bool,
        run: BTreeSet<String>,
        dosyalar: BTreeSet<PathBuf>,
        kilitli: BTreeSet<PathBuf>,
        kurulum_dizini: Option<PathBuf>,
        kaldirma_kaydi: bool,
        durdurulan: Vec<PathBuf>,
        masaustu_acik: bool,
        veri_bekliyor: bool,
        veri_cagri: usize,
        yazilan_run: Vec<String>,
    }

    impl GecisIslemleri for SahteGecis {
        fn gorev_var_mi(&mut self, ad: &str) -> bool {
            self.gorevler.contains(ad)
        }
        fn gorev_bitir(&mut self, ad: &str) -> Result<(), String> {
            self.bitirilen.push(ad.to_string());
            Ok(())
        }
        fn gorev_sil(&mut self, ad: &str) -> Result<(), String> {
            self.gorevler.remove(ad);
            Ok(())
        }
        fn gorev_klasoru_sil(&mut self, _ad: &str) -> Result<bool, String> {
            let bos = !self.gorevler.iter().any(|g| g.contains('\\'));
            let silindi = self.klasor && bos;
            if silindi {
                self.klasor = false;
            }
            Ok(silindi)
        }
        fn run_var_mi(&mut self, deger: &str) -> bool {
            self.run.contains(deger)
        }
        fn run_sil(&mut self, deger: &str) -> Result<(), String> {
            self.run.remove(deger);
            Ok(())
        }
        fn run_yaz(&mut self, deger: &str, komut: &str) -> Result<(), String> {
            self.run.insert(deger.to_string());
            self.yazilan_run.push(komut.to_string());
            Ok(())
        }
        fn masaustu_exe(&mut self) -> Option<PathBuf> {
            Some(PathBuf::from(r"C:\Programlar\Kadran\kadran-masaustu.exe"))
        }
        fn eski_kurulum_dizini(&mut self) -> Option<PathBuf> {
            self.kaldirma_kaydi
                .then(|| self.kurulum_dizini.clone())
                .flatten()
        }
        fn kaldirma_kaydi_var_mi(&mut self) -> bool {
            self.kaldirma_kaydi
        }
        fn kaldirma_kaydini_sil(&mut self) -> Result<(), String> {
            self.kaldirma_kaydi = false;
            Ok(())
        }
        fn eski_servisi_durdur(&mut self, exe: &Path) -> Result<(), String> {
            self.durdurulan.push(exe.to_path_buf());
            Ok(())
        }
        fn eski_masaustunu_kapat(&mut self) -> Result<bool, String> {
            Ok(std::mem::take(&mut self.masaustu_acik))
        }
        fn kisayol_adaylari(&mut self) -> Vec<PathBuf> {
            vec![
                PathBuf::from(r"C:\Baslat\Cetvel.lnk"),
                PathBuf::from(r"C:\Masaustu\Cetvel.lnk"),
            ]
        }
        fn dosya_var_mi(&mut self, yol: &Path) -> bool {
            self.dosyalar.contains(yol)
        }
        fn dosya_sil(&mut self, yol: &Path) -> Result<(), String> {
            if self.kilitli.contains(yol) {
                return Err("kullanımda".to_string());
            }
            self.dosyalar.remove(yol);
            Ok(())
        }
        fn eski_kopyalar(&mut self, dizin: &Path) -> Vec<PathBuf> {
            self.dosyalar
                .iter()
                .filter(|p| {
                    p.parent() == Some(dizin)
                        && p.file_name()
                            .and_then(|a| a.to_str())
                            .is_some_and(|a| a.starts_with("cetvel-eski-"))
                })
                .cloned()
                .collect()
        }
        fn klasor_bossa_sil(&mut self, dizin: &Path) -> Result<bool, String> {
            Ok(!self.dosyalar.iter().any(|p| p.starts_with(dizin)))
        }
        fn veri_gecisi(&mut self) -> Vec<String> {
            self.veri_cagri += 1;
            if std::mem::take(&mut self.veri_bekliyor) {
                vec!["Veri klasörü taşındı.".to_string()]
            } else {
                Vec::new()
            }
        }
    }

    fn eski_kurulumlu() -> SahteGecis {
        let d = PathBuf::from(r"C:\Programlar\Cetvel");
        let mut dosyalar: BTreeSet<PathBuf> =
            ESKI_KURULUM_DOSYALARI.iter().map(|a| d.join(a)).collect();
        dosyalar.insert(d.join("cetvel-eski-123.exe"));
        dosyalar.insert(PathBuf::from(r"C:\Baslat\Cetvel.lnk"));
        dosyalar.insert(PathBuf::from(r"C:\Masaustu\Cetvel.lnk"));
        SahteGecis {
            gorevler: ESKI_GOREV_ADLARI.iter().map(|a| a.to_string()).collect(),
            klasor: true,
            run: ESKI_RUN_DEGERLERI.iter().map(|a| a.to_string()).collect(),
            dosyalar,
            kurulum_dizini: Some(d),
            kaldirma_kaydi: true,
            masaustu_acik: true,
            veri_bekliyor: true,
            ..Default::default()
        }
    }

    #[test]
    fn eski_kurulumun_tum_izleri_veri_silinmeden_temizlenir() {
        let mut k = eski_kurulumlu();
        let r = eski_kurulumu_gecir(&mut k);
        assert!(r.uyarilar.is_empty(), "{:?}", r.uyarilar);
        assert_eq!(
            k.durdurulan,
            vec![PathBuf::from(r"C:\Programlar\Cetvel\cetvel.exe")]
        );
        assert_eq!(k.bitirilen.len(), ESKI_GOREV_ADLARI.len());
        assert!(k.gorevler.is_empty() && !k.klasor);
        // Eski masaüstü otomatik başlıyordu: Kadran kaydı yazıldı, eski kayıtlar silindi.
        assert_eq!(k.run, BTreeSet::from([MASAUSTU_RUN.to_string()]));
        assert_eq!(
            k.yazilan_run,
            vec![r#""C:\Programlar\Kadran\kadran-masaustu.exe" --arka-plan"#.to_string()]
        );
        assert!(k.dosyalar.is_empty(), "{:?}", k.dosyalar);
        assert!(!k.kaldirma_kaydi);
        assert!(!k.masaustu_acik);
        assert_eq!(k.veri_cagri, 1);
        let metin = r.yapilan.join("\n");
        for parca in [
            "servisi durduruldu",
            "masaüstü uygulaması kapatıldı",
            "Veri klasörü taşındı",
            "'CetvelServis' silindi",
            "'Cetvel' silindi",
            "Cetvel.lnk",
            "7 dosya silindi",
            "otomatik başlatma Kadran'a aktarıldı",
            "kaldırma kaydı silindi",
        ] {
            assert!(metin.contains(parca), "{parca}: {metin}");
        }
    }

    #[test]
    fn ikinci_calistirma_hicbir_sey_yapmaz_ve_uyarmaz() {
        let mut k = eski_kurulumlu();
        let _ = eski_kurulumu_gecir(&mut k);
        let r = eski_kurulumu_gecir(&mut k);
        assert!(r.yapilan.is_empty(), "{:?}", r.yapilan);
        assert!(r.uyarilar.is_empty(), "{:?}", r.uyarilar);
        assert_eq!(k.veri_cagri, 2);
        // Hiç eski kurulum yoksa da sessiz.
        let mut bos = SahteGecis::default();
        let r = eski_kurulumu_gecir(&mut bos);
        assert_eq!(r, GecisRaporu::default());
        assert!(bos.durdurulan.is_empty());
    }

    #[test]
    fn kilitli_eski_ikili_uyarilir_kalanlar_temizlenir_sonra_tamamlanir() {
        let mut k = eski_kurulumlu();
        let kilitli = PathBuf::from(r"C:\Programlar\Cetvel\cetvel-masaustu.exe");
        k.kilitli.insert(kilitli.clone());
        let r = eski_kurulumu_gecir(&mut k);
        assert_eq!(r.uyarilar.len(), 1, "{:?}", r.uyarilar);
        assert!(r.uyarilar[0].contains("cetvel-masaustu.exe"));
        assert!(k.dosyalar.contains(&kilitli));
        // Silinemeyen dosya varken kaldırma kaydı korunur ki sonraki çalıştırma klasörü bulsun.
        assert!(k.kaldirma_kaydi);
        k.kilitli.clear();
        let r = eski_kurulumu_gecir(&mut k);
        assert!(r.uyarilar.is_empty(), "{:?}", r.uyarilar);
        assert!(k.dosyalar.is_empty(), "{:?}", k.dosyalar);
        assert!(!k.kaldirma_kaydi);
        assert!(r.yapilan.join("\n").contains("1 dosya silindi"));
    }

    #[test]
    fn kurulum_dizini_kayittan_cozulur() {
        assert_eq!(
            kurulum_dizini_coz(Some("\"C:\\A\\Cetvel\""), None),
            Some(PathBuf::from(r"C:\A\Cetvel"))
        );
        assert_eq!(
            kurulum_dizini_coz(Some("  "), Some("\"C:\\B\\Cetvel\\uninstall.exe\"")),
            Some(PathBuf::from(r"C:\B\Cetvel"))
        );
        assert_eq!(kurulum_dizini_coz(None, None), None);
    }
}
