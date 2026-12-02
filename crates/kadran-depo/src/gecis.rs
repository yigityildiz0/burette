//! Cetvel → Kadran veri klasörü geçişi (`%LOCALAPPDATA%\Cetvel` → `%LOCALAPPDATA%\Kadran`,
//! `%APPDATA%\Cetvel` → `%APPDATA%\Kadran`).
//!
//! Servis başlangıcı, masaüstü başlangıcı ve `kadran gecis` (kurulum kancası) çağırır; her çağrı
//! güvenle yinelenebilir (idempotent):
//! - Eski yol yoksa ya da zaten bağlantıysa (junction) dokunulmaz.
//! - Yeni yol yoksa eski klasör aynı birimde yeniden adlandırılır, eski yol yeniye işaret eden
//!   kalıcı junction olur (eski adla okuyan modlar ve Orkestra bozulmaz).
//! - Yeniden adlandırma kilitli dosya yüzünden olmazsa içerik kopyalanır ve boyutları doğrulanır;
//!   eski klasör yerinde kalır, sonraki açılışta yeniden denenir.
//! - İkisi de gerçek klasörse yeni esas alınır: eskide olup yenide olmayan dosyalar kopyalanır,
//!   sonra eski klasör kenara alınıp junction kurulur; kenara alınan kopya, tüm dosyaları yenide
//!   bulunduğu doğrulanınca silinir. Junction kurulamazsa eski klasör geri adlandırılır.
//!
//! Veri hiçbir adımda doğrulanmadan silinmez.

use std::io;
use std::path::{Path, PathBuf};

use crate::KadranYollar;

/// Eski ürün adı (veri klasörü adı).
pub const ESKI_AD: &str = "Cetvel";

/// Tek klasör geçişinin sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GecisSonucu {
    /// Eski klasör yok: yapılacak bir şey yok.
    EskiYok,
    /// Eski yol zaten bağlantı (junction/sembolik bağ): dokunulmadı.
    ZatenBagli,
    /// Eski klasör yeniye taşındı; `baglanti`: eski yolda junction kuruldu mu.
    Tasindi { baglanti: bool },
    /// Taşınamadı (kilitli dosya); içerik kopyalanıp doğrulandı, eski klasör yerinde kaldı.
    Kopyalandi { dosya: usize },
    /// İkisi de gerçek klasördü: eksik dosyalar kopyalandı; `baglanti`: junction kuruldu mu.
    Birlestirildi { kopyalanan: usize, baglanti: bool },
    /// Geçiş yapılamadı (sonraki açılışta yeniden denenir).
    Hata(String),
}

impl GecisSonucu {
    /// Kısa Türkçe açıklama (günlük ve CLI çıktısı için).
    pub fn metin(&self) -> String {
        match self {
            Self::EskiYok => "eski klasör yok".to_string(),
            Self::ZatenBagli => "eski yol zaten bağlantı".to_string(),
            Self::Tasindi { baglanti: true } => "taşındı, eski yol bağlantı oldu".to_string(),
            Self::Tasindi { baglanti: false } => {
                "taşındı (eski yolda bağlantı kurulamadı)".to_string()
            }
            Self::Kopyalandi { dosya } => format!(
                "{dosya} dosya kopyalandı (eski klasör kilitli; sonraki açılışta bağlantı denenecek)"
            ),
            Self::Birlestirildi {
                kopyalanan,
                baglanti,
            } => format!(
                "{kopyalanan} eksik dosya kopyalandı, {}",
                if *baglanti {
                    "eski yol bağlantı oldu"
                } else {
                    "eski klasör kilitli (sonraki açılışta yeniden denenecek)"
                }
            ),
            Self::Hata(m) => format!("geçiş yapılamadı: {m}"),
        }
    }

    /// Eski yol artık yeniye bağlı mı ya da hiç yok mu (geçiş tamam).
    pub fn tamam_mi(&self) -> bool {
        matches!(
            self,
            Self::EskiYok
                | Self::ZatenBagli
                | Self::Tasindi { baglanti: true }
                | Self::Birlestirildi { baglanti: true, .. }
        )
    }
}

