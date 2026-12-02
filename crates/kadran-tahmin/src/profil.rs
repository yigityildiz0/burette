//! Haftalık etkinlik profili: haftanın 168 saatinin (UTC saat-hafta kovası; İstanbul ofseti sabit
//! olduğu için saat dilimi gerekmez) her biri için "bu saatte kullanım sürüyor mu" olasılığı.
//!
//! Her kova Beta sayacıdır: gözlenen saat (kesirli) ve etkin saat birikir, haftada 0,85 sönümle
//! eskir. Öncül, profilin genel etkin oranına çekilmiş Beta'dır (veri yokken Beta(1,1) = 0,5).
//! Profil zamana dayalıdır; plan değişiminden (ölçü birimi) etkilenmez.

use kadran_model::UtcZaman;

pub const KOVA_SAYISI: usize = 168;
const HAFTA_SN: f64 = 604_800.0;
const HAFTALIK_SONUM: f64 = 0.85;
/// Öncülün gücü (saat cinsinden sahte gözlem).
const ONCUL_GUC: f64 = 2.0;
const Z90: f64 = 1.2816;
/// Tek kesitin profile yazılabilecek en uzun süresi: daha uzun boşluk gözlem sayılmaz.
const EN_UZUN_KESIT_SN: i64 = 8 * 86_400;

/// Kova başına `[p10, p50, p90]` etkin olasılık tablosu.
pub type OlasilikTablosu = [[f64; 3]; KOVA_SAYISI];

/// Tembel sönüm: değerler `ref_ts` anına göre `exp(λ·(t − ref))` ağırlıkla saklanır, okurken
/// `exp(−λ·(son − ref))` ile çarpılır (ekleme başına 336 çarpma yerine O(1)). Ağırlık bu sınırı
/// aşınca dizi yeniden tabanlanır.
const YENIDEN_TABAN_AGIRLIK: f64 = 1e12;

#[derive(Debug, Clone, PartialEq)]
pub struct EtkinlikProfili {
    etkin: [f64; KOVA_SAYISI],
    gozlem: [f64; KOVA_SAYISI],
    /// Görülen en geç kesit sonu (sönüm bu ana göre).
    son: Option<i64>,
    ref_ts: i64,
}

impl Default for EtkinlikProfili {
    fn default() -> Self {
        Self {
            etkin: [0.0; KOVA_SAYISI],
            gozlem: [0.0; KOVA_SAYISI],
            son: None,
            ref_ts: 0,
        }
    }
}

fn unix(z: UtcZaman) -> i64 {
    z.as_offset().unix_timestamp()
}

/// Saniye başına sönüm katsayısı `λ = −ln(0,85) / hafta`.
fn lambda() -> f64 {
    -HAFTALIK_SONUM.ln() / HAFTA_SN
}

/// Zamanın saat-hafta kovası (`0..168`).
pub fn kova(z: UtcZaman) -> usize {
    kova_ts(unix(z))
}

/// Unix saniyesinin saat-hafta kovası (`0..168`).
pub fn kova_ts(ts: i64) -> usize {
    ts.div_euclid(3600).rem_euclid(KOVA_SAYISI as i64) as usize
}

impl EtkinlikProfili {
    /// `[bas, bit)` aralığını saat kovalarına bölerek ekler. Kesit, bitiş anına göre haftada 0,85
    /// sönümle ağırlıklanır (geç gelen eski kesit de doğru sönümlenir).
    pub fn ekle(&mut self, bas: UtcZaman, bit: UtcZaman, etkin: bool) {
        let (b, e) = (unix(bas), unix(bit));
        if e <= b || e - b > EN_UZUN_KESIT_SN {
            return;
        }
        let son = match self.son {
            None => {
                self.ref_ts = e;
                e
            }
            Some(s) => s.max(e),
        };
        self.son = Some(son);
        let mut agirlik = (lambda() * (e - self.ref_ts) as f64).exp();
        if agirlik > YENIDEN_TABAN_AGIRLIK {
            // Diziyi `e` anına taşı: saklanan × exp(−λ·(e − ref)).
            let f = 1.0 / agirlik;
            for i in 0..KOVA_SAYISI {
                self.etkin[i] *= f;
                self.gozlem[i] *= f;
            }
            self.ref_ts = e;
            agirlik = 1.0;
        }
        let mut t = b;
        while t < e {
            let saat_sonu = (t.div_euclid(3600) + 1) * 3600;
            let s = saat_sonu.min(e);
            let k = kova_ts(t);
            let sure = agirlik * (s - t) as f64 / 3600.0;
            self.gozlem[k] += sure;
            if etkin {
                self.etkin[k] += sure;
            }
            t = s;
        }
    }

    /// Saklanan değerleri bugünkü (son kesit anındaki) değere çeviren çarpan.
    fn okuma_carpani(&self) -> f64 {
        self.son
            .map_or(1.0, |s| (-lambda() * (s - self.ref_ts) as f64).exp())
    }

    /// Profilin toplam (sönümlü) gözlem saati.
    pub fn kapsam_saat(&self) -> f64 {
        self.gozlem.iter().sum::<f64>() * self.okuma_carpani()
    }

