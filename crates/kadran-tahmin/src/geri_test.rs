//! Tahmin doğrulama kapısı (`plan.md §7`): kapanan pencerelerde, kapanıştan 1 sa, 6 sa ve 24 sa
//! önce verilen "sıfırlanmadan biter" tahmini gerçekle karşılaştırılır.
//!
//! Ölçütler: kesinlik ≥ 0,80, duyarlılık ≥ 0,70, bitiş anı medyan mutlak hatası ≤ 30 dk; veri
//! eşiği hafta penceresinde ≥ 2, 5 sa penceresinde ≥ 20 kapanmış pencere. Değerlendirilen
//! dönemlerde hiç tükenme yoksa (olumlu örnek yok) kesinlik/duyarlılık tanımsızdır: o zaman
//! yanlış alarm olmaması ve sıfırlamadaki kullanım tahmininin medyan hatasının ≤ 10 puan
//! olması aranır.
//!
//! [`geri_oynat`] geçmiş örnekleri zaman sırasıyla (yalnız o ana kadarki bilgiyle) besler; her
//! iz aralığında üretilen tahminler kayıt olur. Böylece kapı yeni kurulumda haftalar beklemeden
//! geçmiş veriyle ölçülür.

use serde::Serialize;

use kadran_model::{PencereOlcum, TahminDurumu, UtcZaman};

use crate::OrnekNoktasi;
use crate::akis::{AYNI_SIFIRLAMA_TOLERANSI_SN, DonemOzeti};
use crate::motor::TahminAkisi;

pub const KESINLIK_ALT: f64 = 0.80;
pub const DUYARLILIK_ALT: f64 = 0.70;
pub const MAE_UST_DK: f64 = 30.0;
pub const KULLANIM_HATASI_UST: f64 = 0.10;

/// Belli bir anda verilmiş tahminin özeti (`tahmin_izi` satırı).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IzKaydi {
    pub zaman: UtcZaman,
    pub sifirlama: UtcZaman,
    /// Sıfırlamadan önce bitecekse orta bitiş anı.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitis_p50: Option<UtcZaman>,
    pub biter_mi: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sifirlamada_p50: Option<f64>,
    pub guven: f64,
}

/// Kapı ölçümü.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct KapiSonucu {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kesinlik: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duyarlilik: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mae_dk: Option<f64>,
    /// Tükenmeyen dönemlerde sıfırlamadaki kullanım tahmininin medyan mutlak hatası (kesir).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kullanim_hatasi: Option<f64>,
    /// Değerlendirilebilen kapanmış pencere sayısı.
    pub n_pencere: usize,
    /// Karşılaştırılan (dönem, ufuk) tahmin sayısı.
    pub n_tahmin: usize,
    pub dogru_pozitif: usize,
    pub yanlis_pozitif: usize,
    pub yanlis_negatif: usize,
    pub dogru_negatif: usize,
    pub en_az_pencere: usize,
    pub gecti: bool,
    pub neden: String,
}

/// Kapı için gereken en az kapanmış pencere: hafta 2, 5 sa ve daha kısa 20, arası 14 güne denk.
pub fn en_az_pencere(uzunluk_dk: u64) -> usize {
    if uzunluk_dk >= 10_080 {
        2
    } else if uzunluk_dk <= 300 {
        20
    } else {
        (14 * 1440 / uzunluk_dk.max(1)).clamp(2, 20) as usize
    }
}

/// Değerlendirme ufukları (sn): pencereden kısa olan 1 sa, 6 sa, 24 sa; hiçbiri yoksa pencerenin
/// beşte biri.
pub fn ufuklar_sn(uzunluk_dk: u64) -> Vec<i64> {
    let l = (uzunluk_dk.max(1) * 60) as i64;
    let v: Vec<i64> = [3600, 21_600, 86_400]
        .into_iter()
        .filter(|h| *h < l)
        .collect();
    if v.is_empty() {
        vec![(l / 5).max(15)]
    } else {
        v
    }
}

