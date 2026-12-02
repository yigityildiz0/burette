//! Maliyet tarayıcısını (`kadran-maliyet`) servis içinde çalıştıran görev.
//!
//! - İlk dizinleme: tek `spawn_blocking` iş parçacığında, arka plan iş parçacığı kipinde (düşük
//!   CPU/G/Ç önceliği), `bitti` olana dek turlar arasında 75 ms ara verilerek.
//! - Sonrası etkinlik güdümlü: Claude/Codex günlük ağaçlarında değişim bildirimi geldiyse
//!   [`ETKIN_ARALIK`] (90 sn) arayla, gelmediyse en geç [`BOSTA_ARALIK`] (12 dk) bir tur; pilde
//!   aralıklar iki katı.
//! - Yalnız kalıcı durum değiştiyse ya da yerel gün döndüyse `maliyet.json` atomik yazılır
//!   (geçici dosya + yeniden adlandırma); değişiklik yokken diske yazılmaz.
//! - `[maliyet] tarayici_acik = false` iken hiç çalışmaz (tarayıcı ve SQLite kapatılır).
//!
//! 35 günden eski dosyalar `kadran-maliyet` içinde zaten atlanır (değişim zamanı 32 günden eski
//! dosya/klasör taranmaz, 35 günden eski kova budanır).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use kadran_depo::{KadranYollar, atomik_yaz_json};
use kadran_maliyet::{MaliyetAyari, MaliyetOzeti, MaliyetTarayici};
use time::{OffsetDateTime, UtcOffset};
use tokio::sync::watch;

use crate::durum::PaylasilanServisDurumu;
use crate::etkinlik::{ArkaPlanKipi, DegisimIzleyici, pilde_mi, yerel_saat_farki};

/// Günlükler değişiyorken en sık tur aralığı.
pub const ETKIN_ARALIK: Duration = Duration::from_secs(90);
/// Değişim yokken en geç tur aralığı.
pub const BOSTA_ARALIK: Duration = Duration::from_secs(12 * 60);
/// İlk dizinlemede turlar arası ara (diski ve çekirdeği boğmamak için).
const DIZINLEME_ARASI: Duration = Duration::from_millis(75);
/// Ayar kapalıyken yeniden bakma aralığı.
const KAPALI_BAKIS: Duration = Duration::from_secs(60);

/// İzlenecek günlük kökleri: `<claude>/projects`, `<codex>/sessions`.
fn gunluk_dizinleri(ayar: &MaliyetAyari) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(k) = &ayar.claude_kok {
        v.push(k.join("projects"));
    }
    if let Some(k) = &ayar.codex_kok {
        v.push(k.join("sessions"));
    }
    v
}

/// Tek bir arka plan işinin sonucu.
struct IsSonucu {
    tarayici: Option<MaliyetTarayici>,
    ozet: Option<MaliyetOzeti>,
    bitti: bool,
}

/// Tarayıcıyı `bitti` olana (ya da iptale) dek turlar; gerekiyorsa özet üretir. Arka plan
/// iş parçacığı kipinde çalışır (bloklayan iş parçacığında çağrılmalı).
fn turla_ve_ozetle(
    tarayici: Option<MaliyetTarayici>,
    ayar: MaliyetAyari,
    ozet_zorla: bool,
    iptal: &AtomicBool,
) -> IsSonucu {
    let _kip = ArkaPlanKipi::baslat();
    let mut t = match tarayici {
        Some(t) => t,
        None => match MaliyetTarayici::yeni(ayar) {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("maliyet tarayıcısı açılamadı: {e}");
                return IsSonucu {
                    tarayici: None,
                    ozet: None,
                    bitti: false,
                };
            }
        },
    };
    let mut degisti = false;
    let mut bitti = false;
    loop {
        match t.tur(OffsetDateTime::now_utc()) {
            Ok(s) => {
                degisti |= s.degisti;
                if s.bitti {
                    bitti = true;
                    break;
                }
            }
            Err(e) => {
                tracing::warn!("maliyet turu tamamlanamadı: {e}");
                break;
            }
        }
        if iptal.load(Ordering::Relaxed) {
            break;
        }
        std::thread::sleep(DIZINLEME_ARASI);
    }
    let ozet = if degisti || ozet_zorla {
        t.ozet(OffsetDateTime::now_utc(), yerel_saat_farki())
            .map_err(|e| tracing::warn!("maliyet özeti üretilemedi: {e}"))
            .ok()
    } else {
        None
    };
    IsSonucu {
        tarayici: Some(t),
        ozet,
        bitti,
    }
}

/// Yerel gün numarası (gün dönümünde "bugün" alanları yeniden hesaplansın).
fn yerel_gun(fark: UtcOffset) -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp() + i64::from(fark.whole_seconds()))
        .div_euclid(86_400)
}

