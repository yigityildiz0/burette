//! Günlük klasörlerinin ucuz taranması.
//!
//! Değişim zamanı sınırdan (şimdi − 32 gün) eski dosya aday olmaz, açılmaz. Claude'da proje
//! klasörleri her turda listelenir (oturum dosyaları oraya eklenir); daha derin klasörlere (alt ajan
//! ve iş akışı dökümleri) yalnız klasörün kendi değişim zamanı sınır içindeyse inilir. Codex'te ad
//! tarihi sınırdan eski gün klasörleri atlanır. Ara sıra yapılan **tam tarama** bu budamaları
//! uygulamaz: eski klasörde hâlâ yazılan dosya (`codex resume`) böyle bulunur ve sonraki ucuz
//! turlarda da izlenir.
//!
//! Windows'ta klasör girdisinin boy/zaman bilgisi (`FindNextFile`) dosya açmadan gelir; ancak açık
//! tutulan dosyada gecikebilir. Codex dosyayı açık tutup yazdığı için Codex'te her zaman canlı
//! bilgi (`fs::metadata`) kullanılır. Claude Code her eklemede dosyayı kapatır (bu makinede 2.956
//! dosyada klasör girdisi ile canlı bilgi aynı çıktı); canlı bilgi yalnız tam taramada son 24
//! saatte değişmiş dosyalar için alınır (gecikme olsa da en çok bir tam tarama aralığı sürer).

use std::fs::{DirEntry, Metadata};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::sayac::{Platform, karma};

/// Claude proje kökünün altında inilecek en derin klasör düzeyi.
const AZAMI_DERINLIK: u32 = 6;

#[derive(Debug, Clone)]
pub(crate) struct Aday {
    pub platform: Platform,
    pub yol: PathBuf,
    pub karma: u64,
    pub boy: u64,
    pub degisim_ns: i64,
    pub olusma_ns: Option<i64>,
    /// Ucuz tarama da bu dosyaya ulaşır mı (ulaşmıyorsa tam taramalar arasında ayrıca izlenir).
    pub ucuz_kapsar: bool,
}

/// Tarama sınırları (Unix nanosaniye).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sinirlar {
    /// Bundan eski değişim zamanlı dosya ve klasör atlanır.
    pub eski_ns: i64,
    /// Tam taramada bundan yeni Claude dosyasında canlı `fs::metadata` kullanılır.
    pub sicak_ns: i64,
    /// Codex: bundan eski (yıl, ay, gün) adlı klasörler ucuz taramada atlanır.
    pub eski_gun: (i32, u32, u32),
    pub tam: bool,
}

pub(crate) fn zaman_ns(t: SystemTime) -> Option<i64> {
    let d = t.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    i64::try_from(d.as_nanos()).ok()
}

/// Yolun kalıcı karması (Windows'ta büyük/küçük harf duyarsız).
pub(crate) fn yol_karmasi(yol: &Path) -> u64 {
    let metin = yol.to_string_lossy();
    if cfg!(windows) {
        karma(&[metin.to_lowercase().as_bytes()])
    } else {
        karma(&[metin.as_bytes()])
    }
}

fn aday_yap(platform: Platform, yol: PathBuf, m: &Metadata, ucuz_kapsar: bool) -> Option<Aday> {
    let degisim_ns = m.modified().ok().and_then(zaman_ns)?;
    Some(Aday {
        platform,
        karma: yol_karmasi(&yol),
        yol,
        boy: m.len(),
        degisim_ns,
        olusma_ns: m.created().ok().and_then(zaman_ns),
        ucuz_kapsar,
    })
}

/// Tek bir bilinen dosyayı canlı bilgiyle yeniden değerlendirir.
pub(crate) fn tek_aday(platform: Platform, yol: &Path, s: &Sinirlar) -> Option<Aday> {
    let m = std::fs::metadata(yol).ok()?;
    if !m.is_file() {
        return None;
    }
    aday_yap(platform, yol.to_path_buf(), &m, false).filter(|a| a.degisim_ns >= s.eski_ns)
}

fn girdi_zamani(g: &DirEntry) -> Option<i64> {
    g.metadata().ok()?.modified().ok().and_then(zaman_ns)
}

