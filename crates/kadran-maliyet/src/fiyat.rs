//! Fiyat tablosu (ABD doları / 1M token) ve maliyet hesabı.
//!
//! Gömülü varsayılan tablo resmî fiyat sayfalarından alınmıştır (erişim tarihi
//! [`FIYAT_ERISIM_TARIHI`]); kullanıcı kendi tablosunu [`FiyatTablosu::birlestir`] ile üstüne
//! yazabilir. Tutarlar abonelikteki gerçek fatura değil, aynı tokenların API liste fiyatıdır.
//!
//! - Anthropic: `https://platform.claude.com/docs/en/about-claude/pricing` (claude-api becerisi ile
//!   çapraz doğrulandı). Hızlı mod tüm kalemlerde ×2 (Fable 5.2, Opus 5.5, Opus 5; Opus 4.8 araştırma
//!   önizlemesi ×2, 2026-11-30'da kaldırıldı). `inference_geo: "us"` Claude 4.6 ve sonrasında ×1,1.
//!   Haiku 5.5 istemi 100.000 token'ı aşınca yüksek katman. Web araması 1.000 aramada 10 $.
//! - OpenAI: `https://developers.openai.com/api/docs/pricing`, Standard katman. "30m write" önbellek
//!   yazma 5 dk alanına, "12h write" 1 sa alanına yazıldı; 272K giriş token'ı aşan istek uzun bağlam
//!   katmanıdır. Tabloda olmayan Codex adları (`gpt-5.5-codex`) son ek budanarak temel modele eşlenir.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model::aday_anahtarlar;
use crate::sayac::{Sayac, katman};

/// Varsayılan fiyatların resmî sayfalardan alındığı gün.
pub const FIYAT_ERISIM_TARIHI: &str = "2026-12-02";
/// Anthropic fiyat sayfası.
pub const ANTHROPIC_FIYAT_KAYNAGI: &str =
    "https://platform.claude.com/docs/en/about-claude/pricing";
/// OpenAI fiyat sayfası.
pub const OPENAI_FIYAT_KAYNAGI: &str = "https://developers.openai.com/api/docs/pricing";

/// Bir fiyat katmanı ($ / 1M token). Önbellek alanı yoksa: yazma = giriş fiyatı (ayrı ücret
/// yok), 1 sa yazma = 5 dk yazma, okuma = giriş fiyatı (indirim yok).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KatmanFiyati {
    pub giris: f64,
    pub cikti: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onbellek_yazma_5dk: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onbellek_yazma_1sa: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onbellek_okuma: Option<f64>,
}

impl KatmanFiyati {
    fn usd(&self, s: &Sayac) -> f64 {
        let y5 = self.onbellek_yazma_5dk.unwrap_or(self.giris);
        let y1 = self.onbellek_yazma_1sa.unwrap_or(y5);
        let ok = self.onbellek_okuma.unwrap_or(self.giris);
        (s.giris as f64 * self.giris
            + s.cikti as f64 * self.cikti
            + s.yazma_5dk as f64 * y5
            + s.yazma_1sa as f64 * y1
            + s.okuma as f64 * ok)
            / 1_000_000.0
    }
}

/// İstem uzunluğuna bağlı yüksek fiyat katmanı.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UzunBaglam {
    /// İstemin (tüm giriş + önbellek tokenları) bu sayıyı **aşması** durumunda geçerli.
    pub esik_token: u64,
    pub fiyat: KatmanFiyati,
}

/// Bir modelin fiyatı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelFiyati {
    /// Model anahtarı ([`crate::model_anahtari`] biçiminde, ör. `claude-opus-5-5`).
    pub kimlik: String,
    /// Aynı fiyatın geçerli olduğu diğer anahtarlar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takma_adlar: Vec<String>,
    /// Arayüzde gösterilecek kısa ad (ör. "Opus 5.5").
    pub gorunen: String,
    pub fiyat: KatmanFiyati,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uzun_baglam: Option<UzunBaglam>,
    /// Hızlı mod çarpanı (tüm kalemlere). Yoksa hızlı mod istekleri "fiyatı bilinmiyor" sayılır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hizli_carpan: Option<f64>,
    /// `inference_geo: "us"` çarpanı (yoksa 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abd_carpani: Option<f64>,
    /// Sunucu tarafı web araması başına $.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arama_basina_usd: Option<f64>,
}

