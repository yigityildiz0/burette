//! Artımlı akış durumu: bir havuzun tek sayacının (pencere ya da `alt:<ad>`) örnek akışını
//! örnek başına O(1) işler.
//!
//! Yapılanlar:
//! - **Temizleme:** sıfırlama dakikaya yuvarlanır ve ±600 sn içinde aynı dönem sayılır (06:59 /
//!   07:00 titremesi tek dönemdir). Son 30 dk'da daha ince hassasiyetli kaynak görüldüyse kaba
//!   (tam sayı) satırlar atlanır. Küçük geri gitmeler süzülür, ısrar ederse yeni taban olur.
//! - **Boşta ayıklama:** iki artış arasındaki boşluk `τ = clamp(3 × medyan_aralık, 10 dk, 60 dk)`
//!   değerini aşarsa aralık boşta sayılır; artışa etkin süre olarak medyan aralık yazılır (hız
//!   biliniyorsa hızla tutarlı süre: uzun boşluktaki büyük sıçrama hızı şişirmez).
//! - **Etkin hız:** etkin saniye başına pencere kesri, etkin zamanda EWMA. Tam sayı kaynakta
//!   basamak geçiş anları kullanıldığı için niceleme hızı şişirmez.
//! - **Plan kırılması:** aynı dönemde (sıfırlama anı dışında) ≥ 5 puanlık düşüş ölçü biriminin
//!   değiştiğini gösterir (yeni limitin yüzdesi): hız ve oturumlar sıfırlanır.
//! - **Dönem özeti:** kapanan her dönemin en yüksek kullanımı ve tükenme anı (kapı için).

use std::collections::VecDeque;

use kadran_model::UtcZaman;

use crate::OrnekNoktasi;

/// Aynı sıfırlama sayılan en büyük fark (sn).
pub const AYNI_SIFIRLAMA_TOLERANSI_SN: i64 = 600;
/// Aynı dönemde bu kadar (kesir) düşüş plan değişimi sayılır.
pub const PLAN_KIRILMA_ESIGI: f64 = 0.05;
/// Bu kullanımdan sonrası "tükendi" sayılır (tahmin `U = 1` anını arar; %100 ile aynı ölçüt).
pub const TUKENME_ESIGI: f64 = 0.999;
/// İnce kaynak bu süre görülmezse kaba kaynak yeniden kabul edilir.
const INCE_KAYNAK_GECERLILIK_SN: i64 = 1800;
const BOSTA_ESIK_ALT_SN: f64 = 600.0;
const BOSTA_ESIK_UST_SN: f64 = 3600.0;
const VARSAYILAN_ARALIK_SN: f64 = 300.0;
const ARALIK_TAVANI: usize = 32;
/// Medyana giren en uzun artış aralığı: gece boşlukları medyanı şişirmesin.
const MEDYAN_ARALIK_UST_SN: f64 = 7200.0;
const OTURUM_TAVANI: usize = 512;
const DONEM_TAVANI: usize = 256;
const ARTIS_EPS: f64 = 1e-6;
const YENIDEN_TABAN_SAYISI: u32 = 3;
const YENIDEN_TABAN_SURE_SN: i64 = 600;
/// Sıfırlamasız (`u = 0`, pencere başlamadı) ardışık örnekler arası bu süreden kısaysa boşta
/// gözlemi sayılır.
const BOS_IZLEME_UST_SN: i64 = 7200;
/// Sıfırlamaya bu kadar yakın düşüş plan kırılması değil, sıfırlamadır.
const SIFIRLAMA_YAKINI_SN: i64 = 300;
/// Hız bandı için anlamlı oturumun en kısa etkin süresi.
const ANLAMLI_OTURUM_SN: f64 = 300.0;
const BANT_OTURUM_SAYISI: usize = 64;

/// Profil için gözlem kesiti: `[bas, bit)` aralığı etkin miydi?
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kesit {
    pub bas: UtcZaman,
    pub bit: UtcZaman,
    pub etkin: bool,
}

