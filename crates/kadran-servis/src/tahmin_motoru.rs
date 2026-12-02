//! Servis tahmin motoru (`profil_v2`): havuz/sayaç başına [`TahminAkisi`] haritası.
//!
//! - Bir akış ilk gerektiğinde son 28 günün örnekleriyle (tek sorgu) tohumlanır; tohumlama
//!   aynı zamanda geri testtir (kapı hemen ölçülür).
//! - Sonraki yayınlarda yalnız yeni örnek beslenir (her yayında 10 000 satırlık sorgu yok).
//! - Saatte bir verilen tahmin `tahmin_izi` tablosuna yazılır; plan kırılması `olaylar`'a
//!   `plan_degisti` olarak düşer.
//! - Alt sayaçlar (`Weekly · Fable`) `alt:<ad>` akışıyla tahmin edilir.

use std::collections::BTreeMap;

use kadran_depo::{GecmisDeposu, GecmisOrnegi, TahminIziSatiri};
use kadran_model::{
    AnlikV2, Durum, GuvenEtiketi, HavuzAnlik, KaynakTuru, TahminBilgisi, TahminDurumu, UtcZaman,
    etiket_suresi_dk,
};
use kadran_tahmin::geri_test::IzKaydi;
use kadran_tahmin::{
    AkisOlayi, DonemHatasi, KapiSonucu, OrnekNoktasi, SayacOlcumu, TahminAkisi, YONTEM_V2,
    baskiyi_guncelle,
};
use serde::Serialize;

/// Tohum ufku (gün) ve en çok satır.
const TOHUM_GUN: i64 = 28;
const TOHUM_SINIRI: usize = 50_000;
/// Plan değişiminden sonra havuza düşülen not (sonek).
pub const PLAN_NOTU: &str = "yeni limit; hız yeniden öğreniliyor";
/// Süre bilinmeyen sayaç (alt sayaç) için varsayılan pencere: hafta.
const VARSAYILAN_UZUNLUK_DK: u64 = 10_080;

/// `"<havuz>/<sayaç>"`.
pub fn akis_anahtari(havuz: &str, sayac: &str) -> String {
    format!("{havuz}/{sayac}")
}

/// Sayaç adından pencere uzunluğu (dk): `5s` → 300, `hafta` → 10 080; `alt:<ad>` ve
/// çözülemeyen ad → hafta.
pub fn sayac_uzunlugu_dk(sayac: &str) -> u64 {
    if sayac.starts_with("alt:") {
        return VARSAYILAN_UZUNLUK_DK;
    }
    etiket_suresi_dk(sayac)
        .filter(|d| *d > 0)
        .unwrap_or(VARSAYILAN_UZUNLUK_DK)
}

/// Kaynak metni hesaplanmış ya da tahmini mi (gürültü eşiği uygulanır)?
fn tahmini_kaynak_metni(kaynak: &str) -> bool {
    matches!(kaynak, "hesap" | "agy_usage" | "tahmini")
}

fn gecmisten_nokta(o: &GecmisOrnegi, havuz_tahmini: bool, h: Option<f64>) -> OrnekNoktasi {
    OrnekNoktasi {
        zaman: o.zaman,
        kullanilan: o.kullanilan,
        sifirlama: o.sifirlama,
        tahmini_kaynak: havuz_tahmini || tahmini_kaynak_metni(&o.kaynak),
        hassasiyet: o.hassasiyet.or(h),
    }
}

fn izden_satira(akis: &str, iz: &IzKaydi) -> TahminIziSatiri {
    TahminIziSatiri {
        akis: akis.to_string(),
        tahmin_zamani: iz.zaman,
        sifirlama: iz.sifirlama,
        bitis_p50: iz.bitis_p50,
        biter_mi: iz.biter_mi,
        sifirlamada_p50: iz.sifirlamada_p50,
        guven: iz.guven,
        yontem: YONTEM_V2.to_string(),
    }
}

fn satirdan_ize(s: &TahminIziSatiri) -> IzKaydi {
    IzKaydi {
        zaman: s.tahmin_zamani,
        sifirlama: s.sifirlama,
        bitis_p50: s.bitis_p50,
        biter_mi: s.biter_mi,
        sifirlamada_p50: s.sifirlamada_p50,
        guven: s.guven,
    }
}

