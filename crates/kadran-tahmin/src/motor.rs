//! Tek sayacın tahmin motoru: akış + haftalık profil + tahmin izleri + kapı.
//!
//! Servis açılışta geçmişten tohumlar ([`crate::geri_test::geri_oynat`] ile aynı yol), sonra her
//! yeni örneği [`TahminAkisi::besle`] ile O(1) işler. Her iz aralığında (en çok saatte bir)
//! verilen tahmin kayıt olur; kapı bu kayıtları kapanan dönemlerle karşılaştırır.

use kadran_model::{TahminBilgisi, UtcZaman};

use crate::OrnekNoktasi;
use crate::akis::{AkisDurumu, AkisOlayi, DonemOzeti};
use crate::geri_test::{IzKaydi, KapiSonucu, iz_araligi_sn, kapi_olc};
use crate::profil::EtkinlikProfili;
use crate::v2::{SayacOlcumu, tahmin_v2, tahmin_v2_ic};

/// Bellekte tutulan en çok iz; aşılınca eski yarısı atılır.
const IZ_TAVANI: usize = 4096;
/// Bu süreden kısa pencerede yayımlanan tahmin `ewma_v1`'dir: geri testte (Codex ve Claude 5 sa,
/// 28 gün) profil yöntemi süren oturumun devamını eksik saydı (kaçırma 0,29-0,50, v1'de
/// 0,05-0,12). Profil yöntemi gün ve hafta pencerelerinde yayımlanır (bitiş hatası yarıya indi).
pub const V2_EN_KISA_PENCERE_DK: u64 = 1440;
/// Kısa pencerede v1 için bellekte tutulan dönem örneği tavanı.
const DONEM_ORNEK_TAVANI: usize = 2048;
/// Kapı en çok bu aralıkla yeniden ölçülür.
const KAPI_ARALIGI_SN: i64 = 1800;

#[derive(Debug, Clone)]
pub struct TahminAkisi {
    akis: AkisDurumu,
    /// Kısa pencerede süren dönemin kabul edilen örnekleri (v1 girdisi; uzun pencerede boş).
    donem_ornekleri: Vec<OrnekNoktasi>,
    profil: EtkinlikProfili,
    izler: Vec<IzKaydi>,
    yeni_izler: Vec<IzKaydi>,
    son_iz_dilimi: Option<i64>,
    hazir: bool,
    kapi: Option<KapiSonucu>,
    son_kapi: Option<UtcZaman>,
}

impl TahminAkisi {
    pub fn yeni(uzunluk_dk: u64) -> Self {
        Self {
            akis: AkisDurumu::yeni(uzunluk_dk),
            donem_ornekleri: Vec::new(),
            profil: EtkinlikProfili::default(),
            izler: Vec::new(),
            yeni_izler: Vec::new(),
            son_iz_dilimi: None,
            hazir: false,
            kapi: None,
            son_kapi: None,
        }
    }

    /// Örneği akışa ve profile işler; iz aralığı dolduysa o anın tahminini kaydeder.
    pub fn besle(&mut self, o: &OrnekNoktasi) -> AkisOlayi {
        let sonuc = self.akis.besle(o);
        for k in &sonuc.kesitler {
            self.profil.ekle(k.bas, k.bit, k.etkin);
        }
        if sonuc.olay.kabul_mu() && self.v1_mi() {
            if matches!(
                sonuc.olay,
                AkisOlayi::DonemDegisti { .. } | AkisOlayi::PlanKirilmasi { .. }
            ) {
                self.donem_ornekleri.clear();
            }
            if self.donem_ornekleri.len() >= DONEM_ORNEK_TAVANI {
                self.donem_ornekleri.drain(..DONEM_ORNEK_TAVANI / 2);
            }
            self.donem_ornekleri.push(o.clone());
        }
        if sonuc.olay.kabul_mu() {
            let aralik = iz_araligi_sn(self.akis.uzunluk_dk());
            let dilim = o.zaman.as_offset().unix_timestamp().div_euclid(aralik);
            // Dilim yalnız iz üretilince kapanır: dilimin ilk örneğinde hız henüz
            // öğrenilmediyse sonraki örnek yine dener (o yol ucuzdur).
            if self.son_iz_dilimi.is_none_or(|d| dilim > d)
                && let Some(iz) = self.iz_uret(o.zaman)
            {
                self.son_iz_dilimi = Some(dilim);
                if self.izler.len() >= IZ_TAVANI {
                    self.izler.drain(..IZ_TAVANI / 2);
                }
                self.izler.push(iz.clone());
                self.yeni_izler.push(iz);
            }
        }
        sonuc.olay
    }

