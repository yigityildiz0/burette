//! Platformun verdiği ham model kimliğini (`gpt-6.2-sol`, `gemini-4-neon-xhigh`,
//! `us.anthropic.claude-opus-5-5`, `glm-5.3:high` …) sağlayıcı, aile, sürüm, varyant, efor, tarih ve
//! görünen ada ayırır.
//!
//! Kural **sabit model listesine dayanmaz**; yeni çıkan bir model (ör. `gpt-7-nova`,
//! `gemini-5-zircon-high`) kod güncellemesi olmadan doğru adlandırılır:
//! - Sağlayıcı yalnız **önek** tablosundan gelir ([`ONEKLER`]: `claude`, `gpt`, `o<n>`, `codex`,
//!   `gemini`, `deepseek`, `glm`, `qwen`, `llama`, `mistral`, `grok` …). Öneki tanınmayan kimlik de
//!   ayrıştırılır, yalnız sağlayıcısı boş kalır.
//! - Aile: sağlayıcı önekinden sonraki ilk alfabetik parça (`sol`, `neon`, `opus`, `flash`).
//! - Sürüm: ilk ardışık sayı parçaları (`5`,`5` → `5.5`; `3`,`5` → `3.5`) ya da noktalı tek parça
//!   (`6.2`); `v4`, `4o` gibi tek parça da sürümdür.
//! - Efor: `:` sonrasındaki değer ya da sondaki `minimal|low|medium|high|xhigh` parçası. `max` ve
//!   `ultra` yalnız `:` sonrasında efordur; sonda gelirse varyanttır (`gpt-6.2-codex-max`).
//!   `-lite`, `-tiered` gibi parçalar varyanttır.
//! - Tarih: geçerli 8 haneli `YYYYMMDD` parçası (`20241022` → `2024-10-22`).

use serde::{Deserialize, Serialize};

use crate::model::model_kimligi;

/// Ayrıştırılmış model kimliği (`ajanlar.json` → `ajanlar[].model_bilgi`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelBilgisi {
    /// Platformun verdiği kimlik (doğrulanmış kısa metin; büyük/küçük harf korunur).
    pub ham: String,
    /// `anthropic`, `openai`, `google`, `deepseek`, `zhipu`, `alibaba`, `meta`, `mistral`, `xai`,
    /// `moonshot`; önek tanınmazsa yok.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saglayici: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub varyant: Option<String>,
    /// Kimliğe gömülü efor; yoksa ajanın ayrı bildirilen eforu (yayında birleştirilir).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efor: Option<String>,
    /// `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tarih: Option<String>,
    /// İnsan okunur ad: `GPT-6.2 Sol`, `Gemini 4 Neon`, `Claude Opus 5.5`.
    pub gorunen: String,
}

/// Sağlayıcı öneki: kimlikteki ilk eşleşen parça.
struct Onek {
    kok: &'static str,
    saglayici: &'static str,
    marka: &'static str,
    /// Marka sürüme tireyle bağlanır (`GPT-6.2`, `GLM-5.3`, `DeepSeek-V4`).
    tire: bool,
}

/// Sağlayıcı önek tablosu (model adı değil, marka önekidir; yeni model bunu değiştirmez).
const ONEKLER: &[Onek] = &[
    Onek {
        kok: "claude",
        saglayici: "anthropic",
        marka: "Claude",
        tire: false,
    },
    Onek {
        kok: "gpt",
        saglayici: "openai",
        marka: "GPT",
        tire: true,
    },
    Onek {
        kok: "chatgpt",
        saglayici: "openai",
        marka: "ChatGPT",
        tire: true,
    },
    Onek {
        kok: "codex",
        saglayici: "openai",
        marka: "Codex",
        tire: false,
    },
    Onek {
        kok: "gemini",
        saglayici: "google",
        marka: "Gemini",
        tire: false,
    },
    Onek {
        kok: "gemma",
        saglayici: "google",
        marka: "Gemma",
        tire: false,
    },
    Onek {
        kok: "deepseek",
        saglayici: "deepseek",
        marka: "DeepSeek",
        tire: true,
    },
    Onek {
        kok: "glm",
        saglayici: "zhipu",
        marka: "GLM",
        tire: true,
    },
    Onek {
        kok: "qwen",
        saglayici: "alibaba",
        marka: "Qwen",
        tire: false,
    },
    Onek {
        kok: "qwq",
        saglayici: "alibaba",
        marka: "QwQ",
        tire: true,
    },
    Onek {
        kok: "llama",
        saglayici: "meta",
        marka: "Llama",
        tire: false,
    },
    Onek {
        kok: "mistral",
        saglayici: "mistral",
        marka: "Mistral",
        tire: false,
    },
    Onek {
        kok: "grok",
        saglayici: "xai",
        marka: "Grok",
        tire: false,
    },
    Onek {
        kok: "kimi",
        saglayici: "moonshot",
        marka: "Kimi",
        tire: false,
    },
];

