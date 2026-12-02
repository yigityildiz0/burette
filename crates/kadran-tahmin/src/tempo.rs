//! Pencere harcama temposu (`kadran-mimari.md §3.1`, §6).
//!
//! - `beklenen = geçen / uzunluk`, `fark = kullanılan − beklenen` (`-1..=1`).
//! - `|fark| ≤ 0,02` → `planinda`; negatif `yedekte`, pozitif `acikta`. Pencerenin ilk %3'ünde
//!   ya da sıfırlama/uzunluk bilinmiyorsa `bilinmiyor`.
//! - Şiddet (puan): `≤ 2` yok, `≤ 6` hafif, `≤ 12` orta, üstü güçlü.
//! - `yeter = kalan / hız ≥ kalan süre`; hız tahmin v2 (`saatlik_hiz`, duvar saati) varsa
//!   oradan, yoksa doğrusal (`kullanılan / geçen`).
//! - `risk`: tahmin v2 `sifirlamada_kullanim` (p10/p50/p90) dağılımından "sıfırlamadan biter"
//!   olasılığı, %5 adımla. Tahmin yoksa risk yok.
//!
//! Saf hesap: arayüz, tepsi ve modlar aynı sonucu okur.

use kadran_model::{
    Durum, HavuzAnlik, KullanimAraligi, TahminBilgisi, TahminDurumu, Tempo, TempoDurumu,
    TempoSiddeti, UtcZaman,
};

/// Pencerenin bu ilk kesrinde tempo kararı verilmez.
pub const TEMPO_ISINMA_ORANI: f64 = 0.03;
/// `|fark|` bu değere kadar "planında".
pub const PLANINDA_ESIGI: f64 = 0.02;

/// Tek bir sayacın tempo girdisi.
#[derive(Debug, Clone, Copy)]
pub struct TempoGirdisi<'a> {
    pub uzunluk_dk: u64,
    pub kullanilan: f64,
    pub sifirlama: Option<UtcZaman>,
    /// `Some(false)`: pencere başlamadı.
    pub aktif: Option<bool>,
    pub tahmin: Option<&'a TahminBilgisi>,
}

fn siddet(fark: f64) -> TempoSiddeti {
    let puan = (fark.abs() * 100.0 * 1e6).round() / 1e6;
    if puan <= 2.0 {
        TempoSiddeti::Yok
    } else if puan <= 6.0 {
        TempoSiddeti::Hafif
    } else if puan <= 12.0 {
        TempoSiddeti::Orta
    } else {
        TempoSiddeti::Guclu
    }
}

fn bilinmiyor() -> Tempo {
    Tempo {
        durum: TempoDurumu::Bilinmiyor,
        fark: 0.0,
        siddet: TempoSiddeti::Yok,
        yeter: None,
        bitis: None,
        risk: None,
    }
}

/// `%5` adıma yuvarlar ve `0..=1`'e kıstırır.
fn bes_adim(p: f64) -> f64 {
    ((p.clamp(0.0, 1.0) * 20.0).round() / 20.0).clamp(0.0, 1.0)
}

/// p10/p50/p90 aralığından sıfırlama anında kullanımın `≥ 1` (kota biter) olma olasılığı.
///
/// Parçalı doğrusal dağılım: (p10, 0,1), (p50, 0,5), (p90, 0,9); kuyruklar komşu aralık
/// genişliğinde doğrusal. Tahmin motoru p'leri `1`'e kıstırdığından `pX ≥ 1` "en az" demektir.
pub fn bitme_riski(aralik: &KullanimAraligi) -> Option<f64> {
    let (p10, p50, p90) = (aralik.p10, aralik.p50, aralik.p90);
    if ![p10, p50, p90].iter().all(|p| p.is_finite()) || p10 > p50 + 1e-9 || p50 > p90 + 1e-9 {
        return None;
    }
    const BIR: f64 = 1.0 - 1e-9;
    let ara = |a: f64, fa: f64, b: f64, fb: f64| -> f64 {
        if (b - a).abs() < 1e-12 {
            fb
        } else {
            fa + (fb - fa) * ((1.0 - a) / (b - a)).clamp(0.0, 1.0)
        }
    };
    // F(1): kullanımın 1'in altında kalma olasılığı.
    let f = if p10 >= BIR {
        // En iyimser senaryo bile bitiriyor.
        0.05
    } else if p50 >= BIR {
        ara(p10, 0.1, p50, 0.5)
    } else if p90 >= BIR {
        ara(p50, 0.5, p90, 0.9)
    } else {
        let genislik = (p90 - p50).max(0.01);
        ara(p90, 0.9, p90 + genislik, 1.0)
    };
    Some(bes_adim(1.0 - f))
}

