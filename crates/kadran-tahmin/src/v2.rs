//! Profil tabanlı bitiş tahmini (`profil_v2`).
//!
//! `U(t) = u + r_a · A(t)`: `r_a` etkin saniye başına hız (akış), `A(t)` şimdiden `t`'ye
//! beklenen etkin saniye (haftalık profil). Sıfırlamaya kadar adımlarla taranır; ilk `U ≥ 1`
//! anı bitiştir. Güven aralığı hız yayılımı (oturum hızlarının logaritması) ile profil
//! p10/p90'ının birleşimidir; niceleme için kalana ±h/2 eklenir.

use kadran_model::{
    AltSayac, KullanimAraligi, PencereOlcum, TahminBilgisi, TahminDurumu, UtcZaman,
};

use crate::akis::AkisDurumu;
use crate::profil::{EtkinlikProfili, OlasilikTablosu, kova_ts};

/// `TahminBilgisi.yontem` değeri.
pub const YONTEM_V2: &str = "profil_v2";
/// Oturum sürekliliği: şu an kullanım sürüyorsa etkin olasılığın tabanı
/// `ETKIN_ALT_OLASILIK · exp(−Δt / T)`; `T` ortalama oturum süresi (bu sınırlar içinde). Profil
/// saat ortalamasıdır; süren bir oturumun devam etme eğilimini (kısa pencerede belirleyici)
/// taşımaz.
const ETKIN_ALT_OLASILIK: f64 = 0.9;
const OTURUM_SURESI_ALT_SN: f64 = 1800.0;
const OTURUM_SURESI_UST_SN: f64 = 6.0 * 3600.0;
/// Sıfırlama sonrasına uzatılan taramanın üst sınırı (v1 ile uyum: bitiş sıfırlamadan sonra
/// da yazılabilir, `sifirlanmadan_biter = false`).
const UZATMA_UST_SN: i64 = 35 * 86_400;
const UZATMA_ADIM_SN: i64 = 900;
const Z90: f64 = 1.2816;

/// Tahmin edilecek sayacın anlık ölçümü (pencere ya da alt sayaç).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SayacOlcumu {
    pub kullanilan: f64,
    pub kalan: f64,
    pub sifirlama: Option<UtcZaman>,
    pub uzunluk_dk: u64,
}

impl From<&PencereOlcum> for SayacOlcumu {
    fn from(p: &PencereOlcum) -> Self {
        Self {
            kullanilan: p.kullanilan,
            kalan: p.kalan,
            sifirlama: p.sifirlama,
            uzunluk_dk: p.uzunluk_dk,
        }
    }
}

impl SayacOlcumu {
    /// Alt sayaçtan ölçüm; süre yoksa `varsayilan_dk` (ör. ebeveyn penceresinin süresi).
    pub fn alt_sayactan(a: &AltSayac, varsayilan_dk: u64) -> Self {
        Self {
            kullanilan: a.kullanilan,
            kalan: a
                .kalan
                .unwrap_or_else(|| (1.0 - a.kullanilan).clamp(0.0, 1.0)),
            sifirlama: a.sifirlama,
            uzunluk_dk: a.uzunluk_dk.filter(|d| *d > 0).unwrap_or(varsayilan_dk),
        }
    }
}

/// Pencere uzunluğuna göre tarama adımı (sn): 5 sa → 900, 5 dk → 15.
pub fn adim_sn(uzunluk_dk: u64) -> i64 {
    ((uzunluk_dk.max(1) * 60) as i64 / 20).clamp(15, 900)
}

fn unix(z: UtcZaman) -> i64 {
    z.as_offset().unix_timestamp()
}

fn zamana(ts: i64, yedek: UtcZaman) -> UtcZaman {
    UtcZaman::from_unix_timestamp(ts).unwrap_or(yedek)
}

fn yuvarla4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}

fn tahmin_yok(neden: &str) -> TahminBilgisi {
    TahminBilgisi {
        durum: TahminDurumu::TahminYok,
        neden: Some(neden.to_string()),
        yontem: Some(YONTEM_V2.to_string()),
        ..TahminBilgisi::default()
    }
}

/// Profil taraması: adım sonlarında birikimli beklenen etkin saniye (`[p10, p50, p90]`).
struct Tarama {
    /// `(adım sonu ts, birikimli A)`; ilk öğe `(simdi, 0)`.
    adimlar: Vec<(i64, [f64; 3])>,
    /// Sıfırlama anındaki birikimli A.
    sifirlamada: [f64; 3],
}

