use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::zaman::UtcZaman;

/// Anlık v2 kök veri yapısı (`anlik.json`).
///
/// Okuma ileri uyumludur ([`Deserialize`] elle yazıldı): ayrıştırılamayan (yeni sürüm biçimli)
/// bir havuz tüm anlığı reddettirmez; atlanır ve [`AnlikV2::notlar`]'a not düşülür. Bilinmeyen
/// `durum` değeri `bilinmiyor` sayılır, havuz kullanılamaz işaretlenir ve havuza not eklenir.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct AnlikV2 {
    /// Şema sürümü (sabit `2`).
    pub sema: u32,
    /// Üretici uygulama kimliği (`"cetvel"`; tüketici uyumu için eski adla sabit değer).
    pub yazan: String,
    /// Üretici sürümü.
    pub surum: String,
    /// Anlık üretim zamanı (UTC `Z`).
    pub zaman: UtcZaman,
    /// Her anlamlı değişiklikte artan sıra numarası.
    pub sira: u64,
    /// Havuz kimliğine göre durum haritası.
    pub havuzlar: BTreeMap<String, HavuzAnlik>,
    /// Okuyucu tarafı notları (ör. atlanan bilinmeyen biçimli havuz). Servis yazmaz; boşsa
    /// serileştirilmez.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notlar: Vec<String>,
}

/// Bilinen `durum` değerleri (`Durum` serileştirme adları ve takma adları).
const BILINEN_DURUMLAR: [&str; 7] = [
    "ok",
    "bayat",
    "baglanmadi",
    "bagli_degil",
    "kapali",
    "hata",
    "bilinmiyor",
];

/// Yeni sürümde biçimi değişmiş olabilecek, havuzun özü için gerekmeyen alanlar: ilk ayrıştırma
/// başarısızsa bunlar çıkarılıp yeniden denenir.
const ATLANABILIR_ALANLAR: [&str; 13] = [
    "kesif",
    "plan",
    "tempo",
    "durum_sayfasi",
    "hata_sayaci",
    "etkin_kalan_zincir",
    "baski",
    "tahmin",
    "ek",
    "alt_sayaclar",
    "bakiye",
    "kaynak",
    "hata",
];

fn kisa_hata(e: &serde_json::Error) -> String {
    e.to_string().chars().take(120).collect()
}

/// Tek havuzu esnek ayrıştırır; `Err` ise havuz atlanmalıdır (notu döner).
fn havuz_esnek_coz(id: &str, mut deger: serde_json::Value) -> Result<HavuzAnlik, String> {
    let bilinmeyen_durum = deger
        .get("durum")
        .and_then(serde_json::Value::as_str)
        .filter(|d| !BILINEN_DURUMLAR.contains(d))
        .map(|d| d.chars().take(40).collect::<String>());

    let mut havuz = match serde_json::from_value::<HavuzAnlik>(deger.clone()) {
        Ok(h) => h,
        Err(ilk_hata) => {
            let mut atilanlar = Vec::new();
            if let Some(nesne) = deger.as_object_mut() {
                for alan in ATLANABILIR_ALANLAR {
                    if nesne.remove(alan).is_some() {
                        atilanlar.push(alan);
                    }
                }
            }
            match serde_json::from_value::<HavuzAnlik>(deger) {
                Ok(mut h) if !atilanlar.is_empty() => {
                    h.notlar.push(format!(
                        "tanınmayan alanlar yok sayıldı: {}",
                        atilanlar.join(", ")
                    ));
                    h
                }
                _ => {
                    return Err(format!(
                        "havuz '{id}' tanınmayan biçimde, atlandı ({})",
                        kisa_hata(&ilk_hata)
                    ));
                }
            }
        }
    };
    if let Some(d) = bilinmeyen_durum {
        havuz.durum = Durum::Bilinmiyor;
        havuz.kullanilabilir = Some(false);
        havuz
            .notlar
            .push(format!("bilinmeyen durum değeri '{d}': bilinmiyor sayıldı"));
    }
    Ok(havuz)
}

impl<'de> Deserialize<'de> for AnlikV2 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Ham {
            sema: u32,
            yazan: String,
            surum: String,
            zaman: UtcZaman,
            sira: u64,
            havuzlar: BTreeMap<String, serde_json::Value>,
            #[serde(default)]
            notlar: Vec<String>,
        }
        let ham = Ham::deserialize(deserializer)?;
        let mut notlar = ham.notlar;
        let mut havuzlar = BTreeMap::new();
        for (id, deger) in ham.havuzlar {
            match havuz_esnek_coz(&id, deger) {
                Ok(h) => {
                    havuzlar.insert(id, h);
                }
                Err(not) => notlar.push(not),
            }
        }
        Ok(Self {
            sema: ham.sema,
            yazan: ham.yazan,
            surum: ham.surum,
            zaman: ham.zaman,
            sira: ham.sira,
            havuzlar,
            notlar,
        })
    }
}

impl AnlikV2 {
    /// Yeni bir v2 anlık belgesi oluşturur.
    pub fn yeni(zaman: UtcZaman, sira: u64, havuzlar: BTreeMap<String, HavuzAnlik>) -> Self {
        Self {
            sema: 2,
            yazan: "cetvel".to_string(),
            surum: env!("CARGO_PKG_VERSION").to_string(),
            zaman,
            sira,
            havuzlar,
            notlar: Vec::new(),
        }
    }
}