/// Yalnız sağlayıcı ipucu veren yönlendirme parçaları (`us.anthropic.…`, `openai/…`); görünen
/// ada girmez.
const MARKA_SOZCUKLERI: &[(&str, &str)] = &[
    ("anthropic", "anthropic"),
    ("openai", "openai"),
    ("google", "google"),
    ("vertex", "google"),
    ("deepseek", "deepseek"),
    ("zhipu", "zhipu"),
    ("alibaba", "alibaba"),
    ("meta", "meta"),
    ("xai", "xai"),
    ("moonshot", "moonshot"),
];

/// Kimliğin sonunda gelse bile her zaman efor olan değerler.
const EFOR_KESIN: [&str; 5] = ["minimal", "low", "medium", "high", "xhigh"];
/// Yalnız `:` sonrasında efor sayılan değerler (sonda gelirse varyant: `codex-max`, `ultra`).
const EFOR_IKI_ANLAMLI: [&str; 2] = ["max", "ultra"];

/// Efor değeri tanınıyor mu (`none` dahil, `:` sonrası için).
pub fn efor_degeri_mi(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    EFOR_KESIN.contains(&s.as_str()) || EFOR_IKI_ANLAMLI.contains(&s.as_str()) || s == "none"
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Parca {
    /// Yalnız harf.
    Harf(String),
    /// Yalnız rakam.
    Sayi(String),
    /// Noktalı sayı (`6.2`).
    Noktali(String),
    /// Harf + rakam karışık (`4o`, `v4`, `o3`, `8b`).
    Karisik(String),
}

impl Parca {
    fn metin(&self) -> &str {
        match self {
            Parca::Harf(s) | Parca::Sayi(s) | Parca::Noktali(s) | Parca::Karisik(s) => s,
        }
    }
}

fn parca_turu(s: &str) -> Option<Parca> {
    if s.is_empty() {
        return None;
    }
    let p = if s.bytes().all(|b| b.is_ascii_alphabetic()) {
        Parca::Harf(s.to_string())
    } else if s.bytes().all(|b| b.is_ascii_digit()) {
        Parca::Sayi(s.to_string())
    } else if s.contains('.')
        && s.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        Parca::Noktali(s.to_string())
    } else if s.bytes().all(|b| b.is_ascii_alphanumeric()) || v_surumu_mu(s) {
        // `v3.1` noktalı v-sürümü tek parçadır (noktadan bölünürse `.1` kaybolur).
        Parca::Karisik(s.to_string())
    } else {
        return None;
    };
    Some(p)
}

/// Bilinen kökün sürüme bitişik yazımı (`qwen2.5`, `llama3.1`, `gemma3`, `glm4`, `gpt4`):
/// kök ve sürüm ayrı parça olur.
fn onek_surum_ayir(s: &str) -> Option<[Parca; 2]> {
    let o = ONEKLER
        .iter()
        .find(|o| s.len() > o.kok.len() && s.starts_with(o.kok))?;
    let sayi = &s[o.kok.len()..];
    let gecerli = sayi.bytes().next().is_some_and(|b| b.is_ascii_digit())
        && !sayi.ends_with('.')
        && sayi.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && !sayi.contains("..");
    if !gecerli {
        return None;
    }
    let surum = if sayi.contains('.') {
        Parca::Noktali(sayi.to_string())
    } else {
        Parca::Sayi(sayi.to_string())
    };
    Some([Parca::Harf(o.kok.to_string()), surum])
}