/// Servis kapanana dek maliyet tarayıcısını çalıştırır.
pub async fn maliyet_izleyicisi_calistir(
    durum: Arc<PaylasilanServisDurumu>,
    yollar: KadranYollar,
    mut kapanis: watch::Receiver<bool>,
) {
    let iptal = Arc::new(AtomicBool::new(false));
    let mut tarayici: Option<MaliyetTarayici> = None;
    let mut izleyici: Option<DegisimIzleyici> = None;
    let mut ilk_tamam = false;
    let mut son_tur: Option<Instant> = None;
    let mut son_gun: Option<i64> = None;

    loop {
        if *kapanis.borrow() {
            break;
        }
        let acik = durum.ayarlar_kopya().maliyet.tarayici_acik;
        let carpan = if pilde_mi() { 2 } else { 1 };
        let bekle = if !acik {
            // Kapalı: tarayıcı ve izleyici bırakılır (SQLite kapanır, bellek geri verilir).
            tarayici = None;
            izleyici = None;
            ilk_tamam = false;
            son_tur = None;
            KAPALI_BAKIS
        } else {
            let ayar = MaliyetAyari::varsayilan(Some(yollar.maliyet_veritabani()));
            let iz = izleyici.get_or_insert_with(|| DegisimIzleyici::yeni(gunluk_dizinleri(&ayar)));
            let degisti = iz.yokla();
            let gecen = son_tur.map(|s| s.elapsed());
            let gun = yerel_gun(yerel_saat_farki());
            let gun_dondu = son_gun.is_some_and(|g| g != gun);
            let dosya_yok = !yollar.maliyet_dosyasi().exists();
            let zamani = !ilk_tamam
                || gecen.is_none()
                || (degisti && gecen.is_some_and(|g| g >= ETKIN_ARALIK * carpan))
                || gecen.is_some_and(|g| g >= BOSTA_ARALIK * carpan)
                || gun_dondu
                || dosya_yok;
            if zamani {
                let ozet_zorla = gun_dondu || dosya_yok || son_gun.is_none();
                let mevcut = tarayici.take();
                let iptal_k = Arc::clone(&iptal);
                let sonuc = tokio::task::spawn_blocking(move || {
                    turla_ve_ozetle(mevcut, ayar, ozet_zorla, &iptal_k)
                })
                .await;
                match sonuc {
                    Ok(s) => {
                        tarayici = s.tarayici;
                        ilk_tamam |= s.bitti;
                        if let Some(ozet) = s.ozet {
                            match atomik_yaz_json(&yollar.maliyet_dosyasi(), &ozet) {
                                Ok(()) => son_gun = Some(gun),
                                Err(e) => tracing::warn!("maliyet.json yazılamadı: {e}"),
                            }
                        } else if son_gun.is_none() && !dosya_yok {
                            son_gun = Some(gun);
                        }
                    }
                    Err(_) => tracing::warn!("maliyet turu yarıda kaldı; sonraki turda yeniden"),
                }
                son_tur = Some(Instant::now());
                if ilk_tamam && !degisti {
                    // İlk dizinleme sonrası tepe bellek geri verilsin.
                    crate::etkinlik::calisma_kumesini_kirp();
                }
            }
            // Değişim bildirimi bloklamadan sorgulanır: kısa uyku, tur kararı yukarıda.
            ETKIN_ARALIK * carpan
        };
        tokio::select! {
            _ = tokio::time::sleep(bekle) => {}
            _ = kapanis.changed() => {}
        }
    }
    iptal.store(true, Ordering::Relaxed);
}

/// `GET /v1/maliyet`: yayımlanan `maliyet.json` içeriği (yoksa `None`).
pub fn maliyet_json_oku(yollar: &KadranYollar) -> Option<serde_json::Value> {
    let metin = std::fs::read_to_string(yollar.maliyet_dosyasi()).ok()?;
    serde_json::from_str(&metin).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bos_kaynaklarla_ilk_dizinleme_biter_ve_ozet_uretir() {
        let kok = std::env::temp_dir().join(format!("kadran-maliyet-iz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kok);
        std::fs::create_dir_all(kok.join("claude").join("projects")).unwrap();
        let ayar = MaliyetAyari {
            claude_kok: Some(kok.join("claude")),
            codex_kok: Some(kok.join("codex")),
            durum_yolu: Some(kok.join("maliyet.sqlite")),
            ..MaliyetAyari::varsayilan(None)
        };
        let iptal = AtomicBool::new(false);
        let s = turla_ve_ozetle(None, ayar.clone(), true, &iptal);
        assert!(s.bitti);
        let ozet = s.ozet.expect("zorlanan özet");
        let json = serde_json::to_value(&ozet).unwrap();
        assert!(json.get("platformlar").is_some());
        // İkinci tur: değişiklik yoksa özet (ve disk yazımı) yok.
        let s2 = turla_ve_ozetle(s.tarayici, ayar, false, &iptal);
        assert!(s2.bitti && s2.ozet.is_none());
        assert_eq!(gunluk_dizinleri(&MaliyetAyari::varsayilan(None)).len(), 2);
        let _ = std::fs::remove_dir_all(&kok);
    }
}