/// İz (tahmin kaydı) aralığı: pencerenin beşte biri, en çok 1 sa.
pub fn iz_araligi_sn(uzunluk_dk: u64) -> i64 {
    ((uzunluk_dk.max(1) * 60) as i64 / 5).clamp(15, 3600)
}

fn medyan(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    })
}

fn yuvarla(x: f64, basamak: i32) -> f64 {
    let c = 10_f64.powi(basamak);
    (x * c).round() / c
}

/// İzleri (zamana göre artan) kapanmış dönemlerle karşılaştırır.
pub fn kapi_olc<'a>(
    izler: &[IzKaydi],
    donemler: impl IntoIterator<Item = &'a DonemOzeti>,
    uzunluk_dk: u64,
    simdi: UtcZaman,
) -> KapiSonucu {
    let uzunluk_sn = (uzunluk_dk.max(1) * 60) as i64;
    let kapsam_payi = 7200.max(uzunluk_sn / 10);
    let iz_araligi = iz_araligi_sn(uzunluk_dk);
    let ufuklar = ufuklar_sn(uzunluk_dk);
    let mut s = KapiSonucu {
        en_az_pencere: en_az_pencere(uzunluk_dk),
        ..KapiSonucu::default()
    };
    let mut hatalar_dk = Vec::new();
    let mut kullanim_hatalari = Vec::new();

    for d in donemler {
        if d.plan_kirildi || d.sifirlama > simdi {
            continue;
        }
        let degerlendirilir = d.tukenme.is_some() || d.sifirlama.fark_sn(d.son) <= kapsam_payi;
        if !degerlendirilir {
            continue;
        }
        s.n_pencere += 1;
        let kapanis = d.tukenme.unwrap_or(d.sifirlama);
        for h in &ufuklar {
            let hedef = kapanis.ekle_sn(-h);
            // `hedef`ten önceki son iz (bir iz aralığı + 1 dk tolerans içinde).
            let son_idx = izler.partition_point(|iz| iz.zaman <= hedef);
            let Some(iz) = izler[..son_idx]
                .iter()
                .rev()
                .find(|iz| iz.sifirlama.fark_sn(d.sifirlama).abs() <= AYNI_SIFIRLAMA_TOLERANSI_SN)
            else {
                continue;
            };
            if hedef.fark_sn(iz.zaman) > iz_araligi + 60 || iz.zaman < d.ilk {
                continue;
            }
            s.n_tahmin += 1;
            match (iz.biter_mi, d.tukenme) {
                (true, Some(t)) => {
                    s.dogru_pozitif += 1;
                    if let Some(b) = iz.bitis_p50 {
                        hatalar_dk.push((b.fark_sn(t).abs() as f64) / 60.0);
                    }
                }
                (true, None) => s.yanlis_pozitif += 1,
                (false, Some(_)) => s.yanlis_negatif += 1,
                (false, None) => {
                    s.dogru_negatif += 1;
                    if let Some(p) = iz.sifirlamada_p50 {
                        kullanim_hatalari.push((p - d.en_yuksek).abs());
                    }
                }
            }
        }
    }

    let tp = s.dogru_pozitif as f64;
    let pozitif_tahmin = s.dogru_pozitif + s.yanlis_pozitif;
    let gercek_pozitif = s.dogru_pozitif + s.yanlis_negatif;
    s.kesinlik = (pozitif_tahmin > 0).then(|| yuvarla(tp / pozitif_tahmin as f64, 3));
    s.duyarlilik = (gercek_pozitif > 0).then(|| yuvarla(tp / gercek_pozitif as f64, 3));
    s.mae_dk = medyan(hatalar_dk).map(|x| yuvarla(x, 1));
    s.kullanim_hatasi = medyan(kullanim_hatalari).map(|x| yuvarla(x, 3));

    if s.n_pencere < s.en_az_pencere {
        s.neden = format!(
            "yetersiz kapanmış pencere ({}/{})",
            s.n_pencere, s.en_az_pencere
        );
        return s;
    }
    if s.n_tahmin == 0 {
        s.neden = "değerlendirilebilir tahmin yok".to_string();
        return s;
    }
    if gercek_pozitif > 0 {
        let kesinlik_tamam = s.kesinlik.is_some_and(|k| k >= KESINLIK_ALT);
        let duyarlilik_tamam = s.duyarlilik.is_some_and(|d| d >= DUYARLILIK_ALT);
        let mae_tamam = s.mae_dk.is_some_and(|m| m <= MAE_UST_DK);
        s.gecti = kesinlik_tamam && duyarlilik_tamam && mae_tamam;
        s.neden = if s.gecti {
            "ölçütler tuttu".to_string()
        } else {
            let mut eksik = Vec::new();
            if !kesinlik_tamam {
                eksik.push("kesinlik");
            }
            if !duyarlilik_tamam {
                eksik.push("duyarlılık");
            }
            if !mae_tamam {
                eksik.push("bitiş hatası");
            }
            format!("tutmayan ölçüt: {}", eksik.join(", "))
        };
    } else {
        let alarm_yok = s.yanlis_pozitif == 0;
        let kullanim_tamam = s.kullanim_hatasi.is_some_and(|k| k <= KULLANIM_HATASI_UST);
        s.gecti = alarm_yok && kullanim_tamam;
        s.neden = if s.gecti {
            "tükenme yok; yanlış alarm yok ve sıfırlama kullanımı tuttu".to_string()
        } else if !alarm_yok {
            "tükenme yokken yanlış alarm".to_string()
        } else {
            "sıfırlamadaki kullanım tahmini tutmadı".to_string()
        };
    }
    s
}

