//! Claude Code oturum okuyucusu (`~\.claude`, ya da `CLAUDE_CONFIG_DIR`): platform `claude_dis`.
//!
//! Kaynaklar (salt okuma, kilitlemeden):
//! - `sessions\<pid>.json`: canlı oturum kaydı. Yalnız `pid`, `sessionId`, `procStart`, `status`,
//!   `statusUpdatedAt`, `updatedAt`, `startedAt` okunur (`cwd`, `name` okunmaz). Süreç canlılığı
//!   PID + `procStart` (oluşturma FILETIME'ı) eşleşmesiyle doğrulanır; PID yeniden kullanımı yanıltmaz.
//! - `projects\<proje>\<sessionId>.jsonl`: ana oturum dökümü.
//! - `projects\<proje>\<sessionId>\subagents\agent-<id>.jsonl` ve
//!   `…\subagents\workflows\wf_<id>\agent-<id>.jsonl`: alt ajanlar; yanlarındaki
//!   `agent-<id>.meta.json` (yalnız `agentType`, `spawnDepth`, `model`, `effort`, `finished`,
//!   `toolUseId`; `description` okunmaz) ve `wf_<id>\journal.jsonl` (`type`, `agentId`; `result`
//!   metni okunmaz).
//!
//! Dökümler dev olabilir (178 MB'lık dosya, 8,9 GB toplam): ilk görüşte yalnız son
//! [`ILK_KUYRUK`] okunur, sonra ofsetten devam edilir; tur başına toplam [`TUR_BUTCESI`] bayt.
//! Satırlardan yalnız tür, zaman, model, efor, araç adı/kimliği ve hata bayrağı alınır; ileti
//! metni, başlık (`custom-title`), son istem (`last-prompt`), ajan adı (`agent-name`), `cwd`
//! ayrıştırılmaz bile (serde yalnız bildirilen alanları okur). Bash komut metni yalnız bellekte
//! etkinlik türüne çevrilir.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use kadran_model::UtcZaman;
use serde::Deserialize;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use crate::esnek::{EsnekBool, EsnekMetin, EsnekNesne};
use crate::kayit::{AjanKaydi, Kurallar, olay_oncesi};
use crate::kuyruk::{JsonlKuyruk, KuyrukSinirlari};
use crate::model::{AjanDurumu, Etkinlik, Platform, kisa_ad, model_kimligi};
use crate::model_kimlik::model_ayristir;
use crate::siniflandir::{arac_adi_etkinligi, hata_turu_metinden};
use crate::surec::surec_canli;
use crate::{KaynakDurumu, OkumaSonucu};

const MIB: u64 = 1024 * 1024;
/// İlk görüşte dökümün sonundan okunan bölüm.
pub const ILK_KUYRUK: u64 = 2 * MIB;
/// Tur başına tüm Claude dosyalarından okunacak en çok bayt.
pub const TUR_BUTCESI: u64 = 16 * MIB;
/// Tek dosyadan tek turda okunacak en çok bayt.
const DOSYA_TUR_AZAMI: u64 = 8 * MIB;
/// Klasörlerin tam dolaşma aralığı; arada yalnız sıcak dosyalar yoklanır.
const TAM_TARAMA_SN: i64 = 60;
/// Süreci kapalı oturumun dökümü bu süre içinde yazılmadıysa oturum bitmiş sayılır.
const KAPALI_SUREC_BEKLEME_SN: i64 = 120;
/// İzlenen en çok dosya (bellek sınırı).
const AZAMI_DOSYA: usize = 1024;
/// Araç çağrısı → ajan eşlemesi için en çok girdi.
const LRU_KAPASITE: usize = 4096;
/// `sessions\*.json` en çok bu kadar dosya ve dosya başına bu kadar bayt.
const AZAMI_OTURUM_DOSYASI: usize = 256;
const AZAMI_KUCUK_DOSYA: u64 = 64 * 1024;

/// Kimlik metni güvenli mi (yol karakteri yok, makul uzunluk).
fn kimlik_gecerli(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn ms_zamani(ms: i64) -> Option<UtcZaman> {
    UtcZaman::from_unix_timestamp(ms.div_euclid(1000))
}

fn sistem_zamani(t: SystemTime) -> Option<UtcZaman> {
    let sn = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    UtcZaman::from_unix_timestamp(i64::try_from(sn).ok()?)
}

/// Dosyanın değişim zamanı (tutamaç üzerinden; dizin girdisinin gecikmeli zamanına güvenilmez).
fn degisim_zamani(yol: &Path) -> Option<UtcZaman> {
    std::fs::metadata(yol)
        .and_then(|m| m.modified())
        .ok()
        .and_then(sistem_zamani)
}

fn kucuk_dosya_oku(yol: &Path) -> Option<Vec<u8>> {
    let m = std::fs::metadata(yol).ok()?;
    if !m.is_file() || m.len() > AZAMI_KUCUK_DOSYA {
        return None;
    }
    std::fs::read(yol).ok()
}

/// Sınırlı, ekleme sırasını koruyan eşleme (en eski girdi atılır).
#[derive(Debug, Default)]
struct SinirliHarita {
    harita: HashMap<String, String>,
    sira: VecDeque<String>,
}

impl SinirliHarita {
    fn ekle(&mut self, anahtar: &str, deger: &str) {
        if !kimlik_gecerli_genis(anahtar) {
            return;
        }
        if self
            .harita
            .insert(anahtar.to_string(), deger.to_string())
            .is_none()
        {
            self.sira.push_back(anahtar.to_string());
            while self.sira.len() > LRU_KAPASITE {
                if let Some(eski) = self.sira.pop_front() {
                    self.harita.remove(&eski);
                }
            }
        }
    }

    fn al(&self, anahtar: &str) -> Option<&str> {
        self.harita.get(anahtar).map(String::as_str)
    }

    fn var_mi(&self, anahtar: &str) -> bool {
        self.harita.contains_key(anahtar)
    }
}

/// Araç çağrısı kimlikleri (`toolu_…`) için biraz daha geniş denetim.
fn kimlik_gecerli_genis(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|b| b.is_ascii_graphic() && b != b'\\' && b != b'/')
}

// ---------------------------------------------------------------- satır türleri (beyaz liste)

/// `message.content`: metin (istem) ya da blok dizisi. Yalnız blok türü, araç adı/kimliği, hata
/// bayrağı ve (Bash için) komut alınır.
#[derive(Debug, Default)]
struct IcerikOzeti {
    metin_var: bool,
    bloklar: Vec<Blok>,
}

