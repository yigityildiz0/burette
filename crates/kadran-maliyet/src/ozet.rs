//! Kovalardan yerel güne göre özet (`maliyet.json` gövdesi).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::depo::KovaAnahtari;
use crate::fiyat::Fiyatlar;
use crate::sayac::{Platform, Sayac};
use crate::toplayici::{CEYREK_SN, SonIstek};

/// `maliyet.json` şema sürümü.
pub const MALIYET_SEMA_SURUMU: u32 = 1;
/// Grafikteki gün sayısı (bugün dahil).
pub const GRAFIK_GUN: usize = 31;
/// `gun30_*` alanlarının kapsadığı gün sayısı (bugün dahil).
pub const DONEM_GUN: usize = 30;
const GUN_SN: i64 = 86_400;

/// API-eşdeğeri notu (arayüzde gösterilebilir).
pub const API_DEGERI_NOTU: &str = "Tutarlar yerel günlüklerdeki tokenların API liste fiyatıyla \
     karşılığıdır; abonelikte ödenen gerçek ücret değildir.";

/// Tüm platformların özeti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaliyetOzeti {
    pub sema: u32,
    /// Özetin üretildiği an (RFC 3339, UTC).
    pub olusturma: String,
    /// "Bugün" hesabında kullanılan yerel saat farkı (dakika).
    pub yerel_saat_farki_dk: i32,
    pub fiyat_erisim_tarihi: String,
    pub api_degeri_notu: String,
    /// Anahtar: `claude`, `codex`.
    pub platformlar: BTreeMap<String, PlatformOzeti>,
}

/// Tek platformun özeti. `gun30_*` ve `token_30` son [`DONEM_GUN`] yerel günü (bugün dahil),
/// `gunluk` son [`GRAFIK_GUN`] günü eskiden yeniye kapsar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlatformOzeti {
    /// Günlük kökü bulundu mu (araç bu makinede hiç çalışmamışsa `false`).
    pub kaynak_bulundu: bool,
    /// İlk dizinleme bitti mi (bitmediyse sayılar eksik olabilir).
    pub ilk_dizinleme_tamam: bool,
    pub bugun_usd: f64,
    pub gun30_usd: f64,
    pub token_bugun: u64,
    pub token_30: u64,
    pub istek_bugun: u64,
    pub istek_30: u64,
    /// En son isteğin toplam tokenı ve zamanı.
    pub son_istek_token: Option<u64>,
    pub son_istek_zamani: Option<String>,
    pub gunluk: Vec<GunlukOzet>,
    /// Son 30 günde modeller; $'a (yoksa tokena) göre azalan.
    pub model_paylari: Vec<ModelPayi>,
    /// `model_paylari`nın ilkinin görünen adı.
    pub en_cok_model: Option<String>,
    pub token_dokumu_30: TokenDokumu,
    /// Son 30 günde fiyatı bilinmeyen (modeli tabloda olmayan) token; $ toplamlarına girmez.
    pub fiyati_bilinmeyen_token: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GunlukOzet {
    /// Yerel tarih (YYYY-MM-DD).
    pub tarih: String,
    pub usd: f64,
    pub token: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelPayi {
    /// Model anahtarı (ör. `claude-opus-5-5`).
    pub model: String,
    /// Görünen ad (ör. "Opus 5.5").
    pub gorunen: String,
    pub token: u64,
    /// Fiyatı bilinmiyorsa `None`.
    pub usd: Option<f64>,
    /// 0..1: $ payı (hiç fiyatlı kullanım yoksa token payı).
    pub pay: f64,
}

/// Token kırılımı. `akil_yurutme` `cikti`nın içindedir, toplama ayrıca girmez.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenDokumu {
    pub giris: u64,
    pub cikti: u64,
    pub onbellek_yazma: u64,
    pub onbellek_okuma: u64,
    pub akil_yurutme: u64,
}

fn yuvarla(usd: f64) -> f64 {
    (usd * 10_000.0).round() / 10_000.0
}

fn tarih_metni(gun: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(gun * GUN_SN)
        .map(|z| {
            let t = z.date();
            format!("{:04}-{:02}-{:02}", t.year(), u8::from(t.month()), t.day())
        })
        .unwrap_or_default()
}

fn rfc3339(sn: i64) -> Option<String> {
    time::OffsetDateTime::from_unix_timestamp(sn)
        .ok()?
        .format(&time::format_description::well_known::Rfc3339)
        .ok()
}

/// İlk gösterilen günün ilk çeyreği (kovaları okurken alt sınır).
pub(crate) fn alt_sinir_ceyrek(simdi_sn: i64, fark_sn: i64) -> i64 {
    let bugun = (simdi_sn + fark_sn).div_euclid(GUN_SN);
    let ilk_gun = bugun - (GRAFIK_GUN as i64 - 1);
    (ilk_gun * GUN_SN - fark_sn).div_euclid(CEYREK_SN)
}

pub(crate) struct PlatformGirdisi {
    pub kaynak_bulundu: bool,
    pub ilk_dizinleme_tamam: bool,
    pub son_istek: Option<SonIstek>,
}

#[derive(Default)]
struct ModelBirikimi {
    token: u64,
    usd: f64,
    bilinmeyen: bool,
}