/// Havuzun kaynağından tahmin girdisi özellikleri: `(örnek zamanı, tahmini mi, hassasiyet)`.
/// Hesaplanmış (`hesap`) havuz örnek vermez (geçmişe de yazılmaz).
fn havuz_ornek_bilgisi(
    havuz: &HavuzAnlik,
    varsayilan: UtcZaman,
) -> Option<(UtcZaman, bool, Option<f64>)> {
    match &havuz.kaynak {
        Some(k) if k.tur == KaynakTuru::Hesap => None,
        Some(k) => Some((
            k.okuma,
            k.guven == GuvenEtiketi::Tahmini || k.tur == KaynakTuru::AgyUsage,
            k.hassasiyet,
        )),
        None => Some((varsayilan, false, None)),
    }
}

/// Servis genelindeki akış haritası.
#[derive(Debug, Default)]
pub struct TahminMotoru {
    akislar: BTreeMap<String, TahminAkisi>,
}

impl TahminMotoru {
    pub fn yeni() -> Self {
        Self::default()
    }

    /// Akış sayısı (tanı).
    pub fn akis_sayisi(&self) -> usize {
        self.akislar.len()
    }

    /// Bellekteki akış (testler ve tanı).
    pub fn akis(&self, havuz: &str, sayac: &str) -> Option<&TahminAkisi> {
        self.akislar.get(&akis_anahtari(havuz, sayac))
    }