/// `<claude_kok>/projects` altındaki tüm `*.jsonl` dökümleri.
pub(crate) fn claude_tara(projeler: &Path, s: &Sinirlar, cikti: &mut Vec<Aday>) {
    claude_klasor(projeler, 0, true, s, cikti);
}

fn claude_klasor(klasor: &Path, derinlik: u32, kapsar: bool, s: &Sinirlar, cikti: &mut Vec<Aday>) {
    let Ok(okuyucu) = std::fs::read_dir(klasor) else {
        return;
    };
    for g in okuyucu.flatten() {
        let Ok(tur) = g.file_type() else {
            continue;
        };
        if tur.is_symlink() {
            continue;
        }
        if tur.is_dir() {
            if derinlik >= AZAMI_DERINLIK || g.file_name() == "tool-results" {
                continue;
            }
            // Proje klasörleri (derinlik 0'ın çocukları) her zaman; daha derini yalnız yeniyse.
            let yeni = derinlik == 0 || girdi_zamani(&g).is_some_and(|z| z >= s.eski_ns);
            if yeni || s.tam {
                claude_klasor(&g.path(), derinlik + 1, kapsar && yeni, s, cikti);
            }
        } else if tur.is_file()
            && g.file_name()
                .to_str()
                .is_some_and(|ad| ad.ends_with(".jsonl"))
        {
            let Ok(m) = g.metadata() else {
                continue;
            };
            let Some(z) = m.modified().ok().and_then(zaman_ns) else {
                continue;
            };
            if z < s.eski_ns {
                continue;
            }
            let yol = g.path();
            let aday = if s.tam && z >= s.sicak_ns {
                std::fs::metadata(&yol)
                    .ok()
                    .and_then(|canli| aday_yap(Platform::Claude, yol.clone(), &canli, kapsar))
            } else {
                aday_yap(Platform::Claude, yol, &m, kapsar)
            };
            cikti.extend(aday);
        }
    }
}

fn sayisal_alt_klasorler(yol: &Path) -> Vec<(u32, PathBuf)> {
    let Ok(okuyucu) = std::fs::read_dir(yol) else {
        return Vec::new();
    };
    okuyucu
        .flatten()
        .filter(|g| g.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|g| Some((g.file_name().to_str()?.parse::<u32>().ok()?, g.path())))
        .collect()
}

fn rollout_ekle(klasor: &Path, kapsar: bool, s: &Sinirlar, cikti: &mut Vec<Aday>) {
    let Ok(okuyucu) = std::fs::read_dir(klasor) else {
        return;
    };
    for g in okuyucu.flatten() {
        let ad_uygun = g
            .file_name()
            .to_str()
            .is_some_and(|ad| ad.starts_with("rollout-") && ad.ends_with(".jsonl"));
        if !ad_uygun || !g.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        // Codex dosyayı açık tutup yazar: canlı bilgi.
        let yol = g.path();
        let Ok(m) = std::fs::metadata(&yol) else {
            continue;
        };
        if let Some(a) = aday_yap(Platform::Codex, yol, &m, kapsar)
            && a.degisim_ns >= s.eski_ns
        {
            cikti.push(a);
        }
    }
}

/// `<codex_kok>/sessions` altındaki `rollout-*.jsonl` dosyaları (kökteki düz dosyalar ve
/// `YYYY/MM/DD` klasörleri).
pub(crate) fn codex_tara(oturumlar: &Path, s: &Sinirlar, cikti: &mut Vec<Aday>) {
    rollout_ekle(oturumlar, true, s, cikti);
    let (sy, sa, sg) = s.eski_gun;
    for (yil, yil_yolu) in sayisal_alt_klasorler(oturumlar) {
        let yil = yil as i32;
        if !s.tam && yil < sy {
            continue;
        }
        for (ay, ay_yolu) in sayisal_alt_klasorler(&yil_yolu) {
            if !s.tam && (yil, ay) < (sy, sa) {
                continue;
            }
            for (gun, gun_yolu) in sayisal_alt_klasorler(&ay_yolu) {
                let kapsar = (yil, ay, gun) >= (sy, sa, sg);
                if kapsar || s.tam {
                    rollout_ekle(&gun_yolu, kapsar, s, cikti);
                }
            }
        }
    }
}