/// Tek sayacın temposu. Pencere başlamadıysa, uzunluk ya da sıfırlama bilinmiyorsa
/// `bilinmiyor`.
pub fn tempo_hesapla(g: TempoGirdisi<'_>, simdi: UtcZaman) -> Tempo {
    let Some(sifirlama) = g.sifirlama else {
        return bilinmiyor();
    };
    if g.aktif == Some(false) || g.uzunluk_dk == 0 || !g.kullanilan.is_finite() {
        return bilinmiyor();
    }
    let uzunluk_sn = (g.uzunluk_dk as f64) * 60.0;
    let kalan_sure_sn = sifirlama.fark_sn(simdi) as f64;
    if kalan_sure_sn <= 0.0 {
        return bilinmiyor();
    }
    let gecen_sn = (uzunluk_sn - kalan_sure_sn).clamp(0.0, uzunluk_sn);
    let beklenen = gecen_sn / uzunluk_sn;
    if beklenen < TEMPO_ISINMA_ORANI {
        return bilinmiyor();
    }
    let kullanilan = g.kullanilan.clamp(0.0, 1.0);
    let fark = ((kullanilan - beklenen) * 1e4).round() / 1e4;
    let fark = fark.clamp(-1.0, 1.0);
    let durum = if fark.abs() <= PLANINDA_ESIGI + 1e-9 {
        TempoDurumu::Planinda
    } else if fark < 0.0 {
        TempoDurumu::Yedekte
    } else {
        TempoDurumu::Acikta
    };

    // Hız (saatte pencere kesri): kullanılabilir tahmin v2 > doğrusal.
    let tahmin = g
        .tahmin
        .filter(|t| t.durum != TahminDurumu::TahminYok && t.neden.is_none());
    let hiz_saat = tahmin
        .and_then(|t| t.saatlik_hiz)
        .filter(|h| h.is_finite() && *h >= 0.0)
        .or_else(|| (gecen_sn > 0.0).then(|| kullanilan / (gecen_sn / 3600.0)));
    let kalan = 1.0 - kullanilan;
    let (yeter, bitis) = match hiz_saat {
        _ if kalan <= 1e-9 => (Some(false), None),
        Some(h) if h <= 1e-9 => (Some(true), None),
        Some(h) => {
            let tukenme_sn = kalan / h * 3600.0;
            if tukenme_sn >= kalan_sure_sn {
                (Some(true), None)
            } else {
                let hesap = simdi.ekle_sn(tukenme_sn.round() as i64);
                let bitis = tahmin
                    .and_then(|t| t.bitis_tahmini)
                    .filter(|b| *b > simdi && *b < sifirlama)
                    .unwrap_or(hesap);
                (Some(false), Some(bitis))
            }
        }
        None => (None, None),
    };
    let risk = if kalan <= 1e-9 {
        Some(1.0)
    } else {
        tahmin
            .and_then(|t| t.sifirlamada_kullanim.as_ref())
            .and_then(bitme_riski)
    };
    Tempo {
        durum,
        fark,
        siddet: siddet(fark),
        yeter,
        bitis,
        risk,
    }
}

