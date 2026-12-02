//! Claude Code döküm satırı: `type == "assistant"` satırlarındaki `message.model`,
//! `message.usage` ve `timestamp`.
//!
//! Aynı API yanıtı (içerik bloğu başına) birden çok satıra yazılır; ayrıca devam ettirilen ya da
//! çatallanan oturum eski iletileri yeni dosyaya kopyalar. İkisi de `message.id` + `requestId`
//! anahtarıyla elenir: art arda tekrar dosya durumundaki son anahtarla (veritabanına gitmeden),
//! dosyalar arası tekrar kalıcı tekrar tablosuyla.
//!
//! Yalnız sayılar, model adı, kimlik karması ve zaman okunur; `content` alanı bildirilmediği için
//! ayrıştırılmaz (serde atlar), saklanmaz.

use std::borrow::Cow;

use serde::Deserialize;

use crate::depo::DosyaDurumu;
use crate::model::model_anahtari;
use crate::sayac::{Platform, Sayac, karma, katman, zaman_sn};
use crate::toplayici::Toplayici;

#[derive(Deserialize)]
struct Satir<'a> {
    #[serde(rename = "type", borrow, default)]
    tur: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    timestamp: Option<Cow<'a, str>>,
    #[serde(rename = "requestId", borrow, default)]
    istek: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    message: Option<Mesaj<'a>>,
}

#[derive(Deserialize)]
struct Mesaj<'a> {
    #[serde(borrow, default)]
    id: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    model: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    usage: Option<Kullanim<'a>>,
}

#[derive(Deserialize)]
struct Kullanim<'a> {
    #[serde(default)]
    input_tokens: Option<u64>,
    #[serde(default)]
    output_tokens: Option<u64>,
    #[serde(default)]
    cache_creation_input_tokens: Option<u64>,
    #[serde(default)]
    cache_read_input_tokens: Option<u64>,
    #[serde(default)]
    cache_creation: Option<OnbellekYazma>,
    #[serde(default)]
    server_tool_use: Option<SunucuAraci>,
    #[serde(default)]
    output_tokens_details: Option<CiktiAyrintisi>,
    #[serde(borrow, default)]
    speed: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    inference_geo: Option<Cow<'a, str>>,
}

#[derive(Deserialize)]
struct OnbellekYazma {
    #[serde(default)]
    ephemeral_5m_input_tokens: Option<u64>,
    #[serde(default)]
    ephemeral_1h_input_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct SunucuAraci {
    #[serde(default)]
    web_search_requests: Option<u64>,
}

#[derive(Deserialize)]
struct CiktiAyrintisi {
    #[serde(default)]
    thinking_tokens: Option<u64>,
}

pub(crate) fn satir_isle(satir: &[u8], t: &mut Toplayici<'_>, d: &mut DosyaDurumu) {
    if t.bul.claude_kullanim.find(satir).is_none() || t.bul.claude_asistan.find(satir).is_none() {
        return;
    }
    let Ok(s) = serde_json::from_slice::<Satir<'_>>(satir) else {
        return;
    };
    if s.tur.as_deref() != Some("assistant") {
        return;
    }
    let Some(m) = s.message else {
        return;
    };
    let Some(u) = m.usage else {
        return;
    };
    let Some(model) = m.model.as_deref().and_then(model_anahtari) else {
        return;
    };
    let Some(zaman) = s.timestamp.as_deref().and_then(zaman_sn) else {
        return;
    };
    if zaman < t.pencere_bas_sn {
        return;
    }
    if let Some(id) = m.id.as_deref() {
        let anahtar = karma(&[id.as_bytes(), s.istek.as_deref().unwrap_or("").as_bytes()]) as i64;
        if d.son_anahtar == Some(anahtar) {
            t.tekrar += 1;
            return;
        }
        d.son_anahtar = Some(anahtar);
        if !t.ilk_kez_mi(anahtar, zaman) {
            return;
        }
    }

    let giris = u.input_tokens.unwrap_or(0);
    let okuma = u.cache_read_input_tokens.unwrap_or(0);
    let yazma_toplam = u.cache_creation_input_tokens.unwrap_or(0);
    let (yazma_5dk, yazma_1sa) = match &u.cache_creation {
        Some(c) => {
            let y5 = c.ephemeral_5m_input_tokens.unwrap_or(0);
            let y1 = c.ephemeral_1h_input_tokens.unwrap_or(0);
            // Kırılımı olmayan (eski) kısım 5 dk sayılır.
            (y5 + yazma_toplam.saturating_sub(y5 + y1), y1)
        }
        None => (yazma_toplam, 0),
    };
    let sayac = Sayac {
        giris,
        cikti: u.output_tokens.unwrap_or(0),
        yazma_5dk,
        yazma_1sa,
        okuma,
        akil: u
            .output_tokens_details
            .and_then(|a| a.thinking_tokens)
            .unwrap_or(0),
        istek: 1,
        arama: u
            .server_tool_use
            .and_then(|a| a.web_search_requests)
            .unwrap_or(0),
    };
    if sayac.bos_mu() {
        return;
    }
    let mut bayrak = 0u8;
    let istem = giris + okuma + yazma_5dk + yazma_1sa;
    if t.fiyat.uzun_esigi(&model).is_some_and(|e| istem > e) {
        bayrak |= katman::UZUN;
    }
    if u.speed.as_deref() == Some("fast") {
        bayrak |= katman::HIZLI;
    }
    if u.inference_geo.as_deref() == Some("us") {
        bayrak |= katman::ABD;
    }
    t.ekle(Platform::Claude, model, zaman, bayrak, sayac);
}