/// Fiyat tablosu. JSON/TOML'dan okunabilir; alan adları Türkçe snake_case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FiyatTablosu {
    /// Fiyatların kaynaktan alındığı gün (YYYY-MM-DD).
    pub erisim_tarihi: String,
    #[serde(default)]
    pub kaynaklar: Vec<String>,
    #[serde(default)]
    pub modeller: Vec<ModelFiyati>,
}

impl Default for FiyatTablosu {
    fn default() -> Self {
        Self::varsayilan()
    }
}

const fn k(g: f64, c: f64, y5: f64, y1: f64, o: f64) -> KatmanFiyati {
    KatmanFiyati {
        giris: g,
        cikti: c,
        onbellek_yazma_5dk: Some(y5),
        onbellek_yazma_1sa: Some(y1),
        onbellek_okuma: Some(o),
    }
}

/// Önbellek yazma ücreti olmayan (yalnız okuma indirimi olan) OpenAI katmanı.
const fn ko(g: f64, c: f64, o: f64) -> KatmanFiyati {
    KatmanFiyati {
        giris: g,
        cikti: c,
        onbellek_yazma_5dk: None,
        onbellek_yazma_1sa: None,
        onbellek_okuma: Some(o),
    }
}

fn model(kimlik: &str, gorunen: &str, fiyat: KatmanFiyati) -> ModelFiyati {
    ModelFiyati {
        kimlik: kimlik.to_string(),
        takma_adlar: Vec::new(),
        gorunen: gorunen.to_string(),
        fiyat,
        uzun_baglam: None,
        hizli_carpan: None,
        abd_carpani: None,
        arama_basina_usd: None,
    }
}

/// Claude modeli: web araması 0,01 $; `abd` Claude 4.6 ve sonrası için ×1,1.
fn claude(kimlik: &str, gorunen: &str, fiyat: KatmanFiyati, abd: bool) -> ModelFiyati {
    ModelFiyati {
        abd_carpani: abd.then_some(1.1),
        arama_basina_usd: Some(0.01),
        ..model(kimlik, gorunen, fiyat)
    }
}

fn hizli(mut m: ModelFiyati, carpan: f64) -> ModelFiyati {
    m.hizli_carpan = Some(carpan);
    m
}

fn uzun(mut m: ModelFiyati, esik_token: u64, fiyat: KatmanFiyati) -> ModelFiyati {
    m.uzun_baglam = Some(UzunBaglam { esik_token, fiyat });
    m
}

/// OpenAI uzun bağlam eşiği (giriş token'ı).
const OPENAI_UZUN_ESIK: u64 = 272_000;