/// Kesintisiz kullanım oturumu (aralarında `τ`'dan uzun boşluk olmayan artışlar).
#[derive(Debug, Clone, PartialEq)]
pub struct EtkinOturum {
    pub bas: UtcZaman,
    pub bit: UtcZaman,
    pub du: f64,
    pub etkin_sn: f64,
}

/// Etkin hız dağılımı ([`AkisDurumu::hiz_dagilimi`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HizDagilimi {
    /// Etkin saniye başına hız (EWMA, orta değer).
    pub r50: f64,
    /// Oturum hızlarının log-yayılımı.
    pub sigma: f64,
    /// Etkin (ağırlıklı) oturum sayısı.
    pub n_etkin: f64,
    /// Ortalama oturum etkin süresi (sn).
    pub ort_oturum_sn: f64,
}

/// Kapanan (ya da süren) bir dönemin özeti.
#[derive(Debug, Clone, PartialEq)]
pub struct DonemOzeti {
    pub sifirlama: UtcZaman,
    pub ilk: UtcZaman,
    pub son: UtcZaman,
    pub en_yuksek: f64,
    /// Kullanımın ilk kez [`TUKENME_ESIGI`]'ne ulaştığı an.
    pub tukenme: Option<UtcZaman>,
    /// Dönem içinde plan değişti: ölçü birimi karışık, kapıya girmez.
    pub plan_kirildi: bool,
}

/// Bir örneğin akıştaki sonucu.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum AkisOlayi {
    /// Örnek kullanılmadı (neden).
    Atlandi(&'static str),
    /// Kabul edildi, artış yok.
    #[default]
    Eklendi,
    /// Kullanım arttı.
    Artis { du: f64 },
    /// Yeni dönem başladı (ilk örnekte `kapanan` yok).
    DonemDegisti { kapanan: Option<DonemOzeti> },
    /// Aynı dönemde büyük düşüş: plan (limit) değişti.
    PlanKirilmasi {
        zaman: UtcZaman,
        onceki: f64,
        yeni: f64,
    },
}

impl AkisOlayi {
    /// Örnek akışa kabul edildi mi?
    pub fn kabul_mu(&self) -> bool {
        !matches!(self, AkisOlayi::Atlandi(_))
    }
}

/// [`AkisDurumu::besle`] dönüşü.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AkisSonucu {
    pub olay: AkisOlayi,
    /// Profile işlenecek gözlem kesitleri.
    pub kesitler: Vec<Kesit>,
}

/// Bir sayacın artımlı akış durumu.
#[derive(Debug, Clone)]
pub struct AkisDurumu {
    uzunluk_dk: u64,
    yari_omur_sn: f64,
    // Dönem
    donem_sifirlama: Option<UtcZaman>,
    donem_ilk: Option<UtcZaman>,
    donem_en_yuksek: f64,
    donem_tukenme: Option<UtcZaman>,
    donem_plan_kirildi: bool,
    donem_ornek: u64,
    donem_tam_sayi: bool,
    son: Option<OrnekNoktasi>,
    son_zaman: Option<UtcZaman>,
    capa: Option<UtcZaman>,
    capa_artis_mi: bool,
    son_artis: Option<UtcZaman>,
    dusuk_sayac: u32,
    dusuk_ilk: Option<UtcZaman>,
    // Hassasiyet
    ince_h: Option<f64>,
    ince_son: Option<UtcZaman>,
    // Hız
    r_aktif: Option<f64>,
    aktif_sn: f64,
    artis_sayisi: u64,
    toplam_du: f64,
    tumu_tahmini: bool,
    araliklar: VecDeque<f64>,
    /// `araliklar` medyanı (değişince yeniden hesaplanır).
    medyan_onbellek: f64,
    oturum: Option<EtkinOturum>,
    oturumlar: VecDeque<EtkinOturum>,
    plan_kirilmasi: Option<UtcZaman>,
    donemler: VecDeque<DonemOzeti>,
    bos_son: Option<UtcZaman>,
}

fn dakikaya_yuvarla(z: UtcZaman) -> UtcZaman {
    let ts = z.as_offset().unix_timestamp();
    let yuvarlak = (ts + 30).div_euclid(60) * 60;
    UtcZaman::from_unix_timestamp(yuvarlak).unwrap_or(z)
}