/// Yol bir bağlantı (junction ya da sembolik bağ) mı. Windows'ta Rust `is_symlink`, ad vekili
/// (name surrogate) etiketli yeniden ayrıştırma noktalarını, yani junction'ı da kapsar.
pub fn baglanti_mi(yol: &Path) -> bool {
    std::fs::symlink_metadata(yol).is_ok_and(|m| m.file_type().is_symlink())
}

/// Yerel ve gezici kökler için geçişi yapar: `(eski yol, sonuç)` listesi. Yeni kökler
/// `yollar`dan, eski kökler aynı üst klasördeki `Cetvel` adından türetilir.
pub fn veri_gecisi_yap(yollar: &KadranYollar) -> Vec<(PathBuf, GecisSonucu)> {
    [&yollar.local_kok, &yollar.roaming_kok]
        .into_iter()
        .map(|yeni| {
            let eski = yeni.with_file_name(ESKI_AD);
            let sonuc = if eski == *yeni {
                GecisSonucu::EskiYok
            } else {
                klasor_gecisi(&eski, yeni)
            };
            (eski, sonuc)
        })
        .collect()
}

/// Tek klasörün geçişi (bkz. modül belgesi).
pub fn klasor_gecisi(eski: &Path, yeni: &Path) -> GecisSonucu {
    let eski_meta = match std::fs::symlink_metadata(eski) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return GecisSonucu::EskiYok,
        Err(e) => return GecisSonucu::Hata(format!("eski klasör okunamadı: {e}")),
    };
    if eski_meta.file_type().is_symlink() {
        return GecisSonucu::ZatenBagli;
    }
    if !eski_meta.is_dir() {
        return GecisSonucu::Hata("eski yol klasör değil".to_string());
    }
    match std::fs::metadata(yeni) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => tasi_ya_da_kopyala(eski, yeni),
        Err(e) => GecisSonucu::Hata(format!("yeni klasör okunamadı: {e}")),
        Ok(m) if !m.is_dir() => GecisSonucu::Hata("yeni yol klasör değil".to_string()),
        Ok(_) => birlestir(eski, yeni),
    }
}

fn tasi_ya_da_kopyala(eski: &Path, yeni: &Path) -> GecisSonucu {
    if let Some(ust) = yeni.parent()
        && let Err(e) = std::fs::create_dir_all(ust)
    {
        return GecisSonucu::Hata(format!("üst klasör oluşturulamadı: {e}"));
    }
    match std::fs::rename(eski, yeni) {
        Ok(()) => GecisSonucu::Tasindi {
            baglanti: junction_olustur(eski, yeni).is_ok(),
        },
        // Kilitli dosya (çalışan eski servis) ya da başka birim: kopyala ve doğrula.
        Err(_) => match eksikleri_kopyala(eski, yeni) {
            Ok(dosya) => GecisSonucu::Kopyalandi { dosya },
            Err(e) => GecisSonucu::Hata(format!("kopyalanamadı: {e}")),
        },
    }
}

fn birlestir(eski: &Path, yeni: &Path) -> GecisSonucu {
    let kopyalanan = match eksikleri_kopyala(eski, yeni) {
        Ok(n) => n,
        Err(e) => return GecisSonucu::Hata(format!("eksik dosyalar kopyalanamadı: {e}")),
    };
    let yedek = kenar_yolu(eski);
    if std::fs::symlink_metadata(&yedek).is_ok() {
        // Önceki denemeden kalan kenar kopyası: yenide eksiği yoksa silinir, varsa korunur.
        if yenide_hepsi_var(&yedek, yeni) {
            let _ = std::fs::remove_dir_all(&yedek);
        } else {
            return GecisSonucu::Birlestirildi {
                kopyalanan,
                baglanti: false,
            };
        }
    }
    if std::fs::rename(eski, &yedek).is_err() {
        // Eski klasörde açık dosya var: bağlantı sonraki açılışta denenir.
        return GecisSonucu::Birlestirildi {
            kopyalanan,
            baglanti: false,
        };
    }
    match junction_olustur(eski, yeni) {
        Ok(()) => {
            if yenide_hepsi_var(&yedek, yeni) {
                let _ = std::fs::remove_dir_all(&yedek);
            }
            GecisSonucu::Birlestirildi {
                kopyalanan,
                baglanti: true,
            }
        }
        Err(_) => {
            let _ = std::fs::rename(&yedek, eski);
            GecisSonucu::Birlestirildi {
                kopyalanan,
                baglanti: false,
            }
        }
    }
}