impl<'de> Deserialize<'de> for IcerikOzeti {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Z;
        impl<'de> Visitor<'de> for Z {
            type Value = IcerikOzeti;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("metin ya da blok dizisi")
            }
            fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(IcerikOzeti {
                    metin_var: true,
                    bloklar: Vec::new(),
                })
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Self::Value, A::Error> {
                let mut o = IcerikOzeti::default();
                while let Some(EsnekNesne(b)) = s.next_element::<EsnekNesne<Blok>>()? {
                    if let Some(b) = b
                        && o.bloklar.len() < 512
                    {
                        o.bloklar.push(b);
                    }
                }
                Ok(o)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                while m.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(IcerikOzeti::default())
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(IcerikOzeti::default())
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(IcerikOzeti::default())
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(IcerikOzeti::default())
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(IcerikOzeti::default())
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(IcerikOzeti::default())
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(IcerikOzeti::default())
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                d.deserialize_any(self)
            }
        }
        d.deserialize_any(Z)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Blok {
    #[serde(rename = "type")]
    tur: EsnekMetin,
    name: EsnekMetin,
    id: EsnekMetin,
    is_error: EsnekBool,
    input: EsnekNesne<AracGirdisi>,
}

/// Yalnız kabuk komutu (bellekte etkinlik türü için; saklanmaz).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AracGirdisi {
    command: EsnekMetin,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ClMesaj {
    model: EsnekMetin,
    stop_reason: EsnekMetin,
    content: IcerikOzeti,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AracSonucu {
    #[serde(rename = "agentId")]
    ajan: EsnekMetin,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ClSatir {
    #[serde(rename = "type")]
    tur: EsnekMetin,
    subtype: EsnekMetin,
    timestamp: EsnekMetin,
    effort: EsnekMetin,
    #[serde(rename = "isSidechain")]
    yan_zincir: EsnekBool,
    #[serde(rename = "isApiErrorMessage")]
    api_hatasi: EsnekBool,
    error: EsnekMetin,
    message: EsnekNesne<ClMesaj>,
    #[serde(rename = "toolUseResult")]
    arac_sonucu: EsnekNesne<AracSonucu>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OturumDosyasi {
    pid: Option<i64>,
    #[serde(rename = "sessionId")]
    oturum: EsnekMetin,
    #[serde(rename = "procStart")]
    surec_baslangic: EsnekMetin,
    status: EsnekMetin,
    #[serde(rename = "statusUpdatedAt")]
    durum_zamani: Option<i64>,
    #[serde(rename = "updatedAt")]
    guncelleme: Option<i64>,
    #[serde(rename = "startedAt")]
    baslama: Option<i64>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
struct MetaOzet {
    #[serde(rename = "agentType")]
    ajan_turu: EsnekMetin,
    #[serde(rename = "spawnDepth")]
    derinlik: Option<i64>,
    model: EsnekMetin,
    effort: EsnekMetin,
    finished: EsnekBool,
    #[serde(rename = "toolUseId")]
    arac_kimligi: EsnekMetin,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct GunlukSatiri {
    #[serde(rename = "type")]
    tur: EsnekMetin,
    #[serde(rename = "agentId")]
    ajan: EsnekMetin,
}

// ---------------------------------------------------------------- okuyucu durumu

#[derive(Debug, Clone, PartialEq, Eq)]
enum DosyaTuru {
    Ana {
        oturum: String,
    },
    Alt {
        oturum: String,
        ajan: String,
        meta: PathBuf,
        gunluk: Option<PathBuf>,
    },
}

impl DosyaTuru {
    fn oturum(&self) -> &str {
        match self {
            DosyaTuru::Ana { oturum } | DosyaTuru::Alt { oturum, .. } => oturum,
        }
    }

    fn yerel(&self) -> String {
        match self {
            DosyaTuru::Ana { oturum } => oturum.clone(),
            DosyaTuru::Alt { oturum, ajan, .. } => format!("{oturum}/{ajan}"),
        }
    }
}

#[derive(Debug, Clone)]
struct Aday {
    yol: PathBuf,
    tur: DosyaTuru,
    degisim: UtcZaman,
}

#[derive(Debug)]
struct ClDosya {
    kuyruk: JsonlKuyruk,
    tur: DosyaTuru,
    kayit: AjanKaydi,
    meta: MetaOzet,
    meta_imza: Option<(u64, Option<SystemTime>)>,
    /// Son turda `AskUserQuestion` gibi kullanıcı bekleyen araç görüldü.
    kullanici_bekliyor: bool,
    /// Dökümün en son büyüdüğü an (ilk görüşte dosya zamanı).
    son_buyume: UtcZaman,
    /// Dosyanın en son yoklandığı an (uyarlanır yoklama).
    son_yoklama: Option<UtcZaman>,
}

/// Uyarlanır yoklama: son [`SICAK_SN`] içinde büyüyen döküm her tur, durgun döküm
/// [`DURGUN_ARALIK_SN`], bitmiş ajanın dökümü [`BITMIS_ARALIK_SN`] aralıkla yoklanır. Canlı ana
/// oturum her tur yoklanır.
const SICAK_SN: i64 = 30;
const DURGUN_ARALIK_SN: i64 = 6;
const BITMIS_ARALIK_SN: i64 = 30;
/// Oturum kaydındaki sürecin canlılığı en geç bu aralıkla yeniden doğrulanır.
const CANLILIK_ARALIK_SN: i64 = 10;

#[derive(Debug, Clone)]
struct CanliOturum {
    /// `busy`, `idle` ya da başka (küçük harf).
    durum: String,
    /// Durumun en son değiştiği an.
    durum_zamani: Option<UtcZaman>,
    baslama: Option<UtcZaman>,
}

/// `sessions\<pid>.json` önbelleği: dosya değişmedikçe yeniden ayrıştırılmaz, süreç canlılığı
/// [`CANLILIK_ARALIK_SN`]'de bir doğrulanır.
#[derive(Debug, Clone)]
struct OturumOnbellek {
    imza: (u64, Option<SystemTime>),
    /// (`sessionId`, pid, `procStart`, durum); geçersiz dosyada `None`.
    kayit: Option<(String, u32, Option<u64>, CanliOturum)>,
    canli: Option<bool>,
    son_denetim: Option<UtcZaman>,
}

/// Claude Code klasörünü yoklayan okuyucu.
#[derive(Debug)]
pub struct ClaudeOkuyucu {
    kok: PathBuf,
    dosyalar: BTreeMap<PathBuf, ClDosya>,
    /// İş akışı günlükleri ve son yoklama anları.
    gunlukler: BTreeMap<PathBuf, (JsonlKuyruk, Option<UtcZaman>)>,
    oturum_onbellek: HashMap<PathBuf, OturumOnbellek>,
    adaylar: Vec<Aday>,
    son_tam_tarama: Option<UtcZaman>,
    /// Bu turun canlı oturumları (`sessionId` → durum); süreci ölmüş olanlar yok.
    canli: HashMap<String, CanliOturum>,
    /// `sessions` klasörü var (yeni Claude Code): canlı listede olmayan oturum kapalıdır.
    oturum_kaydi_var: bool,
    /// Ana döküm yolu önbelleği (`sessionId` → yol); her tam taramada yalnız adaylarla yeniden
    /// kurulur (tüm dökümleri tutup büyümez).
    ana_yollar: HashMap<String, PathBuf>,
    /// Dökümü henüz bulunamayan canlı oturumlar: proje klasörleri her turda yeniden taranmasın.
    ana_yol_yok: HashMap<String, std::time::Instant>,
    /// Araç çağrısı kimliği → çağıran ajanın yerel kimliği (`Agent` aracıyla doğan ebeveyn).
    arac_ebeveyn: SinirliHarita,
    /// Alt ajan kimliği → başlatan ajanın yerel kimliği (`toolUseResult.agentId`).
    ajan_ebeveyn: SinirliHarita,
    /// İş akışı günlüğünde `result` satırı görülen alt ajanlar.
    biten: SinirliHarita,
    /// Son turda okunan toplam bayt (ölçüm için).
    son_okunan_bayt: u64,
}

impl ClaudeOkuyucu {
    /// `kok`: Claude Code ana klasörü (`~\.claude`).
    pub fn yeni(kok: impl Into<PathBuf>) -> Self {
        Self {
            kok: kok.into(),
            dosyalar: BTreeMap::new(),
            gunlukler: BTreeMap::new(),
            oturum_onbellek: HashMap::new(),
            adaylar: Vec::new(),
            son_tam_tarama: None,
            canli: HashMap::new(),
            oturum_kaydi_var: false,
            ana_yollar: HashMap::new(),
            ana_yol_yok: HashMap::new(),
            arac_ebeveyn: SinirliHarita::default(),
            ajan_ebeveyn: SinirliHarita::default(),
            biten: SinirliHarita::default(),
            son_okunan_bayt: 0,
        }
    }

    /// Son turda okunan bayt.
    pub fn son_okunan_bayt(&self) -> u64 {
        self.son_okunan_bayt
    }

    /// İlk görüşte okunmayı bekleyen (bütçe yüzünden ertelenen) dosya var mı.
    pub fn bekleyen_var(&self) -> bool {
        self.dosyalar.values().any(|d| d.kuyruk.bekleyen_var())
            || self
                .adaylar
                .iter()
                .any(|a| !self.dosyalar.contains_key(&a.yol))
    }

    pub fn tara(&mut self, simdi: UtcZaman, kurallar: &Kurallar) -> OkumaSonucu {
        let projeler = self.kok.join("projects");
        if !projeler.is_dir() {
            self.dosyalar.clear();
            self.gunlukler.clear();
            self.adaylar.clear();
            return OkumaSonucu::durum(KaynakDurumu::Bulunamadi);
        }
        self.canli_oturumlari_oku(simdi);

        let tam_tarama_zamani = self
            .son_tam_tarama
            .is_none_or(|t| !(0..TAM_TARAMA_SN).contains(&simdi.fark_sn(t)));
        if tam_tarama_zamani {
            self.adaylar = self.tam_tarama(&projeler, simdi, kurallar.pencere_sn);
            self.son_tam_tarama = Some(simdi);
            let gecerli: HashSet<&PathBuf> = self.adaylar.iter().map(|a| &a.yol).collect();
            self.dosyalar.retain(|yol, _| gecerli.contains(yol));
            let gunlukler: HashSet<PathBuf> = self
                .adaylar
                .iter()
                .filter_map(|a| match &a.tur {
                    DosyaTuru::Alt { gunluk, .. } => gunluk.clone(),
                    DosyaTuru::Ana { .. } => None,
                })
                .collect();
            self.gunlukler.retain(|y, _| gunlukler.contains(y));
        }
        // Tam taramalar arasında açılan canlı oturumun dökümü de hemen izlenir.
        let eksik: Vec<String> = self
            .canli
            .keys()
            .filter(|s| {
                !self
                    .adaylar
                    .iter()
                    .any(|a| matches!(&a.tur, DosyaTuru::Ana { oturum } if oturum == *s))
            })
            .cloned()
            .collect();
        for oturum in eksik {
            if let Some(yol) = self.ana_yol_bul(&projeler, &oturum) {
                self.adaylar.push(Aday {
                    degisim: degisim_zamani(&yol).unwrap_or(simdi),
                    yol,
                    tur: DosyaTuru::Ana { oturum },
                });
            }
        }

        // Öncelik: canlı ana oturumlar, sonra en yeni değişen.
        let mut sira: Vec<Aday> = self.adaylar.clone();
        sira.sort_by(|a, b| {
            let ca = matches!(&a.tur, DosyaTuru::Ana { oturum } if self.canli.contains_key(oturum));
            let cb = matches!(&b.tur, DosyaTuru::Ana { oturum } if self.canli.contains_key(oturum));
            cb.cmp(&ca).then(b.degisim.cmp(&a.degisim))
        });
        sira.truncate(AZAMI_DOSYA);

        let mut butce = TUR_BUTCESI;
        let mut hata_var = false;
        for aday in sira {
            let dosya = self.dosyalar.entry(aday.yol.clone()).or_insert_with(|| {
                let mut kayit =
                    AjanKaydi::yeni(Platform::ClaudeDis, aday.tur.yerel(), olay_oncesi());
                kayit.oturum_yerel = Some(aday.tur.oturum().to_string());
                match &aday.tur {
                    DosyaTuru::Ana { .. } => kayit.ad = "Claude Code".to_string(),
                    DosyaTuru::Alt { .. } => {
                        kayit.alt_ajan = true;
                        kayit.derinlik = 1;
                        kayit.ad = "Alt ajan".to_string();
                    }
                }
                ClDosya {
                    kuyruk: JsonlKuyruk::sinirli(
                        &aday.yol,
                        KuyrukSinirlari::yalniz_kuyruk(ILK_KUYRUK, DOSYA_TUR_AZAMI),
                    ),
                    tur: aday.tur.clone(),
                    kayit,
                    meta: MetaOzet::default(),
                    meta_imza: None,
                    kullanici_bekliyor: false,
                    son_buyume: aday.degisim,
                    son_yoklama: None,
                }
            });
            // Uyarlanır yoklama: durgun ve bitmiş dökümler her tur açılmaz.
            let canli_ana =
                matches!(&dosya.tur, DosyaTuru::Ana { oturum } if self.canli.contains_key(oturum));
            let aralik = if canli_ana || simdi.fark_sn(dosya.son_buyume) <= SICAK_SN {
                0
            } else if dosya.kayit.durum.bitmis_mi() {
                BITMIS_ARALIK_SN
            } else {
                DURGUN_ARALIK_SN
            };
            if !dosya.kuyruk.bekleyen_var()
                && dosya
                    .son_yoklama
                    .is_some_and(|t| (0..aralik).contains(&simdi.fark_sn(t)))
            {
                continue;
            }
            dosya.son_yoklama = Some(simdi);
            let onceki_boy = dosya.kuyruk.son_boy();
            let ilk = !dosya.kuyruk.okundu_mu();
            let meta_yolu = match &dosya.tur {
                DosyaTuru::Alt { meta, .. } => Some(meta.clone()),
                DosyaTuru::Ana { .. } => None,
            };
            if let Some(meta) = meta_yolu {
                meta_tazele(dosya, &meta);
            }
            let yerel = dosya.tur.yerel();
            let ana = matches!(dosya.tur, DosyaTuru::Ana { .. });
            let arac_ebeveyn = &mut self.arac_ebeveyn;
            let ajan_ebeveyn = &mut self.ajan_ebeveyn;
            let ClDosya {
                kuyruk,
                kayit,
                kullanici_bekliyor,
                ..
            } = &mut *dosya;
            let sonuc = kuyruk.oku_isle_butceli(&mut butce, |satir| match satir {
                Some(satir) => satir_isle(
                    kayit,
                    kullanici_bekliyor,
                    satir,
                    ana,
                    &yerel,
                    arac_ebeveyn,
                    ajan_ebeveyn,
                ),
                None => {
                    // Dosya değişti: sayaçlar ve durum baştan kurulur.
                    let mut yeni =
                        AjanKaydi::yeni(Platform::ClaudeDis, yerel.clone(), olay_oncesi());
                    yeni.oturum_yerel = kayit.oturum_yerel.clone();
                    yeni.ad = kayit.ad.clone();
                    yeni.alt_ajan = kayit.alt_ajan;
                    yeni.derinlik = kayit.derinlik;
                    *kayit = yeni;
                }
            });
            if sonuc.is_err() {
                hata_var = true;
            } else if !ilk && dosya.kuyruk.son_boy() != onceki_boy {
                dosya.son_buyume = simdi;
            }
            if butce == 0 {
                break;
            }
        }

        // İş akışı günlükleri: `result` satırı görülen ajan bitmiştir. Süren ajanı olan günlük
        // her tur, yalnız bitmiş ajanları olan günlük seyrek yoklanır.
        let mut gunluk_yollari: BTreeMap<PathBuf, bool> = BTreeMap::new();
        for d in self.dosyalar.values() {
            if let DosyaTuru::Alt {
                gunluk: Some(g),
                ajan,
                ..
            } = &d.tur
            {
                let suruyor = !d.kayit.durum.bitmis_mi() && !self.biten.var_mi(ajan);
                *gunluk_yollari.entry(g.clone()).or_default() |= suruyor;
            }
        }
        for (yol, suruyor) in gunluk_yollari {
            let (kuyruk, son) = self.gunlukler.entry(yol.clone()).or_insert_with(|| {
                (
                    JsonlKuyruk::sinirli(
                        &yol,
                        KuyrukSinirlari::yalniz_kuyruk(ILK_KUYRUK, DOSYA_TUR_AZAMI),
                    ),
                    None,
                )
            });
            let aralik = if suruyor { 0 } else { BITMIS_ARALIK_SN };
            if son.is_some_and(|t| (0..aralik).contains(&simdi.fark_sn(t))) {
                continue;
            }
            *son = Some(simdi);
            let biten = &mut self.biten;
            let _ = kuyruk.oku_isle_butceli(&mut butce, |satir| {
                if let Some(satir) = satir
                    && let Ok(g) = serde_json::from_str::<GunlukSatiri>(satir)
                    && g.tur.as_deref() == Some("result")
                    && let Some(a) = g.ajan.as_deref()
                    && kimlik_gecerli(a)
                {
                    biten.ekle(a, "1");
                }
            });
        }
        self.son_okunan_bayt = TUR_BUTCESI - butce;

        let kayitlar = self.kayitlari_derle(simdi);
        OkumaSonucu {
            durum: if hata_var && kayitlar.is_empty() {
                KaynakDurumu::Okunamadi
            } else {
                KaynakDurumu::Izleniyor
            },
            kayitlar,
        }
    }

    /// `sessions\*.json`: canlı (süreci doğrulanmış) oturumlar. Dosya değişmedikçe yeniden
    /// ayrıştırılmaz; süreç canlılığı [`CANLILIK_ARALIK_SN`]'de bir doğrulanır.
    fn canli_oturumlari_oku(&mut self, simdi: UtcZaman) {
        self.canli.clear();
        let dizin = self.kok.join("sessions");
        let Ok(okuyucu) = std::fs::read_dir(&dizin) else {
            self.oturum_kaydi_var = false;
            self.oturum_onbellek.clear();
            return;
        };
        self.oturum_kaydi_var = true;
        let mut gorulen: HashSet<PathBuf> = HashSet::new();
        for g in okuyucu.flatten().take(AZAMI_OTURUM_DOSYASI) {
            let yol = g.path();
            if yol.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(m) = std::fs::metadata(&yol) else {
                continue;
            };
            let imza = (m.len(), m.modified().ok());
            gorulen.insert(yol.clone());
            let mut o = match self.oturum_onbellek.get(&yol) {
                Some(o) if o.imza == imza => o.clone(),
                _ => OturumOnbellek {
                    imza,
                    kayit: oturum_dosyasi_ayristir(&yol),
                    canli: None,
                    son_denetim: None,
                },
            };
            let Some((oturum, pid, olusturma, durum)) = o.kayit.clone() else {
                self.oturum_onbellek.insert(yol, o);
                continue;
            };
            if o.son_denetim
                .is_none_or(|t| !(0..CANLILIK_ARALIK_SN).contains(&simdi.fark_sn(t)))
            {
                o.canli = surec_canli(pid, olusturma);
                o.son_denetim = Some(simdi);
            }
            // Bilinemeyen (izin) durumda kayıt güvenilir sayılır.
            if o.canli != Some(false) {
                self.canli.insert(oturum, durum);
            }
            self.oturum_onbellek.insert(yol, o);
        }
        self.oturum_onbellek.retain(|y, _| gorulen.contains(y));
    }

    /// Ana dökümü bulur: önce önbellek, sonra proje klasörleri.
    fn ana_yol_bul(&mut self, projeler: &Path, oturum: &str) -> Option<PathBuf> {
        const OLUMSUZ_ONBELLEK_SN: u64 = 10;
        if let Some(y) = self.ana_yollar.get(oturum)
            && y.is_file()
        {
            return Some(y.clone());
        }
        if self
            .ana_yol_yok
            .get(oturum)
            .is_some_and(|t| t.elapsed().as_secs() < OLUMSUZ_ONBELLEK_SN)
        {
            return None;
        }
        let ad = format!("{oturum}.jsonl");
        let bulunan = std::fs::read_dir(projeler)
            .ok()?
            .flatten()
            .filter(|g| g.file_type().is_ok_and(|t| t.is_dir()))
            .map(|g| g.path().join(&ad))
            .find(|y| y.is_file());
        let Some(bulunan) = bulunan else {
            self.ana_yol_yok
                .insert(oturum.to_string(), std::time::Instant::now());
            return None;
        };
        self.ana_yol_yok.remove(oturum);
        self.ana_yollar.insert(oturum.to_string(), bulunan.clone());
        Some(bulunan)
    }

    /// Proje klasörlerini dolaşır; pencere içinde değişen dökümleri ve canlı oturumların ana
    /// dökümlerini aday yapar. Alt ajan klasörlerine yalnız oturum sıcaksa, canlıysa ya da
    /// `subagents` klasörü yakında değiştiyse inilir.
    fn tam_tarama(&mut self, projeler: &Path, simdi: UtcZaman, pencere_sn: i64) -> Vec<Aday> {
        let pencerede = |z: Option<UtcZaman>| z.is_some_and(|z| simdi.fark_sn(z) <= pencere_sn);
        let mut adaylar = Vec::new();
        let Ok(proje_okuyucu) = std::fs::read_dir(projeler) else {
            return adaylar;
        };
        self.ana_yollar.clear();
        self.ana_yol_yok.clear();
        for proje in proje_okuyucu.flatten() {
            if !proje.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let Ok(ic) = std::fs::read_dir(proje.path()) else {
                continue;
            };
            let mut sicak_oturumlar: HashSet<String> = HashSet::new();
            let mut alt_dizinler: Vec<(String, PathBuf)> = Vec::new();
            for g in ic.flatten() {
                let Some(ad) = g.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                let Ok(tur) = g.file_type() else {
                    continue;
                };
                if tur.is_file() {
                    let Some(oturum) = ad.strip_suffix(".jsonl").filter(|s| kimlik_gecerli(s))
                    else {
                        continue;
                    };
                    let yol = g.path();
                    let degisim = degisim_zamani(&yol);
                    let canli = self.canli.contains_key(oturum);
                    if pencerede(degisim) || canli {
                        self.ana_yollar.insert(oturum.to_string(), yol.clone());
                        sicak_oturumlar.insert(oturum.to_string());
                        adaylar.push(Aday {
                            yol,
                            tur: DosyaTuru::Ana {
                                oturum: oturum.to_string(),
                            },
                            degisim: degisim.unwrap_or(simdi),
                        });
                    }
                } else if tur.is_dir() && kimlik_gecerli(&ad) {
                    alt_dizinler.push((ad, g.path()));
                }
            }
            for (oturum, dizin) in alt_dizinler {
                let alt = dizin.join("subagents");
                let canli = self.canli.contains_key(&oturum);
                if !(sicak_oturumlar.contains(&oturum) || canli || pencerede(degisim_zamani(&alt)))
                {
                    continue;
                }
                alt_ajanlari_topla(&alt, &oturum, None, simdi, pencere_sn, &mut adaylar);
                let Ok(wf_okuyucu) = std::fs::read_dir(alt.join("workflows")) else {
                    continue;
                };
                for wf in wf_okuyucu.flatten() {
                    let Some(ad) = wf.file_name().to_str().map(str::to_string) else {
                        continue;
                    };
                    if !ad.starts_with("wf_") || !wf.file_type().is_ok_and(|t| t.is_dir()) {
                        continue;
                    }
                    let wf_yolu = wf.path();
                    let gunluk = wf_yolu.join("journal.jsonl");
                    // Kapalı oturumda eski iş akışları atlanır; canlı oturumda uzun süren ajan
                    // kaçmasın diye hepsine bakılır.
                    if !canli
                        && !pencerede(degisim_zamani(&wf_yolu))
                        && !pencerede(degisim_zamani(&gunluk))
                    {
                        continue;
                    }
                    alt_ajanlari_topla(
                        &wf_yolu,
                        &oturum,
                        Some(gunluk),
                        simdi,
                        pencere_sn,
                        &mut adaylar,
                    );
                }
            }
        }
        adaylar
    }

    /// Okunan dosyalardan yayınlanacak kayıtları üretir (canlı oturum ve bitiş sinyalleri uygulanır).
    fn kayitlari_derle(&self, simdi: UtcZaman) -> Vec<AjanKaydi> {
        let mut sonuc: Vec<AjanKaydi> = Vec::new();
        let mut gorulen_ana: HashSet<String> = HashSet::new();
        for d in self.dosyalar.values() {
            if !d.kuyruk.okundu_mu() {
                continue;
            }
            let mut k = d.kayit.clone();
            match &d.tur {
                DosyaTuru::Ana { oturum } => {
                    gorulen_ana.insert(oturum.clone());
                    let dokum_son = k.son_etkinlik;
                    self.canli_uygula(&mut k, oturum, simdi, Some(dokum_son));
                }
                DosyaTuru::Alt { oturum, ajan, .. } => {
                    k.derinlik = d.meta.derinlik.map(|x| x.clamp(1, 16) as u32).unwrap_or(1);
                    if let Some(r) = d.meta.ajan_turu.as_deref().and_then(kisa_ad) {
                        k.ad = r.clone();
                        k.rol = Some(r);
                    }
                    if k.model.is_none()
                        && let Some(m) = d.meta.model.as_deref()
                        && model_ayristir(m).is_some_and(|b| b.saglayici.is_some())
                    {
                        k.model = model_kimligi(m);
                    }
                    if k.efor.is_none() {
                        k.efor = d.meta.effort.as_deref().and_then(model_kimligi);
                    }
                    let ebeveyn = d
                        .meta
                        .arac_kimligi
                        .as_deref()
                        .and_then(|t| self.arac_ebeveyn.al(t))
                        .or_else(|| self.ajan_ebeveyn.al(ajan))
                        .map(str::to_string)
                        .filter(|e| *e != k.yerel_kimlik)
                        .unwrap_or_else(|| oturum.clone());
                    k.ebeveyn_yerel = Some(ebeveyn);
                    let bitti = self.biten.var_mi(ajan) || d.meta.finished.0 == Some(true);
                    let oturum_kapali = self.oturum_kaydi_var && !self.canli.contains_key(oturum);
                    if !k.durum.bitmis_mi()
                        && (bitti
                            || (oturum_kapali
                                && simdi.fark_sn(k.son_etkinlik) > KAPALI_SUREC_BEKLEME_SN))
                    {
                        let z = k.son_etkinlik;
                        k.bitir(z, AjanDurumu::Bitti, None);
                    }
                }
            }
            sonuc.push(k);
        }
        // Dökümü henüz okunmamış (bütçe) ya da bulunamamış canlı oturum da görünür.
        for (oturum, c) in &self.canli {
            if gorulen_ana.contains(oturum) {
                continue;
            }
            let z = c.durum_zamani.or(c.baslama).unwrap_or(simdi);
            let mut k = AjanKaydi::yeni(Platform::ClaudeDis, oturum.clone(), z);
            k.ad = "Claude Code".to_string();
            k.oturum_yerel = Some(oturum.clone());
            k.baslama = c.baslama.filter(|b| *b <= z).or(Some(z));
            self.canli_uygula(&mut k, oturum, simdi, None);
            sonuc.push(k);
        }
        // Alt ajanını bekleyen ana oturum (ör. uzun iş akışı) askıda değildir: oturumdaki süren
        // alt ajanların en son etkinliği ana oturuma da yansır.
        let mut cocuk_son: HashMap<String, UtcZaman> = HashMap::new();
        for k in sonuc.iter().filter(|k| k.alt_ajan && !k.durum.bitmis_mi()) {
            if let Some(o) = &k.oturum_yerel {
                let e = cocuk_son.entry(o.clone()).or_insert(k.son_etkinlik);
                *e = (*e).max(k.son_etkinlik);
            }
        }
        for k in sonuc.iter_mut().filter(|k| !k.alt_ajan) {
            if k.durum == AjanDurumu::Calisiyor
                && let Some(z) = k.oturum_yerel.as_ref().and_then(|o| cocuk_son.get(o))
                && *z > k.son_etkinlik
            {
                k.son_etkinlik = *z;
            }
        }
        sonuc
    }

    /// Ana oturuma canlı oturum kaydını uygular: `busy` çalışıyor, `idle` bekliyor; süreci
    /// kapanmış oturum bitmiştir. Oturum kaydının durumu yalnız dökümün son olayından sonra
    /// değiştiyse dökümü ezer (`dokum_son`; döküm yoksa `None`): kayıt geride kalmış olabilir.
    fn canli_uygula(
        &self,
        k: &mut AjanKaydi,
        oturum: &str,
        simdi: UtcZaman,
        dokum_son: Option<UtcZaman>,
    ) {
        match self.canli.get(oturum) {
            Some(c) => {
                let kayit_daha_yeni = match (c.durum_zamani, dokum_son) {
                    (_, None) => true,
                    (Some(z), Some(d)) => z > d,
                    (None, Some(_)) => false,
                };
                if let Some(z) = c.durum_zamani {
                    if z > k.son_etkinlik {
                        k.son_etkinlik = z;
                    }
                    if k.baslama.is_none() {
                        k.baslama = c.baslama.filter(|b| *b <= z).or(Some(z));
                    }
                }
                match c.durum.as_str() {
                    "busy" => {
                        // Kullanıcıya soru soran araç (AskUserQuestion) beklerken oturum meşgul görünür.
                        let soru_bekliyor = k.durum == AjanDurumu::Bekliyor
                            && k.etkinlik == Some(Etkinlik::Bekleme);
                        // Durum dökümün son olayından (tur sonu, hata) sonra meşgule döndüyse yeni
                        // tur başlamıştır.
                        if kayit_daha_yeni && !soru_bekliyor && k.durum != AjanDurumu::Calisiyor {
                            k.durum = AjanDurumu::Calisiyor;
                            k.bitis = None;
                            k.hata_turu = None;
                            k.tur_hatasi = None;
                            if k.etkinlik.is_none_or(|e| e == Etkinlik::Bekleme) {
                                k.etkinlik = Some(Etkinlik::Dusunme);
                            }
                        }
                    }
                    "idle"
                        if kayit_daha_yeni
                            && matches!(k.durum, AjanDurumu::Calisiyor | AjanDurumu::Askida) =>
                    {
                        k.durum = AjanDurumu::Bekliyor;
                        k.etkinlik = None;
                    }
                    _ => {}
                }
            }
            // Süreç yok: döküm yakın zamanda yazılmadıysa oturum kapanmıştır.
            None if self.oturum_kaydi_var
                && !k.durum.bitmis_mi()
                && simdi.fark_sn(k.son_etkinlik) > KAPALI_SUREC_BEKLEME_SN =>
            {
                let z = k.son_etkinlik;
                k.bitir(z, AjanDurumu::Bitti, None);
            }
            None => {}
        }
    }
}

/// Oturum kaydını beyaz listeyle ayrıştırır: (`sessionId`, pid, `procStart`, durum).
fn oturum_dosyasi_ayristir(yol: &Path) -> Option<(String, u32, Option<u64>, CanliOturum)> {
    let bayt = kucuk_dosya_oku(yol)?;
    let o = serde_json::from_slice::<OturumDosyasi>(&bayt).ok()?;
    let oturum = o
        .oturum
        .as_deref()
        .filter(|s| kimlik_gecerli(s))?
        .to_string();
    let pid = o.pid.and_then(|p| u32::try_from(p).ok())?;
    let olusturma = o
        .surec_baslangic
        .as_deref()
        .and_then(|s| s.trim().parse::<u64>().ok());
    let durum_zamani = o
        .durum_zamani
        .into_iter()
        .chain(o.guncelleme)
        .max()
        .and_then(ms_zamani);
    Some((
        oturum,
        pid,
        olusturma,
        CanliOturum {
            durum: o.status.as_deref().unwrap_or("").to_ascii_lowercase(),
            durum_zamani,
            baslama: o.baslama.and_then(ms_zamani),
        },
    ))
}

/// `dizin` içindeki `agent-<id>.jsonl` dosyalarından pencere içinde değişenleri aday yapar.
fn alt_ajanlari_topla(
    dizin: &Path,
    oturum: &str,
    gunluk: Option<PathBuf>,
    simdi: UtcZaman,
    pencere_sn: i64,
    adaylar: &mut Vec<Aday>,
) {
    let Ok(okuyucu) = std::fs::read_dir(dizin) else {
        return;
    };
    for g in okuyucu.flatten() {
        let Some(ad) = g.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let Some(ajan) = ad
            .strip_prefix("agent-")
            .and_then(|s| s.strip_suffix(".jsonl"))
            .filter(|s| kimlik_gecerli(s))
        else {
            continue;
        };
        if !g.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let yol = g.path();
        let Some(degisim) = degisim_zamani(&yol) else {
            continue;
        };
        if simdi.fark_sn(degisim) > pencere_sn {
            continue;
        }
        adaylar.push(Aday {
            tur: DosyaTuru::Alt {
                oturum: oturum.to_string(),
                ajan: ajan.to_string(),
                meta: dizin.join(format!("agent-{ajan}.meta.json")),
                gunluk: gunluk.clone(),
            },
            yol,
            degisim,
        });
    }
}

/// Yan `meta.json` değiştiyse yeniden okur (yalnız beyaz listedeki alanlar).
fn meta_tazele(dosya: &mut ClDosya, meta: &Path) {
    let imza = std::fs::metadata(meta)
        .ok()
        .map(|m| (m.len(), m.modified().ok()));
    if imza.is_none() || imza == dosya.meta_imza {
        return;
    }
    dosya.meta_imza = imza;
    if let Some(bayt) = kucuk_dosya_oku(meta)
        && let Ok(m) = serde_json::from_slice::<MetaOzet>(&bayt)
    {
        dosya.meta = m;
    }
}

fn tur_sonu(kayit: &mut AjanKaydi, ana: bool, z: UtcZaman) {
    if ana {
        kayit.tur_bitti_bekliyor(z);
    } else {
        kayit.bitir(z, AjanDurumu::Bitti, None);
    }
}

/// Tek döküm satırını işler.
fn satir_isle(
    kayit: &mut AjanKaydi,
    kullanici_bekliyor: &mut bool,
    satir: &str,
    ana: bool,
    yerel: &str,
    arac_ebeveyn: &mut SinirliHarita,
    ajan_ebeveyn: &mut SinirliHarita,
) {
    let Ok(s) = serde_json::from_str::<ClSatir>(satir) else {
        return;
    };
    // Eski sürümler alt ajan satırlarını ana dökümün içine yazıyordu: ana oturumun durumunu bozmasın.
    if ana && s.yan_zincir.0 == Some(true) {
        return;
    }
    let Some(z) = s
        .timestamp
        .as_deref()
        .and_then(|t| UtcZaman::parse_tarih_veya_zaman(t).ok())
    else {
        // Zaman damgasız satırlar (`data-flow-records`, `custom-title` …) durumu değiştirmez.
        return;
    };
    match s.tur.as_deref().unwrap_or("") {
        "assistant" => {
            let Some(m) = s.message.0 else {
                kayit.zaman_isle(z);
                return;
            };
            if let Some(model) = m
                .model
                .as_deref()
                .filter(|x| !x.starts_with('<'))
                .and_then(model_kimligi)
            {
                kayit.model = Some(model);
            }
            if let Some(e) = s.effort.as_deref().and_then(model_kimligi) {
                kayit.efor = Some(e);
            }
            if s.api_hatasi.0 == Some(true) {
                let ipucu = s.error.as_deref().unwrap_or("");
                kayit.tur_hatasi_isle(z, hata_turu_metinden(ipucu));
                return;
            }
            *kullanici_bekliyor = false;
            let mut son_etkinlik: Option<Etkinlik> = None;
            for b in &m.content.bloklar {
                if b.tur.as_deref() != Some("tool_use") {
                    continue;
                }
                kayit.sayilar.arac += 1;
                let ad = b.name.as_deref().unwrap_or("");
                let komut = b.input.0.as_ref().and_then(|g| g.command.as_deref());
                let e = arac_adi_etkinligi(ad, komut);
                if matches!(ad, "Agent" | "Task") {
                    kayit.sayilar.alt_ajan += 1;
                    if let Some(id) = b.id.as_deref() {
                        arac_ebeveyn.ekle(id, yerel);
                    }
                }
                if e == Etkinlik::Bekleme {
                    *kullanici_bekliyor = true;
                }
                son_etkinlik = Some(e);
            }
            match m.stop_reason.as_deref() {
                Some("tool_use") => {
                    if *kullanici_bekliyor && !kayit.durum.bitmis_mi() {
                        kayit.zaman_isle(z);
                        kayit.durum = AjanDurumu::Bekliyor;
                        kayit.etkinlik = Some(Etkinlik::Bekleme);
                    } else {
                        kayit.etkinlik_isle(z, son_etkinlik.unwrap_or(Etkinlik::Arac));
                    }
                }
                Some("end_turn" | "stop_sequence" | "max_tokens" | "refusal") => {
                    tur_sonu(kayit, ana, z);
                }
                _ => kayit.etkinlik_isle(z, son_etkinlik.unwrap_or(Etkinlik::Yanit)),
            }
        }
        "user" => {
            if let Some(a) = s.arac_sonucu.0.as_ref().and_then(|r| r.ajan.as_deref())
                && kimlik_gecerli(a)
            {
                ajan_ebeveyn.ekle(a, yerel);
            }
            let Some(m) = s.message.0 else {
                kayit.zaman_isle(z);
                return;
            };
            let sonuclar: Vec<&Blok> = m
                .content
                .bloklar
                .iter()
                .filter(|b| b.tur.as_deref() == Some("tool_result"))
                .collect();
            if sonuclar.is_empty() {
                // Yeni istem: tur başlar (metin okunmaz, yalnız varlığı).
                if m.content.metin_var || !m.content.bloklar.is_empty() {
                    *kullanici_bekliyor = false;
                    kayit.basladi(z);
                    kayit.etkinlik = Some(Etkinlik::Dusunme);
                } else {
                    kayit.zaman_isle(z);
                }
            } else {
                kayit.sayilar.arac_hatasi += sonuclar
                    .iter()
                    .filter(|b| b.is_error.0 == Some(true))
                    .count() as u64;
                *kullanici_bekliyor = false;
                // Araç sonucu döndü: model yeniden düşünüyor.
                kayit.etkinlik_isle(z, Etkinlik::Dusunme);
            }
        }
        "api-request" => kayit.etkinlik_isle(z, Etkinlik::Dusunme),
        "system" => match s.subtype.as_deref().unwrap_or("") {
            "stop_hook_summary" => tur_sonu(kayit, ana, z),
            // `api_error` yeniden deneme bildirimidir; tur sürebilir, durum değişmez.
            _ => kayit.zaman_isle(z),
        },
        _ => kayit.zaman_isle(z),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kimlik_denetimi_yol_karakterini_reddeder() {
        assert!(kimlik_gecerli("3f135099-c510-5e10-676f-66a6bcea46ef"));
        assert!(kimlik_gecerli("a829b1c2d3e4f5a6b"));
        assert!(!kimlik_gecerli("..\\gizli"));
        assert!(!kimlik_gecerli("a/b"));
        assert!(!kimlik_gecerli(""));
        assert!(!kimlik_gecerli(&"a".repeat(200)));
    }

    #[test]
    fn sinirli_harita_kapasiteyi_asmaz() {
        let mut h = SinirliHarita::default();
        for i in 0..(LRU_KAPASITE + 100) {
            h.ekle(&format!("toolu_{i}"), "x");
        }
        assert_eq!(h.harita.len(), LRU_KAPASITE);
        assert!(!h.var_mi("toolu_0"));
        assert!(h.var_mi(&format!("toolu_{}", LRU_KAPASITE + 99)));
        h.ekle("a/b", "x");
        assert!(!h.var_mi("a/b"));
    }

    #[test]
    fn satir_turleri_durum_makinesi() {
        let z = |s: u32| format!("2026-12-01T10:00:{s:02}.123Z");
        let mut k = AjanKaydi::yeni(
            Platform::ClaudeDis,
            "s1",
            UtcZaman::parse_tarih_veya_zaman("2026-12-01T09:00:00Z").unwrap(),
        );
        let mut bek = false;
        let mut ae = SinirliHarita::default();
        let mut je = SinirliHarita::default();
        let mut isle = |k: &mut AjanKaydi, satir: String| {
            satir_isle(k, &mut bek, &satir, true, "s1", &mut ae, &mut je);
        };
        isle(
            &mut k,
            format!(
                r#"{{"type":"user","timestamp":"{}","message":{{"role":"user","content":"GIZLI_ISTEM"}}}}"#,
                z(1)
            ),
        );
        assert_eq!(k.durum, AjanDurumu::Calisiyor);
        isle(
            &mut k,
            format!(
                r#"{{"type":"assistant","timestamp":"{}","effort":"xhigh","message":{{"model":"claude-opus-5-5","stop_reason":"tool_use","content":[{{"type":"tool_use","id":"toolu_1","name":"Bash","input":{{"command":"cargo test --gizli"}}}}]}}}}"#,
                z(2)
            ),
        );
        assert_eq!(k.etkinlik, Some(Etkinlik::Test));
        assert_eq!(k.model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(k.efor.as_deref(), Some("xhigh"));
        assert_eq!(k.sayilar.arac, 1);
        isle(
            &mut k,
            format!(
                r#"{{"type":"user","timestamp":"{}","message":{{"content":[{{"type":"tool_result","tool_use_id":"toolu_1","is_error":true,"content":"GIZLI_CIKTI"}}]}}}}"#,
                z(3)
            ),
        );
        assert_eq!(k.sayilar.arac_hatasi, 1);
        assert_eq!(k.etkinlik, Some(Etkinlik::Dusunme));
        isle(
            &mut k,
            format!(
                r#"{{"type":"assistant","timestamp":"{}","message":{{"model":"claude-opus-5-5","stop_reason":"end_turn","content":[{{"type":"text","text":"GIZLI_YANIT"}}]}}}}"#,
                z(4)
            ),
        );
        assert_eq!(k.durum, AjanDurumu::Bekliyor);
        // Sentetik API hatası iletisi: hata ve tür.
        isle(
            &mut k,
            format!(
                r#"{{"type":"user","timestamp":"{}","message":{{"content":[{{"type":"text","text":"x"}}]}}}}"#,
                z(5)
            ),
        );
        isle(
            &mut k,
            format!(
                r#"{{"type":"assistant","timestamp":"{}","isApiErrorMessage":true,"error":"rate_limit","message":{{"model":"<synthetic>","content":[{{"type":"text","text":"API Error"}}]}}}}"#,
                z(6)
            ),
        );
        assert_eq!(k.durum, AjanDurumu::Hata);
        assert_eq!(k.hata_turu, Some(crate::HataTuru::HizSiniri));
        assert_eq!(
            k.model.as_deref(),
            Some("claude-opus-5-5"),
            "sentetik model yazılmaz"
        );
        // Zaman damgasız satır ve bozuk satır durumu değiştirmez.
        isle(
            &mut k,
            r#"{"type":"custom-title","customTitle":"GIZLI_BASLIK"}"#.to_string(),
        );
        isle(&mut k, "{bozuk".to_string());
        assert_eq!(k.durum, AjanDurumu::Hata);
        // Ana dökümdeki yan zincir (eski sürüm alt ajan) satırı ana oturumu etkilemez.
        isle(
            &mut k,
            format!(
                r#"{{"type":"user","timestamp":"{}","isSidechain":true,"message":{{"content":"x"}}}}"#,
                z(7)
            ),
        );
        assert_eq!(k.durum, AjanDurumu::Hata);
    }
}