fn tam_yuzde_mi(u: f64) -> bool {
    let y = u * 100.0;
    (y - y.round()).abs() < 1e-6
}

impl AkisDurumu {
    /// `uzunluk_dk` pencere uzunluğu; EWMA yarı ömrü buradan türer (5 sa → 15 dk, hafta → 2 sa).
    pub fn yeni(uzunluk_dk: u64) -> Self {
        let uzunluk_sn = (uzunluk_dk.max(1) * 60) as f64;
        Self {
            uzunluk_dk,
            yari_omur_sn: (uzunluk_sn * 0.05).clamp(60.0, 7200.0),
            donem_sifirlama: None,
            donem_ilk: None,
            donem_en_yuksek: 0.0,
            donem_tukenme: None,
            donem_plan_kirildi: false,
            donem_ornek: 0,
            donem_tam_sayi: true,
            son: None,
            son_zaman: None,
            capa: None,
            capa_artis_mi: false,
            son_artis: None,
            dusuk_sayac: 0,
            dusuk_ilk: None,
            ince_h: None,
            ince_son: None,
            r_aktif: None,
            aktif_sn: 0.0,
            artis_sayisi: 0,
            toplam_du: 0.0,
            tumu_tahmini: true,
            araliklar: VecDeque::new(),
            medyan_onbellek: VARSAYILAN_ARALIK_SN,
            oturum: None,
            oturumlar: VecDeque::new(),
            plan_kirilmasi: None,
            donemler: VecDeque::new(),
            bos_son: None,
        }
    }

    fn medyani_yenile(&mut self) {
        self.medyan_onbellek = if self.araliklar.len() < 3 {
            VARSAYILAN_ARALIK_SN
        } else {
            let mut v: Vec<f64> = self.araliklar.iter().copied().collect();
            v.sort_by(f64::total_cmp);
            let n = v.len();
            if n % 2 == 1 {
                v[n / 2]
            } else {
                0.5 * (v[n / 2 - 1] + v[n / 2])
            }
        };
    }