/// Havuzun anlık durumu (`plan.md §5.1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct HavuzAnlik {
    /// Platform kimliği (`codex`, `claude`, `deepseek`, vb.).
    pub platform: String,
    /// İnsan okunur etiket.
    pub etiket: String,
    /// Operasyonel okuma/havuz durumu.
    pub durum: Durum,
    /// Tüm pencerelerin en küçüğü olan etkin kalan oran (`0.0..=1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etkin_kalan: Option<f64>,
    /// Etkin kalanı belirleyen en kısıtlayıcı pencere adı (ör. `"hafta"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baglayici_pencere: Option<String>,
    /// Havuzun şu an kullanılabilir olup olmadığı (`etkin_kalan > 0` ve `durum == Ok`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kullanilabilir: Option<bool>,
    /// Veri kaynağı ve tazelik bilgisi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kaynak: Option<KaynakBilgisi>,
    /// Pencere adına göre ölçümler (`5dk`, `5s`, `gun`, `hafta`, `ay`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pencereler: BTreeMap<String, PencereOlcum>,
    /// Alt sayaçlar (ör. model-bazlı ek limit kimlikleri).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub alt_sayaclar: BTreeMap<String, AltSayac>,
    /// Pencere bazlı tahmin bilgisi (M4'te dolar).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tahmin: BTreeMap<String, TahminBilgisi>,
    /// Kullanım baskısı etiketi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baski: Option<Baski>,
    /// Bakiye bilgisi (bakiye tabanlı sağlayıcılar için).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bakiye: Option<BakiyeBilgisi>,
    /// Sağlayıcıya özgü ek alanlar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ek: Option<EkBilgi>,
    /// Varsa güvenli hata bilgisi (üçüncü taraf ham metni içermez).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hata: Option<HataBilgisi>,
    /// Yerel bilgilendirme notları.
    #[serde(default)]
    pub notlar: Vec<String>,
    /// Çalışma anında keşif ve yaşam döngüsü bilgisi (dinamik kova, ilk/son görülme, iç içe
    /// ebeveyn havuz). Eski okuyucular için isteğe bağlı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kesif: Option<KesifBilgisi>,
    /// `min(etkin_kalan, ebeveyn_havuz.etkin_kalan)`; yalnız ebeveyn havuzu varsa doldurulur.
    /// `etkin_kalan` anlamı değişmez (kendi pencerelerinin en darı).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etkin_kalan_zincir: Option<f64>,
    /// Abonelik planı (bilinmiyorsa yok). Arayüz ve tüketiciler için bilgi; kota hesabına girmez.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<PlanBilgisi>,
    /// Pencere anahtarına göre tempo (`pencereler` ile aynı anahtarlar; `alt:<kisa>` dahil).
    /// Servis hesaplar; arayüz, tepsi ve modlar yalnız çizer. Boşsa serileştirilmez.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tempo: BTreeMap<String, Tempo>,
    /// Ardışık okuma hatası sayısı (başarılı okumada sıfırlanır). İlk hata arayüze yansımaz;
    /// önceki veri gösterilmeye devam eder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hata_sayaci: Option<u32>,
    /// Sağlayıcının durum sayfası özeti (isteğe bağlı; varsayılan kapalı özellik).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub durum_sayfasi: Option<DurumSayfasi>,
}

/// Bir pencerenin harcama temposu (`kadran-mimari.md §3.1`, §6).
///
/// `beklenen = geçen süre / pencere uzunluğu`, `fark = kullanılan − beklenen`. `|fark| ≤ 0,02`
/// `planinda`; negatif fark `yedekte` (beklenenden az harcandı), pozitif fark `acikta`.
/// Pencerenin ilk %3'ünde durum `bilinmiyor`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Tempo {
    /// Tempo durumu.
    pub durum: TempoDurumu,
    /// `kullanılan − beklenen` (`-1..=1`).
    #[serde(default)]
    pub fark: f64,
    /// Farkın şiddeti: `|fark|` puan olarak ≤2 `yok`, ≤6 `hafif`, ≤12 `orta`, üstü `guclu`.
    #[serde(default)]
    pub siddet: TempoSiddeti,
    /// Bu hızla kalan pay sıfırlamaya kadar yetiyor mu (hız bilinmiyorsa yok).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yeter: Option<bool>,
    /// Yetmiyorsa tahmini bitiş anı (UTC `Z`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitis: Option<UtcZaman>,
    /// Sıfırlamadan önce bitme olasılığı (`0..=1`, %5 adım; tahmin v2 p10/p50/p90'dan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk: Option<f64>,
}

/// Tempo durumu. Bilinmeyen (yeni sürüm) değer `bilinmiyor` okunur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TempoDurumu {
    /// Beklenenden az harcandı (pay birikiyor).
    Yedekte,
    /// Beklenen çizgide (`|fark| ≤ 0,02`).
    Planinda,
    /// Beklenenden çok harcandı.
    Acikta,
    /// Karar için yeterli veri yok (pencerenin ilk %3'ü, sıfırlama ya da uzunluk bilinmiyor).
    #[default]
    #[serde(other)]
    Bilinmiyor,
}

/// Tempo farkının şiddeti. Bilinmeyen değer `yok` okunur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TempoSiddeti {
    Hafif,
    Orta,
    Guclu,
    #[default]
    #[serde(other)]
    Yok,
}

/// Sağlayıcı durum sayfası özeti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DurumSayfasi {
    /// Olay seviyesi.
    pub seviye: DurumSeviyesi,
    /// Olay başlığı (sağlayıcının metni; olay yoksa boş olabilir).
    #[serde(default)]
    pub baslik: String,
    /// Durum sayfası bağlantısı.
    #[serde(default)]
    pub baglanti: String,
    /// Durumun okunduğu ya da olayın güncellendiği an.
    pub zaman: UtcZaman,
}

/// Durum sayfası olay seviyesi. Bilinmeyen değer `yok` okunur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DurumSeviyesi {
    Kucuk,
    Buyuk,
    #[default]
    #[serde(other)]
    Yok,
}

/// Havuzun abonelik planı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlanBilgisi {
    /// Makine kodu: `ultra`, `max_20x`, `max_5x`, `pro`, `free`, `plus`, `business`, `team`,
    /// `enterprise`, `edu` ya da sağlayıcının küçük harfli ham adı.
    pub kod: String,
    /// İnsan okunur ad (ör. `"Ultra"`, `"Max 20x"`).
    pub gorunen: String,
    /// Bilginin kaynağı.
    pub kaynak: PlanKaynagi,
    /// Güven: sağlayıcı yanıtı `kesin`, çıkarım ve önbellek `tahmini`. Eski sayısal değer
    /// (`0..=1`) de okunur ([`PlanGuveni::sayidan`]); yazımda her zaman metin.
    pub guven: PlanGuveni,
}

/// Plan bilgisinin güveni (`"kesin" | "tahmini"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanGuveni {
    /// Sağlayıcının kendi yanıtı (ör. app-server `planType`, kullanım yükündeki plan alanı).
    Kesin,
    /// Önbellek ya da pencere davranışından çıkarım.
    Tahmini,
}

impl PlanGuveni {
    /// Eski sayısal güven eşlemesi: `≥ 0,9` kesin, altı tahmini (NaN tahmini).
    pub fn sayidan(guven: f64) -> Self {
        if guven >= 0.9 {
            Self::Kesin
        } else {
            Self::Tahmini
        }
    }
}