    /// Genel etkin oran (öncülün ortası).
    pub fn genel_oran(&self) -> f64 {
        let f = self.okuma_carpani();
        let e: f64 = self.etkin.iter().sum::<f64>() * f;
        let g: f64 = self.gozlem.iter().sum::<f64>() * f;
        (1.0 + e) / (2.0 + g)
    }

    /// Her kova için `[p10, p50, p90]` (Beta sonsalı; normal yaklaşımı, `[0,1]`'e kırpılır).
    pub fn tablo(&self) -> OlasilikTablosu {
        let m = self.genel_oran();
        let f = self.okuma_carpani();
        let mut tablo = [[0.0; 3]; KOVA_SAYISI];
        for (k, satir) in tablo.iter_mut().enumerate() {
            let (etkin, gozlem) = (self.etkin[k] * f, self.gozlem[k] * f);
            let a = ONCUL_GUC * m + etkin;
            let b = ONCUL_GUC * (1.0 - m) + (gozlem - etkin).max(0.0);
            let ab = a + b;
            let ort = a / ab;
            let sd = (a * b / (ab * ab * (ab + 1.0))).sqrt();
            *satir = [
                (ort - Z90 * sd).clamp(0.0, 1.0),
                ort,
                (ort + Z90 * sd).clamp(0.0, 1.0),
            ];
        }
        tablo
    }

    /// `[bas, bit)` aralığında beklenen etkin saniye `[p10, p50, p90]`. `simdi_etkin` ise ilk
    /// 30 dk için olasılık en az 0,8 alınır (süren oturum hemen bitmez).
    pub fn beklenen_etkin_sn(&self, bas: UtcZaman, bit: UtcZaman, simdi_etkin: bool) -> [f64; 3] {
        let tablo = self.tablo();
        let mut top = [0.0; 3];
        let mut t = unix(bas);
        let e = unix(bit);
        while t < e {
            let s = (t + 900).min(e);
            let dt = (s - t) as f64;
            let mut p = tablo[kova_ts(t + (s - t) / 2)];
            if simdi_etkin && t - unix(bas) < 1800 {
                for pi in &mut p {
                    *pi = pi.max(0.8);
                }
            }
            for i in 0..3 {
                top[i] += p[i] * dt;
            }
            t = s;
        }
        top
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
    }

    #[test]
    fn veri_yokken_oncul_yarim_ve_bant_sirali() {
        let p = EtkinlikProfili::default();
        let t = p.tablo();
        assert!((t[0][1] - 0.5).abs() < 1e-9);
        for satir in t {
            assert!(satir[0] <= satir[1] && satir[1] <= satir[2]);
        }
    }

    #[test]
    fn gunduz_etkin_gece_bos_profili_ogrenilir() {
        let mut p = EtkinlikProfili::default();
        let bas = z("2026-11-02T00:00:00Z");
        for gun in 0..21 {
            let g = bas.ekle_sn(gun * 86_400);
            p.ekle(g, g.ekle_sn(9 * 3600), false);
            p.ekle(g.ekle_sn(9 * 3600), g.ekle_sn(17 * 3600), true);
            p.ekle(g.ekle_sn(17 * 3600), g.ekle_sn(24 * 3600), false);
        }
        let t = p.tablo();
        let gece = t[kova(z("2026-11-23T03:30:00Z"))][1];
        let gunduz = t[kova(z("2026-11-23T12:30:00Z"))][1];
        // 3 haftalık veride Beta(1,1)-güçlü öncül hâlâ biraz çeker.
        assert!(gece < 0.2, "gece {gece}");
        assert!(gunduz > 0.65, "gündüz {gunduz}");
        assert!(gunduz > 3.0 * gece);
        // Bir gün (24 sa) için beklenen etkin süre ~8 sa.
        let a = p.beklenen_etkin_sn(z("2026-11-23T00:00:00Z"), z("2026-11-24T00:00:00Z"), false);
        let saat = a[1] / 3600.0;
        assert!((7.0..=10.0).contains(&saat), "{saat}");
        assert!(a[0] <= a[1] && a[1] <= a[2]);
    }

    #[test]
    fn eski_gozlem_soner() {
        let mut p = EtkinlikProfili::default();
        let t0 = z("2026-11-02T10:00:00Z");
        p.ekle(t0, t0.ekle_sn(3600), true);
        let once = p.kapsam_saat();
        // 4 hafta sonra küçük bir gözlem: eski birikim 0,85^4 ile çarpılır.
        let t1 = t0.ekle_sn(4 * 604_800);
        p.ekle(t1, t1.ekle_sn(60), false);
        let beklenen = once * 0.85_f64.powi(4) + 60.0 / 3600.0;
        assert!((p.kapsam_saat() - beklenen).abs() < 1e-3);
    }

    #[test]
    fn simdi_etkinse_ilk_yarim_saat_en_az_yuzde_seksen() {
        let p = EtkinlikProfili::default();
        let t0 = z("2026-11-02T10:00:00Z");
        let a = p.beklenen_etkin_sn(t0, t0.ekle_sn(1800), true);
        assert!(a[1] >= 0.8 * 1800.0 - 1e-6);
    }
}