impl FiyatTablosu {
    /// Gömülü varsayılan tablo.
    pub fn varsayilan() -> Self {
        let mut m = vec![
            // ---- Anthropic (2026-12-02)
            hizli(
                claude(
                    "claude-fable-5-2",
                    "Fable 5.2",
                    k(8.0, 40.0, 10.0, 16.0, 0.20),
                    true,
                ),
                2.0,
            ),
            hizli(
                claude(
                    "claude-mythos-5-2",
                    "Mythos 5.2",
                    k(8.0, 40.0, 10.0, 16.0, 0.20),
                    true,
                ),
                2.0,
            ),
            claude(
                "claude-fable-5-1",
                "Fable 5.1",
                k(10.0, 50.0, 12.5, 20.0, 0.25),
                true,
            ),
            claude(
                "claude-mythos-5-1",
                "Mythos 5.1",
                k(10.0, 50.0, 12.5, 20.0, 0.25),
                true,
            ),
            claude(
                "claude-fable-5",
                "Fable 5",
                k(10.0, 50.0, 12.5, 20.0, 1.0),
                true,
            ),
            claude(
                "claude-mythos-5",
                "Mythos 5",
                k(10.0, 50.0, 12.5, 20.0, 1.0),
                true,
            ),
            hizli(
                claude(
                    "claude-opus-5-5",
                    "Opus 5.5",
                    k(4.0, 20.0, 5.0, 8.0, 0.20),
                    true,
                ),
                2.0,
            ),
            hizli(
                claude(
                    "claude-opus-5",
                    "Opus 5",
                    k(5.0, 25.0, 6.25, 10.0, 0.50),
                    true,
                ),
                2.0,
            ),
            hizli(
                claude(
                    "claude-opus-4-8",
                    "Opus 4.8",
                    k(5.0, 25.0, 6.25, 10.0, 0.50),
                    true,
                ),
                2.0,
            ),
            claude(
                "claude-opus-4-7",
                "Opus 4.7",
                k(5.0, 25.0, 6.25, 10.0, 0.50),
                true,
            ),
            claude(
                "claude-opus-4-6",
                "Opus 4.6",
                k(5.0, 25.0, 6.25, 10.0, 0.50),
                true,
            ),
            claude(
                "claude-opus-4-5",
                "Opus 4.5",
                k(5.0, 25.0, 6.25, 10.0, 0.50),
                false,
            ),
            claude(
                "claude-opus-4-1",
                "Opus 4.1",
                k(15.0, 75.0, 18.75, 30.0, 1.50),
                false,
            ),
            claude(
                "claude-opus-4",
                "Opus 4",
                k(15.0, 75.0, 18.75, 30.0, 1.50),
                false,
            ),
            claude(
                "claude-sonnet-5-5",
                "Sonnet 5.5",
                k(2.0, 10.0, 2.5, 4.0, 0.10),
                true,
            ),
            claude(
                "claude-sonnet-5",
                "Sonnet 5",
                k(2.0, 10.0, 2.5, 4.0, 0.20),
                true,
            ),
            claude(
                "claude-sonnet-4-6",
                "Sonnet 4.6",
                k(3.0, 15.0, 3.75, 6.0, 0.30),
                true,
            ),
            claude(
                "claude-sonnet-4-5",
                "Sonnet 4.5",
                k(3.0, 15.0, 3.75, 6.0, 0.30),
                false,
            ),
            claude(
                "claude-sonnet-4",
                "Sonnet 4",
                k(3.0, 15.0, 3.75, 6.0, 0.30),
                false,
            ),
            uzun(
                claude(
                    "claude-haiku-5-5",
                    "Haiku 5.5",
                    k(0.10, 0.50, 0.125, 0.20, 0.01),
                    true,
                ),
                100_000,
                k(0.50, 2.50, 0.625, 1.0, 0.05),
            ),
            claude(
                "claude-haiku-4-5",
                "Haiku 4.5",
                k(1.0, 5.0, 1.25, 2.0, 0.10),
                false,
            ),
            // ---- OpenAI, Standard (2026-12-02)
            uzun(
                model(
                    "gpt-6.2-astra",
                    "GPT-6.2 Astra",
                    k(8.0, 40.0, 10.0, 20.0, 0.40),
                ),
                OPENAI_UZUN_ESIK,
                k(16.0, 60.0, 20.0, 40.0, 0.80),
            ),
            uzun(
                model("gpt-6.2-sol", "GPT-6.2 Sol", k(2.0, 10.0, 2.5, 5.0, 0.10)),
                OPENAI_UZUN_ESIK,
                k(4.0, 15.0, 5.0, 10.0, 0.20),
            ),
            uzun(
                model("gpt-6-astra", "GPT-6 Astra", k(10.0, 50.0, 12.5, 25.0, 1.0)),
                OPENAI_UZUN_ESIK,
                k(20.0, 75.0, 25.0, 50.0, 2.0),
            ),
            uzun(
                model("gpt-6.1-sol", "GPT-6.1 Sol", k(2.0, 10.0, 2.5, 5.0, 0.10)),
                OPENAI_UZUN_ESIK,
                k(4.0, 15.0, 5.0, 10.0, 0.20),
            ),
            uzun(
                model(
                    "gpt-6.1-terra",
                    "GPT-6.1 Terra",
                    k(1.0, 5.0, 1.25, 2.5, 0.05),
                ),
                OPENAI_UZUN_ESIK,
                k(2.0, 7.5, 2.5, 5.0, 0.10),
            ),
            uzun(
                model("gpt-6-luna", "GPT-6 Luna", k(0.10, 0.50, 0.125, 0.25, 0.01)),
                OPENAI_UZUN_ESIK,
                k(0.20, 0.75, 0.25, 0.50, 0.02),
            ),
            uzun(
                model("gpt-6-sol", "GPT-6 Sol", k(2.0, 10.0, 2.5, 5.0, 0.20)),
                OPENAI_UZUN_ESIK,
                k(4.0, 15.0, 5.0, 10.0, 0.40),
            ),
            uzun(
                model("gpt-5.6-sol", "GPT-5.6 Sol", k(5.0, 30.0, 6.25, 12.5, 0.50)),
                OPENAI_UZUN_ESIK,
                k(10.0, 45.0, 12.5, 25.0, 1.0),
            ),
            uzun(
                model(
                    "gpt-5.6-terra",
                    "GPT-5.6 Terra",
                    k(2.0, 12.0, 2.5, 5.0, 0.20),
                ),
                OPENAI_UZUN_ESIK,
                k(4.0, 18.0, 5.0, 10.0, 0.40),
            ),
            uzun(
                model(
                    "gpt-5.6-luna",
                    "GPT-5.6 Luna",
                    k(0.20, 1.20, 0.25, 0.50, 0.02),
                ),
                OPENAI_UZUN_ESIK,
                k(0.40, 1.80, 0.50, 1.0, 0.04),
            ),
            uzun(
                model("gpt-5.5", "GPT-5.5", ko(5.0, 30.0, 0.50)),
                OPENAI_UZUN_ESIK,
                ko(10.0, 45.0, 1.0),
            ),
            uzun(
                model("gpt-5.4", "GPT-5.4", ko(2.5, 15.0, 0.25)),
                OPENAI_UZUN_ESIK,
                ko(5.0, 22.5, 0.50),
            ),
            model("gpt-5.4-mini", "GPT-5.4 mini", ko(0.75, 4.5, 0.075)),
            model("gpt-5.4-nano", "GPT-5.4 nano", ko(0.20, 1.25, 0.02)),
            model("gpt-5.3-codex", "GPT-5.3 Codex", ko(1.75, 14.0, 0.175)),
            model("gpt-5.2", "GPT-5.2", ko(1.75, 14.0, 0.175)),
            model("gpt-5.1", "GPT-5.1", ko(1.25, 10.0, 0.125)),
            model("gpt-5", "GPT-5", ko(1.25, 10.0, 0.125)),
            model("gpt-5-mini", "GPT-5 mini", ko(0.25, 2.0, 0.025)),
            model("gpt-5-nano", "GPT-5 nano", ko(0.05, 0.40, 0.005)),
        ];
        m.shrink_to_fit();
        Self {
            erisim_tarihi: FIYAT_ERISIM_TARIHI.to_string(),
            kaynaklar: vec![
                ANTHROPIC_FIYAT_KAYNAGI.to_string(),
                OPENAI_FIYAT_KAYNAGI.to_string(),
            ],
            modeller: m,
        }
    }