impl<'de> Deserialize<'de> for PlanGuveni {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Ham {
            Sayi(f64),
            Metin(String),
        }
        Ok(match Ham::deserialize(deserializer)? {
            Ham::Sayi(g) => Self::sayidan(g),
            Ham::Metin(m) if m == "kesin" => Self::Kesin,
            // Bilinmeyen metin güvenli tarafa (tahmini) düşer.
            Ham::Metin(_) => Self::Tahmini,
        })
    }
}

/// Plan bilgisinin kaynağı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanKaynagi {
    /// Kullanım yanıtının kendisi (ör. köprü yükündeki plan alanı).
    KullanimYaniti,
    /// Yerel profil önbelleği (`~/.claude.json`; bayat olabilir).
    ProfilOnbellegi,
    /// Codex app-server yanıtı (`planType`).
    AppServer,
    /// Pencere biçiminden ya da ipuçlarından çıkarım.
    #[serde(other)]
    Tahmin,
}

impl PlanBilgisi {
    /// Ham plan adını (`"Max 20x"`, `"default_claude_max_20x"`, `"claude_pro"`, `"plus"`)
    /// koda ve görünen ada çevirir. Boş ya da tanınmayan biçimde `None`.
    pub fn hamdan(ham: &str, kaynak: PlanKaynagi, guven: PlanGuveni) -> Option<Self> {
        let kod = plan_kodu(ham)?;
        Some(Self {
            gorunen: plan_gorunen_ad(&kod),
            kod,
            kaynak,
            guven,
        })
    }

    /// Kod bilinen ve 5 saatlik pencere taşımayan bir plan mı (şimdilik yalnız Claude Ultra)?
    pub fn bes_saatsiz_mi(&self) -> bool {
        self.kod == "ultra"
    }
}

/// Ham plan adından kod: küçük harf, `[a-z0-9_]`; bilinen Claude/OpenAI kademeleri sadeleşir.
pub fn plan_kodu(ham: &str) -> Option<String> {
    let k: String = ham
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let k = k.trim_matches('_');
    if k.is_empty() || k.len() > 48 {
        return None;
    }
    let parca = |p: &str| k.split('_').any(|x| x == p);
    let kod = if k.contains("ultra") {
        "ultra".to_string()
    } else if k.contains("max") && k.contains("20x") {
        "max_20x".to_string()
    } else if k.contains("max") && k.contains("5x") {
        "max_5x".to_string()
    } else if k.contains("enterprise") {
        "enterprise".to_string()
    } else if parca("team") || parca("teams") {
        "team".to_string()
    } else if parca("business") {
        "business".to_string()
    } else if parca("edu") || parca("education") {
        "edu".to_string()
    } else if parca("pro") {
        "pro".to_string()
    } else if parca("plus") {
        "plus".to_string()
    } else if parca("free") {
        "free".to_string()
    } else if parca("max") {
        "max".to_string()
    } else {
        // Tanınmayan ad: `claude_` öneki ve `default_` gibi gürültü atılmadan olduğu gibi.
        k.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    };
    Some(kod)
}

/// Plan kodunun görünen adı.
pub fn plan_gorunen_ad(kod: &str) -> String {
    match kod {
        "ultra" => "Ultra".to_string(),
        "max_20x" => "Max 20x".to_string(),
        "max_5x" => "Max 5x".to_string(),
        "max" => "Max".to_string(),
        "pro" => "Pro".to_string(),
        "free" => "Free".to_string(),
        "plus" => "Plus".to_string(),
        "business" => "Business".to_string(),
        "team" => "Team".to_string(),
        "enterprise" => "Enterprise".to_string(),
        "edu" => "Edu".to_string(),
        diger => {
            let mut ad = String::new();
            for (i, p) in diger.split('_').filter(|p| !p.is_empty()).enumerate() {
                if i > 0 {
                    ad.push(' ');
                }
                let mut c = p.chars();
                if let Some(ilk) = c.next() {
                    ad.push(ilk.to_ascii_uppercase());
                    ad.push_str(c.as_str());
                }
            }
            ad
        }
    }
}

/// Havuzun keşif ve yaşam döngüsü bilgisi (`kovalar.json` kaydından beslenir).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KesifBilgisi {
    /// Bilinen sabit eşlemeden değil, çalışma anında keşfedildi.
    pub dinamik: bool,
    /// Sağlayıcının ham grup/kova kimliği ya da adı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grup: Option<String>,
    pub ilk_gorulme: UtcZaman,
    pub son_gorulme: UtcZaman,
    pub yasam: KovaYasam,
    /// İç içe: bu havuzu kullanmak ayrıca ebeveyn havuzdan da düşer (`agy_argon` -> `agy_gemini`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ebeveyn_havuz: Option<String>,
    /// Ebeveyn ilişkisinin güveni (kanıt çelişkiliyse `tahmini`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ebeveyn_guven: Option<GuvenEtiketi>,
}

/// Kovanın yaşam evresi: sağlayıcı yanıtında görülüyor mu?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KovaYasam {
    Aktif,
    /// Platform başarıyla okunduğu hâlde yanıtta yok (7 gün son değerleriyle gösterilir).
    Gorulmuyor,
    #[serde(other)]
    Bilinmiyor,
}

/// Resmî kotası olmayan, yalnız yerel kullanım sayacı üreten araçların platform kimlikleri.
pub const KULLANIM_SAYACI_PLATFORMLARI: &[&str] = &["opencode", "dsh"];

impl HavuzAnlik {
    /// Havuz bir kota değil, kotası olmayan yerel aracın kullanım sayacıysa `true`: `ek.kullanim`
    /// dolu ya da (okuma hatası, kapalı, kurulu değil gibi `ek` taşımayan durumlarda) platform
    /// [`KULLANIM_SAYACI_PLATFORMLARI`] içinde. Böyle havuzlar kota özetlerine (tepsi, sağlık,
    /// orkestra uyumu) katılmaz.
    pub fn kullanim_sayaci_mi(&self) -> bool {
        self.ek.as_ref().is_some_and(|e| e.kullanim.is_some())
            || KULLANIM_SAYACI_PLATFORMLARI.contains(&self.platform.as_str())
    }