fn profili_tara(
    simdi: UtcZaman,
    sifirlama: UtcZaman,
    uzat: bool,
    uzunluk_dk: u64,
    tablo: &OlasilikTablosu,
    simdi_etkin: bool,
    oturum_sn: f64,
) -> Tarama {
    let adim = adim_sn(uzunluk_dk);
    let uzunluk_sn = (uzunluk_dk.max(1) * 60) as i64;
    let simdi_ts = unix(simdi);
    let sif_ts = unix(sifirlama);
    let son_ts = if uzat {
        (sif_ts + (7 * uzunluk_sn).max(86_400))
            .min(simdi_ts + UZATMA_UST_SN)
            .max(sif_ts)
    } else {
        sif_ts
    };
    let mut adimlar = Vec::with_capacity(((son_ts - simdi_ts) / adim).clamp(1, 8192) as usize + 2);
    adimlar.push((simdi_ts, [0.0; 3]));
    let mut a = [0.0; 3];
    let mut sifirlamada = None;
    let mut t = simdi_ts;
    while t < son_ts {
        let adim_t = if t < sif_ts {
            adim
        } else {
            adim.max(UZATMA_ADIM_SN)
        };
        let mut e = t + adim_t;
        if t < sif_ts && e > sif_ts {
            e = sif_ts;
        }
        e = e.min(son_ts);
        let dt = (e - t) as f64;
        let mut p = tablo[kova_ts(t + (e - t) / 2)];
        if simdi_etkin {
            let orta = (t + (e - t) / 2 - simdi_ts) as f64;
            let taban = ETKIN_ALT_OLASILIK * (-orta / oturum_sn).exp();
            for pi in &mut p {
                *pi = pi.max(taban);
            }
        }
        for i in 0..3 {
            a[i] += p[i] * dt;
        }
        adimlar.push((e, a));
        t = e;
        if t == sif_ts {
            sifirlamada = Some(a);
        }
    }
    Tarama {
        adimlar,
        sifirlamada: sifirlamada.unwrap_or(a),
    }
}

/// `hiz · A(t) ≥ kalan` ilk anı (adım içinde doğrusal ara değer).
fn kesisim(tarama: &Tarama, i: usize, hiz: f64, kalan: f64) -> Option<i64> {
    let (ilk_ts, _) = *tarama.adimlar.first()?;
    if kalan <= 0.0 {
        return Some(ilk_ts);
    }
    if !(hiz.is_finite() && hiz > 0.0) {
        return None;
    }
    let hedef = kalan / hiz;
    let mut onceki = tarama.adimlar[0];
    for &(ts, a) in &tarama.adimlar[1..] {
        if a[i] >= hedef {
            let artis = a[i] - onceki.1[i];
            let kesir = if artis > 0.0 {
                ((hedef - onceki.1[i]) / artis).clamp(0.0, 1.0)
            } else {
                1.0
            };
            return Some(onceki.0 + ((ts - onceki.0) as f64 * kesir).round() as i64);
        }
        onceki = (ts, a);
    }
    None
}

/// Profil tabanlı tahmin. `hazir`: kapı ölçütleri tuttuysa durum `hazir`.
pub fn tahmin_v2(
    akis: &AkisDurumu,
    profil: &EtkinlikProfili,
    olcum: &SayacOlcumu,
    simdi: UtcZaman,
    hazir: bool,
) -> TahminBilgisi {
    tahmin_v2_ic(akis, profil, olcum, simdi, hazir, true)
}