    /// Yeni örneği işler. Zaman sırası dışı (eski) örnek atlanır.
    pub fn besle(&mut self, o: &OrnekNoktasi) -> AkisSonucu {
        let mut sonuc = AkisSonucu::default();
        if !o.kullanilan.is_finite() || !(-1e-9..=1.0 + 1e-9).contains(&o.kullanilan) {
            sonuc.olay = AkisOlayi::Atlandi("geçersiz oran");
            return sonuc;
        }
        if self.son_zaman.is_some_and(|s| o.zaman <= s) {
            sonuc.olay = AkisOlayi::Atlandi("eski örnek");
            return sonuc;
        }
        let u = o.kullanilan.clamp(0.0, 1.0);

        // Sıfırlamasız örnek: pencere başlamadı (`u = 0`) ya da hesaplanmış satır. Dönem/hız
        // dışında kalır; ardışık boş örnekler profile boşta gözlemi olarak girer.
        let Some(ham_sifirlama) = o.sifirlama else {
            if u <= ARTIS_EPS {
                if let Some(b) = self.bos_son {
                    let fark = o.zaman.fark_sn(b);
                    if fark > 0 && fark <= BOS_IZLEME_UST_SN {
                        sonuc.kesitler.push(Kesit {
                            bas: b,
                            bit: o.zaman,
                            etkin: false,
                        });
                    }
                }
                self.bos_son = Some(o.zaman);
            }
            sonuc.olay = AkisOlayi::Atlandi("sıfırlama yok");
            return sonuc;
        };
        self.bos_son = None;
        let sifirlama = dakikaya_yuvarla(ham_sifirlama);
        if sifirlama <= o.zaman {
            sonuc.olay = AkisOlayi::Atlandi("sıfırlama geçmiş");
            return sonuc;
        }
        if self.kaba_mi(o) {
            sonuc.olay = AkisOlayi::Atlandi("kaba hassasiyet");
            return sonuc;
        }

        let ayni_donem = self
            .donem_sifirlama
            .is_some_and(|d| sifirlama.fark_sn(d).abs() <= AYNI_SIFIRLAMA_TOLERANSI_SN);
        if !ayni_donem {
            let kapanan = self.donemi_kapat(&mut sonuc.kesitler);
            self.donem_baslat(o, u, sifirlama);
            sonuc.olay = AkisOlayi::DonemDegisti { kapanan };
            return sonuc;
        }
        // Yavaş kaymayı izle (tolerans hep son değere göre).
        self.donem_sifirlama = Some(sifirlama);

        let onceki_u = self.son.as_ref().map_or(0.0, |s| s.kullanilan);
        if u + ARTIS_EPS < onceki_u {
            let dusus = onceki_u - u;
            if dusus >= PLAN_KIRILMA_ESIGI && sifirlama.fark_sn(o.zaman) > SIFIRLAMA_YAKINI_SN {
                self.plan_kir(o, u, sifirlama, &mut sonuc.kesitler);
                sonuc.olay = AkisOlayi::PlanKirilmasi {
                    zaman: o.zaman,
                    onceki: onceki_u,
                    yeni: u,
                };
                return sonuc;
            }
            // Küçük geri gitme (karışık kaynak, düzeltme): süzülür; ısrar ederse yeni taban.
            self.dusuk_sayac += 1;
            let ilk = *self.dusuk_ilk.get_or_insert(o.zaman);
            if self.dusuk_sayac >= YENIDEN_TABAN_SAYISI
                && o.zaman.fark_sn(ilk) >= YENIDEN_TABAN_SURE_SN
            {
                self.dusuk_sayac = 0;
                self.dusuk_ilk = None;
                self.ornegi_kaydet(o, u);
                sonuc.olay = AkisOlayi::Eklendi;
            } else {
                sonuc.olay = AkisOlayi::Atlandi("geri gitti");
            }
            return sonuc;
        }
        self.dusuk_sayac = 0;
        self.dusuk_ilk = None;
        if !o.tahmini_kaynak {
            self.tumu_tahmini = false;
        }

        if u > onceki_u + ARTIS_EPS {
            let du = u - onceki_u;
            self.artis_isle(o.zaman, du, &mut sonuc.kesitler);
            sonuc.olay = AkisOlayi::Artis { du };
        } else {
            sonuc.olay = AkisOlayi::Eklendi;
        }
        self.ornegi_kaydet(o, u);
        sonuc
    }

    /// Daha ince hassasiyetli kaynak son 30 dk'da görüldüyse kaba örnek atlanır. Kabul edilen
    /// örnek ince kaynak kaydını günceller.
    fn kaba_mi(&mut self, o: &OrnekNoktasi) -> bool {
        let Some(h) = o.hassasiyet.filter(|h| h.is_finite() && *h > 0.0) else {
            return false;
        };
        match (self.ince_h, self.ince_son) {
            (Some(ince), Some(son)) if h > ince + 1e-9 => {
                if o.zaman.fark_sn(son) <= INCE_KAYNAK_GECERLILIK_SN {
                    return true;
                }
                // İnce kaynak sustu: kaba kaynak yeni referans.
                self.ince_h = Some(h);
                self.ince_son = Some(o.zaman);
            }
            (Some(ince), _) => {
                self.ince_h = Some(h.min(ince));
                self.ince_son = Some(o.zaman);
            }
            (None, _) => {
                self.ince_h = Some(h);
                self.ince_son = Some(o.zaman);
            }
        }
        false
    }

    fn ornegi_kaydet(&mut self, o: &OrnekNoktasi, u: f64) {
        self.donem_ornek += 1;
        self.donem_tam_sayi &= tam_yuzde_mi(u);
        if u > self.donem_en_yuksek {
            self.donem_en_yuksek = u;
        }
        if self.donem_tukenme.is_none() && u >= TUKENME_ESIGI {
            self.donem_tukenme = Some(o.zaman);
        }
        let mut kopya = o.clone();
        kopya.kullanilan = u;
        kopya.sifirlama = self.donem_sifirlama;
        self.son_zaman = Some(o.zaman);
        self.son = Some(kopya);
    }