    /// Pencerelerden `etkin_kalan`, `baglayici_pencere`, `kullanilabilir` ve temel `baski` alanlarını hesaplar.
    ///
    /// Haftalık pencere `%0` (`kalan == 0.0`) iken `5s` `%100` (`kalan == 1.0`) görünse dahi
    /// `etkin_kalan = 0.0`, `baglayici_pencere = "hafta"` ve `kullanilabilir = false` olur.
    pub fn hesapla_etkin_durum(&mut self) {
        let mut en_kucuk: Option<(&String, &PencereOlcum)> = None;
        for (ad, olcum) in &self.pencereler {
            if !olcum.kalan.is_finite() {
                continue;
            }
            match en_kucuk {
                None => en_kucuk = Some((ad, olcum)),
                Some((mevcut_ad, mevcut)) => {
                    let fark = olcum.kalan - mevcut.kalan;
                    if fark < -1e-9
                        || (fark.abs() <= 1e-9
                            && (olcum.uzunluk_dk > mevcut.uzunluk_dk
                                || (olcum.uzunluk_dk == mevcut.uzunluk_dk && ad < mevcut_ad)))
                    {
                        en_kucuk = Some((ad, olcum));
                    }
                }
            }
        }

        if let Some((pencere_ad, olcum)) = en_kucuk {
            let etkin = olcum.kalan.clamp(0.0, 1.0);
            let pencere = pencere_ad.clone();
            self.etkin_kalan = Some(etkin);
            self.baglayici_pencere = Some(pencere.clone());

            let aktif_ve_kalan_var = self.durum == Durum::Ok && etkin > 0.0;
            self.kullanilabilir = Some(aktif_ve_kalan_var);

            if self.durum == Durum::Ok {
                let baski = if etkin <= 0.0 {
                    Baski::Kacin
                } else if etkin <= 0.20 {
                    Baski::Dikkat
                } else {
                    Baski::Rahat
                };
                self.baski = Some(baski);
            } else if self.durum == Durum::Bayat && etkin <= 0.0 {
                self.baski = Some(Baski::Kacin);
            }

            if self.durum == Durum::Ok && etkin <= 0.0 {
                let uyari = format!("havuz kullanılamaz: {pencere} penceresi %0 kalan");
                if !self.notlar.iter().any(|n| n == &uyari) {
                    self.notlar.push(uyari);
                }
            }
        } else {
            self.etkin_kalan = None;
            self.baglayici_pencere = None;
            let muaf = self.ek.as_ref().and_then(|e| e.muaf) == Some(true);
            let bakiye_var = self
                .bakiye
                .as_ref()
                .is_some_and(|b| b.toplam > 0.0 && b.kullanilabilir.unwrap_or(true));
            // Kullanım sayacı (kotası olmayan yerel araç) kotaya takılmaz: okunuyorsa kullanılabilir.
            let sayac = self.ek.as_ref().is_some_and(|e| e.kullanim.is_some());
            let kullanilir = self.durum == Durum::Ok && (muaf || bakiye_var || sayac);
            self.kullanilabilir = Some(kullanilir);
            if self.durum == Durum::Ok && self.bakiye.is_some() {
                self.baski = Some(if kullanilir {
                    Baski::Rahat
                } else {
                    Baski::Kacin
                });
            }
        }
    }

    /// Okuma yaşını günceller ve eşik aşıldıysa `Bayat` durumuna geçirir.
    pub fn yas_guncelle(&mut self, simdi: UtcZaman, bayat_esigi_sn: u64) {
        if let Some(kaynak) = self.kaynak.as_mut() {
            let yas = simdi.fark_sn(kaynak.okuma).max(0) as u64;
            kaynak.yas_sn = yas;
            if self.durum == Durum::Ok && yas > bayat_esigi_sn {
                self.durum = Durum::Bayat;
                self.kullanilabilir = Some(false);
            }
        }
    }
}

/// Havuzun okuma / erişim durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Durum {
    Ok,
    Bayat,
    #[serde(alias = "bagli_degil")]
    Baglanmadi,
    Kapali,
    Hata,
    /// Bilinmeyen (yeni sürüm) durum değerleri de buraya düşer; tüm anlık reddedilmez.
    #[serde(other)]
    Bilinmiyor,
}

/// Ölçüm kaynağı metaverisi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KaynakBilgisi {
    pub tur: KaynakTuru,
    pub guven: GuvenEtiketi,
    pub okuma: UtcZaman,
    pub yas_sn: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hassasiyet: Option<f64>,
}

/// Okuma yöntemi / kaynak türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KaynakTuru {
    ModKoprusu,
    Statusline,
    CodexAppServer,
    RolloutYedek,
    AgyUsage,
    ResmiApi,
    BakiyeApi,
    Hesap,
    // Yerel aracın kendi oturum veritabanı ya da günlüğü (salt okuma; OpenCode, DeepSeek Harness).
    YerelGunluk,
    #[serde(other)]
    Bilinmiyor,
}

/// Veri güvenilirlik etiketi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GuvenEtiketi {
    ResmiArayuz,
    ResmiApi,
    Tahmini,
    Bayat,
    // Yerel kayıttan sayılmış kesin sayaç (kota değil).
    YerelKayit,
    #[serde(other)]
    Bilinmiyor,
}

fn yanlis_mi(deger: &bool) -> bool {
    !*deger
}

/// Tek bir kota penceresinin normalize edilmiş ölçümü.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PencereOlcum {
    pub uzunluk_dk: u64,
    pub kullanilan: f64,
    pub kalan: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sifirlama: Option<UtcZaman>,
    /// Sağlayıcının ham pencere etiketi (ör. `"Weekly"`, `"5h"`) ya da görünen ad (`"Fable"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etiket: Option<String>,
    /// `false`: pencere var ama başlamadı (sıfırlama yok, kullanım 0; arayüz "Başlamadı" der).
    /// Yoksa ya da `true` ise pencere işliyor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aktif: Option<bool>,
    /// Bu yükte gelmedi, önceki okumadan taşındı (yalnız kısmi köprü yükünde). Taşınan pencere
    /// geçmişe yazılmaz ve tahmine örnek olmaz. Yalnız `true` iken serileştirilir.
    #[serde(default, skip_serializing_if = "yanlis_mi")]
    pub tasindi: bool,
    /// Taşınan pencerenin asıl ölçüldüğü an (yalnız `tasindi` iken yazılır). Taşıma bu andan
    /// en çok [`TASIMA_EN_UZUN_SN`] sürer; zincirleme taşımada yaş sıfırlanmaz.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub olcum_zamani: Option<UtcZaman>,
}

