//! Codex rollout satırı: `turn_context.payload.model` ve `event_msg` / `token_count` olaylarındaki
//! `info.total_token_usage`.
//!
//! İstek başına kullanım, birikmiş toplamın bir önceki toplamdan farkıdır (aynı toplamla yinelenen
//! olay yeni istek değildir). Toplam geriye giderse (sayaç sıfırlandı) o olayın
//! `last_token_usage` değeri alınır. OpenAI kuralı: `input_tokens` önbellek okuma ve yazmayı,
//! `output_tokens` akıl yürütmeyi içerir; kovaya ayrık alanlar olarak yazılır. `token_usage_record`
//! satırları aynı kullanımı ikinci kez taşıdığı için okunmaz.

use std::borrow::Cow;

use serde::Deserialize;

use crate::depo::DosyaDurumu;
use crate::model::model_anahtari;
use crate::sayac::{Platform, Sayac, katman, zaman_sn};
use crate::toplayici::Toplayici;

/// Model bilgisi olmayan Codex kullanımı bu anahtarla kaydedilir (fiyatı bilinmiyor sayılır).
pub(crate) const BILINMEYEN_MODEL: &str = "codex-bilinmeyen";

#[derive(Deserialize)]
struct Satir<'a> {
    #[serde(borrow, default)]
    timestamp: Option<Cow<'a, str>>,
    #[serde(rename = "type", borrow, default)]
    tur: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    payload: Option<Yuk<'a>>,
}

#[derive(Deserialize)]
struct Yuk<'a> {
    #[serde(rename = "type", borrow, default)]
    tur: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    model: Option<Cow<'a, str>>,
    #[serde(default)]
    info: Option<Bilgi>,
}

#[derive(Deserialize)]
struct Bilgi {
    #[serde(default)]
    total_token_usage: Option<Kullanim>,
    #[serde(default)]
    last_token_usage: Option<Kullanim>,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
struct Kullanim {
    input_tokens: u64,
    cached_input_tokens: u64,
    cache_write_input_tokens: u64,
    output_tokens: u64,
    reasoning_output_tokens: u64,
}

impl Kullanim {
    fn dizi(&self) -> [u64; 5] {
        [
            self.input_tokens,
            self.cached_input_tokens,
            self.cache_write_input_tokens,
            self.output_tokens,
            self.reasoning_output_tokens,
        ]
    }
}

pub(crate) fn satir_isle(satir: &[u8], t: &mut Toplayici<'_>, d: &mut DosyaDurumu) {
    if t.bul.codex_sayac.find(satir).is_none() && t.bul.codex_baglam.find(satir).is_none() {
        return;
    }
    let Ok(s) = serde_json::from_slice::<Satir<'_>>(satir) else {
        return;
    };
    let Some(yuk) = s.payload else {
        return;
    };
    match s.tur.as_deref() {
        Some("turn_context") => {
            if let Some(m) = yuk.model.as_deref().and_then(model_anahtari)
                && d.model.as_deref() != Some(m.as_str())
            {
                d.model = Some(m);
            }
        }
        Some("event_msg") if yuk.tur.as_deref() == Some("token_count") => {
            let Some(bilgi) = yuk.info else {
                return;
            };
            let Some(toplam) = bilgi.total_token_usage else {
                return;
            };
            let yeni = toplam.dizi();
            let fark = match d.onceki {
                None => yeni,
                Some(o) if o == yeni => return,
                Some(o) if yeni.iter().zip(o).any(|(y, e)| *y < e) => {
                    bilgi.last_token_usage.map(|l| l.dizi()).unwrap_or(yeni)
                }
                Some(o) => std::array::from_fn(|i| yeni[i] - o[i]),
            };
            d.onceki = Some(yeni);
            let [giris, onbellek, yazma, cikti, akil] = fark;
            let sayac = Sayac {
                giris: giris.saturating_sub(onbellek).saturating_sub(yazma),
                cikti,
                yazma_5dk: yazma,
                yazma_1sa: 0,
                okuma: onbellek,
                akil,
                istek: 1,
                arama: 0,
            };
            if sayac.bos_mu() {
                return;
            }
            let Some(zaman) = s.timestamp.as_deref().and_then(zaman_sn) else {
                return;
            };
            if zaman < t.pencere_bas_sn {
                return;
            }
            let model = d
                .model
                .clone()
                .unwrap_or_else(|| BILINMEYEN_MODEL.to_string());
            let istem = bilgi
                .last_token_usage
                .map(|l| l.input_tokens)
                .unwrap_or(giris);
            let bayrak = if t.fiyat.uzun_esigi(&model).is_some_and(|e| istem > e) {
                katman::UZUN
            } else {
                0
            };
            t.ekle(Platform::Codex, model, zaman, bayrak, sayac);
        }
        _ => {}
    }
}