    fn artis_isle(&mut self, t: UtcZaman, du: f64, kesitler: &mut Vec<Kesit>) {
        let capa = self.capa.unwrap_or(t);
        let g = t.fark_sn(capa).max(0) as f64;
        let tau = self.bosta_esigi_sn();
        let m = self.medyan_aralik_sn().min(g.max(1.0));
        let (etkin, hiz_bilgisi) = if g <= tau {
            (g.max(1.0), true)
        } else {
            match self.r_aktif.filter(|r| *r > 0.0) {
                Some(r) => {
                    let tutarli = du / r;
                    if tutarli <= m {
                        (m, true)
                    } else if tutarli >= g {
                        (g.max(1.0), true)
                    } else {
                        // Hızla tutarlı süre: artış yeni bilgi taşımaz, EWMA değişmez.
                        (tutarli, false)
                    }
                }
                None => (m.max(1.0), true),
            }
        };

        if g > tau {
            let etkin_bas = t.ekle_sn(-(etkin.round() as i64));
            if etkin_bas > capa {
                kesitler.push(Kesit {
                    bas: capa,
                    bit: etkin_bas,
                    etkin: false,
                });
            }
            kesitler.push(Kesit {
                bas: etkin_bas.max(capa),
                bit: t,
                etkin: true,
            });
        } else if t > capa {
            kesitler.push(Kesit {
                bas: capa,
                bit: t,
                etkin: true,
            });
        }

        if self.capa_artis_mi && g <= MEDYAN_ARALIK_UST_SN && g > 0.0 {
            self.araliklar.push_back(g);
            while self.araliklar.len() > ARALIK_TAVANI {
                self.araliklar.pop_front();
            }
            self.medyani_yenile();
        }

        if hiz_bilgisi {
            let r_i = du / etkin;
            let alfa = 1.0 - 0.5_f64.powf(etkin / self.yari_omur_sn);
            self.r_aktif = Some(match self.r_aktif {
                None => r_i,
                Some(r) => alfa * r_i + (1.0 - alfa) * r,
            });
        }
        self.aktif_sn += etkin;
        self.artis_sayisi += 1;
        self.toplam_du += du;

        let surdur = g <= tau && self.oturum.is_some();
        if surdur {
            if let Some(ot) = self.oturum.as_mut() {
                ot.bit = t;
                ot.du += du;
                ot.etkin_sn += etkin;
            }
        } else {
            self.oturumu_kapat();
            self.oturum = Some(EtkinOturum {
                bas: t.ekle_sn(-(etkin.round() as i64)),
                bit: t,
                du,
                etkin_sn: etkin,
            });
        }
        self.capa = Some(t);
        self.capa_artis_mi = true;
        self.son_artis = Some(t);
    }

    fn oturumu_kapat(&mut self) {
        if let Some(ot) = self.oturum.take() {
            self.oturumlar.push_back(ot);
            while self.oturumlar.len() > OTURUM_TAVANI {
                self.oturumlar.pop_front();
            }
        }
    }

    fn donemi_kapat(&mut self, kesitler: &mut Vec<Kesit>) -> Option<DonemOzeti> {
        let ozet = self.donem_ozeti()?;
        // Son artıştan son örneğe kadar artış yoksa ve boşluk τ'yu aştıysa boşta gözlemi. Kota
        // tükendiyse boşluk zorunludur (alışkanlık değil): profile yazılmaz.
        if ozet.tukenme.is_none()
            && let (Some(capa), Some(son)) = (self.capa, self.son_zaman)
            && son.fark_sn(capa) as f64 > self.bosta_esigi_sn()
        {
            kesitler.push(Kesit {
                bas: capa,
                bit: son,
                etkin: false,
            });
        }
        self.oturumu_kapat();
        self.donemler.push_back(ozet.clone());
        while self.donemler.len() > DONEM_TAVANI {
            self.donemler.pop_front();
        }
        Some(ozet)
    }

    fn donem_baslat(&mut self, o: &OrnekNoktasi, u: f64, sifirlama: UtcZaman) {
        self.donem_sifirlama = Some(sifirlama);
        self.donem_ilk = Some(o.zaman);
        self.donem_en_yuksek = 0.0;
        self.donem_tukenme = None;
        self.donem_plan_kirildi = false;
        self.donem_ornek = 0;
        self.donem_tam_sayi = true;
        self.capa = Some(o.zaman);
        self.capa_artis_mi = false;
        self.dusuk_sayac = 0;
        self.dusuk_ilk = None;
        if !o.tahmini_kaynak {
            self.tumu_tahmini = false;
        }
        self.ornegi_kaydet(o, u);
    }