    fn iz_uret(&self, simdi: UtcZaman) -> Option<IzKaydi> {
        let son = self.akis.son_ornek()?;
        let sifirlama = son.sifirlama?;
        let olcum = SayacOlcumu {
            kullanilan: son.kullanilan,
            kalan: (1.0 - son.kullanilan).clamp(0.0, 1.0),
            sifirlama: Some(sifirlama),
            uzunluk_dk: self.akis.uzunluk_dk(),
        };
        let t = tahmin_v2_ic(&self.akis, &self.profil, &olcum, simdi, false, false);
        if t.durum == kadran_model::TahminDurumu::TahminYok {
            return None;
        }
        let biter_mi = t.sifirlanmadan_biter == Some(true);
        Some(IzKaydi {
            zaman: simdi,
            sifirlama,
            bitis_p50: t.bitis_tahmini.filter(|_| biter_mi),
            biter_mi,
            sifirlamada_p50: t.sifirlamada_kullanim.map(|s| s.p50),
            guven: t.guven.unwrap_or(0.0),
        })
    }

    /// Bu akış kısa pencere mi (yayımlanan tahmin `ewma_v1`)?
    pub fn v1_mi(&self) -> bool {
        self.akis.uzunluk_dk() < V2_EN_KISA_PENCERE_DK
    }

    /// Anlık ölçüm için tahmin. Uzun pencerede `profil_v2` (kapı tuttuysa `hazir`); kısa pencerede
    /// süren dönemin örnekleriyle `ewma_v1` ([`V2_EN_KISA_PENCERE_DK`]).
    pub fn tahmin(&self, olcum: &SayacOlcumu, simdi: UtcZaman) -> TahminBilgisi {
        if self.v1_mi() {
            return self.tahmin_v1(olcum, simdi);
        }
        tahmin_v2(&self.akis, &self.profil, olcum, simdi, self.hazir)
    }

    /// Profil yöntemi (pencere uzunluğundan bağımsız; geri test ve tanı için).
    pub fn tahmin_profil(&self, olcum: &SayacOlcumu, simdi: UtcZaman) -> TahminBilgisi {
        tahmin_v2(&self.akis, &self.profil, olcum, simdi, self.hazir)
    }

    fn tahmin_v1(&self, olcum: &SayacOlcumu, simdi: UtcZaman) -> TahminBilgisi {
        let pencere = kadran_model::PencereOlcum {
            aktif: None,
            uzunluk_dk: olcum.uzunluk_dk,
            kullanilan: olcum.kullanilan,
            kalan: olcum.kalan,
            sifirlama: olcum.sifirlama,
            etiket: None,
            tasindi: false,
            olcum_zamani: None,
        };
        // Örnekler kendi `tahmini_kaynak` işaretini taşır; v1 gürültü eşiğini onlardan uygular.
        crate::pencere_tahmini(&self.donem_ornekleri, &pencere, simdi, false)
    }

    /// Kapıyı kayıtlı izler ve kapanmış (ya da süresi dolmuş) dönemlerle yeniden ölçer.
    pub fn kapi_guncelle(&mut self, simdi: UtcZaman) -> &KapiSonucu {
        let sonuc = self.kapi_izlerle(&self.izler, simdi);
        self.hazir = sonuc.gecti;
        self.son_kapi = Some(simdi);
        self.kapi.insert(sonuc)
    }

    /// Verilen izleri (ör. `tahmin_izi` tablosundaki canlı kayıtlar, zamana göre artan) bu
    /// akışın kapanmış dönemleriyle karşılaştırır; durumu değiştirmez.
    pub fn kapi_izlerle(&self, izler: &[IzKaydi], simdi: UtcZaman) -> KapiSonucu {
        kapi_olc(
            izler,
            &self.degerlendirilecek_donemler(simdi),
            self.akis.uzunluk_dk(),
            simdi,
        )
    }