/// `o1`, `o3`, `o4` … (OpenAI akıl yürütme serisi).
fn o_serisi_mi(s: &str) -> bool {
    s.len() >= 2 && s.len() <= 3 && s.starts_with('o') && s[1..].bytes().all(|b| b.is_ascii_digit())
}

/// `v4`, `v3.1` gibi sürüm parçası.
fn v_surumu_mu(s: &str) -> bool {
    s.len() >= 2
        && s.starts_with('v')
        && s[1..].bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && s[1..].bytes().next().is_some_and(|b| b.is_ascii_digit())
}

/// `4o`, `3b` gibi rakamla başlayıp kısa harf ekiyle biten parça.
fn sayi_ekli_mi(s: &str) -> bool {
    let rakam = s.bytes().take_while(u8::is_ascii_digit).count();
    rakam > 0
        && rakam < s.len()
        && s.len() - rakam <= 2
        && s[rakam..].bytes().all(|b| b.is_ascii_alphabetic())
}

/// 8 haneli geçerli tarih (`YYYYMMDD`, 2000-2099).
fn tarih_parcasi(s: &str) -> Option<String> {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let yil: u32 = s[0..4].parse().ok()?;
    let ay: u32 = s[4..6].parse().ok()?;
    let gun: u32 = s[6..8].parse().ok()?;
    ((2000..=2099).contains(&yil) && (1..=12).contains(&ay) && (1..=31).contains(&gun))
        .then(|| format!("{yil:04}-{ay:02}-{gun:02}"))
}

fn bas_harf_buyuk(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(ilk) => ilk.to_ascii_uppercase().to_string() + c.as_str(),
        None => String::new(),
    }
}

/// Ham kimliği parçalara böler: `/` öncesi yönlendirme atılır, `-_@ ` ayırıcıdır, nokta yalnız
/// sayılar arasında kalır (`6.2`), aksi hâlde ayırıcıdır (`us.anthropic.claude`).
fn parcala(govde: &str) -> Vec<Parca> {
    let son_bolum = govde.rsplit('/').next().unwrap_or(govde);
    let mut sonuc = Vec::new();
    for kaba in son_bolum.split(['-', '_', '@', ' ']) {
        if kaba.is_empty() {
            continue;
        }
        if let Some(ikili) = onek_surum_ayir(kaba) {
            sonuc.extend(ikili);
            continue;
        }
        match parca_turu(kaba) {
            Some(p) => sonuc.push(p),
            None => {
                // Sayı dışı noktalı parça (`us.anthropic.claude`, `2.5pro`): noktadan da böl.
                for ince in kaba.split('.') {
                    if let Some(p) = parca_turu(ince) {
                        sonuc.push(p);
                    }
                }
            }
        }
    }
    sonuc
}