/// Dönemin tamamına yayılan hata özeti: kapının 1/6/24 sa ufuklarının dışında, dönem boyunca
/// verilen her iz (en çok saatte bir) gerçekle karşılaştırılır. Erken ve alarmcı tahmin burada
/// görünür (ör. haftanın başında "10 saatte biter").
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DonemHatasi {
    /// Karşılaştırılan iz sayısı.
    pub n_tahmin: usize,
    /// Tükenmeyen dönemlerde "sıfırlamadan biter" diyen izlerin oranı.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yanlis_alarm_orani: Option<f64>,
    /// Tükenen dönemlerde "bitmez" diyen izlerin oranı.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kacirma_orani: Option<f64>,
    /// Sıfırlamadaki kullanım tahmininin medyan mutlak hatası (yüzde puanı).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kullanim_mae_puan: Option<f64>,
    /// Tükenen dönemde "biter" diyen izlerin bitiş anı medyan mutlak hatası (saat).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitis_mae_saat: Option<f64>,
}

/// İzleri (zamana göre artan) kapanmış dönemlerin tamamıyla karşılaştırır.
pub fn donem_hatasi_olc<'a>(
    izler: &[IzKaydi],
    donemler: impl IntoIterator<Item = &'a DonemOzeti>,
    uzunluk_dk: u64,
    simdi: UtcZaman,
) -> DonemHatasi {
    let uzunluk_sn = (uzunluk_dk.max(1) * 60) as i64;
    let kapsam_payi = 7200.max(uzunluk_sn / 10);
    let mut h = DonemHatasi::default();
    let (mut negatif, mut alarm, mut pozitif, mut kacirma) = (0usize, 0usize, 0usize, 0usize);
    let mut kullanim = Vec::new();
    let mut bitis = Vec::new();
    for d in donemler {
        if d.plan_kirildi || d.sifirlama > simdi {
            continue;
        }
        if d.tukenme.is_none() && d.sifirlama.fark_sn(d.son) > kapsam_payi {
            continue;
        }
        let kapanis = d.tukenme.unwrap_or(d.sifirlama);
        let bas = izler.partition_point(|iz| iz.zaman < d.ilk);
        for iz in izler[bas..].iter().take_while(|iz| iz.zaman < kapanis) {
            if iz.sifirlama.fark_sn(d.sifirlama).abs() > AYNI_SIFIRLAMA_TOLERANSI_SN {
                continue;
            }
            h.n_tahmin += 1;
            if let Some(p) = iz.sifirlamada_p50 {
                kullanim.push((p.min(1.0) - d.en_yuksek).abs() * 100.0);
            }
            match d.tukenme {
                None => {
                    negatif += 1;
                    if iz.biter_mi {
                        alarm += 1;
                    }
                }
                Some(t) => {
                    pozitif += 1;
                    if !iz.biter_mi {
                        kacirma += 1;
                    } else if let Some(b) = iz.bitis_p50 {
                        bitis.push(b.fark_sn(t).abs() as f64 / 3600.0);
                    }
                }
            }
        }
    }
    h.yanlis_alarm_orani = (negatif > 0).then(|| yuvarla(alarm as f64 / negatif as f64, 3));
    h.kacirma_orani = (pozitif > 0).then(|| yuvarla(kacirma as f64 / pozitif as f64, 3));
    h.kullanim_mae_puan = medyan(kullanim).map(|x| yuvarla(x, 1));
    h.bitis_mae_saat = medyan(bitis).map(|x| yuvarla(x, 1));
    h
}