/// Junction kurulurken eski klasörün geçici olarak alındığı kardeş yol.
fn kenar_yolu(eski: &Path) -> PathBuf {
    let ad = eski
        .file_name()
        .map(|a| a.to_string_lossy().into_owned())
        .unwrap_or_else(|| ESKI_AD.to_string());
    eski.with_file_name(format!("{ad}.gecis-yedegi"))
}

/// `kaynak` ağacındaki, `hedef`te karşılığı olmayan dosyaları kopyalar ve boyutlarını doğrular.
/// Bağlantılar izlenmez. Kopyalanan dosya sayısını döndürür.
fn eksikleri_kopyala(kaynak: &Path, hedef: &Path) -> io::Result<usize> {
    std::fs::create_dir_all(hedef)?;
    let mut sayi = 0;
    for giris in std::fs::read_dir(kaynak)? {
        let giris = giris?;
        let tur = giris.file_type()?;
        let k = giris.path();
        let h = hedef.join(giris.file_name());
        if tur.is_symlink() {
            continue;
        }
        if tur.is_dir() {
            sayi += eksikleri_kopyala(&k, &h)?;
        } else if tur.is_file() && std::fs::symlink_metadata(&h).is_err() {
            let boy = std::fs::copy(&k, &h)?;
            if std::fs::metadata(&h)?.len() != boy {
                return Err(io::Error::other(format!(
                    "kopya doğrulanamadı: {}",
                    h.display()
                )));
            }
            sayi += 1;
        }
    }
    Ok(sayi)
}

/// `kaynak`taki her dosyanın `hedef`te aynı göreli yolda bulunup bulunmadığı.
fn yenide_hepsi_var(kaynak: &Path, hedef: &Path) -> bool {
    let Ok(okuyucu) = std::fs::read_dir(kaynak) else {
        return false;
    };
    okuyucu.flatten().all(|g| {
        let h = hedef.join(g.file_name());
        match g.file_type() {
            Ok(t) if t.is_dir() => yenide_hepsi_var(&g.path(), &h),
            Ok(t) if t.is_file() => h.exists(),
            _ => true,
        }
    })
}