/// Havuzun tüm pencereleri ve alt sayaçları (`alt:<ad>`) için tempoyu yeniden doldurur.
/// Kotası olmayan (kullanım sayacı), hatalı, kapalı ve bağlanmamış havuzlarda tempo boştur.
pub fn havuz_tempolarini_doldur(havuz: &mut HavuzAnlik, simdi: UtcZaman) {
    havuz.tempo.clear();
    if !matches!(havuz.durum, Durum::Ok | Durum::Bayat) || havuz.kullanim_sayaci_mi() {
        return;
    }
    for (ad, p) in &havuz.pencereler {
        let t = tempo_hesapla(
            TempoGirdisi {
                uzunluk_dk: p.uzunluk_dk,
                kullanilan: p.kullanilan,
                sifirlama: p.sifirlama,
                aktif: p.aktif,
                tahmin: havuz.tahmin.get(ad),
            },
            simdi,
        );
        havuz.tempo.insert(ad.clone(), t);
    }
    for (ad, a) in &havuz.alt_sayaclar {
        let ebeveyn = a.ebeveyn.as_deref().and_then(|e| havuz.pencereler.get(e));
        let anahtar = format!("alt:{ad}");
        let t = tempo_hesapla(
            TempoGirdisi {
                uzunluk_dk: a.uzunluk_dk.or(ebeveyn.map(|e| e.uzunluk_dk)).unwrap_or(0),
                kullanilan: a.kullanilan,
                sifirlama: a.sifirlama.or(ebeveyn.and_then(|e| e.sifirlama)),
                aktif: None,
                tahmin: havuz.tahmin.get(&anahtar),
            },
            simdi,
        );
        havuz.tempo.insert(anahtar, t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).unwrap()
    }

    fn girdi(kullanilan: f64, sifirlama: &str) -> TempoGirdisi<'static> {
        TempoGirdisi {
            uzunluk_dk: 10_080,
            kullanilan,
            sifirlama: Some(z(sifirlama)),
            aktif: None,
            tahmin: None,
        }
    }

    #[test]
    fn yari_gecen_haftada_esikler_ve_siddet() {
        // Sıfırlamaya 3,5 gün: geçen %50.
        let simdi = z("2026-12-02T19:00:00Z");
        let sif = "2026-12-06T07:00:00Z";
        let t = tempo_hesapla(girdi(0.51, sif), simdi);
        assert_eq!(
            (t.durum, t.siddet),
            (TempoDurumu::Planinda, TempoSiddeti::Yok)
        );
        assert!((t.fark - 0.01).abs() < 1e-9);
        let t = tempo_hesapla(girdi(0.45, sif), simdi);
        assert_eq!(
            (t.durum, t.siddet),
            (TempoDurumu::Yedekte, TempoSiddeti::Hafif)
        );
        let t = tempo_hesapla(girdi(0.60, sif), simdi);
        assert_eq!(
            (t.durum, t.siddet),
            (TempoDurumu::Acikta, TempoSiddeti::Orta)
        );
        let t = tempo_hesapla(girdi(0.80, sif), simdi);
        assert_eq!(
            (t.durum, t.siddet),
            (TempoDurumu::Acikta, TempoSiddeti::Guclu)
        );
        assert!((t.fark - 0.30).abs() < 1e-9);
        // Sınır: tam 2 / 6 / 12 puan.
        assert_eq!(
            tempo_hesapla(girdi(0.52, sif), simdi).siddet,
            TempoSiddeti::Yok
        );
        assert_eq!(
            tempo_hesapla(girdi(0.56, sif), simdi).siddet,
            TempoSiddeti::Hafif
        );
        assert_eq!(
            tempo_hesapla(girdi(0.62, sif), simdi).siddet,
            TempoSiddeti::Orta
        );
        assert_eq!(
            tempo_hesapla(girdi(0.38, sif), simdi).siddet,
            TempoSiddeti::Orta
        );
    }

    #[test]
    fn ilk_yuzde_uc_baslamamis_ve_bilinmeyen_pencere_bilinmiyor() {
        // Haftanın %2'si geçti (≈ 3,4 sa).
        let simdi = z("2026-11-29T10:21:00Z");
        let t = tempo_hesapla(girdi(0.10, "2026-12-06T07:00:00Z"), simdi);
        assert_eq!(t.durum, TempoDurumu::Bilinmiyor);
        assert!(t.yeter.is_none() && t.risk.is_none());
        let mut g = girdi(0.0, "2026-12-06T07:00:00Z");
        g.aktif = Some(false);
        assert_eq!(
            tempo_hesapla(g, z("2026-12-03T00:00:00Z")).durum,
            TempoDurumu::Bilinmiyor
        );
        let mut g = girdi(0.2, "2026-12-06T07:00:00Z");
        g.sifirlama = None;
        assert_eq!(tempo_hesapla(g, simdi).durum, TempoDurumu::Bilinmiyor);
        g.sifirlama = Some(z("2026-11-01T00:00:00Z"));
        assert_eq!(tempo_hesapla(g, simdi).durum, TempoDurumu::Bilinmiyor);
    }

    #[test]
    fn dogrusal_hizla_yeter_ve_bitis() {
        // 5 saatlik pencerenin 2 saati geçti, %60 kullanıldı: hız %30/sa, kalan %40 → 80 dk;
        // sıfırlamaya 3 sa var → yetmez, bitiş 80 dk sonra.
        let simdi = z("2026-12-02T12:00:00Z");
        let g = TempoGirdisi {
            uzunluk_dk: 300,
            kullanilan: 0.60,
            sifirlama: Some(z("2026-12-02T15:00:00Z")),
            aktif: None,
            tahmin: None,
        };
        let t = tempo_hesapla(g, simdi);
        assert_eq!(t.yeter, Some(false));
        assert_eq!(t.bitis, Some(simdi.ekle_sn(80 * 60)));
        assert!(t.risk.is_none(), "tahmin yoksa risk yok");
        // %30 kullanılmış: hız %15/sa, kalan %70 → 4 sa 40 dk > 3 sa → yeter.
        let t = tempo_hesapla(
            TempoGirdisi {
                kullanilan: 0.30,
                ..g
            },
            simdi,
        );
        assert_eq!((t.yeter, t.bitis), (Some(true), None));
        // Dolu pencere: yetmez, risk 1.
        let t = tempo_hesapla(
            TempoGirdisi {
                kullanilan: 1.0,
                ..g
            },
            simdi,
        );
        assert_eq!((t.yeter, t.risk), (Some(false), Some(1.0)));
    }

    #[test]
    fn tahmin_v2_hizi_ve_riski_kullanilir() {
        let simdi = z("2026-12-02T12:00:00Z");
        let tahmin = TahminBilgisi {
            durum: TahminDurumu::Deneysel,
            saatlik_hiz: Some(0.01),
            bitis_tahmini: None,
            sifirlamada_kullanim: Some(KullanimAraligi {
                p10: 0.6,
                p50: 0.8,
                p90: 1.0,
            }),
            ..Default::default()
        };
        let g = TempoGirdisi {
            uzunluk_dk: 300,
            kullanilan: 0.60,
            sifirlama: Some(z("2026-12-02T15:00:00Z")),
            aktif: None,
            tahmin: Some(&tahmin),
        };
        let t = tempo_hesapla(g, simdi);
        // v2 hızı %1/sa: doğrusal hız yetmez derdi, v2 yeter der.
        assert_eq!(t.yeter, Some(true));
        // p90 = 1 (kıstırılmış): en az %10 risk.
        assert_eq!(t.risk, Some(0.1));
        // Neden taşıyan (tahmin_yok) tahmin yok sayılır → doğrusal.
        let yok = TahminBilgisi {
            durum: TahminDurumu::TahminYok,
            neden: Some("hız henüz öğrenilmedi".into()),
            saatlik_hiz: Some(0.01),
            ..Default::default()
        };
        let t = tempo_hesapla(
            TempoGirdisi {
                tahmin: Some(&yok),
                ..g
            },
            simdi,
        );
        assert_eq!(t.yeter, Some(false));
    }

    #[test]
    fn risk_dagilimdan_bes_adimla() {
        let r = |p10, p50, p90| bitme_riski(&KullanimAraligi { p10, p50, p90 });
        assert_eq!(r(0.2, 0.3, 0.4), Some(0.0));
        assert_eq!(r(1.0, 1.0, 1.0), Some(0.95));
        assert_eq!(r(0.6, 1.0, 1.0), Some(0.5));
        assert_eq!(r(0.5, 0.75, 1.0), Some(0.1));
        // p50 ile p90 arasının ortasında 1: F = 0,7 → risk 0,3.
        assert_eq!(r(0.6, 0.9, 1.1), Some(0.3));
        // Sağ kuyruk: p90 = 0,95, genişlik 0,1 → F(1) = 0,95 → risk 0,05.
        assert_eq!(r(0.7, 0.85, 0.95), Some(0.05));
        assert!(r(0.9, 0.5, 1.0).is_none(), "sırasız aralık");
        assert!(r(f64::NAN, 0.5, 1.0).is_none());
    }

    #[test]
    fn havuzda_pencere_ve_alt_sayac_anahtarlari() {
        use kadran_model::{AltSayac, PencereOlcum};
        use std::collections::BTreeMap;
        let simdi = z("2026-12-02T19:00:00Z");
        let hafta = PencereOlcum {
            uzunluk_dk: 10_080,
            kullanilan: 0.30,
            kalan: 0.70,
            sifirlama: Some(z("2026-12-06T07:00:00Z")),
            etiket: None,
            aktif: None,
            tasindi: false,
            olcum_zamani: None,
        };
        let mut h = HavuzAnlik {
            tempo: BTreeMap::new(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "claude".into(),
            etiket: "Claude".into(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: None,
            pencereler: BTreeMap::from([("hafta".to_string(), hafta)]),
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: None,
            ek: None,
            hata: None,
            notlar: Vec::new(),
            kesif: None,
            etkin_kalan_zincir: None,
            plan: None,
        };
        h.alt_sayaclar.insert(
            "fable".into(),
            AltSayac {
                kullanilan: 0.70,
                kalan: Some(0.30),
                uzunluk_dk: None,
                sifirlama: None,
                etiket: Some("Weekly · Fable".into()),
                ebeveyn: Some("hafta".into()),
                ilk_gorulme: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        havuz_tempolarini_doldur(&mut h, simdi);
        assert_eq!(h.tempo["hafta"].durum, TempoDurumu::Yedekte);
        assert_eq!(h.tempo["alt:fable"].durum, TempoDurumu::Acikta);
        h.durum = Durum::Hata;
        havuz_tempolarini_doldur(&mut h, simdi);
        assert!(h.tempo.is_empty());
    }
}
