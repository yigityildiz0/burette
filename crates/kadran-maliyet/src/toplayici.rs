//! Satır işleyicilerin ortak bağlamı: ön süzgeçler, kova birikimi, tekrar denetimi.

use std::collections::HashMap;

use memchr::memmem::Finder;

use crate::depo::{Depo, KovaAnahtari};
use crate::fiyat::Fiyatlar;
use crate::sayac::{Platform, Sayac};

/// 15 dakikalık dilim (saniye). Yerel gün sınırı her saat dilimi farkında (15 dk katları) kesin
/// hesaplansın diye kovalar günlük değil 15 dakikalıktır.
pub(crate) const CEYREK_SN: i64 = 900;

/// JSON ayrıştırmadan önce bayt düzeyinde aranan işaretler.
pub(crate) struct Bulucular {
    pub claude_kullanim: Finder<'static>,
    pub claude_asistan: Finder<'static>,
    pub codex_sayac: Finder<'static>,
    pub codex_baglam: Finder<'static>,
}

impl Bulucular {
    pub fn yeni() -> Self {
        Self {
            claude_kullanim: Finder::new(b"\"usage\""),
            claude_asistan: Finder::new(b"\"assistant\""),
            codex_sayac: Finder::new(b"\"token_count\""),
            codex_baglam: Finder::new(b"\"turn_context\""),
        }
    }
}

/// Son istek (platform başına).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SonIstek {
    pub zaman_sn: i64,
    pub token: u64,
}

pub(crate) struct Toplayici<'a> {
    pub depo: &'a Depo,
    pub fiyat: &'a Fiyatlar,
    pub bul: &'a Bulucular,
    /// Bundan eski kayıtlar sayılmaz (budama penceresi).
    pub pencere_bas_sn: i64,
    pub kovalar: &'a mut HashMap<KovaAnahtari, Sayac>,
    pub son_istek: &'a mut [Option<SonIstek>; 2],
    pub yeni_istek: u64,
    pub tekrar: u64,
    pub hata: Option<rusqlite::Error>,
}

impl Toplayici<'_> {
    /// Claude ileti anahtarını genel tekrar tablosuna yazar; görülmüşse `false`.
    pub fn ilk_kez_mi(&mut self, anahtar: i64, zaman_sn: i64) -> bool {
        match self
            .depo
            .gorulen_ekle(anahtar, zaman_sn.div_euclid(CEYREK_SN))
        {
            Ok(yeni) => {
                if !yeni {
                    self.tekrar += 1;
                }
                yeni
            }
            Err(e) => {
                self.hata.get_or_insert(e);
                false
            }
        }
    }

    pub fn ekle(&mut self, platform: Platform, model: String, zaman_sn: i64, katman: u8, s: Sayac) {
        let ceyrek = zaman_sn.div_euclid(CEYREK_SN);
        self.kovalar
            .entry((platform, model, ceyrek, katman))
            .or_default()
            .ekle(&s);
        self.yeni_istek += s.istek;
        let son = &mut self.son_istek[platform.indeks()];
        if son.is_none_or(|x| zaman_sn >= x.zaman_sn) {
            *son = Some(SonIstek {
                zaman_sn,
                token: s.token(),
            });
        }
    }
}