/// Eski yöntemin (`ewma_v1`, [`crate::pencere_tahmini`]) izleri: aynı örnekler, aynı iz aralığı
/// ve o ana kadarki bilgiyle. Karşılaştırma (`kadran tahmin-sina`) içindir.
pub fn v1_izleri(ornekler: &[OrnekNoktasi], uzunluk_dk: u64) -> Vec<IzKaydi> {
    let aralik = iz_araligi_sn(uzunluk_dk);
    let mut izler = Vec::new();
    let mut donem: Vec<OrnekNoktasi> = Vec::new();
    let mut donem_sifirlama: Option<UtcZaman> = None;
    let mut son_dilim: Option<i64> = None;
    for o in ornekler {
        let Some(sifirlama) = o.sifirlama else {
            continue;
        };
        if !o.kullanilan.is_finite() || sifirlama <= o.zaman {
            continue;
        }
        let ayni = donem_sifirlama
            .is_some_and(|d| sifirlama.fark_sn(d).abs() <= AYNI_SIFIRLAMA_TOLERANSI_SN);
        if !ayni {
            donem.clear();
        }
        donem_sifirlama = Some(sifirlama);
        donem.push(o.clone());
        let dilim = o.zaman.as_offset().unix_timestamp().div_euclid(aralik);
        if son_dilim.is_some_and(|d| dilim <= d) {
            continue;
        }
        let u = o.kullanilan.clamp(0.0, 1.0);
        let olcum = PencereOlcum {
            aktif: None,
            uzunluk_dk,
            kullanilan: u,
            kalan: 1.0 - u,
            sifirlama: Some(sifirlama),
            etiket: None,
            tasindi: false,
            olcum_zamani: None,
        };
        let t = crate::pencere_tahmini(&donem, &olcum, o.zaman, o.tahmini_kaynak);
        if t.durum == TahminDurumu::TahminYok {
            continue;
        }
        son_dilim = Some(dilim);
        let biter_mi = t.sifirlanmadan_biter == Some(true);
        let kalan_sa = sifirlama.fark_sn(o.zaman).max(0) as f64 / 3600.0;
        izler.push(IzKaydi {
            zaman: o.zaman,
            sifirlama,
            bitis_p50: t.bitis_tahmini.filter(|_| biter_mi),
            biter_mi,
            sifirlamada_p50: t.saatlik_hiz.map(|r| (u + r.max(0.0) * kalan_sa).min(1.0)),
            guven: 0.0,
        });
    }
    izler
}