/// `uzat = false`: tarama sıfırlamada durur (geri test izleri için ucuz yol).
pub(crate) fn tahmin_v2_ic(
    akis: &AkisDurumu,
    profil: &EtkinlikProfili,
    olcum: &SayacOlcumu,
    simdi: UtcZaman,
    hazir: bool,
    uzat: bool,
) -> TahminBilgisi {
    let u = olcum.kullanilan;
    if !u.is_finite() || !(0.0..=1.0).contains(&u) {
        return tahmin_yok("geçersiz kullanım değeri");
    }
    if u >= 1.0 {
        return tahmin_yok("pencere kotası zaten doldu");
    }
    let Some(sifirlama) = olcum.sifirlama else {
        return tahmin_yok("aktif sıfırlama zamanı yok");
    };
    if sifirlama <= simdi {
        return tahmin_yok("pencere sıfırlanma zamanı geçti");
    }
    if akis.artis_sayisi() > 0 && akis.tahmini_gurultu_mu() {
        return tahmin_yok("tahmini kaynakta değişim gürültü aralığında");
    }
    if !akis.ogrenildi() {
        let neden = if akis
            .plan_kirilmasi()
            .is_some_and(|p| simdi.fark_sn(p) < 86_400)
        {
            "plan değişti; hız yeniden öğreniliyor"
        } else {
            "hız henüz öğrenilmedi (en az 3 artış ve 10 dk etkin süre gerekir)"
        };
        return tahmin_yok(neden);
    }
    let Some(dagilim) = akis.hiz_dagilimi() else {
        return tahmin_yok("hız henüz öğrenilmedi");
    };

    let tablo = profil.tablo();
    let simdi_etkin = akis.simdi_etkin_mi(simdi);
    let tarama = profili_tara(
        simdi,
        sifirlama,
        uzat,
        olcum.uzunluk_dk,
        &tablo,
        simdi_etkin,
        dagilim
            .ort_oturum_sn
            .clamp(OTURUM_SURESI_ALT_SN, OTURUM_SURESI_UST_SN),
    );

    // Ufuktaki beklenen oturum sayısı arttıkça ortalama hızın yayılımı daralır.
    let gelecek_oturum = (tarama.sifirlamada[1] / dagilim.ort_oturum_sn.max(60.0)).max(1.0);
    let sigma = dagilim.sigma * (1.0 / gelecek_oturum + 1.0 / dagilim.n_etkin.max(1.0)).sqrt();
    let k = (Z90 * sigma).exp();
    let r50 = dagilim.r50;
    let hizlar = [r50 / k, r50, r50 * k];

    let h = akis.nicem();
    let kalan = (1.0 - u).clamp(0.0, 1.0);
    let kalanlar = [kalan + h / 2.0, kalan, (kalan - h / 2.0).max(0.0)];
    let bitisler: Vec<Option<UtcZaman>> = (0..3)
        .map(|i| kesisim(&tarama, i, hizlar[i], kalanlar[i]).map(|ts| zamana(ts, simdi)))
        .collect();
    let (gec, orta, erken) = (bitisler[0], bitisler[1], bitisler[2]);
    let sifirlanmadan_biter = orta.is_some_and(|b| b < sifirlama);

    // Duvar saati hızı: tahmin ufkundaki (bitiş ya da sıfırlama) ortalama; bitişle tutarlı.
    let (ufuk, a50_ufuk) = match orta {
        Some(b) if b < sifirlama => (b, kalan / r50),
        _ => (sifirlama, tarama.sifirlamada[1]),
    };
    let ufuk_sn = (ufuk.fark_sn(simdi) as f64).max(1.0);
    let gorev = (a50_ufuk / ufuk_sn).clamp(0.0, 1.0);
    let saatlik = r50 * gorev * 3600.0;

    let sifirlamada_kullanim = KullanimAraligi {
        p10: (u + hizlar[0] * tarama.sifirlamada[0]).min(1.0),
        p50: (u + hizlar[1] * tarama.sifirlamada[1]).min(1.0),
        p90: (u + hizlar[2] * tarama.sifirlamada[2]).min(1.0),
    };
    let kesintisiz_sn = kalan / r50;
    let bitis_kesintisiz = (kesintisiz_sn.is_finite()
        && kesintisiz_sn < sifirlama.fark_sn(simdi) as f64)
        .then(|| simdi.ekle_sn(kesintisiz_sn.round() as i64));
    let gunluk_butce = (olcum.uzunluk_dk >= 1440).then(|| {
        let kalan_gun = (sifirlama.fark_sn(simdi) as f64 / 86_400.0).max(1.0 / 24.0);
        (olcum.kalan / kalan_gun).clamp(0.0, 1.0)
    });
    let bosta_sn = akis
        .son_artis()
        .map(|s| simdi.fark_sn(s).max(0) as f64)
        .filter(|b| *b > akis.bosta_esigi_sn())
        .map_or(0, |b| b as u64);

    TahminBilgisi {
        durum: if hazir {
            TahminDurumu::Hazir
        } else {
            TahminDurumu::Deneysel
        },
        etiket: (!hazir).then(|| "deneysel".to_string()),
        neden: None,
        bitis_tahmini: orta,
        bitis_erken: erken,
        bitis_gec: gec,
        saatlik_hiz: Some(yuvarla4(saatlik)),
        sifirlanmadan_biter: Some(sifirlanmadan_biter),
        gunluk_butce,
        yontem: Some(YONTEM_V2.to_string()),
        guven: Some(guven_hesapla(akis, profil, hizlar[0], hizlar[2], simdi)),
        aktif_saatlik_hiz: Some(yuvarla4(r50 * 3600.0)),
        gorev_orani: Some(yuvarla4(gorev)),
        bitis_kesintisiz,
        sifirlamada_kullanim: Some(sifirlamada_kullanim),
        son_artis: akis.son_artis(),
        bosta_sn: Some(bosta_sn),
        ornek: Some(akis.donem_ornek_sayisi()),
    }
}