/// Taşınan (yükte gelmeyen) pencere ya da alt sayacın asıl ölçümünden sonra en çok yaşayacağı süre.
pub const TASIMA_EN_UZUN_SN: i64 = 6 * 3600;

/// Ek alt sayaç bilgisi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AltSayac {
    pub kullanilan: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kalan: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uzunluk_dk: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sifirlama: Option<UtcZaman>,
    /// Ham etiket (ör. `"Weekly · Fable"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etiket: Option<String>,
    /// Aynı havuzda bu sayaçla birlikte düşen üst pencere anahtarı (ör. `"hafta"`). Arayüzdeki
    /// kullanılabilir pay `min(alt.kalan, pencereler[ebeveyn].kalan)` ("tavan çentiği").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ebeveyn: Option<String>,
    /// Sayacın ilk görüldüğü an (`kovalar.json` kaydından).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ilk_gorulme: Option<UtcZaman>,
    /// Bu yükte gelmedi, önceki okumadan taşındı; geçmişe yazılmaz. Yalnız `true` iken yazılır.
    #[serde(default, skip_serializing_if = "yanlis_mi")]
    pub tasindi: bool,
    /// Taşınan sayacın asıl ölçüldüğü an (yalnız `tasindi` iken yazılır).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub olcum_zamani: Option<UtcZaman>,
}

/// Tahmin bilgisi (`plan.md §7`).
///
/// `saatlik_hiz` her yöntemde duvar saati hızıdır (saatte pencerenin kesri). `profil_v2`
/// yönteminde ek alanlar dolar; eski okuyucular bunları yok sayar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TahminBilgisi {
    pub durum: TahminDurumu,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etiket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neden: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitis_tahmini: Option<UtcZaman>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitis_erken: Option<UtcZaman>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitis_gec: Option<UtcZaman>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saatlik_hiz: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sifirlanmadan_biter: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gunluk_butce: Option<f64>,
    /// Tahmin yöntemi: `ewma_v1` ya da `profil_v2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yontem: Option<String>,
    /// Tahmine güven (`0..=1`): veri miktarı, profil kapsamı ve bant genişliğinden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guven: Option<f64>,
    /// Etkin (kullanım süren) saatte pencerenin kesri.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aktif_saatlik_hiz: Option<f64>,
    /// Tahmin ufkunda beklenen etkin süre oranı (`0..=1`); `saatlik_hiz = aktif × görev`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gorev_orani: Option<f64>,
    /// Aralıksız bu tempoda bitiş anı; sıfırlamadan önce bitmiyorsa yok.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitis_kesintisiz: Option<UtcZaman>,
    /// Sıfırlama anında beklenen kullanım (`0..=1` kesir) güven aralığı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sifirlamada_kullanim: Option<KullanimAraligi>,
    /// Son artışın görüldüğü an.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub son_artis: Option<UtcZaman>,
    /// Boşta geçen süre (sn); kullanım sürüyorsa `0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bosta_sn: Option<u64>,
    /// Bu dönemde tahmine giren örnek sayısı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ornek: Option<u64>,
}

/// `p10 ≤ p50 ≤ p90` kesirli aralık.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KullanimAraligi {
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TahminDurumu {
    Deneysel,
    Hazir,
    #[default]
    #[serde(other)]
    TahminYok,
}

/// Kota kullanım baskısı etiketi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Baski {
    Rahat,
    Dikkat,
    Kacin,
}

/// Bakiye bilgisi (bakiye tabanlı API'ler için).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BakiyeBilgisi {
    pub para_birimi: String,
    pub toplam: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hibe: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yuklenen: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kullanilabilir: Option<bool>,
}

/// Platforma özgü ek alanlar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EkBilgi {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sifirlama_kredisi: Option<SifirlamaKredisi>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub olagan_kullanim: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_turu: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kredi_bakiye: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sinirsiz_kredi: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_turu: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kampanya_bitis: Option<UtcZaman>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eszamanli_istek: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eszamanli_tavan: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seviye: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muaf: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kalan_istek_baslik: Option<u64>,
    /// Resmî kotası olmayan yerel araçlar (OpenCode, DeepSeek Harness) için kullanım sayacı.
    /// Bu alan doluysa havuz bir kota değil, yalnız sayaçtır: yüzde/pencere yoktur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kullanim: Option<KullanimSayaci>,
}

/// Kotası olmayan yerel bir aracın kullanım sayacı (son 24 saat, son 7 gün, toplam).
///
/// Belirteç sayıları yalnız kaynak açıkça verdiyse doludur (ör. sıkıştırılmış günlükte `None`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KullanimSayaci {
    /// Her zaman `true`: arayüz "kota yok, kullanım sayacı" etiketini gösterir.
    pub kota_yok: bool,
    pub oturum_24s: u64,
    pub oturum_7g: u64,
    pub oturum_toplam: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub belirtec_24s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub belirtec_7g: Option<u64>,
    /// En son oturum etkinliği.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub son_etkinlik: Option<UtcZaman>,
}

/// Codex sıfırlama kredisi özeti.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SifirlamaKredisi {
    pub adet: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub son: Option<UtcZaman>,
}

/// Ham üçüncü taraf hata metni taşımayan sadeleştirilmiş hata yapısı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HataBilgisi {
    pub tur: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_kodu: Option<u16>,
}

/// Pencere süresini (dakika) standart pencere adına çevirir (`plan.md §5.1`).
///
/// Ad yalnız bilinen tam süreler için atanır (5 -> `5dk`, 60 -> `1s`, 300 -> `5s`, 1440 -> `gun`,
/// 10080 -> `hafta`, 43200 -> `ay`); diğerleri `"<N>dk"`. Geniş aralıklar (8 sa -> `5s`) iki farklı
/// pencerenin aynı ada düşüp birbirini ezmesine yol açıyordu.
pub fn pencere_adi_dakikadan(uzunluk_dk: u64) -> String {
    crate::pencere::pencere_anahtari_dakikadan(uzunluk_dk)
}