pub(crate) fn hesapla(
    kovalar: &[(KovaAnahtari, Sayac)],
    fiyat: &Fiyatlar,
    simdi: time::OffsetDateTime,
    yerel: time::UtcOffset,
    girdiler: [PlatformGirdisi; 2],
) -> MaliyetOzeti {
    let fark_sn = i64::from(yerel.whole_seconds());
    let simdi_sn = simdi.unix_timestamp();
    let bugun = (simdi_sn + fark_sn).div_euclid(GUN_SN);
    let ilk_gun = bugun - (GRAFIK_GUN as i64 - 1);
    let donem_ilk = bugun - (DONEM_GUN as i64 - 1);

    let mut platformlar = BTreeMap::new();
    for (p, girdi) in Platform::HEPSI.into_iter().zip(girdiler) {
        let mut gunluk: Vec<GunlukOzet> = (0..GRAFIK_GUN as i64)
            .map(|i| GunlukOzet {
                tarih: tarih_metni(ilk_gun + i),
                usd: 0.0,
                token: 0,
            })
            .collect();
        let mut ozet = PlatformOzeti {
            kaynak_bulundu: girdi.kaynak_bulundu,
            ilk_dizinleme_tamam: girdi.ilk_dizinleme_tamam,
            bugun_usd: 0.0,
            gun30_usd: 0.0,
            token_bugun: 0,
            token_30: 0,
            istek_bugun: 0,
            istek_30: 0,
            son_istek_token: girdi.son_istek.map(|s| s.token),
            son_istek_zamani: girdi.son_istek.and_then(|s| rfc3339(s.zaman_sn)),
            gunluk: Vec::new(),
            model_paylari: Vec::new(),
            en_cok_model: None,
            token_dokumu_30: TokenDokumu::default(),
            fiyati_bilinmeyen_token: 0,
        };
        let mut modeller: HashMap<&str, ModelBirikimi> = HashMap::new();
        for ((kp, model, ceyrek, katman), s) in kovalar {
            if *kp != p {
                continue;
            }
            let gun = (ceyrek * CEYREK_SN + fark_sn).div_euclid(GUN_SN);
            if gun < ilk_gun || gun > bugun {
                continue;
            }
            let usd = fiyat.usd(model, *katman, s);
            let token = s.token();
            let g = &mut gunluk[(gun - ilk_gun) as usize];
            g.token += token;
            g.usd += usd.unwrap_or(0.0);
            if gun == bugun {
                ozet.bugun_usd += usd.unwrap_or(0.0);
                ozet.token_bugun += token;
                ozet.istek_bugun += s.istek;
            }
            if gun < donem_ilk {
                continue;
            }
            ozet.gun30_usd += usd.unwrap_or(0.0);
            ozet.token_30 += token;
            ozet.istek_30 += s.istek;
            let d = &mut ozet.token_dokumu_30;
            d.giris += s.giris;
            d.cikti += s.cikti;
            d.onbellek_yazma += s.yazma_5dk + s.yazma_1sa;
            d.onbellek_okuma += s.okuma;
            d.akil_yurutme += s.akil;
            let m = modeller.entry(model.as_str()).or_default();
            m.token += token;
            match usd {
                Some(u) => m.usd += u,
                None => {
                    m.bilinmeyen = true;
                    ozet.fiyati_bilinmeyen_token += token;
                }
            }
        }
        let toplam_usd: f64 = modeller.values().map(|m| m.usd).sum();
        let toplam_token: u64 = modeller.values().map(|m| m.token).sum();
        let mut paylar: Vec<ModelPayi> = modeller
            .into_iter()
            .map(|(model, m)| {
                // Modelin bir kısmı fiyatlıysa (ör. hızlı mod fiyatsız) bilinen kısım gösterilir.
                let usd = (!m.bilinmeyen || m.usd > 0.0).then_some(yuvarla(m.usd));
                let pay = if toplam_usd > 0.0 {
                    m.usd / toplam_usd
                } else if toplam_token > 0 {
                    m.token as f64 / toplam_token as f64
                } else {
                    0.0
                };
                ModelPayi {
                    model: model.to_string(),
                    gorunen: fiyat.gorunen(model),
                    token: m.token,
                    usd,
                    pay: (pay * 10_000.0).round() / 10_000.0,
                }
            })
            .collect();
        paylar.sort_by(|a, b| {
            b.usd
                .unwrap_or(0.0)
                .total_cmp(&a.usd.unwrap_or(0.0))
                .then(b.token.cmp(&a.token))
                .then(a.model.cmp(&b.model))
        });
        ozet.en_cok_model = paylar.first().map(|m| m.gorunen.clone());
        ozet.model_paylari = paylar;
        for g in &mut gunluk {
            g.usd = yuvarla(g.usd);
        }
        ozet.gunluk = gunluk;
        ozet.bugun_usd = yuvarla(ozet.bugun_usd);
        ozet.gun30_usd = yuvarla(ozet.gun30_usd);
        platformlar.insert(p.ad().to_string(), ozet);
    }
    MaliyetOzeti {
        sema: MALIYET_SEMA_SURUMU,
        olusturma: rfc3339(simdi_sn).unwrap_or_default(),
        yerel_saat_farki_dk: yerel.whole_seconds() / 60,
        fiyat_erisim_tarihi: fiyat.tablo().erisim_tarihi.clone(),
        api_degeri_notu: API_DEGERI_NOTU.to_string(),
        platformlar,
    }
}