    /// Kapanmış dönemler ve sıfırlaması geçmiş süren dönem (kapı ve hata ölçümü için).
    pub fn degerlendirilecek_donemler(&self, simdi: UtcZaman) -> Vec<DonemOzeti> {
        let suren = self.akis.donem_ozeti().filter(|d| d.sifirlama <= simdi);
        self.akis.donemler().cloned().chain(suren).collect()
    }

    /// Son ölçümden bu yana yeterli süre geçtiyse kapıyı yeniden ölçer.
    pub fn kapi_guncelle_gerekirse(&mut self, simdi: UtcZaman) {
        if self
            .son_kapi
            .is_none_or(|s| simdi.fark_sn(s) >= KAPI_ARALIGI_SN)
        {
            self.kapi_guncelle(simdi);
        }
    }

    /// Son çağrıdan bu yana üretilen izler (servis `tahmin_izi` tablosuna yazar).
    pub fn yeni_izleri_al(&mut self) -> Vec<IzKaydi> {
        std::mem::take(&mut self.yeni_izler)
    }

    pub fn hazir(&self) -> bool {
        self.hazir
    }

    pub fn kapi(&self) -> Option<&KapiSonucu> {
        self.kapi.as_ref()
    }

    pub fn akis(&self) -> &AkisDurumu {
        &self.akis
    }

    pub fn profil(&self) -> &EtkinlikProfili {
        &self.profil
    }

    pub fn izler(&self) -> &[IzKaydi] {
        &self.izler
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kadran_model::TahminDurumu;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
    }

    fn besle(akis: &mut TahminAkisi, t0: UtcZaman, sif: UtcZaman, adim: f64, n: i64) -> f64 {
        let mut u = 0.0;
        for i in 0..n {
            u = 0.02 + i as f64 * adim;
            akis.besle(&OrnekNoktasi {
                zaman: t0.ekle_sn(i * 120),
                kullanilan: u,
                sifirlama: Some(sif),
                tahmini_kaynak: false,
                hassasiyet: Some(0.1),
            });
        }
        u
    }

    /// Kısa pencere (5 sa) `ewma_v1`, uzun pencere (hafta) `profil_v2` yayımlar.
    #[test]
    fn kisa_pencere_v1_uzun_pencere_v2_yayimlar() {
        let t0 = z("2026-12-01T10:00:00Z");
        let sif = t0.ekle_sn(5 * 3600);
        let mut kisa = TahminAkisi::yeni(300);
        assert!(kisa.v1_mi());
        let u = besle(&mut kisa, t0, sif, 0.01, 40);
        let simdi = t0.ekle_sn(39 * 120);
        let olcum = SayacOlcumu {
            kullanilan: u,
            kalan: 1.0 - u,
            sifirlama: Some(sif),
            uzunluk_dk: 300,
        };
        let t = kisa.tahmin(&olcum, simdi);
        assert_eq!(t.yontem.as_deref(), Some(crate::YONTEM_V1));
        assert_eq!(t.durum, TahminDurumu::Deneysel);
        // Saatte %30 tempoda kalan ~%59 sıfırlamadan (~3,7 sa) önce biter.
        assert_eq!(t.sifirlanmadan_biter, Some(true));
        let p = kisa.tahmin_profil(&olcum, simdi);
        assert_eq!(p.yontem.as_deref(), Some(crate::YONTEM_V2));

        // Yeni dönem v1 örneklerini sıfırlar.
        let sif2 = sif.ekle_sn(5 * 3600);
        kisa.besle(&OrnekNoktasi {
            zaman: sif.ekle_sn(60),
            kullanilan: 0.01,
            sifirlama: Some(sif2),
            tahmini_kaynak: false,
            hassasiyet: Some(0.1),
        });
        assert_eq!(kisa.donem_ornekleri.len(), 1);

        let mut uzun = TahminAkisi::yeni(10_080);
        assert!(!uzun.v1_mi());
        let hs = t0.ekle_sn(4 * 86_400);
        let u = besle(&mut uzun, t0, hs, 0.001, 40);
        assert!(
            uzun.donem_ornekleri.is_empty(),
            "uzun pencere örnek biriktirmez"
        );
        let t = uzun.tahmin(
            &SayacOlcumu {
                kullanilan: u,
                kalan: 1.0 - u,
                sifirlama: Some(hs),
                uzunluk_dk: 10_080,
            },
            t0.ekle_sn(39 * 120),
        );
        assert_eq!(t.yontem.as_deref(), Some(crate::YONTEM_V2));
    }
}