/// Geçmiş örnekleri (zaman sırasıyla) yeni bir akışa besler ve kapıyı ölçer.
pub fn geri_oynat(ornekler: &[OrnekNoktasi], uzunluk_dk: u64, simdi: UtcZaman) -> TahminAkisi {
    let mut akis = TahminAkisi::yeni(uzunluk_dk);
    for o in ornekler {
        akis.besle(o);
    }
    akis.kapi_guncelle(simdi);
    let _ = akis.yeni_izleri_al();
    akis
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
    }

    fn donem(sif: UtcZaman, tukenme: Option<UtcZaman>, en_yuksek: f64) -> DonemOzeti {
        DonemOzeti {
            sifirlama: sif,
            ilk: sif.ekle_sn(-7 * 86_400),
            son: tukenme.unwrap_or(sif.ekle_sn(-600)),
            en_yuksek,
            tukenme,
            plan_kirildi: false,
        }
    }

    fn iz(zaman: UtcZaman, sif: UtcZaman, bitis: Option<UtcZaman>, sk: f64) -> IzKaydi {
        IzKaydi {
            zaman,
            sifirlama: sif,
            bitis_p50: bitis,
            biter_mi: bitis.is_some(),
            sifirlamada_p50: Some(sk),
            guven: 0.8,
        }
    }

    #[test]
    fn olcutler_ve_kapi_hesaplanir() {
        let s1 = z("2026-11-09T07:00:00Z");
        let s2 = z("2026-11-16T07:00:00Z");
        let t1 = z("2026-11-08T12:00:00Z"); // s1 haftası 12:00'de tükendi
        let donemler = [donem(s1, Some(t1), 1.0), donem(s2, None, 0.62)];
        let mut izler = Vec::new();
        // s1: 24/6/1 sa önce "biter" ve bitişi 10 dk hatayla bildi.
        for h in [86_400, 21_600, 3600] {
            izler.push(iz(t1.ekle_sn(-h), s1, Some(t1.ekle_sn(600)), 1.0));
        }
        // s2: "bitmez", sıfırlamada %60 dedi (gerçek %62).
        for h in [86_400, 21_600, 3600] {
            izler.push(iz(s2.ekle_sn(-h), s2, None, 0.60));
        }
        izler.sort_by_key(|i| i.zaman);
        let k = kapi_olc(&izler, &donemler, 10_080, z("2026-11-17T00:00:00Z"));
        assert_eq!(k.n_pencere, 2);
        assert_eq!(k.n_tahmin, 6);
        assert_eq!((k.dogru_pozitif, k.dogru_negatif), (3, 3));
        assert_eq!(k.kesinlik, Some(1.0));
        assert_eq!(k.duyarlilik, Some(1.0));
        assert_eq!(k.mae_dk, Some(10.0));
        assert!(k.gecti, "{}", k.neden);

        // Yanlış alarm kesinliği düşürür.
        let mut kotu = izler.clone();
        for i in kotu.iter_mut().filter(|i| i.sifirlama == s2) {
            i.biter_mi = true;
            i.bitis_p50 = Some(s2.ekle_sn(-3600));
        }
        let k2 = kapi_olc(&kotu, &donemler, 10_080, z("2026-11-17T00:00:00Z"));
        assert_eq!(k2.kesinlik, Some(0.5));
        assert!(!k2.gecti);
    }

    #[test]
    fn donem_hatasi_erken_alarmi_ve_kullanim_hatasini_olcer() {
        let s1 = z("2026-11-09T07:00:00Z");
        let s2 = z("2026-11-16T07:00:00Z");
        let t1 = z("2026-11-08T12:00:00Z");
        let mut d1 = donem(s1, Some(t1), 1.0);
        d1.ilk = s1.ekle_sn(-7 * 86_400);
        let d2 = donem(s2, None, 0.62);
        let mut izler = Vec::new();
        // s1 (tükendi): biri "bitmez" (kaçırma), biri 2 sa hatayla "biter".
        izler.push(iz(t1.ekle_sn(-50 * 3600), s1, None, 0.9));
        izler.push(iz(t1.ekle_sn(-10 * 3600), s1, Some(t1.ekle_sn(7200)), 1.0));
        // s2 (tükenmedi): biri yanlış alarm, üçü doğru; kullanım tahmini %60 ve %72.
        izler.push(iz(
            s2.ekle_sn(-6 * 86_400),
            s2,
            Some(s2.ekle_sn(-86_400)),
            0.72,
        ));
        for g in [5, 3, 1] {
            izler.push(iz(s2.ekle_sn(-g * 86_400), s2, None, 0.60));
        }
        izler.sort_by_key(|i| i.zaman);
        let h = donem_hatasi_olc(&izler, [&d1, &d2], 10_080, z("2026-11-17T00:00:00Z"));
        assert_eq!(h.n_tahmin, 6);
        assert_eq!(h.yanlis_alarm_orani, Some(0.25));
        assert_eq!(h.kacirma_orani, Some(0.5));
        assert_eq!(h.bitis_mae_saat, Some(2.0));
        // Hatalar (puan): 10, 0, 10, 2, 2, 2 → medyan 2.
        assert_eq!(h.kullanim_mae_puan, Some(2.0));
    }

    #[test]
    fn v1_izleri_saatte_bir_ve_donem_basinda_sifirlanir() {
        let s1 = z("2026-12-01T12:00:00Z");
        let s2 = z("2026-12-01T17:00:00Z");
        let t0 = z("2026-12-01T07:05:00Z");
        let mut ornekler = Vec::new();
        for i in 0..150 {
            let t = t0.ekle_sn(i * 120);
            let (sif, u) = if t < s1 {
                (s1, 0.01 + i as f64 * 0.003)
            } else {
                (s2, 0.01 + (i - 147) as f64 * 0.003)
            };
            ornekler.push(OrnekNoktasi {
                zaman: t,
                kullanilan: u.max(0.0),
                sifirlama: Some(sif),
                tahmini_kaynak: false,
                hassasiyet: Some(0.1),
            });
        }
        let izler = v1_izleri(&ornekler, 300);
        assert!(!izler.is_empty());
        for cift in izler.windows(2) {
            assert!(cift[1].zaman.fark_sn(cift[0].zaman) >= 1, "zaman sıralı");
            let d0 = cift[0].zaman.as_offset().unix_timestamp() / 3600;
            let d1 = cift[1].zaman.as_offset().unix_timestamp() / 3600;
            assert!(d1 > d0, "saatte en çok bir iz");
        }
        assert!(izler.iter().all(|i| i.sifirlama == s1));
    }

    #[test]
    fn az_pencerede_kapi_gecmez_ve_plan_kirilan_donem_sayilmaz() {
        let s1 = z("2026-11-09T07:00:00Z");
        let mut d = donem(s1, None, 0.4);
        let izler = vec![iz(s1.ekle_sn(-3600), s1, None, 0.4)];
        let k = kapi_olc(&izler, [&d], 10_080, s1.ekle_sn(60));
        assert_eq!(k.n_pencere, 1);
        assert!(!k.gecti);
        assert!(k.neden.contains("yetersiz"));
        d.plan_kirildi = true;
        let k = kapi_olc(&izler, [&d], 10_080, s1.ekle_sn(60));
        assert_eq!(k.n_pencere, 0);
        assert_eq!(en_az_pencere(300), 20);
        assert_eq!(en_az_pencere(10_080), 2);
        assert_eq!(ufuklar_sn(300), vec![3600]);
        assert_eq!(ufuklar_sn(10_080), vec![3600, 21_600, 86_400]);
    }
}