    /// JSON metninden tablo okur (kullanıcı geçersiz kılma dosyası için).
    pub fn json_den(metin: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(metin)
    }

    /// `ust` tablodaki her model aynı kimlikli modelin yerine geçer, yenileri eklenir. Erişim
    /// tarihi ve kaynaklar `ust`ünkülerle birleşir.
    pub fn birlestir(&mut self, ust: FiyatTablosu) {
        for yeni in ust.modeller {
            match self.modeller.iter_mut().find(|m| m.kimlik == yeni.kimlik) {
                Some(eski) => *eski = yeni,
                None => self.modeller.push(yeni),
            }
        }
        for k in ust.kaynaklar {
            if !self.kaynaklar.contains(&k) {
                self.kaynaklar.push(k);
            }
        }
        if !ust.erisim_tarihi.is_empty() && ust.erisim_tarihi != self.erisim_tarihi {
            self.erisim_tarihi =
                format!("{} (+ kullanıcı {})", self.erisim_tarihi, ust.erisim_tarihi);
        }
    }

    /// Ham ya da anahtar biçimindeki model adının fiyatını bulur (son ek budamalı).
    pub fn bul(&self, model_adi: &str) -> Option<&ModelFiyati> {
        let anahtar = crate::model::model_anahtari(model_adi)?;
        aday_anahtarlar(&anahtar).iter().find_map(|a| {
            self.modeller.iter().find(|m| {
                std::iter::once(&m.kimlik)
                    .chain(m.takma_adlar.iter())
                    .any(|ad| crate::model::model_anahtari(ad).as_deref() == Some(a.as_str()))
            })
        })
    }
}