    fn plan_kir(
        &mut self,
        o: &OrnekNoktasi,
        u: f64,
        sifirlama: UtcZaman,
        kesitler: &mut Vec<Kesit>,
    ) {
        self.donem_plan_kirildi = true;
        let _ = self.donemi_kapat(kesitler);
        // Ölçü birimi değişti: hız ve kadans yeniden öğrenilir; profil (zamana dayalı) korunur.
        self.r_aktif = None;
        self.aktif_sn = 0.0;
        self.artis_sayisi = 0;
        self.toplam_du = 0.0;
        self.tumu_tahmini = true;
        self.araliklar.clear();
        self.medyani_yenile();
        self.oturum = None;
        self.oturumlar.clear();
        self.plan_kirilmasi = Some(o.zaman);
        self.donem_baslat(o, u, sifirlama);
    }

    /// Boşta sayılma eşiği `τ` (sn).
    pub fn bosta_esigi_sn(&self) -> f64 {
        (3.0 * self.medyan_aralik_sn()).clamp(BOSTA_ESIK_ALT_SN, BOSTA_ESIK_UST_SN)
    }

    /// Son artış aralıklarının medyanı (az veride varsayılan 5 dk).
    pub fn medyan_aralik_sn(&self) -> f64 {
        self.medyan_onbellek
    }

    /// Etkin saniye başına pencere kesri (EWMA).
    pub fn etkin_hiz(&self) -> Option<f64> {
        self.r_aktif.filter(|r| r.is_finite() && *r > 0.0)
    }

    /// Hız tahmine yetecek kadar öğrenildi mi (≥ 3 artış ve ≥ 10 dk etkin süre)?
    pub fn ogrenildi(&self) -> bool {
        self.artis_sayisi >= 3 && self.aktif_sn >= 600.0 && self.etkin_hiz().is_some()
    }

    /// Tüm örnekler tahmini kaynaktan ve toplam artış gürültü aralığında (≤ 1 puan) mı?
    pub fn tahmini_gurultu_mu(&self) -> bool {
        self.tumu_tahmini && self.toplam_du <= 0.01
    }

    /// Etkin hız dağılımı: oturum hızlarının logaritmasından süre ağırlıklı yayılım (σ), etkin
    /// oturum sayısı ve ortalama oturum süresi. Az oturumda varsayılan yayılım σ = 0,5.
    pub fn hiz_dagilimi(&self) -> Option<HizDagilimi> {
        let r50 = self.etkin_hiz()?;
        let mut sayi = 0usize;
        let mut w_top = 0.0;
        let mut w2_top = 0.0;
        let mut wx_top = 0.0;
        let mut wxx_top = 0.0;
        for ot in self
            .oturum
            .iter()
            .chain(self.oturumlar.iter().rev())
            .filter(|o| o.etkin_sn >= ANLAMLI_OTURUM_SN && o.du > 0.0)
            .take(BANT_OTURUM_SAYISI)
        {
            let x = (ot.du / ot.etkin_sn).ln();
            if !x.is_finite() {
                continue;
            }
            let w = ot.etkin_sn;
            sayi += 1;
            w_top += w;
            w2_top += w * w;
            wx_top += w * x;
            wxx_top += w * x * x;
        }
        let n_etkin = if w2_top > 0.0 {
            w_top * w_top / w2_top
        } else {
            0.0
        };
        let sigma = if n_etkin >= 3.0 {
            let mu = wx_top / w_top;
            (wxx_top / w_top - mu * mu).max(0.0).sqrt().max(0.15)
        } else {
            0.5
        };
        Some(HizDagilimi {
            r50,
            sigma,
            n_etkin,
            ort_oturum_sn: if sayi > 0 {
                w_top / sayi as f64
            } else {
                1800.0
            },
        })
    }