/// Güven (`0..=1`): oturum sayısı (veri), profil kapsamı (bir hafta gözlem = tam) ve hız
/// bandının darlığı; son 24 sa'te plan değiştiyse yarıya iner.
fn guven_hesapla(
    akis: &AkisDurumu,
    profil: &EtkinlikProfili,
    r10: f64,
    r90: f64,
    simdi: UtcZaman,
) -> f64 {
    let n = akis.anlamli_oturum_sayisi() as f64;
    let veri = if n > 0.0 {
        1.0 - (-n / 4.0).exp()
    } else {
        (akis.artis_sayisi() as f64 / 30.0).min(0.3)
    };
    let kapsam = (profil.kapsam_saat() / 168.0).min(1.0);
    let oran = if r10 > 0.0 { r90 / r10 } else { f64::INFINITY };
    let bant = (1.0 - oran.ln() / 32_f64.ln()).clamp(0.2, 1.0);
    let mut g = veri.sqrt() * (0.4 + 0.6 * kapsam) * bant;
    if akis
        .plan_kirilmasi()
        .is_some_and(|p| simdi.fark_sn(p) < 86_400)
    {
        g *= 0.5;
    }
    (g.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OrnekNoktasi;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
    }

    #[test]
    fn ogrenilmemis_akista_tahmin_yok_neden_yazar() {
        let akis = AkisDurumu::yeni(300);
        let profil = EtkinlikProfili::default();
        let simdi = z("2026-12-01T10:00:00Z");
        let olcum = SayacOlcumu {
            kullanilan: 0.2,
            kalan: 0.8,
            sifirlama: Some(simdi.ekle_sn(3600)),
            uzunluk_dk: 300,
        };
        let t = tahmin_v2(&akis, &profil, &olcum, simdi, false);
        assert_eq!(t.durum, TahminDurumu::TahminYok);
        assert_eq!(t.yontem.as_deref(), Some(YONTEM_V2));
        assert!(t.neden.unwrap().contains("öğrenilmedi"));
    }

    #[test]
    fn sabit_tempoda_bitis_dogru_ve_bant_sirali() {
        // 5 sa penceresi; 2 dk'da bir +%0,5 (saatte %15), 1 sa gözlem. Profil boş (0,5) ama
        // kullanım sürdüğü için ilk 30 dk ≥ 0,8.
        let t0 = z("2026-12-01T10:00:00Z");
        let s = t0.ekle_sn(5 * 3600);
        let mut akis = AkisDurumu::yeni(300);
        let mut profil = EtkinlikProfili::default();
        for i in 0..=30 {
            let r = akis.besle(&OrnekNoktasi {
                zaman: t0.ekle_sn(i * 120),
                kullanilan: 0.10 + i as f64 * 0.005,
                sifirlama: Some(s),
                tahmini_kaynak: false,
                hassasiyet: None,
            });
            for k in r.kesitler {
                profil.ekle(k.bas, k.bit, k.etkin);
            }
        }
        let simdi = t0.ekle_sn(3600);
        let olcum = SayacOlcumu {
            kullanilan: 0.25,
            kalan: 0.75,
            sifirlama: Some(s),
            uzunluk_dk: 300,
        };
        let t = tahmin_v2(&akis, &profil, &olcum, simdi, false);
        assert_eq!(t.durum, TahminDurumu::Deneysel);
        let hiz = t.aktif_saatlik_hiz.unwrap();
        assert!((hiz - 0.15).abs() < 0.01, "aktif hız {hiz}");
        let (e, o, g) = (
            t.bitis_erken.unwrap(),
            t.bitis_tahmini.unwrap(),
            t.bitis_gec.unwrap(),
        );
        assert!(e <= o && o <= g);
        // Aralıksız tempoda 5 sa; profil (son 1 sa'i etkin, kalanı öncül) ile daha geç.
        let kesintisiz = t.bitis_kesintisiz;
        assert!(
            kesintisiz.is_none(),
            "5 sa sonra sıfırlanır: aralıksız da yetişmez"
        );
        assert_eq!(t.sifirlanmadan_biter, Some(false));
        let sk = t.sifirlamada_kullanim.unwrap();
        assert!(sk.p10 <= sk.p50 && sk.p50 <= sk.p90);
        assert!(sk.p50 > 0.25 && sk.p50 < 1.0);
        // saatlik_hiz duvar saatidir: aktif hız × görev oranı.
        let gorev = t.gorev_orani.unwrap();
        assert!((t.saatlik_hiz.unwrap() - hiz * gorev).abs() < 1e-3);
    }
}