/// Ham model kimliğini ayrıştırır. Boş, güvensiz (yol, boşluklu metin, izin verilmeyen karakter)
/// ya da anlamsız girdide `None` döner; hiçbir girdide panik atmaz.
pub fn model_ayristir(ham: &str) -> Option<ModelBilgisi> {
    let ham = model_kimligi(ham)?;
    let kucuk = ham.to_ascii_lowercase();
    if kucuk.starts_with('<') {
        return None;
    }

    // `:` sonrası etiket: efor ya da yok sayılan sürüm etiketi (`:0`, `:free`, `:latest`).
    let (govde, etiket) = match kucuk.split_once(':') {
        Some((g, e)) => (g, Some(e)),
        None => (kucuk.as_str(), None),
    };
    let mut efor = etiket
        .filter(|e| efor_degeri_mi(e) && *e != "none")
        .map(str::to_string);

    let parcalar = parcala(govde);
    if parcalar.is_empty() {
        return None;
    }

    // Sağlayıcı öneki: ilk eşleşen parça; öncesi (bölge, marka) atılır.
    let mut saglayici: Option<&'static str> = None;
    let mut onek: Option<(usize, &'static str, bool)> = None;
    for (i, p) in parcalar.iter().enumerate() {
        let m = p.metin();
        if let Some(o) = ONEKLER.iter().find(|o| o.kok == m) {
            saglayici = Some(o.saglayici);
            onek = Some((i, o.marka, o.tire));
            break;
        }
        if matches!(p, Parca::Karisik(_)) && o_serisi_mi(m) {
            saglayici = Some("openai");
            onek = Some((i, "", false));
            break;
        }
    }
    let baslangic = onek.map_or(0, |(i, _, _)| i + 1);
    let mut kalan: Vec<Parca> = Vec::new();
    for (i, p) in parcalar.iter().enumerate() {
        let ipucu = MARKA_SOZCUKLERI.iter().find(|(k, _)| *k == p.metin());
        if i < baslangic.saturating_sub(1) || (onek.is_none() && ipucu.is_some()) {
            if saglayici.is_none() {
                saglayici = ipucu.map(|(_, s)| *s);
            }
            continue;
        }
        if i >= baslangic {
            kalan.push(p.clone());
        }
    }
    // O serisi: önek parçası markanın kendisidir (`o3`).
    let marka: Option<(String, bool)> = onek.map(|(i, m, t)| {
        if m.is_empty() {
            (parcalar[i].metin().to_string(), t)
        } else {
            (m.to_string(), t)
        }
    });

    // Sondaki kesin efor parçası (yalnız `:` eforu yoksa).
    if efor.is_none()
        && let Some(Parca::Harf(son)) = kalan.last()
        && EFOR_KESIN.contains(&son.as_str())
        && (marka.is_some() || kalan.len() > 1)
    {
        efor = Some(son.clone());
        kalan.pop();
    }

    let mut surum: Option<String> = None;
    let mut aile: Option<String> = None;
    let mut varyant: Vec<String> = Vec::new();
    let mut tarih: Option<String> = None;
    // Görünen addaki sıra kaynaktaki sırayı izler.
    let mut gorunen_parcalar: Vec<(bool, String)> = Vec::new(); // (sürüm mü, metin)

    let mut i = 0;
    while i < kalan.len() {
        let p = &kalan[i];
        match p {
            Parca::Sayi(s) if tarih.is_none() && tarih_parcasi(s).is_some() => {
                tarih = tarih_parcasi(s);
                i += 1;
            }
            // Sürüm bileşeni en çok 2 hanedir; 3-4 haneli sayı revizyon/tarih kısaltmasıdır
            // (`gpt-4-0613`, `mistral-large-2411`) ve yok sayılır.
            Parca::Sayi(s) if surum.is_none() && s.len() <= 2 => {
                // Ardışık kısa sayılar tek sürüm (`5`,`5` → `5.5`), en çok 3 parça.
                let mut bolumler = vec![s.clone()];
                let mut j = i + 1;
                while j < kalan.len() && bolumler.len() < 3 {
                    match &kalan[j] {
                        Parca::Sayi(t) if t.len() <= 2 => {
                            bolumler.push(t.clone());
                            j += 1;
                        }
                        _ => break,
                    }
                }
                let s = bolumler.join(".");
                gorunen_parcalar.push((true, s.clone()));
                surum = Some(s);
                i = j;
            }
            Parca::Noktali(s) if surum.is_none() => {
                gorunen_parcalar.push((true, s.clone()));
                surum = Some(s.clone());
                i += 1;
            }
            Parca::Karisik(s) if surum.is_none() && (v_surumu_mu(s) || sayi_ekli_mi(s)) => {
                let (gosterim, deger) = if v_surumu_mu(s) {
                    (format!("V{}", &s[1..]), s[1..].to_string())
                } else {
                    (s.clone(), s.clone())
                };
                gorunen_parcalar.push((true, gosterim));
                surum = Some(deger);
                i += 1;
            }
            Parca::Harf(s) => {
                if aile.is_none() {
                    aile = Some(s.clone());
                } else {
                    varyant.push(s.clone());
                }
                gorunen_parcalar.push((false, bas_harf_buyuk(s)));
                i += 1;
            }
            Parca::Karisik(s) if !(v_surumu_mu(s) || o_serisi_mi(s)) => {
                varyant.push(s.clone());
                gorunen_parcalar.push((false, s.clone()));
                i += 1;
            }
            // Sürümden sonraki sayılar (revizyon `001`, `v2`) görünen ada ve alanlara girmez.
            _ => i += 1,
        }
    }

    let mut gorunen = String::new();
    if let Some((m, tire)) = &marka {
        gorunen.push_str(m);
        for (k, (surum_mu, metin)) in gorunen_parcalar.iter().enumerate() {
            gorunen.push(if k == 0 && *tire && *surum_mu {
                '-'
            } else {
                ' '
            });
            gorunen.push_str(metin);
        }
    } else {
        gorunen = gorunen_parcalar
            .iter()
            .map(|(_, m)| m.as_str())
            .collect::<Vec<_>>()
            .join(" ");
    }
    if gorunen.trim().is_empty() {
        return None;
    }

    Some(ModelBilgisi {
        ham,
        saglayici: saglayici.map(str::to_string),
        aile,
        surum,
        varyant: (!varyant.is_empty()).then(|| varyant.join("-")),
        efor,
        tarih,
        gorunen,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (ham, sağlayıcı, aile, sürüm, varyant, efor, tarih, görünen)
    type Beklenen = (
        &'static str,
        Option<&'static str>,
        Option<&'static str>,
        Option<&'static str>,
        Option<&'static str>,
        Option<&'static str>,
        Option<&'static str>,
        &'static str,
    );

    const TABLO: &[Beklenen] = &[
        (
            "gpt-6.2-sol",
            Some("openai"),
            Some("sol"),
            Some("6.2"),
            None,
            None,
            None,
            "GPT-6.2 Sol",
        ),
        (
            "gpt-6.1-terra",
            Some("openai"),
            Some("terra"),
            Some("6.1"),
            None,
            None,
            None,
            "GPT-6.1 Terra",
        ),
        (
            "gpt-6-astra",
            Some("openai"),
            Some("astra"),
            Some("6"),
            None,
            None,
            None,
            "GPT-6 Astra",
        ),
        (
            "gpt-6-luna",
            Some("openai"),
            Some("luna"),
            Some("6"),
            None,
            None,
            None,
            "GPT-6 Luna",
        ),
        (
            "gemini-4-neon-xhigh",
            Some("google"),
            Some("neon"),
            Some("4"),
            None,
            Some("xhigh"),
            None,
            "Gemini 4 Neon",
        ),
        (
            "gemini-4-hydrogen-tiered-high",
            Some("google"),
            Some("hydrogen"),
            Some("4"),
            Some("tiered"),
            Some("high"),
            None,
            "Gemini 4 Hydrogen Tiered",
        ),
        (
            "gemini-3.8-flash-tiered",
            Some("google"),
            Some("flash"),
            Some("3.8"),
            Some("tiered"),
            None,
            None,
            "Gemini 3.8 Flash Tiered",
        ),
        (
            "gemini-3.5-flash-lite",
            Some("google"),
            Some("flash"),
            Some("3.5"),
            Some("lite"),
            None,
            None,
            "Gemini 3.5 Flash Lite",
        ),
        (
            "gemini-4-argon-high",
            Some("google"),
            Some("argon"),
            Some("4"),
            None,
            Some("high"),
            None,
            "Gemini 4 Argon",
        ),
        (
            "claude-opus-5-5",
            Some("anthropic"),
            Some("opus"),
            Some("5.5"),
            None,
            None,
            None,
            "Claude Opus 5.5",
        ),
        (
            "claude-sonnet-5-5-high",
            Some("anthropic"),
            Some("sonnet"),
            Some("5.5"),
            None,
            Some("high"),
            None,
            "Claude Sonnet 5.5",
        ),
        (
            "claude-3-5-sonnet-20241022",
            Some("anthropic"),
            Some("sonnet"),
            Some("3.5"),
            None,
            None,
            Some("2024-10-22"),
            "Claude 3.5 Sonnet",
        ),
        (
            "us.anthropic.claude-opus-5-5",
            Some("anthropic"),
            Some("opus"),
            Some("5.5"),
            None,
            None,
            None,
            "Claude Opus 5.5",
        ),
        (
            "glm-5.3:high",
            Some("zhipu"),
            None,
            Some("5.3"),
            None,
            Some("high"),
            None,
            "GLM-5.3",
        ),
        (
            "gpt-6.2-codex-max",
            Some("openai"),
            Some("codex"),
            Some("6.2"),
            Some("max"),
            None,
            None,
            "GPT-6.2 Codex Max",
        ),
        (
            "deepseek-v4",
            Some("deepseek"),
            None,
            Some("4"),
            None,
            None,
            None,
            "DeepSeek-V4",
        ),
        (
            "qwen-4-coder",
            Some("alibaba"),
            Some("coder"),
            Some("4"),
            None,
            None,
            None,
            "Qwen 4 Coder",
        ),
        // Uydurma gelecek adlar: tabloya eklenmeden doğru çıkmalı.
        (
            "gpt-7-nova",
            Some("openai"),
            Some("nova"),
            Some("7"),
            None,
            None,
            None,
            "GPT-7 Nova",
        ),
        (
            "gemini-5-zircon-high",
            Some("google"),
            Some("zircon"),
            Some("5"),
            None,
            Some("high"),
            None,
            "Gemini 5 Zircon",
        ),
        (
            "claude-opus-6",
            Some("anthropic"),
            Some("opus"),
            Some("6"),
            None,
            None,
            None,
            "Claude Opus 6",
        ),
        (
            "claude-haiku-6-1",
            Some("anthropic"),
            Some("haiku"),
            Some("6.1"),
            None,
            None,
            None,
            "Claude Haiku 6.1",
        ),
        // Ek biçimler.
        (
            "anthropic/claude-sonnet-4.5",
            Some("anthropic"),
            Some("sonnet"),
            Some("4.5"),
            None,
            None,
            None,
            "Claude Sonnet 4.5",
        ),
        (
            "models/gemini-2.5-pro-preview-06-05",
            Some("google"),
            Some("pro"),
            Some("2.5"),
            Some("preview"),
            None,
            None,
            "Gemini 2.5 Pro Preview",
        ),
        (
            "anthropic.claude-3-5-sonnet-20241022-v2:0",
            Some("anthropic"),
            Some("sonnet"),
            Some("3.5"),
            None,
            None,
            Some("2024-10-22"),
            "Claude 3.5 Sonnet",
        ),
        (
            "o3-mini",
            Some("openai"),
            Some("mini"),
            None,
            None,
            None,
            None,
            "o3 Mini",
        ),
        (
            "gpt-4o",
            Some("openai"),
            None,
            Some("4o"),
            None,
            None,
            None,
            "GPT-4o",
        ),
        (
            "Claude-Opus-5-5",
            Some("anthropic"),
            Some("opus"),
            Some("5.5"),
            None,
            None,
            None,
            "Claude Opus 5.5",
        ),
        (
            "gemini-1.0-ultra",
            Some("google"),
            Some("ultra"),
            Some("1.0"),
            None,
            None,
            None,
            "Gemini 1.0 Ultra",
        ),
        (
            "gpt-6.2-sol:ultra",
            Some("openai"),
            Some("sol"),
            Some("6.2"),
            None,
            Some("ultra"),
            None,
            "GPT-6.2 Sol",
        ),
        (
            "nova-pro-1",
            None,
            Some("nova"),
            Some("1"),
            Some("pro"),
            None,
            None,
            "Nova Pro 1",
        ),
    ];

    /// Denetim bulguları: noktalı v-sürümü, köke bitişik sürüm, 3-4 haneli revizyon.
    #[test]
    fn surum_bicimleri_kaybolmaz_ve_revizyon_surum_olmaz() {
        let b = |h: &str| model_ayristir(h).unwrap_or_else(|| panic!("{h}"));
        let d = b("deepseek-v3.1");
        assert_eq!(
            (d.saglayici.as_deref(), d.surum.as_deref()),
            (Some("deepseek"), Some("3.1"))
        );
        assert!(d.gorunen.contains("3.1"), "{}", d.gorunen);
        for (ham, saglayici, surum) in [
            ("qwen2.5-coder-32b", "alibaba", "2.5"),
            ("llama3.1-70b", "meta", "3.1"),
            ("gemma3", "google", "3"),
            ("glm4", "zhipu", "4"),
            ("gpt-4-0613", "openai", "4"),
            ("gpt-4-1106-preview", "openai", "4"),
            ("claude-3-5-sonnet-20241022", "anthropic", "3.5"),
            ("claude-opus-5-5", "anthropic", "5.5"),
        ] {
            let m = b(ham);
            assert_eq!(m.saglayici.as_deref(), Some(saglayici), "{ham}");
            assert_eq!(m.surum.as_deref(), Some(surum), "{ham}");
        }
        let q = b("qwen2.5-coder-32b");
        assert_eq!(q.aile.as_deref(), Some("coder"));
        let m = b("mistral-large-2411");
        assert_eq!(
            (m.aile.as_deref(), m.surum.as_deref()),
            (Some("large"), None)
        );
        assert!(!m.gorunen.contains("2411"));
    }

    #[test]
    fn tablo_gudumlu_ayristirma() {
        for (ham, saglayici, aile, surum, varyant, efor, tarih, gorunen) in TABLO {
            let b = model_ayristir(ham).unwrap_or_else(|| panic!("ayrışmadı: {ham}"));
            assert_eq!(b.ham, *ham, "ham {ham}");
            assert_eq!(b.saglayici.as_deref(), *saglayici, "sağlayıcı {ham}");
            assert_eq!(b.aile.as_deref(), *aile, "aile {ham}");
            assert_eq!(b.surum.as_deref(), *surum, "sürüm {ham}");
            assert_eq!(b.varyant.as_deref(), *varyant, "varyant {ham}");
            assert_eq!(b.efor.as_deref(), *efor, "efor {ham}");
            assert_eq!(b.tarih.as_deref(), *tarih, "tarih {ham}");
            assert_eq!(b.gorunen, *gorunen, "görünen {ham}");
        }
    }

    #[test]
    fn guvensiz_ve_anlamsiz_girdi_reddedilir() {
        for g in [
            "",
            "   ",
            "<synthetic>",
            r"C:\Users\x\model",
            "/etc/passwd",
            "bir model adı",
            "lütfen bunu yap",
            ":high",
            "---",
            "...",
            &"a".repeat(65),
        ] {
            assert!(model_ayristir(g).is_none(), "kabul edilmemeli: {g:?}");
        }
    }

    #[test]
    fn efor_ayrimi_varyantla_karismaz() {
        assert_eq!(model_ayristir("gpt-6.2-codex-max").unwrap().efor, None);
        assert_eq!(
            model_ayristir("gpt-6.2-codex:max").unwrap().efor.as_deref(),
            Some("max")
        );
        assert_eq!(model_ayristir("gemini-3.5-flash-lite").unwrap().efor, None);
        assert!(efor_degeri_mi("XHIGH") && efor_degeri_mi("ultra") && !efor_degeri_mi("lite"));
    }

    /// Bağımlılıksız LCG ile rastgele girdi: hiçbir girdide panik yok, sonuç tutarlı.
    #[test]
    fn rastgele_girdide_panik_yok() {
        let alfabe: Vec<char> =
            "abcdefghijklmnopqrstuvwxyzABCDEFGHIJ0123456789-_.:/@ <>\\ğüşıöçé€\u{0}\u{7f}"
                .chars()
                .collect();
        let mut durum: u64 = 0x2545_f491_4f6c_dd1d;
        let mut sonraki = || {
            durum = durum
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (durum >> 33) as usize
        };
        for _ in 0..20_000 {
            let uzunluk = sonraki() % 40;
            let s: String = (0..uzunluk)
                .map(|_| alfabe[sonraki() % alfabe.len()])
                .collect();
            if let Some(b) = model_ayristir(&s) {
                assert!(!b.gorunen.trim().is_empty());
                assert!(b.gorunen.len() <= 128);
                assert!(b.ham.len() <= 64);
            }
        }
        // Önek parçalarının uç birleşimleri.
        for s in [
            "gpt",
            "o3",
            "claude-",
            "-claude",
            "gpt-.",
            "v",
            "v.",
            "o",
            "gpt-v",
            "1-2-3-4-5",
            "20241022",
        ] {
            let _ = model_ayristir(s);
        }
    }
}