/// Dizinli fiyat tablosu (her satırda doğrusal arama yapılmasın).
#[derive(Debug, Clone)]
pub(crate) struct Fiyatlar {
    tablo: FiyatTablosu,
    indeks: HashMap<String, usize>,
}

impl Fiyatlar {
    pub fn yeni(tablo: FiyatTablosu) -> Self {
        let mut indeks = HashMap::new();
        for (i, m) in tablo.modeller.iter().enumerate() {
            for ad in std::iter::once(&m.kimlik).chain(m.takma_adlar.iter()) {
                if let Some(a) = crate::model::model_anahtari(ad) {
                    indeks.insert(a, i);
                }
            }
        }
        Self { tablo, indeks }
    }

    pub fn tablo(&self) -> &FiyatTablosu {
        &self.tablo
    }

    pub fn bul(&self, anahtar: &str) -> Option<&ModelFiyati> {
        if let Some(i) = self.indeks.get(anahtar) {
            return self.tablo.modeller.get(*i);
        }
        aday_anahtarlar(anahtar)
            .iter()
            .find_map(|a| self.indeks.get(a.as_str()))
            .and_then(|i| self.tablo.modeller.get(*i))
    }

    /// Modelin uzun bağlam eşiği (varsa).
    pub fn uzun_esigi(&self, anahtar: &str) -> Option<u64> {
        self.bul(anahtar)
            .and_then(|m| m.uzun_baglam.as_ref())
            .map(|u| u.esik_token)
    }

    /// Görünen ad: tabloda varsa onun, yoksa anahtarın kendisi.
    pub fn gorunen(&self, anahtar: &str) -> String {
        self.bul(anahtar)
            .map(|m| m.gorunen.clone())
            .unwrap_or_else(|| anahtar.to_string())
    }

