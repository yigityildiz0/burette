//! Tohumlu sentetik senaryolar (bağımlılıksız LCG): sabit tempo, gece boşluğu, plan kırılması,
//! tam sayı ve karışık hassasiyet, sıfırlama titremesi, alt sayaç ve kapı (`hazir`).

use kadran_model::{AltSayac, TahminDurumu, UtcZaman};
use kadran_tahmin::akis::AkisOlayi;
use kadran_tahmin::{
    OrnekNoktasi, SayacOlcumu, TahminAkisi, YONTEM_V2, geri_oynat, pencere_tahmini,
};

fn z(s: &str) -> UtcZaman {
    UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
}

/// Bağımlılıksız 64 bit LCG (Knuth MMIX sabitleri).
struct Lcg(u64);

impl Lcg {
    fn sonraki(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

/// Dakika çözünürlüklü benzetim çıktısı.
struct Benzetim {
    ornekler: Vec<OrnekNoktasi>,
    /// `(sıfırlama, tükenme)` her dönem için.
    donemler: Vec<(UtcZaman, Option<UtcZaman>)>,
}

struct Kurgu<'a> {
    bas: UtcZaman,
    sure_sn: i64,
    ornek_araligi_sn: i64,
    ilk_sifirlama: UtcZaman,
    uzunluk_sn: i64,
    /// Saatlik kesir hızı (0 = boşta).
    hiz: &'a dyn Fn(UtcZaman) -> f64,
    /// O dakikada örnek alınır mı (ör. yalnız etkin saatlerde)?
    ornekle: &'a dyn Fn(UtcZaman) -> bool,
    /// Gözlenen değerin aşağı yuvarlandığı adım (ör. 0,01 tam sayı yüzde).
    nicem: Option<f64>,
    hassasiyet: Option<f64>,
}

fn benzet(k: &Kurgu) -> Benzetim {
    let mut u = 0.0_f64;
    let mut sif = k.ilk_sifirlama;
    let mut donemler = vec![(sif, None)];
    let mut ornekler = Vec::new();
    let mut t = k.bas;
    let son = k.bas.ekle_sn(k.sure_sn);
    while t < son {
        if t >= sif {
            u = 0.0;
            sif = sif.ekle_sn(k.uzunluk_sn);
            donemler.push((sif, None));
        }
        u = (u + (k.hiz)(t) / 60.0).min(1.0);
        if u >= 0.999 {
            let d = donemler.last_mut().unwrap();
            if d.1.is_none() {
                d.1 = Some(t);
            }
        }
        let dk = t.fark_sn(k.bas) / 60;
        if dk % (k.ornek_araligi_sn / 60).max(1) == 0 && (k.ornekle)(t) {
            let gozlenen = match k.nicem {
                Some(h) => ((u / h) + 1e-9).floor() * h,
                None => u,
            };
            ornekler.push(OrnekNoktasi {
                zaman: t,
                kullanilan: gozlenen.clamp(0.0, 1.0),
                sifirlama: Some(sif),
                tahmini_kaynak: false,
                hassasiyet: k.hassasiyet,
            });
        }
        t = t.ekle_sn(60);
    }
    Benzetim { ornekler, donemler }
}

fn saat(t: UtcZaman) -> i64 {
    t.as_offset()
        .unix_timestamp()
        .div_euclid(3600)
        .rem_euclid(24)
}

fn besle_hepsi(akis: &mut TahminAkisi, ornekler: &[OrnekNoktasi]) -> Vec<AkisOlayi> {
    ornekler.iter().map(|o| akis.besle(o)).collect()
}

fn son_olcum(b: &Benzetim, uzunluk_dk: u64) -> (UtcZaman, SayacOlcumu) {
    let o = b.ornekler.last().unwrap();
    (
        o.zaman,
        SayacOlcumu {
            kullanilan: o.kullanilan,
            kalan: 1.0 - o.kullanilan,
            sifirlama: o.sifirlama,
            uzunluk_dk,
        },
    )
}

#[test]
fn sabit_tempoda_bitis_ve_bant_gercegi_kapsar() {
    // Sürekli çalışan ajan: saatte %0,8 ± %10 (tohumlu), 10 dk örnek, haftalık pencere.
    let bas = z("2026-11-02T07:00:00Z");
    let mut lcg = Lcg(7);
    let carpanlar: Vec<f64> = (0..24 * 20).map(|_| 0.9 + 0.2 * lcg.sonraki()).collect();
    let hiz = |t: UtcZaman| {
        let saat_no = t.fark_sn(bas) / 3600;
        0.008 * carpanlar[saat_no as usize % carpanlar.len()]
    };
    let her_zaman = |_: UtcZaman| true;
    let kurgu = Kurgu {
        bas,
        sure_sn: 10 * 86_400,
        ornek_araligi_sn: 600,
        ilk_sifirlama: z("2026-11-09T07:00:00Z"),
        uzunluk_sn: 7 * 86_400,
        hiz: &hiz,
        ornekle: &her_zaman,
        nicem: None,
        hassasiyet: Some(0.1),
    };
    let b = benzet(&kurgu);
    let mut akis = TahminAkisi::yeni(10_080);
    besle_hepsi(&mut akis, &b.ornekler);
    let (simdi, olcum) = son_olcum(&b, 10_080);
    let t = akis.tahmin(&olcum, simdi);
    assert_eq!(t.yontem.as_deref(), Some(YONTEM_V2));
    assert_eq!(t.durum, TahminDurumu::Deneysel);
    // Gerçek bitiş: benzetimi ileri sürdür.
    let ileri = benzet(&Kurgu {
        sure_sn: 17 * 86_400,
        ..kurgu
    });
    let gercek = ileri.donemler[1].1.expect("ikinci hafta tükenir");
    let (e, o, g) = (
        t.bitis_erken.unwrap(),
        t.bitis_tahmini.unwrap(),
        t.bitis_gec.unwrap(),
    );
    assert!(e <= o && o <= g, "bant sırası");
    let kalan_sn = gercek.fark_sn(simdi) as f64;
    let hata = o.fark_sn(gercek).abs() as f64;
    assert!(hata <= 0.15 * kalan_sn, "orta hata {hata} sn / {kalan_sn}");
    assert!(e <= gercek && gercek <= g, "gerçek bitiş bant içinde");
    assert_eq!(t.sifirlanmadan_biter, Some(true));
    // Duvar saati hızı (görev oranı ~1) ortalama tempoya yakın.
    let saatlik = t.saatlik_hiz.unwrap();
    assert!((saatlik - 0.008).abs() < 0.002, "saatlik {saatlik}");
    assert!(t.guven.unwrap() > 0.2);
}

#[test]
fn gece_boslugunda_bitis_gece_yayilmaz_ve_v1den_iyidir() {
    // 09-18 UTC etkin, saatte %3 (haftalık pencere, günde %27); örnekler yalnız etkin saatlerde
    // (köprü yalnız Claude açıkken yazar). 2 hafta geçmiş, sonra yeni haftanın 2. günü öğlen
    // tahmin: kalan iki gece boyunca beklemeli (aralıksız tempo ertesi sabahı gösterirdi).
    let bas = z("2026-11-02T07:00:00Z");
    let etkin = |t: UtcZaman| (9..18).contains(&saat(t));
    let hiz = |t: UtcZaman| if etkin(t) { 0.03 } else { 0.0 };
    let kurgu = Kurgu {
        bas,
        sure_sn: 15 * 86_400 + 5 * 3600, // 17 Kasım 12:00
        ornek_araligi_sn: 120,
        ilk_sifirlama: z("2026-11-09T07:00:00Z"),
        uzunluk_sn: 7 * 86_400,
        hiz: &hiz,
        ornekle: &etkin,
        nicem: None,
        hassasiyet: Some(0.1),
    };
    let b = benzet(&kurgu);
    let mut akis = TahminAkisi::yeni(10_080);
    besle_hepsi(&mut akis, &b.ornekler);
    let (simdi, olcum) = son_olcum(&b, 10_080);
    let v2 = akis.tahmin(&olcum, simdi);
    let ileri = benzet(&Kurgu {
        sure_sn: 21 * 86_400,
        ..kurgu
    });
    let gercek = ileri.donemler[2].1.expect("üçüncü hafta tükenir");
    let orta = v2.bitis_tahmini.expect("v2 bitiş");
    let v2_hata = orta.fark_sn(gercek).abs();
    assert!(v2_hata <= 3 * 3600, "v2 hata {} dk", v2_hata / 60);
    assert!(
        (9..=18).contains(&saat(orta)),
        "bitiş gece saatine düşmemeli: {orta}"
    );
    // Görev oranı ~9/24.
    let gorev = v2.gorev_orani.unwrap();
    assert!((0.25..=0.5).contains(&gorev), "görev {gorev}");
    // v1: aynı dönemin örnekleriyle (etkin hızı sürekli sanar) daha kötü.
    let donem: Vec<OrnekNoktasi> = b
        .ornekler
        .iter()
        .filter(|o| o.sifirlama == olcum.sifirlama)
        .cloned()
        .collect();
    let mevcut = kadran_model::PencereOlcum {
        aktif: None,
        uzunluk_dk: 10_080,
        kullanilan: olcum.kullanilan,
        kalan: olcum.kalan,
        sifirlama: olcum.sifirlama,
        etiket: None,
        tasindi: false,
        olcum_zamani: None,
    };
    let v1 = pencere_tahmini(&donem, &mevcut, simdi, false);
    if let Some(v1_bitis) = v1.bitis_tahmini {
        assert!(
            v1_bitis.fark_sn(gercek).abs() > v2_hata,
            "v2 ({v2_hata} sn) v1'den iyi olmalı"
        );
    }
}

#[test]
fn plan_kirilmasi_hizi_yeniden_ogrenir_profili_korur() {
    // 18:51 vakası: haftalık %97 → %100 → aynı sıfırlamayla %0; yeni limitte daha yavaş artış.
    let s = z("2026-12-06T07:00:00Z");
    let t0 = z("2026-12-01T17:00:00Z");
    let mut akis = TahminAkisi::yeni(10_080);
    let mut u = 0.80;
    let mut t = t0;
    while u < 1.0 {
        akis.besle(&OrnekNoktasi {
            zaman: t,
            kullanilan: (u * 100.0_f64).round() / 100.0,
            sifirlama: Some(if t.as_offset().unix_timestamp() % 240 == 0 {
                s
            } else {
                s.ekle_sn(-60)
            }),
            tahmini_kaynak: false,
            hassasiyet: Some(0.1),
        });
        u += 0.005;
        t = t.ekle_sn(120);
    }
    let kapsam_once = akis.profil().kapsam_saat();
    let hiz_once = akis.akis().etkin_hiz().unwrap();
    let kirilma = akis.besle(&OrnekNoktasi {
        zaman: t,
        kullanilan: 0.0,
        sifirlama: Some(s),
        tahmini_kaynak: false,
        hassasiyet: Some(0.1),
    });
    assert!(matches!(kirilma, AkisOlayi::PlanKirilmasi { .. }));
    let olcum = SayacOlcumu {
        kullanilan: 0.0,
        kalan: 1.0,
        sifirlama: Some(s),
        uzunluk_dk: 10_080,
    };
    let hemen = akis.tahmin(&olcum, t);
    assert_eq!(hemen.durum, TahminDurumu::TahminYok);
    assert!(hemen.neden.unwrap().contains("plan değişti"));
    assert!(akis.profil().kapsam_saat() >= kapsam_once - 1e-9);
    // Yeni limit: 2 dk'da 0,0005 (saatte %1,5).
    let mut u2 = 0.0;
    for _ in 0..90 {
        t = t.ekle_sn(120);
        u2 += 0.0005;
        akis.besle(&OrnekNoktasi {
            zaman: t,
            kullanilan: u2,
            sifirlama: Some(s),
            tahmini_kaynak: false,
            hassasiyet: Some(0.1),
        });
    }
    let hiz_sonra = akis.akis().etkin_hiz().unwrap() * 3600.0;
    assert!((hiz_sonra - 0.015).abs() < 0.002, "yeni hız {hiz_sonra}");
    assert!(hiz_once * 3600.0 > 0.1, "eski hız yeni limitle karışmamalı");
    let sonra = akis.tahmin(
        &SayacOlcumu {
            kullanilan: u2,
            kalan: 1.0 - u2,
            sifirlama: Some(s),
            uzunluk_dk: 10_080,
        },
        t,
    );
    assert_eq!(sonra.durum, TahminDurumu::Deneysel);
    // Plan değişiminden sonraki 24 sa'te güven yarıya iner.
    assert!(sonra.guven.unwrap() <= 0.5);
    // Plan kırılan dönem kapıya girmez.
    assert!(akis.akis().donemler().all(|d| d.plan_kirildi));
}

#[test]
fn tam_sayi_hassasiyet_hizi_sisirmez() {
    // 60 sn yoklama, tam sayı yüzde, gerçek hız saatte %12 (5 dk'da +%1).
    let bas = z("2026-12-01T09:00:00Z");
    let hiz = |_: UtcZaman| 0.12;
    let her_zaman = |_: UtcZaman| true;
    let b = benzet(&Kurgu {
        bas,
        sure_sn: 2 * 3600,
        ornek_araligi_sn: 60,
        ilk_sifirlama: bas.ekle_sn(5 * 3600),
        uzunluk_sn: 5 * 3600,
        hiz: &hiz,
        ornekle: &her_zaman,
        nicem: Some(0.01),
        hassasiyet: Some(1.0),
    });
    let mut akis = TahminAkisi::yeni(300);
    besle_hepsi(&mut akis, &b.ornekler);
    let aktif = akis.akis().etkin_hiz().unwrap() * 3600.0;
    assert!((aktif - 0.12).abs() < 0.02, "aktif hız {aktif}");
    assert!((akis.akis().nicem() - 0.01).abs() < 1e-12);
    let (simdi, olcum) = son_olcum(&b, 300);
    let t = akis.tahmin(&olcum, simdi);
    let (e, o, g) = (t.bitis_erken, t.bitis_tahmini, t.bitis_gec);
    assert!(o.is_some());
    assert!(e <= o && (g.is_none() || o <= g));
}

#[test]
fn karisik_hassasiyette_kaba_satirlar_atlanir() {
    // İnce kaynak (0,1) yuvarlar, kaba kaynak (1,0) aşağı keser: 0,11 / 0,10 / 0,11 titremesi.
    let bas = z("2026-12-01T09:00:00Z");
    let s = bas.ekle_sn(4 * 86_400);
    let mut akis = TahminAkisi::yeni(10_080);
    let mut atlanan = 0;
    for i in 0..120 {
        let gercek = 0.10 + i as f64 * 0.0004;
        let (deger, h) = if i % 3 == 2 {
            ((gercek * 100.0).floor() / 100.0, 1.0)
        } else {
            ((gercek * 1000.0).round() / 1000.0, 0.1)
        };
        let olay = akis.besle(&OrnekNoktasi {
            zaman: bas.ekle_sn(i * 60),
            kullanilan: deger,
            sifirlama: Some(s),
            tahmini_kaynak: false,
            hassasiyet: Some(h),
        });
        if olay == AkisOlayi::Atlandi("kaba hassasiyet") {
            atlanan += 1;
        }
    }
    assert_eq!(atlanan, 40);
    let hiz = akis.akis().etkin_hiz().unwrap() * 3600.0;
    assert!((hiz - 0.024).abs() < 0.004, "hız {hiz}");
}

#[test]
fn sifirlama_titremesi_tek_donem_ve_tahmin_uretir() {
    let bas = z("2026-12-01T09:00:00Z");
    let s = z("2026-12-06T07:00:00Z");
    let mut akis = TahminAkisi::yeni(10_080);
    for i in 0..90 {
        let sif = match i % 3 {
            0 => s,
            1 => s.ekle_sn(-60),
            _ => s.ekle_sn(-1),
        };
        akis.besle(&OrnekNoktasi {
            zaman: bas.ekle_sn(i * 120),
            kullanilan: 0.05 + i as f64 * 0.001,
            sifirlama: Some(sif),
            tahmini_kaynak: false,
            hassasiyet: Some(0.1),
        });
    }
    assert_eq!(akis.akis().donemler().count(), 0);
    let t = akis.tahmin(
        &SayacOlcumu {
            kullanilan: 0.139,
            kalan: 0.861,
            sifirlama: Some(s.ekle_sn(-60)),
            uzunluk_dk: 10_080,
        },
        bas.ekle_sn(89 * 120),
    );
    assert_eq!(t.durum, TahminDurumu::Deneysel);
}

#[test]
fn alt_sayac_icin_tahmin_uretilir() {
    let bas = z("2026-12-01T09:00:00Z");
    let s = z("2026-12-06T07:00:00Z");
    let mut akis = TahminAkisi::yeni(10_080);
    for i in 0..60 {
        akis.besle(&OrnekNoktasi {
            zaman: bas.ekle_sn(i * 120),
            kullanilan: 0.20 + i as f64 * 0.002,
            sifirlama: Some(s),
            tahmini_kaynak: false,
            hassasiyet: Some(0.1),
        });
    }
    let alt = AltSayac {
        kullanilan: 0.32,
        kalan: None,
        uzunluk_dk: None,
        sifirlama: Some(s),
        etiket: Some("Weekly · Fable".to_string()),
        ebeveyn: Some("hafta".to_string()),
        ilk_gorulme: None,
        tasindi: false,
        olcum_zamani: None,
    };
    let olcum = SayacOlcumu::alt_sayactan(&alt, 10_080);
    assert_eq!(olcum.uzunluk_dk, 10_080);
    assert!((olcum.kalan - 0.68).abs() < 1e-9);
    let t = akis.tahmin(&olcum, bas.ekle_sn(59 * 120));
    assert_eq!(t.durum, TahminDurumu::Deneysel);
    assert!(t.sifirlamada_kullanim.is_some());
}

#[test]
fn kapi_tutunca_tahmin_hazir_olur() {
    // Sürekli çalışan ajan, sabit tempo: her hafta 5. gün tükenir. 4 hafta geri oynatma.
    let bas = z("2026-11-02T07:00:00Z");
    let hiz = |_: UtcZaman| 1.0 / 120.0;
    let her_zaman = |_: UtcZaman| true;
    let kurgu = Kurgu {
        bas,
        sure_sn: 29 * 86_400,
        ornek_araligi_sn: 600,
        ilk_sifirlama: z("2026-11-09T07:00:00Z"),
        uzunluk_sn: 7 * 86_400,
        hiz: &hiz,
        ornekle: &her_zaman,
        nicem: None,
        hassasiyet: Some(0.1),
    };
    let b = benzet(&kurgu);
    let simdi = b.ornekler.last().unwrap().zaman;
    let akis = geri_oynat(&b.ornekler, 10_080, simdi);
    let kapi = akis.kapi().expect("kapı ölçüldü");
    assert!(kapi.n_pencere >= 2, "{kapi:?}");
    assert!(kapi.dogru_pozitif > 0, "{kapi:?}");
    assert!(kapi.gecti, "{kapi:?}");
    assert!(akis.hazir());
    let (_, olcum) = son_olcum(&b, 10_080);
    let t = akis.tahmin(&olcum, simdi);
    assert_eq!(t.durum, TahminDurumu::Hazir);
    assert!(t.etiket.is_none());

    // Aynı veride az pencere: kapı tutmaz.
    let kisa: Vec<OrnekNoktasi> = b
        .ornekler
        .iter()
        .filter(|o| o.zaman.fark_sn(bas) < 9 * 86_400)
        .cloned()
        .collect();
    let kisa_akis = geri_oynat(&kisa, 10_080, kisa.last().unwrap().zaman);
    assert!(!kisa_akis.hazir());
}

#[test]
fn bos_ornekler_profile_bosta_gozlemi_olarak_girer() {
    // Codex: pencere başlamadan u = 0 ve sıfırlama yok.
    let bas = z("2026-12-01T00:00:00Z");
    let mut akis = TahminAkisi::yeni(300);
    for i in 0..60 {
        let olay = akis.besle(&OrnekNoktasi {
            zaman: bas.ekle_sn(i * 300),
            kullanilan: 0.0,
            sifirlama: None,
            tahmini_kaynak: false,
            hassasiyet: None,
        });
        assert_eq!(olay, AkisOlayi::Atlandi("sıfırlama yok"));
    }
    assert!(akis.profil().kapsam_saat() > 4.5);
}