impl AnlikV2 {
    /// Ebeveyn havuzu olan (iç içe kota) havuzlar için `etkin_kalan_zincir` =
    /// `min(kendi etkin_kalan, ebeveyn etkin_kalan)` doldurur; ebeveyni olmayanlarda temizler.
    pub fn zincirleri_hesapla(&mut self) {
        let etkinler: BTreeMap<String, Option<f64>> = self
            .havuzlar
            .iter()
            .map(|(id, h)| (id.clone(), h.etkin_kalan))
            .collect();
        for (id, havuz) in &mut self.havuzlar {
            let ebeveyn = havuz
                .kesif
                .as_ref()
                .and_then(|k| k.ebeveyn_havuz.as_deref())
                .filter(|e| *e != id.as_str());
            havuz.etkin_kalan_zincir = match ebeveyn {
                Some(e) => match (havuz.etkin_kalan, etkinler.get(e).copied().flatten()) {
                    (Some(k), Some(eb)) => Some(k.min(eb)),
                    (k, eb) => k.or(eb),
                },
                None => None,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ornek_zaman(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("gecerli zaman")
    }

    #[test]
    fn plan_kodu_ham_adlari_sadelestirir() {
        for (ham, kod, gorunen) in [
            ("default_claude_max_20x", "max_20x", "Max 20x"),
            ("Max 5x", "max_5x", "Max 5x"),
            ("claude_max", "max", "Max"),
            ("Ultra", "ultra", "Ultra"),
            ("default_claude_ultra", "ultra", "Ultra"),
            ("claude_pro", "pro", "Pro"),
            ("plus", "plus", "Plus"),
            ("business", "business", "Business"),
            ("claude_team", "team", "Team"),
            ("prolite", "prolite", "Prolite"),
        ] {
            let p = PlanBilgisi::hamdan(ham, PlanKaynagi::Tahmin, PlanGuveni::Kesin).expect(ham);
            assert_eq!(
                (p.kod.as_str(), p.gorunen.as_str()),
                (kod, gorunen),
                "{ham}"
            );
            assert_eq!(p.guven, PlanGuveni::Kesin);
        }
        assert!(plan_kodu("  ").is_none());
        assert!(plan_kodu(&"x".repeat(80)).is_none());
        // Bilinmeyen kaynak değeri belgeyi düşürmez.
        let p: PlanBilgisi = serde_json::from_str(
            r#"{"kod":"pro","gorunen":"Pro","kaynak":"yeni_kaynak","guven":0.5}"#,
        )
        .unwrap();
        assert_eq!(p.kaynak, PlanKaynagi::Tahmin);
        assert_eq!(p.guven, PlanGuveni::Tahmini);
    }

    #[test]
    fn plan_guveni_eski_sayiyi_okur_metin_yazar() {
        let oku = |g: &str| -> PlanGuveni {
            let json = format!(r#"{{"kod":"pro","gorunen":"Pro","kaynak":"tahmin","guven":{g}}}"#);
            serde_json::from_str::<PlanBilgisi>(&json).expect(g).guven
        };
        assert_eq!(oku("0.95"), PlanGuveni::Kesin);
        assert_eq!(oku("0.9"), PlanGuveni::Kesin);
        assert_eq!(oku("0.8"), PlanGuveni::Tahmini);
        assert_eq!(oku("1"), PlanGuveni::Kesin);
        assert_eq!(oku(r#""kesin""#), PlanGuveni::Kesin);
        assert_eq!(oku(r#""tahmini""#), PlanGuveni::Tahmini);
        assert_eq!(oku(r#""yeni_deger""#), PlanGuveni::Tahmini);
        let p = PlanBilgisi::hamdan("Max 5x", PlanKaynagi::AppServer, PlanGuveni::Kesin).unwrap();
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["guven"], "kesin");
        let p = PlanBilgisi::hamdan("pro", PlanKaynagi::Tahmin, PlanGuveni::Tahmini).unwrap();
        assert_eq!(serde_json::to_value(&p).unwrap()["guven"], "tahmini");
    }

    #[test]
    fn ornek_anlik_kadran_sozlesmesini_tasir() {
        let ham = include_str!("../../../apps/arayuz/ornek-anlik.json");
        let anlik: AnlikV2 = serde_json::from_str(ham).expect("ornek-anlik.json");
        assert!(anlik.notlar.is_empty(), "{:?}", anlik.notlar);
        crate::anlik_dogrula(&anlik).expect("ornek doğrulanır");
        let cl = &anlik.havuzlar["claude_max"];
        assert_eq!(cl.plan.as_ref().map(|p| p.guven), Some(PlanGuveni::Tahmini));
        assert_eq!(cl.tempo["hafta"].durum, TempoDurumu::Acikta);
        assert_eq!(cl.tempo["alt:fable"].durum, TempoDurumu::Yedekte);
        let cx = &anlik.havuzlar["codex_plus"];
        assert_eq!(cx.plan.as_ref().map(|p| p.guven), Some(PlanGuveni::Kesin));
        assert_eq!(cx.pencereler["5s"].aktif, Some(false));
        assert!(cx.pencereler["5s"].sifirlama.is_none());
        assert_eq!(cx.pencereler["5s"].etiket.as_deref(), Some("5 saatlik"));
        assert_eq!(anlik.havuzlar["agy_argon"].hata_sayaci, Some(3));
    }

    #[test]
    fn kadran_alanlari_istege_bagli_ve_geri_uyumlu() {
        // Eski havuz (yeni alan yok) okunur; yazımda boş yeni alan çıkmaz.
        let eski = r#"{ "platform": "codex", "etiket": "Codex", "durum": "ok",
            "pencereler": { "hafta": { "uzunluk_dk": 10080, "kullanilan": 0.2, "kalan": 0.8 } } }"#;
        let h: HavuzAnlik = serde_json::from_str(eski).expect("eski havuz");
        assert!(h.tempo.is_empty() && h.hata_sayaci.is_none() && h.durum_sayfasi.is_none());
        assert_eq!(h.pencereler["hafta"].aktif, None);
        let json = serde_json::to_value(&h).unwrap();
        for alan in ["tempo", "hata_sayaci", "durum_sayfasi"] {
            assert!(json.get(alan).is_none(), "{alan}");
        }
        assert!(json["pencereler"]["hafta"].get("aktif").is_none());

        // Yeni alanlar gidiş-dönüş korunur.
        let yeni = r#"{ "platform": "claude", "etiket": "Claude", "durum": "ok",
            "pencereler": {
                "5s": { "uzunluk_dk": 300, "kullanilan": 0.0, "kalan": 1.0, "aktif": false,
                        "etiket": "5 saatlik" } },
            "tempo": { "hafta": { "durum": "yedekte", "fark": -0.08, "siddet": "orta",
                                  "yeter": true, "risk": 0.05 },
                       "alt:fable": { "durum": "acikta", "fark": 0.14, "siddet": "guclu",
                                      "yeter": false, "bitis": "2026-12-04T10:00:00Z", "risk": 0.7 } },
            "hata_sayaci": 2,
            "durum_sayfasi": { "seviye": "kucuk", "baslik": "Yavaşlama",
                               "baglanti": "https://ornek.invalid/durum", "zaman": "2026-12-02T09:00:00Z" } }"#;
        let h: HavuzAnlik = serde_json::from_str(yeni).expect("yeni havuz");
        assert_eq!(h.pencereler["5s"].aktif, Some(false));
        assert_eq!(h.tempo["hafta"].durum, TempoDurumu::Yedekte);
        assert_eq!(h.tempo["hafta"].siddet, TempoSiddeti::Orta);
        assert_eq!(
            h.tempo["alt:fable"].bitis,
            Some(ornek_zaman("2026-12-04T10:00:00Z"))
        );
        assert_eq!(h.hata_sayaci, Some(2));
        assert_eq!(
            h.durum_sayfasi.as_ref().map(|d| d.seviye),
            Some(DurumSeviyesi::Kucuk)
        );
        let geri: HavuzAnlik = serde_json::from_value(serde_json::to_value(&h).unwrap()).unwrap();
        assert_eq!(geri, h);

        // Bilinmeyen tempo/şiddet/seviye değeri belgeyi düşürmez.
        let t: Tempo =
            serde_json::from_str(r#"{ "durum": "uzayda", "siddet": "asiri", "fark": 0.0 }"#)
                .unwrap();
        assert_eq!(
            (t.durum, t.siddet),
            (TempoDurumu::Bilinmiyor, TempoSiddeti::Yok)
        );
        let d: DurumSayfasi =
            serde_json::from_str(r#"{ "seviye": "kritik", "zaman": "2026-12-02T09:00:00Z" }"#)
                .unwrap();
        assert_eq!(d.seviye, DurumSeviyesi::Yok);
    }

    #[test]
    fn yeni_tahmin_ve_tasindi_alanlari_istege_bagli_ve_geri_uyumlu() {
        // Eski biçim (ek alan yok) okunur; yazımda boş ek alan çıkmaz.
        let eski = r#"{ "durum": "deneysel", "etiket": "deneysel", "saatlik_hiz": 0.05,
                        "bitis_tahmini": "2026-12-02T10:00:00Z", "sifirlanmadan_biter": true }"#;
        let t: TahminBilgisi = serde_json::from_str(eski).expect("eski tahmin");
        assert!(t.yontem.is_none() && t.guven.is_none());
        let json = serde_json::to_value(&t).unwrap();
        for alan in [
            "yontem",
            "guven",
            "bitis_kesintisiz",
            "sifirlamada_kullanim",
            "ornek",
        ] {
            assert!(json.get(alan).is_none(), "{alan} yazılmamalı");
        }
        // Yeni alanlar sözleşmedeki adlarla gidip gelir.
        let yeni = TahminBilgisi {
            durum: TahminDurumu::Hazir,
            yontem: Some("profil_v2".to_string()),
            guven: Some(0.7),
            aktif_saatlik_hiz: Some(0.12),
            gorev_orani: Some(0.4),
            bitis_kesintisiz: Some(ornek_zaman("2026-12-02T10:00:00Z")),
            sifirlamada_kullanim: Some(KullanimAraligi {
                p10: 0.5,
                p50: 0.6,
                p90: 0.7,
            }),
            son_artis: Some(ornek_zaman("2026-12-01T22:00:00Z")),
            bosta_sn: Some(0),
            ornek: Some(42),
            ..TahminBilgisi::default()
        };
        let v = serde_json::to_value(&yeni).unwrap();
        assert_eq!(v["sifirlamada_kullanim"]["p50"], 0.6);
        assert_eq!(v["yontem"], "profil_v2");
        assert_eq!(v["ornek"], 42);
        let geri: TahminBilgisi = serde_json::from_value(v).unwrap();
        assert_eq!(geri, yeni);

        // `tasindi` yalnız true iken yazılır; yoksa false okunur.
        let p: PencereOlcum =
            serde_json::from_str(r#"{ "uzunluk_dk": 300, "kullanilan": 0.5, "kalan": 0.5 }"#)
                .unwrap();
        assert!(!p.tasindi);
        assert!(serde_json::to_value(&p).unwrap().get("tasindi").is_none());
        let mut t2 = p.clone();
        t2.tasindi = true;
        assert_eq!(serde_json::to_value(&t2).unwrap()["tasindi"], true);
    }

    #[test]
    fn bilinmeyen_enum_degerleri_tum_anligi_reddetmez() {
        let ham = r#"{
            "sema": 2, "yazan": "cetvel", "surum": "9.9.9",
            "zaman": "2026-11-16T10:00:00Z", "sira": 5,
            "havuzlar": {
                "yeni": {
                    "platform": "yeni", "etiket": "Yeni", "durum": "gelecek_durum",
                    "kaynak": { "tur": "yeni_kaynak", "guven": "yeni_guven",
                                "okuma": "2026-11-16T10:00:00Z", "yas_sn": 3 },
                    "tahmin": { "5s": { "durum": "yeni_tahmin" } }
                }
            }
        }"#;
        let anlik: AnlikV2 = serde_json::from_str(ham).expect("ileri uyumlu ayrıştırma");
        let h = &anlik.havuzlar["yeni"];
        assert_eq!(h.durum, Durum::Bilinmiyor);
        assert_eq!(h.kullanilabilir, Some(false));
        assert!(h.notlar.iter().any(|n| n.contains("gelecek_durum")));
        let k = h.kaynak.as_ref().expect("kaynak");
        assert_eq!(k.tur, KaynakTuru::Bilinmiyor);
        assert_eq!(k.guven, GuvenEtiketi::Bilinmiyor);
        assert_eq!(h.tahmin["5s"].durum, TahminDurumu::TahminYok);
        // Takma ad hâlâ çalışır
        let d: Durum = serde_json::from_str("\"bagli_degil\"").expect("alias");
        assert_eq!(d, Durum::Baglanmadi);
    }

    #[test]
    fn bozuk_havuz_atlanir_not_duser_digerleri_korunur() {
        let ham = r#"{
            "sema": 2, "yazan": "cetvel", "surum": "9.9.9",
            "zaman": "2026-11-16T10:00:00Z", "sira": 7,
            "havuzlar": {
                "codex_plus": { "platform": "codex", "etiket": "Codex", "durum": "ok",
                    "pencereler": { "5s": { "uzunluk_dk": 300, "kullanilan": 0.2, "kalan": 0.8 } } },
                "gelecek": { "platform": 42, "durum": "ok" },
                "baski_yeni": { "platform": "x", "etiket": "X", "durum": "ok",
                    "baski": "panik", "notlar": [] }
            }
        }"#;
        let anlik: AnlikV2 = serde_json::from_str(ham).expect("tüm anlık reddedilmemeli");
        assert_eq!(anlik.sira, 7);
        assert!(anlik.havuzlar.contains_key("codex_plus"));
        assert!(!anlik.havuzlar.contains_key("gelecek"));
        assert_eq!(anlik.notlar.len(), 1);
        assert!(anlik.notlar[0].contains("gelecek"));
        // Bilinmeyen `baski` değeri: alan yok sayılır, havuz korunur ve not düşer.
        let b = &anlik.havuzlar["baski_yeni"];
        assert_eq!(b.baski, None);
        assert!(b.notlar.iter().any(|n| n.contains("baski")));
        // Gidiş-dönüş: okuyucu notları yazılır ve yeniden okunur; boşsa alan hiç yazılmaz.
        let tekrar: AnlikV2 =
            serde_json::from_str(&serde_json::to_string(&anlik).unwrap()).unwrap();
        assert_eq!(tekrar.notlar, anlik.notlar);
        let bos = AnlikV2::yeni(anlik.zaman, 1, BTreeMap::new());
        assert!(!serde_json::to_string(&bos).unwrap().contains("notlar"));
    }

    #[test]
    fn haftalik_sifir_bes_saatlik_yuz_iken_etkin_kalan_sifir_ve_kullanilamaz() {
        let mut pencereler = BTreeMap::new();
        pencereler.insert(
            "5s".to_string(),
            PencereOlcum {
                aktif: None,
                uzunluk_dk: 300,
                kullanilan: 0.0,
                kalan: 1.0,
                sifirlama: None,
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        pencereler.insert(
            "hafta".to_string(),
            PencereOlcum {
                aktif: None,
                uzunluk_dk: 10080,
                kullanilan: 1.0,
                kalan: 0.0,
                sifirlama: Some(ornek_zaman("2026-11-20T07:00:00Z")),
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );

        let mut havuz = HavuzAnlik {
            tempo: Default::default(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "codex".to_string(),
            etiket: "Codex".to_string(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: Some(KaynakBilgisi {
                tur: KaynakTuru::CodexAppServer,
                guven: GuvenEtiketi::ResmiArayuz,
                okuma: ornek_zaman("2026-11-15T18:00:00Z"),
                yas_sn: 0,
                hassasiyet: None,
            }),
            pencereler,
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: None,
            ek: None,
            hata: None,
            notlar: Vec::new(),
            etkin_kalan_zincir: None,
            plan: None,
            kesif: None,
        };

        havuz.hesapla_etkin_durum();

        assert_eq!(havuz.etkin_kalan, Some(0.0));
        assert_eq!(havuz.baglayici_pencere.as_deref(), Some("hafta"));
        assert_eq!(havuz.kullanilabilir, Some(false));
        assert_eq!(havuz.baski, Some(Baski::Kacin));

        let json = serde_json::to_value(&havuz).expect("json");
        assert_eq!(json["etkin_kalan"], 0.0);
        assert_eq!(json["baglayici_pencere"], "hafta");
        assert_eq!(json["kullanilabilir"], false);
    }

    #[test]
    fn iki_pencere_esit_kalan_olunca_uzun_pencere_baglayici_secilir() {
        let mut pencereler = BTreeMap::new();
        pencereler.insert(
            "5s".to_string(),
            PencereOlcum {
                aktif: None,
                uzunluk_dk: 300,
                kullanilan: 0.5,
                kalan: 0.5,
                sifirlama: None,
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        pencereler.insert(
            "hafta".to_string(),
            PencereOlcum {
                aktif: None,
                uzunluk_dk: 10080,
                kullanilan: 0.5,
                kalan: 0.5,
                sifirlama: Some(ornek_zaman("2026-11-20T07:00:00Z")),
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );

        let mut havuz = HavuzAnlik {
            tempo: Default::default(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "codex".to_string(),
            etiket: "Codex".to_string(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: None,
            pencereler,
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: None,
            ek: None,
            hata: None,
            notlar: Vec::new(),
            etkin_kalan_zincir: None,
            plan: None,
            kesif: None,
        };

        havuz.hesapla_etkin_durum();
        assert_eq!(havuz.etkin_kalan, Some(0.5));
        assert_eq!(havuz.baglayici_pencere.as_deref(), Some("hafta"));
        assert_eq!(havuz.kullanilabilir, Some(true));
        assert_eq!(havuz.baski, Some(Baski::Rahat));
    }

    #[test]
    fn durum_bagli_degil_takma_adini_kabul_eder_ve_bakiye_etkin_durum_hesaplar() {
        let durum: Durum = serde_json::from_str(r#""bagli_degil""#).expect("alias deserialize");
        assert_eq!(durum, Durum::Baglanmadi);
        assert_eq!(
            serde_json::to_string(&durum).expect("serialize"),
            r#""baglanmadi""#
        );

        let mut havuz = HavuzAnlik {
            tempo: Default::default(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "deepseek".to_string(),
            etiket: "DeepSeek".to_string(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: None,
            pencereler: BTreeMap::new(),
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: Some(BakiyeBilgisi {
                para_birimi: "USD".to_string(),
                toplam: 10.0,
                hibe: Some(2.0),
                yuklenen: Some(8.0),
                kullanilabilir: Some(false),
            }),
            ek: None,
            hata: None,
            notlar: Vec::new(),
            etkin_kalan_zincir: None,
            plan: None,
            kesif: None,
        };
        havuz.hesapla_etkin_durum();
        assert_eq!(havuz.etkin_kalan, None);
        assert_eq!(havuz.kullanilabilir, Some(false));
        assert_eq!(havuz.baski, Some(Baski::Kacin));

        havuz.bakiye.as_mut().unwrap().kullanilabilir = Some(true);
        havuz.hesapla_etkin_durum();
        assert_eq!(havuz.etkin_kalan, None);
        assert_eq!(havuz.kullanilabilir, Some(true));
        assert_eq!(havuz.baski, Some(Baski::Rahat));
    }
}