    /// Kovanın $ karşılığı; fiyat bilinmiyorsa `None`.
    pub fn usd(&self, anahtar: &str, katman_bayragi: u8, s: &Sayac) -> Option<f64> {
        let m = self.bul(anahtar)?;
        let fiyat = if katman_bayragi & katman::UZUN != 0 {
            m.uzun_baglam.as_ref().map(|u| &u.fiyat).unwrap_or(&m.fiyat)
        } else {
            &m.fiyat
        };
        let mut usd = fiyat.usd(s);
        if katman_bayragi & katman::HIZLI != 0 {
            usd *= m.hizli_carpan?;
        }
        if katman_bayragi & katman::ABD != 0 {
            usd *= m.abd_carpani.unwrap_or(1.0);
        }
        usd += s.arama as f64 * m.arama_basina_usd.unwrap_or(0.0);
        Some(usd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(giris: u64, cikti: u64, y5: u64, y1: u64, okuma: u64) -> Sayac {
        Sayac {
            giris,
            cikti,
            yazma_5dk: y5,
            yazma_1sa: y1,
            okuma,
            ..Sayac::default()
        }
    }

    fn yakin(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn opus_5_5_kalemleri_dogru_fiyatlanir() {
        let f = Fiyatlar::yeni(FiyatTablosu::varsayilan());
        // 1M giriş 4 $, 1M çıktı 20 $, 1M 5dk yazma 5 $, 1M 1sa yazma 8 $, 1M okuma 0,20 $.
        let sayac = s(1_000_000, 1_000_000, 1_000_000, 1_000_000, 1_000_000);
        assert!(yakin(f.usd("claude-opus-5-5", 0, &sayac).unwrap(), 37.2));
        // Hızlı mod ×2, ABD ×1,1 üst üste.
        assert!(yakin(
            f.usd("claude-opus-5-5", katman::HIZLI | katman::ABD, &sayac)
                .unwrap(),
            37.2 * 2.0 * 1.1
        ));
        // Web araması 0,01 $.
        let arama = Sayac {
            arama: 3,
            ..Sayac::default()
        };
        assert!(yakin(f.usd("claude-opus-5-5", 0, &arama).unwrap(), 0.03));
    }

    #[test]
    fn haiku_5_5_uzun_istem_yuksek_katman() {
        let f = Fiyatlar::yeni(FiyatTablosu::varsayilan());
        assert_eq!(f.uzun_esigi("claude-haiku-5-5"), Some(100_000));
        let sayac = s(1_000_000, 0, 0, 0, 0);
        assert!(yakin(f.usd("claude-haiku-5-5", 0, &sayac).unwrap(), 0.10));
        assert!(yakin(
            f.usd("claude-haiku-5-5", katman::UZUN, &sayac).unwrap(),
            0.50
        ));
    }

    #[test]
    fn hizli_carpani_olmayan_modelde_hizli_bilinmiyor() {
        let f = Fiyatlar::yeni(FiyatTablosu::varsayilan());
        assert!(
            f.usd("claude-sonnet-5-5", katman::HIZLI, &s(1, 0, 0, 0, 0))
                .is_none()
        );
    }

    #[test]
    fn openai_onbellek_yazma_ucreti_yoksa_giris_fiyati() {
        let f = Fiyatlar::yeni(FiyatTablosu::varsayilan());
        let sayac = s(0, 0, 1_000_000, 0, 1_000_000);
        // gpt-5.5: yazma = giriş 5 $, okuma 0,50 $.
        assert!(yakin(f.usd("gpt-5.5", 0, &sayac).unwrap(), 5.5));
        // Codex son eki temel modele düşer; bilinmeyen model bilinmiyor kalır.
        assert!(yakin(f.usd("gpt-5.5-codex", 0, &sayac).unwrap(), 5.5));
        assert!(f.usd("gpt-9-hayal", 0, &sayac).is_none());
        assert_eq!(f.gorunen("gpt-6.2-sol"), "GPT-6.2 Sol");
        assert_eq!(f.gorunen("gpt-9-hayal"), "gpt-9-hayal");
    }

    #[test]
    fn kullanici_tablosu_ustune_yazar_ve_ekler() {
        let mut t = FiyatTablosu::varsayilan();
        let ust = FiyatTablosu::json_den(
            r#"{"erisim_tarihi":"2026-12-10","modeller":[
                {"kimlik":"claude-opus-5-5","gorunen":"Opus 5.5","fiyat":{"giris":1,"cikti":2}},
                {"kimlik":"yerel-model","takma_adlar":["yerel"],"gorunen":"Yerel","fiyat":{"giris":0,"cikti":0}}
            ]}"#,
        )
        .unwrap();
        let once = t.modeller.len();
        t.birlestir(ust);
        assert_eq!(t.modeller.len(), once + 1);
        assert!(t.erisim_tarihi.contains("2026-12-10"));
        let f = Fiyatlar::yeni(t.clone());
        // Önbellek alanı verilmedi: yazma/okuma giriş fiyatından.
        assert!(yakin(
            f.usd(
                "claude-opus-5-5",
                0,
                &s(1_000_000, 1_000_000, 0, 0, 1_000_000)
            )
            .unwrap(),
            1.0 + 2.0 + 1.0
        ));
        assert_eq!(f.gorunen("yerel"), "Yerel");
        assert_eq!(
            t.bul("claude-opus-5-5-20261101").unwrap().gorunen,
            "Opus 5.5"
        );
    }

    #[test]
    fn varsayilan_tablo_json_gidis_donus() {
        let t = FiyatTablosu::varsayilan();
        let metin = serde_json::to_string(&t).unwrap();
        assert!(metin.contains("\"onbellek_yazma_5dk\""));
        assert_eq!(FiyatTablosu::json_den(&metin).unwrap(), t);
        // Her kimlik kendi anahtar biçiminde ve benzersiz.
        let mut gorulen = std::collections::HashSet::new();
        for m in &t.modeller {
            assert_eq!(
                crate::model::model_anahtari(&m.kimlik).as_deref(),
                Some(m.kimlik.as_str())
            );
            assert!(
                gorulen.insert(m.kimlik.clone()),
                "çift kimlik: {}",
                m.kimlik
            );
        }
    }
}