    /// `(r10, r50, r90)`: tek bir gelecek oturumun hız bandı (`exp(μ ∓ 1,28·σ·√(1+1/n))`).
    pub fn hiz_bandi(&self) -> Option<(f64, f64, f64)> {
        let d = self.hiz_dagilimi()?;
        let k = (1.2816 * d.sigma * (1.0 + 1.0 / d.n_etkin.max(1.0)).sqrt()).exp();
        Some((d.r50 / k, d.r50, d.r50 * k))
    }

    /// Bant hesabına giren anlamlı oturum sayısı.
    pub fn anlamli_oturum_sayisi(&self) -> usize {
        self.oturumlar
            .iter()
            .chain(self.oturum.iter())
            .filter(|o| o.etkin_sn >= ANLAMLI_OTURUM_SN && o.du > 0.0)
            .count()
    }

    /// Kullanım `τ` içinde arttıysa (şu an kullanılıyor) `true`.
    pub fn simdi_etkin_mi(&self, simdi: UtcZaman) -> bool {
        self.son_artis
            .is_some_and(|s| (simdi.fark_sn(s).max(0) as f64) <= self.bosta_esigi_sn())
    }

    /// Ölçümün niceleme adımı (kesir): tam sayı yüzde kaynakta 0,01.
    pub fn nicem(&self) -> f64 {
        if self.donem_ornek > 0 && self.donem_tam_sayi {
            0.01
        } else {
            self.ince_h
                .map_or(0.001, |h| (h / 100.0).clamp(0.0001, 0.05))
        }
    }

    pub fn son_artis(&self) -> Option<UtcZaman> {
        self.son_artis
    }

    pub fn son_ornek(&self) -> Option<&OrnekNoktasi> {
        self.son.as_ref()
    }

    pub fn donem_ornek_sayisi(&self) -> u64 {
        self.donem_ornek
    }

    pub fn plan_kirilmasi(&self) -> Option<UtcZaman> {
        self.plan_kirilmasi
    }

    pub fn uzunluk_dk(&self) -> u64 {
        self.uzunluk_dk
    }

    pub fn artis_sayisi(&self) -> u64 {
        self.artis_sayisi
    }

    pub fn aktif_sn(&self) -> f64 {
        self.aktif_sn
    }

    /// Kapanmış dönemler (eskiden yeniye).
    pub fn donemler(&self) -> impl Iterator<Item = &DonemOzeti> {
        self.donemler.iter()
    }