/// `baglanti` yolunda `hedef` klasörüne işaret eden bir junction (bağlama noktası) kurar.
/// Yönetici yetkisi gerekmez. `baglanti` var olmamalıdır.
pub fn junction_olustur(baglanti: &Path, hedef: &Path) -> io::Result<()> {
    let mutlak = std::fs::canonicalize(hedef)?;
    let metin = mutlak.to_string_lossy().into_owned();
    // `canonicalize` `\\?\C:\...` döndürür; bağlama noktası NT yolu `\??\C:\...` ister.
    let yazdirma = metin.strip_prefix(r"\\?\").unwrap_or(&metin).to_string();
    let yerine = format!(r"\??\{yazdirma}");
    std::fs::create_dir(baglanti)?;
    let sonuc = junction_yaz(baglanti, &yerine, &yazdirma);
    if sonuc.is_err() {
        let _ = std::fs::remove_dir(baglanti);
    }
    sonuc
}

#[cfg(windows)]
fn junction_yaz(baglanti: &Path, yerine: &str, yazdirma: &str) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_MODE,
        OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::core::PCWSTR;

    const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
    const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;

    let yerine16: Vec<u16> = yerine.encode_utf16().collect();
    let yazdirma16: Vec<u16> = yazdirma.encode_utf16().collect();
    let yerine_bayt = (yerine16.len() * 2) as u16;
    let yazdirma_bayt = (yazdirma16.len() * 2) as u16;
    // MountPointReparseBuffer: 4 × u16 başlık + iki NUL sonlu ad.
    let yol_tamponu = yerine_bayt as usize + 2 + yazdirma_bayt as usize + 2;
    let veri_boyu = 8 + yol_tamponu;
    if veri_boyu > 16 * 1024 - 8 {
        return Err(io::Error::other("hedef yol çok uzun"));
    }
    let mut tampon: Vec<u8> = Vec::with_capacity(8 + veri_boyu);
    tampon.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    tampon.extend_from_slice(&(veri_boyu as u16).to_le_bytes());
    tampon.extend_from_slice(&0u16.to_le_bytes());
    tampon.extend_from_slice(&0u16.to_le_bytes()); // SubstituteNameOffset
    tampon.extend_from_slice(&yerine_bayt.to_le_bytes()); // SubstituteNameLength
    tampon.extend_from_slice(&(yerine_bayt + 2).to_le_bytes()); // PrintNameOffset
    tampon.extend_from_slice(&yazdirma_bayt.to_le_bytes()); // PrintNameLength
    for c in yerine16.iter().chain(std::iter::once(&0)) {
        tampon.extend_from_slice(&c.to_le_bytes());
    }
    for c in yazdirma16.iter().chain(std::iter::once(&0)) {
        tampon.extend_from_slice(&c.to_le_bytes());
    }

    let ad: Vec<u16> = baglanti
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: NUL sonlu yol; tutamaç yalnız bu işlevde kullanılır ve kapatılır. Tampon
    // `DeviceIoControl` süresince yaşar ve boyutu doğru verilir.
    unsafe {
        let tutamac = CreateFileW(
            PCWSTR(ad.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_MODE(0),
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
        .map_err(|e| io::Error::other(format!("bağlantı klasörü açılamadı: {e}")))?;
        let mut donen = 0u32;
        let sonuc = DeviceIoControl(
            tutamac,
            FSCTL_SET_REPARSE_POINT,
            Some(tampon.as_ptr().cast()),
            tampon.len() as u32,
            None,
            0,
            Some(&mut donen),
            None,
        );
        let _ = CloseHandle(tutamac);
        sonuc.map_err(|e| io::Error::other(format!("junction yazılamadı: {e}")))
    }
}

#[cfg(not(windows))]
fn junction_yaz(baglanti: &Path, _yerine: &str, yazdirma: &str) -> io::Result<()> {
    std::fs::remove_dir(baglanti)?;
    std::os::unix::fs::symlink(yazdirma, baglanti)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kok(ad: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kadran-gecis-{ad}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn yaz(yol: &Path, icerik: &str) {
        std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
        std::fs::write(yol, icerik).unwrap();
    }

    fn temizle(d: &Path) {
        // Junction'lar önce kaldırılır ki hedefleri iki kez silinmesin.
        for g in std::fs::read_dir(d).unwrap().flatten() {
            if baglanti_mi(&g.path()) {
                std::fs::remove_dir(g.path()).unwrap();
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn eski_yoksa_ve_zaten_bagliysa_dokunulmaz() {
        let d = kok("yok");
        let (eski, yeni) = (d.join("Cetvel"), d.join("Kadran"));
        assert_eq!(klasor_gecisi(&eski, &yeni), GecisSonucu::EskiYok);
        assert!(!yeni.exists());
        std::fs::create_dir(&yeni).unwrap();
        junction_olustur(&eski, &yeni).unwrap();
        assert!(baglanti_mi(&eski));
        assert_eq!(klasor_gecisi(&eski, &yeni), GecisSonucu::ZatenBagli);
        temizle(&d);
    }

    #[test]
    fn eski_klasor_tasinir_eski_yol_baglanti_olur_ve_ikinci_cagri_degismez() {
        let d = kok("tasi");
        let (eski, yeni) = (d.join("Cetvel"), d.join("Kadran"));
        yaz(&eski.join("anlik.json"), "{\"sema\":2}");
        yaz(&eski.join("alt").join("gecmis.sqlite"), "veri");
        let sonuc = klasor_gecisi(&eski, &yeni);
        assert_eq!(sonuc, GecisSonucu::Tasindi { baglanti: true });
        assert!(sonuc.tamam_mi());
        assert!(baglanti_mi(&eski));
        assert!(!baglanti_mi(&yeni));
        assert_eq!(
            std::fs::read_to_string(yeni.join("anlik.json")).unwrap(),
            "{\"sema\":2}"
        );
        // Eski adla okuyan tüketici aynı dosyayı görür; eski yoldan yazılan yenide görünür.
        assert_eq!(
            std::fs::read_to_string(eski.join("alt").join("gecmis.sqlite")).unwrap(),
            "veri"
        );
        std::fs::write(eski.join("yeni.txt"), "x").unwrap();
        assert!(yeni.join("yeni.txt").is_file());
        // İdempotent: ikinci çağrı hiçbir şeyi değiştirmez.
        assert_eq!(klasor_gecisi(&eski, &yeni), GecisSonucu::ZatenBagli);
        temizle(&d);
    }

    #[test]
    fn kilitli_dosya_varsa_kopyalanir_eski_kalir_sonra_birlestirilir() {
        let d = kok("kilit");
        let (eski, yeni) = (d.join("Cetvel"), d.join("Kadran"));
        yaz(&eski.join("ayarlar.toml"), "eski-ayar");
        yaz(&eski.join("alt").join("b.json"), "b");
        // Klasör içinde açık tutamaç varken klasör yeniden adlandırılamaz (çalışan eski servis).
        let kilit = std::fs::File::open(eski.join("alt").join("b.json")).unwrap();
        let sonuc = klasor_gecisi(&eski, &yeni);
        assert_eq!(sonuc, GecisSonucu::Kopyalandi { dosya: 2 });
        assert!(!sonuc.tamam_mi());
        assert!(eski.is_dir() && !baglanti_mi(&eski));
        assert_eq!(
            std::fs::read_to_string(yeni.join("ayarlar.toml")).unwrap(),
            "eski-ayar"
        );
        // Kilit sürerken: ikisi de gerçek, eksik yok, bağlantı kurulamaz (eski korunur).
        assert_eq!(
            klasor_gecisi(&eski, &yeni),
            GecisSonucu::Birlestirildi {
                kopyalanan: 0,
                baglanti: false
            }
        );
        assert!(eski.join("alt").join("b.json").is_file());
        drop(kilit);
        // Yeni servis yenide yazdı; eski servis kapanmadan önce eskiye bir dosya daha bıraktı.
        std::fs::write(yeni.join("ayarlar.toml"), "yeni-ayar").unwrap();
        yaz(&eski.join("son.json"), "son");
        let sonuc = klasor_gecisi(&eski, &yeni);
        assert_eq!(
            sonuc,
            GecisSonucu::Birlestirildi {
                kopyalanan: 1,
                baglanti: true
            }
        );
        // Yeni esas alınır, eksik dosya taşınır, kenar kopyası temizlenir.
        assert_eq!(
            std::fs::read_to_string(yeni.join("ayarlar.toml")).unwrap(),
            "yeni-ayar"
        );
        assert_eq!(
            std::fs::read_to_string(yeni.join("son.json")).unwrap(),
            "son"
        );
        assert!(baglanti_mi(&eski));
        assert!(!kenar_yolu(&eski).exists());
        assert_eq!(klasor_gecisi(&eski, &yeni), GecisSonucu::ZatenBagli);
        temizle(&d);
    }

    #[test]
    fn yollar_icin_yerel_ve_gezici_kok_birlikte_gecirilir() {
        let d = kok("yollar");
        yaz(&d.join("Local").join("Cetvel").join("anlik.json"), "{}");
        let yollar = KadranYollar::ozel_koklerle(
            d.join("Local").join("Kadran"),
            d.join("Roaming").join("Kadran"),
        );
        let sonuc = veri_gecisi_yap(&yollar);
        assert_eq!(sonuc.len(), 2);
        assert_eq!(sonuc[0].0, d.join("Local").join("Cetvel"));
        assert_eq!(sonuc[0].1, GecisSonucu::Tasindi { baglanti: true });
        assert_eq!(sonuc[1].1, GecisSonucu::EskiYok);
        assert!(yollar.local_kok.join("anlik.json").is_file());
        // Gezici kökün eski klasörü olmadığı için yeni kök de oluşturulmaz.
        assert!(!d.join("Roaming").join("Kadran").exists());
        let ikinci = veri_gecisi_yap(&yollar);
        assert!(ikinci.iter().all(|(_, s)| s.tamam_mi()));
        std::fs::remove_dir(d.join("Local").join("Cetvel")).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
}