    /// `durum == ok` havuzların pencere ve alt sayaçlarına `profil_v2` tahmini yazar, baskıyı
    /// günceller. `taban(platform, havuz, pencere)`: orkestra tabanı.
    pub fn havuzlara_uygula<T>(
        &mut self,
        anlik: &mut AnlikV2,
        depo: &GecmisDeposu,
        simdi: UtcZaman,
        taban: T,
    ) where
        T: Fn(&str, &str, &str) -> f64,
    {
        let varsayilan_zaman = anlik.zaman;
        for (havuz_id, havuz) in &mut anlik.havuzlar {
            if havuz.durum != Durum::Ok || havuz.kullanim_sayaci_mi() {
                continue;
            }
            if havuz.pencereler.is_empty() && havuz.alt_sayaclar.is_empty() {
                continue;
            }
            havuz.tahmin.clear();
            havuz.notlar.retain(|n| !n.ends_with(PLAN_NOTU));
            let bilgi = havuz_ornek_bilgisi(havuz, varsayilan_zaman);

            let mut girdiler: Vec<(String, SayacOlcumu)> = Vec::new();
            for (ad, p) in &havuz.pencereler {
                if !p.tasindi {
                    girdiler.push((ad.clone(), SayacOlcumu::from(p)));
                }
            }
            for (ad, a) in &havuz.alt_sayaclar {
                if a.tasindi || !a.kullanilan.is_finite() {
                    continue;
                }
                let ebeveyn_dk = a
                    .ebeveyn
                    .as_deref()
                    .and_then(|e| havuz.pencereler.get(e))
                    .map(|p| p.uzunluk_dk)
                    .filter(|d| *d > 0)
                    .unwrap_or(VARSAYILAN_UZUNLUK_DK);
                let olcum = SayacOlcumu::alt_sayactan(a, ebeveyn_dk);
                girdiler.push((format!("alt:{ad}"), olcum));
            }

            for (sayac, olcum) in girdiler {
                let ornek = bilgi.map(|(zaman, tahmini, h)| OrnekNoktasi {
                    zaman,
                    kullanilan: olcum.kullanilan,
                    sifirlama: olcum.sifirlama,
                    tahmini_kaynak: tahmini,
                    hassasiyet: h,
                });
                let tahmini = bilgi.is_some_and(|b| b.1);
                let h = bilgi.and_then(|b| b.2);
                let (tahmin, not) =
                    self.sayac_isle(havuz_id, &sayac, &olcum, ornek, tahmini, h, depo, simdi);
                if let Some(n) = not
                    && !havuz.notlar.contains(&n)
                {
                    havuz.notlar.push(n);
                }
                havuz.tahmin.insert(sayac, tahmin);
            }

            let platform = havuz.platform.clone();
            let id = havuz_id.clone();
            baskiyi_guncelle(havuz, simdi, |p| taban(&platform, &id, p));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sayac_isle(
        &mut self,
        havuz_id: &str,
        sayac: &str,
        olcum: &SayacOlcumu,
        ornek: Option<OrnekNoktasi>,
        havuz_tahmini: bool,
        h: Option<f64>,
        depo: &GecmisDeposu,
        simdi: UtcZaman,
    ) -> (TahminBilgisi, Option<String>) {
        let anahtar = akis_anahtari(havuz_id, sayac);
        if !self.akislar.contains_key(&anahtar) {
            let uzunluk = if olcum.uzunluk_dk > 0 {
                olcum.uzunluk_dk
            } else {
                sayac_uzunlugu_dk(sayac)
            };
            let akis = Self::tohumla(havuz_id, sayac, uzunluk, havuz_tahmini, h, depo, simdi);
            self.akislar.insert(anahtar.clone(), akis);
        }
        let Some(akis) = self.akislar.get_mut(&anahtar) else {
            return (TahminBilgisi::default(), None);
        };
        if let Some(o) = ornek {
            let olay = akis.besle(&o);
            if let AkisOlayi::PlanKirilmasi {
                zaman,
                onceki,
                yeni,
            } = olay
            {
                plan_olayi_yaz(depo, havuz_id, sayac, zaman, onceki, yeni);
            }
            for iz in akis.yeni_izleri_al() {
                if let Err(e) = depo.tahmin_izi_yaz(&izden_satira(&anahtar, &iz)) {
                    tracing::debug!("tahmin izi yazılamadı: {e}");
                }
            }
        }
        akis.kapi_guncelle_gerekirse(simdi);
        let tahmin = akis.tahmin(olcum, simdi);
        let not = (tahmin.durum == TahminDurumu::TahminYok
            && akis
                .akis()
                .plan_kirilmasi()
                .is_some_and(|p| simdi.fark_sn(p) < 86_400))
        .then(|| format!("{sayac}: {PLAN_NOTU}"));
        (tahmin, not)
    }

    /// Son 28 günün örnekleriyle akışı kurar (geri oynatma) ve kapıyı ölçer. Geçmişteki plan
    /// kırılmaları da `olaylar`'a (tekil) işlenir.
    fn tohumla(
        havuz_id: &str,
        sayac: &str,
        uzunluk_dk: u64,
        havuz_tahmini: bool,
        h: Option<f64>,
        depo: &GecmisDeposu,
        simdi: UtcZaman,
    ) -> TahminAkisi {
        let baslangic = simdi.ekle_sn(-TOHUM_GUN * 86_400);
        let ornekler = depo
            .akis_ornekleri(havuz_id, sayac, baslangic, TOHUM_SINIRI)
            .unwrap_or_default();
        let mut akis = TahminAkisi::yeni(uzunluk_dk);
        for o in &ornekler {
            if let AkisOlayi::PlanKirilmasi {
                zaman,
                onceki,
                yeni,
            } = akis.besle(&gecmisten_nokta(o, havuz_tahmini, h))
            {
                plan_olayi_yaz(depo, havuz_id, sayac, zaman, onceki, yeni);
            }
        }
        // Tohum izleri geri testtir; `tahmin_izi` yalnız canlı tahminleri tutar.
        let _ = akis.yeni_izleri_al();
        akis.kapi_guncelle(simdi);
        akis
    }
}

/// `plan_degisti` olayını tekil anahtarla yazar (tohumlama her açılışta aynı kırılmayı görür).
fn plan_olayi_yaz(
    depo: &GecmisDeposu,
    havuz_id: &str,
    sayac: &str,
    zaman: UtcZaman,
    onceki: f64,
    yeni: f64,
) {
    let anahtar = format!(
        "plan_degisti/{}/{}",
        akis_anahtari(havuz_id, sayac),
        zaman.as_offset().unix_timestamp()
    );
    if depo.olay_var_mi(&anahtar).unwrap_or(true) {
        return;
    }
    let detay = format!(
        "aynı dönemde %{:.0} → %{:.0}: limit değişti, hız yeniden öğreniliyor",
        onceki * 100.0,
        yeni * 100.0
    );
    if let Err(e) = depo.olay_kaydet(
        zaman,
        "plan_degisti",
        Some(havuz_id),
        Some(sayac),
        Some(&anahtar),
        Some(&detay),
    ) {
        tracing::warn!("plan_degisti olayı yazılamadı: {e}");
    }
}

/// `kadran tahmin-sina` raporu (yalnız sayılar ve havuz kimlikleri).
#[derive(Debug, Clone, Serialize)]
pub struct SinaRaporu {
    pub zaman: UtcZaman,
    pub akislar: Vec<SinaAkisi>,
    /// Son 28 gündeki `plan_degisti` olayı sayısı.
    pub plan_degisti: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SinaAkisi {
    pub akis: String,
    pub uzunluk_dk: u64,
    pub ornek: usize,
    /// Kapanmış dönem sayısı (plan kırılanlar dahil).
    pub kapanan_donem: usize,
    /// Geçmişi geri oynatarak ölçülen kapı.
    pub geri_test: KapiSonucu,
    /// `tahmin_izi` (canlı kayıt) ile ölçülen kapı; kayıt yoksa yok.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canli: Option<KapiSonucu>,
    pub canli_iz: usize,
    /// Dönem boyunca (her iz) ölçülen hata: erken ve alarmcı tahmini de yakalar.
    pub donem_hatasi: DonemHatasi,
    /// Son örnekten şimdiki tahmin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tahmin: Option<TahminBilgisi>,
    /// Aynı örneklerle eski yöntem (`ewma_v1`): karşılaştırma.
    pub eski_v1: SinaV1,
    /// Geri oynatmada görülen dönemler (yalnız JSON çıktısında; tanı için).
    pub donemler: Vec<SinaDonemi>,
}

/// Dönem özeti (yalnız zaman ve oranlar).
#[derive(Debug, Clone, Serialize)]
pub struct SinaDonemi {
    pub sifirlama: UtcZaman,
    pub ilk: UtcZaman,
    pub son: UtcZaman,
    pub en_yuksek: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tukenme: Option<UtcZaman>,
    pub plan_kirildi: bool,
}

/// Eski yöntemin (`ewma_v1`) aynı veriyle ölçümü.
#[derive(Debug, Clone, Serialize)]
pub struct SinaV1 {
    pub geri_test: KapiSonucu,
    pub donem_hatasi: DonemHatasi,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tahmin: Option<TahminBilgisi>,
}

/// Gerçek veritabanından (salt okunur) her akışı geri oynatıp kapıyı ölçer; aynı örneklerle eski
/// yöntemi (`ewma_v1`) de ölçer. `simdi` geçmişteyse yalnız o ana kadarki örnekler kullanılır
/// (o anda ne denirdi?).
pub fn sina_raporu(depo: &GecmisDeposu, simdi: UtcZaman) -> SinaRaporu {
    let baslangic = simdi.ekle_sn(-TOHUM_GUN * 86_400);
    let mut akislar = Vec::new();
    for (havuz, sayac) in depo.akis_listesi(baslangic).unwrap_or_default() {
        let ornekler: Vec<GecmisOrnegi> = depo
            .akis_ornekleri(&havuz, &sayac, baslangic, TOHUM_SINIRI)
            .unwrap_or_default()
            .into_iter()
            .filter(|o| o.zaman <= simdi)
            .collect();
        if ornekler.is_empty() {
            continue;
        }
        let noktalar: Vec<OrnekNoktasi> = ornekler
            .iter()
            .map(|o| gecmisten_nokta(o, false, None))
            .collect();
        let uzunluk = sayac_uzunlugu_dk(&sayac);
        let akis = kadran_tahmin::geri_oynat(&noktalar, uzunluk, simdi);
        let anahtar = akis_anahtari(&havuz, &sayac);
        let canli_izler: Vec<IzKaydi> = depo
            .tahmin_izi_oku(&anahtar, baslangic)
            .unwrap_or_default()
            .iter()
            .map(satirdan_ize)
            .collect();
        let canli = (!canli_izler.is_empty()).then(|| akis.kapi_izlerle(&canli_izler, simdi));
        let son_olcum = akis.akis().son_ornek().map(|son| SayacOlcumu {
            kullanilan: son.kullanilan,
            kalan: (1.0 - son.kullanilan).clamp(0.0, 1.0),
            sifirlama: son.sifirlama,
            uzunluk_dk: uzunluk,
        });
        let tahmin = son_olcum.as_ref().map(|o| akis.tahmin(o, simdi));
        let donemler = akis.degerlendirilecek_donemler(simdi);
        let donem_hatasi = kadran_tahmin::donem_hatasi_olc(akis.izler(), &donemler, uzunluk, simdi);

        // Eski yöntem: aynı örnekler, aynı dönemler.
        let v1_izler = kadran_tahmin::v1_izleri(&noktalar, uzunluk);
        let v1_tahmin = son_olcum.as_ref().map(|o| {
            let donem: Vec<OrnekNoktasi> = noktalar
                .iter()
                .filter(|n| {
                    n.sifirlama
                        .zip(o.sifirlama)
                        .is_some_and(|(a, b)| a.fark_sn(b).abs() <= 600)
                })
                .cloned()
                .collect();
            let pencere = kadran_model::PencereOlcum {
                aktif: None,
                uzunluk_dk: uzunluk,
                kullanilan: o.kullanilan,
                kalan: o.kalan,
                sifirlama: o.sifirlama,
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            };
            kadran_tahmin::pencere_tahmini(&donem, &pencere, simdi, false)
        });
        let eski_v1 = SinaV1 {
            geri_test: kadran_tahmin::kapi_olc(&v1_izler, &donemler, uzunluk, simdi),
            donem_hatasi: kadran_tahmin::donem_hatasi_olc(&v1_izler, &donemler, uzunluk, simdi),
            tahmin: v1_tahmin,
        };
        akislar.push(SinaAkisi {
            akis: anahtar,
            uzunluk_dk: uzunluk,
            ornek: ornekler.len(),
            kapanan_donem: akis.akis().donemler().count(),
            geri_test: akis.kapi().cloned().unwrap_or_default(),
            canli,
            canli_iz: canli_izler.len(),
            donem_hatasi,
            tahmin,
            eski_v1,
            donemler: donemler
                .iter()
                .map(|d| SinaDonemi {
                    sifirlama: d.sifirlama,
                    ilk: d.ilk,
                    son: d.son,
                    en_yuksek: d.en_yuksek,
                    tukenme: d.tukenme,
                    plan_kirildi: d.plan_kirildi,
                })
                .collect(),
        });
    }
    let plan_degisti = depo
        .olay_listesi("plan_degisti", baslangic)
        .map(|v| v.len())
        .unwrap_or(0);
    SinaRaporu {
        zaman: simdi,
        akislar,
        plan_degisti,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use kadran_depo::{Ayarlar, KadranYollar, TahminYontemi};
    use serde_json::json;

    use super::*;
    use crate::durum::PaylasilanServisDurumu;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
    }

    fn durum_kur(ayar: Ayarlar, yollar: Option<KadranYollar>) -> PaylasilanServisDurumu {
        PaylasilanServisDurumu::yeni(
            ayar,
            yollar,
            "test-jeton",
            r"\\.\pipe\kadran-test-tahmin",
            Some(GecmisDeposu::bellekte().unwrap()),
        )
    }

    fn depo_ile<R>(d: &PaylasilanServisDurumu, f: impl FnOnce(&GecmisDeposu) -> R) -> R {
        let g = d.gecmis.lock().unwrap();
        f(g.as_ref().unwrap())
    }

    #[test]
    fn sayac_uzunlugu_addan_cozulur() {
        assert_eq!(sayac_uzunlugu_dk("5s"), 300);
        assert_eq!(sayac_uzunlugu_dk("hafta"), 10_080);
        assert_eq!(sayac_uzunlugu_dk("gun"), 1440);
        assert_eq!(sayac_uzunlugu_dk("5dk"), 5);
        assert_eq!(sayac_uzunlugu_dk("alt:fable"), 10_080);
        assert_eq!(sayac_uzunlugu_dk("bilinmeyen"), 10_080);
    }

    /// Ultra geçişi uçtan uca: Max yükü (5s + hafta), sonra yalnız haftalık yetkili yükler.
    /// Anlıkta, tahminde ve geçmişte 5s kalmaz; haftalık plan kırılması `plan_degisti` yazar;
    /// alt sayaç (Fable) `alt:fable` olarak geçmişe girer ve tahmin edilir.
    #[tokio::test]
    async fn ultra_gecisinde_5s_hicbir_yerde_kalmaz_alt_sayac_tahmin_edilir() {
        let kok = std::env::temp_dir().join(format!("kadran-ultra-e2e-{}", std::process::id()));
        let yollar = KadranYollar::ozel_koklerle(kok.join("local"), kok.join("roaming"));
        let d = durum_kur(Ayarlar::default(), Some(yollar.clone()));
        let t0 = z("2026-12-01T18:31:00Z");
        for i in 0..10 {
            let t = t0.ekle_sn(i * 120);
            let yuk = json!({
                "kaynak": "oauth_usage",
                "five_hour": { "utilization": 90 + i, "resets_at": "2026-12-01T20:49:59Z" },
                "seven_day": { "utilization": 90 + i, "resets_at": "2026-12-06T07:00:00Z" }
            });
            d.claude_guncelle(yuk, t).await.unwrap();
        }
        let t1 = z("2026-12-01T18:55:00Z");
        for i in 0..40 {
            let t = t1.ekle_sn(i * 120);
            let yuk = json!({
                "kaynak": "oauth_usage",
                "seven_day": { "utilization": (i as f64) * 0.2, "resets_at": "2026-12-06T07:00:00Z" },
                "seven_day_fable": { "utilization": 10.0 + (i as f64) * 0.5, "resets_at": "2026-12-06T07:00:00Z" }
            });
            d.claude_guncelle(yuk, t).await.unwrap();
        }
        let anlik = d.anlik.read().await.clone();
        let cm = &anlik.havuzlar["claude_max"];
        assert!(!cm.pencereler.contains_key("5s"), "anlıkta 5s yok");
        assert!(!cm.tahmin.contains_key("5s"), "tahminde 5s yok");
        assert_eq!(cm.baglayici_pencere.as_deref(), Some("hafta"));
        let fable = cm.tahmin.get("alt:fable").expect("alt sayaç tahmini");
        assert_eq!(fable.yontem.as_deref(), Some(YONTEM_V2));
        assert_eq!(fable.durum, TahminDurumu::Deneysel);
        let hafta = &cm.tahmin["hafta"];
        assert_eq!(hafta.yontem.as_deref(), Some(YONTEM_V2));

        depo_ile(&d, |depo| {
            let bes = depo.pencere_ornekleri("claude_max", "5s", t1, 100).unwrap();
            assert!(bes.is_empty(), "18:55 sonrası 5s satırı yazılmamalı");
            let alt = depo
                .pencere_ornekleri("claude_max", "alt:fable", t1, 100)
                .unwrap();
            assert_eq!(alt.len(), 40);
            let olaylar = depo.olay_listesi("plan_degisti", t0).unwrap();
            assert_eq!(olaylar.len(), 1, "haftalık %99 → %0 bir kez");
            assert_eq!(olaylar[0].2.as_deref(), Some("hafta"));
        });

        // Yayımlanan dosyalar şemaya uyar; uyumda 5s yok, haftalık tahmin özeti var.
        let v2: AnlikV2 =
            serde_json::from_str(&std::fs::read_to_string(yollar.anlik_dosyasi()).unwrap())
                .unwrap();
        kadran_model::anlik_dogrula(&v2).expect("anlik doğrula");
        let ham = std::fs::read_to_string(yollar.anlik_dosyasi()).unwrap();
        assert!(ham.contains("\"profil_v2\""));
        assert!(!ham.contains("\"5s\""), "anlik.json'da 5s anahtarı yok");
        let uyum: kadran_model::OrkestraUyumV1 =
            serde_json::from_str(&std::fs::read_to_string(yollar.orkestra_uyum_dosyasi()).unwrap())
                .unwrap();
        kadran_model::uyum_dogrula(&uyum).expect("uyum doğrula");
        let cu = &uyum.havuzlar["claude_max"];
        assert!(!cu.pencereler.contains_key("5s"));
        assert!(cu.tahmin.contains_key("hafta"));
        assert!(cu.tahmin.contains_key("alt:fable"));
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[tokio::test]
    async fn saatlik_tahmin_izi_yazilir_ve_v1_geri_donusu_calisir() {
        let d = durum_kur(Ayarlar::default(), None);
        let t0 = z("2026-12-01T09:00:00Z");
        for i in 0..50 {
            let yuk = json!({
                "kaynak": "oauth_usage",
                "seven_day": { "utilization": 10.0 + i as f64 * 0.3, "resets_at": "2026-12-06T07:00:00Z" }
            });
            d.claude_guncelle(yuk, t0.ekle_sn(i * 120)).await.unwrap();
        }
        assert_eq!(d.tahmin_akis_sayisi(), 1);
        let izler = depo_ile(&d, |depo| {
            depo.tahmin_izi_oku("claude_max/hafta", t0).unwrap()
        });
        assert!(
            (1..=3).contains(&izler.len()),
            "saatte en çok bir iz: {}",
            izler.len()
        );

        let mut ayar = Ayarlar::default();
        ayar.tahmin.yontem = TahminYontemi::EwmaV1;
        d.ayarlari_degistir(ayar);
        let yuk = json!({
            "kaynak": "oauth_usage",
            "seven_day": { "utilization": 25.5, "resets_at": "2026-12-06T07:00:00Z" }
        });
        d.claude_guncelle(yuk, t0.ekle_sn(50 * 120)).await.unwrap();
        let anlik = d.anlik.read().await.clone();
        assert_eq!(
            anlik.havuzlar["claude_max"].tahmin["hafta"]
                .yontem
                .as_deref(),
            Some(kadran_tahmin::YONTEM_V1)
        );
    }

    #[tokio::test]
    async fn acilista_hesaplanmis_kopru_penceresi_geri_yuklenmez() {
        let d = durum_kur(Ayarlar::default(), None);
        let simdi = z("2026-12-01T22:30:00Z");
        let mut havuz = crate::claude_kopru::claude_havuzu_guncelle(
            None,
            json!({
                "five_hour": { "utilization": 98, "resets_at": "2026-12-01T20:49:59Z" },
                "seven_day": { "utilization": 3, "resets_at": "2026-12-06T07:00:00Z" }
            }),
            z("2026-12-01T19:00:00Z"),
        )
        .unwrap()
        .0;
        crate::claude_kopru::suresi_dolan_pencereleri_hesapla(&mut havuz, simdi);
        let onceki = AnlikV2::yeni(
            simdi,
            41,
            BTreeMap::from([("claude_max".to_string(), havuz)]),
        );
        d.baslangic_anligi_kur(&onceki).await;
        let anlik = d.anlik.read().await.clone();
        assert_eq!(anlik.sira, 41);
        let cm = &anlik.havuzlar["claude_max"];
        assert!(!cm.pencereler.contains_key("5s"));
        assert_eq!(cm.baglayici_pencere.as_deref(), Some("hafta"));
    }

    #[test]
    fn anlik_yazilamasa_da_uyum_yazilir() {
        let kok = std::env::temp_dir().join(format!("kadran-uyum-bagimsiz-{}", std::process::id()));
        let yollar = KadranYollar::ozel_koklerle(kok.join("local"), kok.join("roaming"));
        std::fs::create_dir_all(yollar.anlik_dosyasi()).unwrap(); // dosya yerine dizin
        let anlik = AnlikV2::yeni(z("2026-12-01T20:00:00Z"), 3, BTreeMap::new());
        let sonuc = crate::anlik_ve_uyum_yayinla(&yollar, &anlik, anlik.zaman);
        assert!(sonuc.is_err(), "anlik.json yazılamaz");
        assert!(
            yollar.orkestra_uyum_dosyasi().is_file(),
            "uyum anlik hatasından bağımsız yazılır"
        );
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn sina_raporu_kisisel_veri_icermez_ve_akislari_listeler() {
        let mut depo = GecmisDeposu::bellekte().unwrap();
        let t0 = z("2026-11-30T09:00:00Z");
        let mut motor_anlik = AnlikV2::yeni(t0, 1, BTreeMap::new());
        for i in 0..60 {
            let t = t0.ekle_sn(i * 120);
            let (havuz, _) = crate::claude_kopru::claude_havuzu_guncelle(
                None,
                json!({ "seven_day": { "utilization": 5.0 + i as f64 * 0.2, "resets_at": "2026-12-06T07:00:00Z" } }),
                t,
            )
            .unwrap();
            motor_anlik = AnlikV2::yeni(
                t,
                i as u64 + 1,
                BTreeMap::from([("claude_max".to_string(), havuz)]),
            );
            depo.anlik_kaydet(&motor_anlik).unwrap();
        }
        let rapor = sina_raporu(&depo, motor_anlik.zaman.ekle_sn(60));
        assert_eq!(rapor.akislar.len(), 1);
        let a = &rapor.akislar[0];
        assert_eq!(a.akis, "claude_max/hafta");
        assert_eq!(a.ornek, 60);
        assert!(
            a.tahmin
                .as_ref()
                .is_some_and(|t| t.durum == TahminDurumu::Deneysel)
        );
        let metin = serde_json::to_string(&rapor).unwrap();
        for yasak in ["Users", "\\\\", "token", "istem"] {
            assert!(!metin.contains(yasak), "raporda '{yasak}' olmamalı");
        }
    }
}