    /// Süren dönemin özeti (henüz kapanmadı).
    pub fn donem_ozeti(&self) -> Option<DonemOzeti> {
        Some(DonemOzeti {
            sifirlama: self.donem_sifirlama?,
            ilk: self.donem_ilk?,
            son: self.son_zaman?,
            en_yuksek: self.donem_en_yuksek,
            tukenme: self.donem_tukenme,
            plan_kirildi: self.donem_plan_kirildi,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
    }

    fn n(t: UtcZaman, u: f64, s: UtcZaman, h: Option<f64>) -> OrnekNoktasi {
        OrnekNoktasi {
            zaman: t,
            kullanilan: u,
            sifirlama: Some(s),
            tahmini_kaynak: false,
            hassasiyet: h,
        }
    }

    #[test]
    fn sifirlama_titremesi_tek_donemdir() {
        let t0 = z("2026-12-01T10:00:00Z");
        let s1 = z("2026-12-06T07:00:00Z");
        let s2 = z("2026-12-06T06:59:00Z");
        let mut a = AkisDurumu::yeni(10080);
        let mut donem = 0;
        for i in 0..40 {
            let s = if i % 2 == 0 { s1 } else { s2 };
            let r = a.besle(&n(t0.ekle_sn(i * 120), 0.10 + i as f64 * 0.001, s, None));
            if matches!(r.olay, AkisOlayi::DonemDegisti { .. }) {
                donem += 1;
            }
        }
        assert_eq!(donem, 1, "yalnız ilk örnek dönem açar");
        assert!(a.donemler().next().is_none());
    }

    #[test]
    fn kaba_hassasiyet_ince_varken_atlanir_ince_susunca_kabul_edilir() {
        let t0 = z("2026-12-01T10:00:00Z");
        let s = z("2026-12-06T07:00:00Z");
        let mut a = AkisDurumu::yeni(10080);
        a.besle(&n(t0, 0.11, s, Some(0.1)));
        let r = a.besle(&n(t0.ekle_sn(60), 0.10, s, Some(1.0)));
        assert_eq!(r.olay, AkisOlayi::Atlandi("kaba hassasiyet"));
        // 31 dk ince kaynak yok: kaba kabul.
        let r = a.besle(&n(t0.ekle_sn(1900), 0.12, s, Some(1.0)));
        assert!(r.olay.kabul_mu());
    }

    #[test]
    fn plan_kirilmasi_hizi_sifirlar_ve_sifirlama_aninda_kirilma_sayilmaz() {
        let t0 = z("2026-12-01T18:00:00Z");
        let s = z("2026-12-06T07:00:00Z");
        let mut a = AkisDurumu::yeni(10080);
        for i in 0..=30 {
            a.besle(&n(
                t0.ekle_sn(i * 120),
                0.70 + i as f64 * 0.01,
                s,
                Some(0.1),
            ));
        }
        assert!(a.ogrenildi());
        let r = a.besle(&n(t0.ekle_sn(31 * 120), 0.0, s, Some(0.1)));
        assert!(matches!(r.olay, AkisOlayi::PlanKirilmasi { .. }));
        assert!(a.etkin_hiz().is_none());
        assert!(!a.ogrenildi());
        assert!(a.donemler().last().is_some_and(|d| d.plan_kirildi));

        // Sıfırlama anındaki düşüş yeni dönemdir, plan kırılması değil.
        let mut b = AkisDurumu::yeni(300);
        let s5 = t0.ekle_sn(3600);
        b.besle(&n(t0, 0.5, s5, None));
        let r = b.besle(&n(s5.ekle_sn(60), 0.02, s5.ekle_sn(5 * 3600), None));
        assert!(matches!(r.olay, AkisOlayi::DonemDegisti { .. }));
    }

    #[test]
    fn kucuk_geri_gitme_suzulur_israrla_taban_olur() {
        let t0 = z("2026-12-01T10:00:00Z");
        let s = z("2026-12-06T07:00:00Z");
        let mut a = AkisDurumu::yeni(10080);
        a.besle(&n(t0, 0.30, s, None));
        assert_eq!(
            a.besle(&n(t0.ekle_sn(60), 0.29, s, None)).olay,
            AkisOlayi::Atlandi("geri gitti")
        );
        a.besle(&n(t0.ekle_sn(400), 0.29, s, None));
        let r = a.besle(&n(t0.ekle_sn(700), 0.29, s, None));
        assert_eq!(r.olay, AkisOlayi::Eklendi);
        assert!((a.son_ornek().unwrap().kullanilan - 0.29).abs() < 1e-9);
    }

    #[test]
    fn uzun_bosluktaki_buyuk_sicrama_hizi_sisirmez() {
        let t0 = z("2026-12-01T09:00:00Z");
        let s = z("2026-12-06T07:00:00Z");
        let mut a = AkisDurumu::yeni(10080);
        // Saatte %6 (2 dk'da 0,002) ile 2 sa etkin.
        for i in 0..=60 {
            a.besle(&n(t0.ekle_sn(i * 120), 0.10 + i as f64 * 0.002, s, None));
        }
        let once = a.etkin_hiz().unwrap() * 3600.0;
        assert!((once - 0.06).abs() < 0.006, "{once}");
        // 10 sa örnek yok, sonra +%15 (görülmeyen kullanım).
        let r = a.besle(&n(t0.ekle_sn(60 * 120 + 36_000), 0.37, s, None));
        assert!(matches!(r.olay, AkisOlayi::Artis { .. }));
        let sonra = a.etkin_hiz().unwrap() * 3600.0;
        assert!(
            (sonra - once).abs() < 1e-9,
            "hız değişmemeli: {once} → {sonra}"
        );
        // Boşluk profile boşta + etkin kesit olarak girer.
        assert_eq!(r.kesitler.len(), 2);
        assert!(!r.kesitler[0].etkin && r.kesitler[1].etkin);
    }
}
