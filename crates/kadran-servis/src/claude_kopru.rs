use std::collections::BTreeMap;

use kadran_model::{
    AltSayac, BakiyeBilgisi, Durum, EkBilgi, GuvenEtiketi, HavuzAnlik, KaynakBilgisi, KaynakTuru,
    PencereOlcum, PlanBilgisi, PlanGuveni, PlanKaynagi, TASIMA_EN_UZUN_SN, UtcZaman,
    pencere_anahtari, slug,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// İki Claude sohbetinin aynı 2 dakika içinde köprü sorgusu tekrarlamasını engelleyen varsayılan kira süresi.
pub const VARSAYILAN_KIRA_SURE_SN: u64 = 120;
const EN_FAZLA_KIRA_SURE_SN: u64 = 600;
const OAUTH_ONCELIK_ESIGI_SN: i64 = 120;
const OKUMA_GELECEK_TOLERANSI_SN: i64 = 60;
const OKUMA_EN_ESKI_SN: i64 = 3600;

#[derive(Debug, Error)]
pub enum ClaudeKopruHatasi {
    #[error("Geçersiz yüzde değeri: {0}")]
    GecersizYuzde(String),
    #[error("Geçersiz sıfırlama zamanı: {0}")]
    GecersizZaman(String),
    #[error("Geçerli pencere verisi bulunamadı")]
    EksikPencere,
    #[error("Desteklenmeyen Claude köprü yükü: {0}")]
    GecersizBicim(String),
}

/// İstemcinin `POST /v1/claude/kira` (veya `/v1/kopru/claude/kira`) isteği.
#[derive(Debug, Clone, Deserialize)]
pub struct KiraIstegi {
    pub istemci: String,
    #[serde(default)]
    pub sure_sn: Option<u64>,
}

/// Kira talebine dönen yanıt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KiraSonucu {
    pub verildi: bool,
    pub sahip: String,
    pub bitis: UtcZaman,
    pub kalan_sn: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neden: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AktifKira {
    pub istemci: String,
    pub baslangic: UtcZaman,
    pub bitis: UtcZaman,
}

/// İki Claude sohbetinin aynı pencerede arka arkaya `oauth/usage` çağırmasını önleyen kira yöneticisi.
#[derive(Debug, Clone)]
pub struct KiraYoneticisi {
    varsayilan_sure_sn: u64,
    aktif: Option<AktifKira>,
}

impl Default for KiraYoneticisi {
    fn default() -> Self {
        Self::yeni(VARSAYILAN_KIRA_SURE_SN)
    }
}

impl KiraYoneticisi {
    pub fn yeni(varsayilan_sure_sn: u64) -> Self {
        Self {
            varsayilan_sure_sn: varsayilan_sure_sn.clamp(10, EN_FAZLA_KIRA_SURE_SN),
            aktif: None,
        }
    }

    pub fn talep_et(
        &mut self,
        istemci: &str,
        istenen_sure_sn: Option<u64>,
        simdi: UtcZaman,
    ) -> KiraSonucu {
        let temiz_istemci = istemci.trim();
        if temiz_istemci.is_empty() {
            return KiraSonucu {
                verildi: false,
                sahip: String::new(),
                bitis: simdi,
                kalan_sn: 0,
                neden: Some("istemci adı boş olamaz".to_string()),
            };
        }

        if let Some(mevcut) = &self.aktif {
            let kalan = mevcut.bitis.fark_sn(simdi);
            if kalan > 0 && mevcut.istemci != temiz_istemci {
                return KiraSonucu {
                    verildi: false,
                    sahip: mevcut.istemci.clone(),
                    bitis: mevcut.bitis,
                    kalan_sn: kalan as u64,
                    neden: Some("başka bir sohbet aktif kiraya sahip".to_string()),
                };
            }
        }

        let sure = istenen_sure_sn
            .unwrap_or(self.varsayilan_sure_sn)
            .clamp(5, EN_FAZLA_KIRA_SURE_SN);
        let bitis = simdi.ekle_sn(sure as i64);
        self.aktif = Some(AktifKira {
            istemci: temiz_istemci.to_string(),
            baslangic: simdi,
            bitis,
        });

        KiraSonucu {
            verildi: true,
            sahip: temiz_istemci.to_string(),
            bitis,
            kalan_sn: sure,
            neden: None,
        }
    }

    pub fn aktif_kira(&self, simdi: UtcZaman) -> Option<&AktifKira> {
        self.aktif.as_ref().filter(|k| k.bitis.fark_sn(simdi) > 0)
    }
}

struct AyristirilmisClaude {
    havuz_id: String,
    kaynak_turu: KaynakTuru,
    /// Yetkili tam yük (`oauth_usage` / `get_usage`): pencere kümesinin tamamını taşır.
    yetkili: bool,
    hassasiyet: f64,
    okuma: UtcZaman,
    pencereler: BTreeMap<String, PencereOlcum>,
    alt_sayaclar: BTreeMap<String, AltSayac>,
    bakiye: Option<BakiyeBilgisi>,
    plan_turu: Option<String>,
    olagan_kullanim: Option<bool>,
    /// Bozuk olduğu için atlanan pencerelerin notları (diğer pencereler yine uygulanır).
    atlanan: Vec<String>,
}

/// Köprü yükündeki havuz kimliği kalıbı: `claude_[a-z0-9_]{1,32}` (yoklanan havuz adlarıyla çakışmaz).
pub fn kopru_havuz_kimligi_gecerli_mi(id: &str) -> bool {
    id.strip_prefix("claude_").is_some_and(|govde| {
        (1..=32).contains(&govde.len())
            && govde
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

/// Yükte gelmeyen pencereler/alt sayaçlar ve bakiye önceki havuzdan taşınır (ör. statusLine
/// yalnız `five_hour` gönderdi; haftalık %0 kaybolup 5s %70 "rahat" göstermesin). Kurallar:
///
/// - Yalnız sıfırlaması bilinen ve henüz geçmemiş öğe taşınır; `sifirlama = None` (hesaplanmış,
///   süresi dolmuş) öğe hiçbir zaman taşınmaz: yoksa süresiz taşınır (Ultra hayalet 5s).
/// - Yetkili tam yükte (`oauth_usage` / `get_usage`) olmayan **pencere** taşınmaz: plan o
///   pencereyi artık vermiyor demektir. Alt sayaçlar yine taşınır (kota-bandi yetkili yükte de
///   yalnız `five_hour`/`seven_day` gönderir).
/// - Taşıma, öğenin asıl ölçümünden ([`PencereOlcum::olcum_zamani`]) en çok
///   [`TASIMA_EN_UZUN_SN`] sürer; zincirleme taşımada yaş sıfırlanmaz (yalnız kısmi yük gelirse
///   bayat değer günlerce yaşamasın).
/// - Taşınan öğe `tasindi = true` işaretlenir; geçmişe yazılmaz, tahmine örnek olmaz.
fn eksik_alanlari_tasi(havuz: &mut HavuzAnlik, eski: &HavuzAnlik, simdi: UtcZaman, yetkili: bool) {
    let eski_okuma = eski.kaynak.as_ref().map(|k| k.okuma);
    // Asıl ölçüm anı: taşınmışsa kendi kaydı, değilse eski yükün okuma anı.
    let olcum_ani = |tasindi: bool, kayit: Option<UtcZaman>| -> Option<UtcZaman> {
        if tasindi {
            kayit.or(eski_okuma)
        } else {
            eski_okuma
        }
    };
    let tasinabilir = |sifirlama: Option<UtcZaman>, olcum: Option<UtcZaman>| {
        sifirlama.is_some_and(|z| simdi.fark_sn(z) < 0)
            && olcum.is_some_and(|o| simdi.fark_sn(o) <= TASIMA_EN_UZUN_SN)
    };
    // 5 sa'siz planda (Ultra) yükte olmayan 5 sa penceresi hiç üretilmez (hayalet 5s).
    let bes_saatsiz = eski.plan.as_ref().is_some_and(PlanBilgisi::bes_saatsiz_mi);
    if !yetkili {
        for (ad, olcum) in &eski.pencereler {
            if bes_saatsiz && ad == "5s" {
                continue;
            }
            let ani = olcum_ani(olcum.tasindi, olcum.olcum_zamani);
            if !havuz.pencereler.contains_key(ad) && tasinabilir(olcum.sifirlama, ani) {
                let mut kopya = olcum.clone();
                kopya.tasindi = true;
                kopya.olcum_zamani = ani;
                havuz.pencereler.insert(ad.clone(), kopya);
                let yas_dk = ani.map_or(0, |a| simdi.fark_sn(a).max(0) / 60);
                havuz.notlar.push(format!(
                    "{ad}: bu yükte yok, önceki okumadan taşındı ({yas_dk} dk önce)"
                ));
            }
        }
    }
    for (ad, sayac) in &eski.alt_sayaclar {
        let ani = olcum_ani(sayac.tasindi, sayac.olcum_zamani);
        if !havuz.alt_sayaclar.contains_key(ad) && tasinabilir(sayac.sifirlama, ani) {
            let mut kopya = sayac.clone();
            kopya.tasindi = true;
            kopya.olcum_zamani = ani;
            havuz.alt_sayaclar.insert(ad.clone(), kopya);
        }
    }
    if havuz.bakiye.is_none() && eski.bakiye.is_some() {
        havuz.bakiye = eski.bakiye.clone();
        if let (Some(ek), Some(eski_ek)) = (havuz.ek.as_mut(), eski.ek.as_ref()) {
            ek.kredi_bakiye = ek
                .kredi_bakiye
                .take()
                .or_else(|| eski_ek.kredi_bakiye.clone());
        }
    }
}

/// `POST /v1/claude` (ve `/v1/kopru/claude`) ile gelen veriyi doğrular ve havuzu günceller.
///
/// Dönüşteki `bool` değer verinin gerçekten uygulandığını (`true`), yoksa daha yüksek
/// hassasiyetli taze bir `oauth_usage` kaydı korunarak atlandığını (`false`) belirtir.
pub fn claude_havuzu_guncelle(
    mevcut: Option<&HavuzAnlik>,
    ham: Value,
    simdi: UtcZaman,
) -> Result<(HavuzAnlik, bool), ClaudeKopruHatasi> {
    claude_havuzu_guncelle_ipuclu(mevcut, ham, simdi, None)
}

/// [`claude_havuzu_guncelle`] + plan çıkarımı için profil önbelleği ipucu.
pub fn claude_havuzu_guncelle_ipuclu(
    mevcut: Option<&HavuzAnlik>,
    ham: Value,
    simdi: UtcZaman,
    ipucu: Option<&ClaudeProfilIpucu>,
) -> Result<(HavuzAnlik, bool), ClaudeKopruHatasi> {
    let yeni = claude_yuku_ayristir(ham, simdi)?;

    if let Some(eski) = mevcut
        && let Some(eski_kaynak) = &eski.kaynak
    {
        let eski_hassasiyet = eski_kaynak.hassasiyet.unwrap_or(1.0);
        let yeni_daha_kaba = yeni.hassasiyet > eski_hassasiyet + 0.2;
        let taze = simdi.fark_sn(eski_kaynak.okuma) <= OAUTH_ONCELIK_ESIGI_SN;
        let tukendi = yeni
            .pencereler
            .values()
            .any(|p| p.kalan <= 0.0 || p.kullanilan >= 1.0);
        let sifirlandi = yeni.pencereler.iter().any(|(ad, yp)| {
            eski.pencereler
                .get(ad)
                .and_then(|ep| ep.sifirlama)
                .zip(yp.sifirlama)
                .is_some_and(|(es, ys)| (ys.fark_sn(es)).abs() > 60)
        });

        if yeni_daha_kaba && taze && !tukendi && !sifirlandi {
            return Ok((eski.clone(), false));
        }
    }

    let mut notlar = Vec::new();
    if let Some(eski) = mevcut {
        for (pencere_ad, yeni_olcum) in &yeni.pencereler {
            if let Some(eski_olcum) = eski.pencereler.get(pencere_ad)
                && let (Some(es), Some(ys)) = (eski_olcum.sifirlama, yeni_olcum.sifirlama)
                && (ys.fark_sn(es)).abs() <= 60
                && yeni_olcum.kullanilan + 1e-6 < eski_olcum.kullanilan
            {
                notlar.push(format!("{pencere_ad}: geri gitti"));
            }
        }
    }

    let yuk_plani = yeni.plan_turu.clone();
    let mut ek = EkBilgi {
        olagan_kullanim: yeni.olagan_kullanim,
        plan_turu: yeni.plan_turu,
        ..EkBilgi::default()
    };
    if let Some(bakiye) = &yeni.bakiye {
        ek.kredi_bakiye = Some(format!("{:.2} {}", bakiye.toplam, bakiye.para_birimi));
    }

    let mut havuz = HavuzAnlik {
        tempo: Default::default(),
        hata_sayaci: None,
        durum_sayfasi: None,
        platform: "claude".to_string(),
        // Kullanıcıya abonelik adı gösterilmez: "claude_max" havuzunun etiketi yalnız "Claude".
        etiket: if yeni.havuz_id == "claude_max" {
            "Claude".to_string()
        } else {
            format!("Claude ({})", yeni.havuz_id)
        },
        durum: Durum::Ok,
        etkin_kalan: None,
        baglayici_pencere: None,
        kullanilabilir: None,
        kaynak: Some(KaynakBilgisi {
            tur: yeni.kaynak_turu,
            guven: GuvenEtiketi::ResmiArayuz,
            okuma: yeni.okuma,
            yas_sn: simdi.fark_sn(yeni.okuma).max(0) as u64,
            hassasiyet: Some(yeni.hassasiyet),
        }),
        pencereler: yeni.pencereler,
        alt_sayaclar: yeni.alt_sayaclar,
        tahmin: BTreeMap::new(),
        baski: None,
        bakiye: yeni.bakiye,
        ek: Some(ek),
        hata: None,
        notlar,
        kesif: None,
        etkin_kalan_zincir: None,
        plan: None,
    };
    havuz.notlar.extend(yeni.atlanan);
    if let Some(eski) = mevcut {
        eksik_alanlari_tasi(&mut havuz, eski, simdi, yeni.yetkili);
    }
    pencere_isaretlerini_guncelle(&mut havuz);
    havuz.plan = claude_plani_belirle(&havuz, mevcut, yuk_plani.as_deref(), yeni.yetkili, ipucu);

    havuz.hesapla_etkin_durum();
    Ok((havuz, true))
}

/// `~/.claude.json` (`oauthAccount`) profil önbelleğinden plan ipucu. Yalnız iki alan okunur
/// (e-posta, ad, kimlikler okunmaz). Claude Code bunu kendi zamanında yeniler: plan değişince
/// bayat kalabilir (Ultra'ya geçişte hâlâ `max_20x` der), bu yüzden yalnız destekleyici ipucudur.
/// Kimlik bilgisi dosyası (`.credentials.json`) hiçbir zaman okunmaz.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClaudeProfilIpucu {
    /// `organizationType` (ör. `claude_max`).
    pub organizasyon_turu: Option<String>,
    /// `organizationRateLimitTier` (ör. `default_claude_max_20x`).
    pub hiz_kademesi: Option<String>,
}

/// Plan kodu bilinen bir kademe mi (tanınmayan ham ad ipucu sayılmaz)?
fn bilinen_plan_kodu(kod: &str) -> bool {
    matches!(
        kod,
        "ultra"
            | "max_20x"
            | "max_5x"
            | "max"
            | "pro"
            | "free"
            | "team"
            | "enterprise"
            | "edu"
            | "business"
    )
}

impl ClaudeProfilIpucu {
    /// `~/.claude.json` içeriğinden ipucu. Diğer alanlar ayrıştırılıp atılır (saklanmaz).
    pub fn json_den(icerik: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct Kok {
            #[serde(rename = "oauthAccount")]
            hesap: Option<Hesap>,
        }
        #[derive(Deserialize)]
        struct Hesap {
            #[serde(rename = "organizationType")]
            tur: Option<String>,
            #[serde(rename = "organizationRateLimitTier")]
            kademe: Option<String>,
        }
        let kisa = |s: Option<String>| s.filter(|v| !v.is_empty() && v.len() <= 64);
        let hesap = serde_json::from_str::<Kok>(icerik).ok()?.hesap?;
        let ipucu = Self {
            organizasyon_turu: kisa(hesap.tur),
            hiz_kademesi: kisa(hesap.kademe),
        };
        (ipucu.organizasyon_turu.is_some() || ipucu.hiz_kademesi.is_some()).then_some(ipucu)
    }

    /// İpucundan plan: önce ayrıntılı kademe, tanınmazsa organizasyon türü.
    pub fn plan(&self, guven: PlanGuveni) -> Option<PlanBilgisi> {
        [
            self.hiz_kademesi.as_deref(),
            self.organizasyon_turu.as_deref(),
        ]
        .into_iter()
        .flatten()
        .filter_map(|h| PlanBilgisi::hamdan(h, PlanKaynagi::ProfilOnbellegi, guven))
        .find(|p| bilinen_plan_kodu(&p.kod))
    }
}

/// Claude havuzunun planı. Sıra:
/// 1. Yükte plan bilgisi (`plan_turu` / `plan`) → `kullanim_yaniti`.
/// 2. Yetkili tam yükte 5 sa penceresi varsa plan 5 sa'lidir: kademeyi profil ipucu verir.
/// 3. Yetkili yükte 5 sa yok ama haftalık bu yükte arttıysa (kullanım sürüyor; 5 sa'li planda
///    5 sa penceresi de çalışır ve yükte olurdu) → 5 sa'siz plan (`ultra`, `tahmin`).
/// 4. Kanıt yoksa (boşta, kısmi yük) önceki plan korunur, yoksa düşük güvenli profil ipucu.
fn claude_plani_belirle(
    havuz: &HavuzAnlik,
    eski: Option<&HavuzAnlik>,
    yuk_plani: Option<&str>,
    yetkili: bool,
    ipucu: Option<&ClaudeProfilIpucu>,
) -> Option<PlanBilgisi> {
    let gercek = |ad: &str| havuz.pencereler.get(ad).filter(|p| !p.tasindi);
    // Çapraz denetim: 5 sa'siz plan (Ultra) etiketi varken işleyen (başlamış) 5 sa penceresi.
    let isleyen_5s = gercek("5s")
        .is_some_and(|p| p.aktif != Some(false) && (p.sifirlama.is_some() || p.kullanilan > 0.0));
    if let Some(p) = yuk_plani
        .and_then(|h| PlanBilgisi::hamdan(h, PlanKaynagi::KullanimYaniti, PlanGuveni::Kesin))
    {
        return Some(if p.bes_saatsiz_mi() && isleyen_5s {
            dogrulama_bekleyen_ultra(p.kaynak)
        } else {
            p
        });
    }
    let eski_plan = eski.and_then(|e| e.plan.clone());
    let zayif_ipucu = ipucu.and_then(|i| i.plan(PlanGuveni::Tahmini));
    if !yetkili {
        return eski_plan.or(zayif_ipucu);
    }
    if gercek("5s").is_some() {
        let bes_saatli = zayif_ipucu
            .clone()
            .filter(|p| !p.bes_saatsiz_mi())
            .or(eski_plan.clone().filter(|p| !p.bes_saatsiz_mi()));
        if bes_saatli.is_some() || !isleyen_5s {
            return bes_saatli;
        }
        // Yalnız Ultra etiketi var ama 5 sa penceresi işliyor: doğrulanana dek bekleyen Ultra.
        return eski_plan
            .or(zayif_ipucu)
            .filter(PlanBilgisi::bes_saatsiz_mi)
            .map(|p| dogrulama_bekleyen_ultra(p.kaynak));
    }
    let Some(hafta) = gercek("hafta") else {
        return eski_plan.or(zayif_ipucu);
    };
    let artti = eski
        .and_then(|e| e.pencereler.get("hafta"))
        .is_some_and(|e| {
            let ayni_donem = e
                .sifirlama
                .zip(hafta.sifirlama)
                .is_some_and(|(a, b)| b.fark_sn(a).abs() <= 600);
            ayni_donem && hafta.kullanilan > e.kullanilan + 1e-6
        });
    if artti {
        let ipucu_ultra = zayif_ipucu
            .as_ref()
            .is_some_and(PlanBilgisi::bes_saatsiz_mi);
        return Some(PlanBilgisi {
            kod: "ultra".to_string(),
            gorunen: kadran_model::plan_gorunen_ad("ultra"),
            kaynak: PlanKaynagi::Tahmin,
            guven: if ipucu_ultra {
                PlanGuveni::Kesin
            } else {
                PlanGuveni::Tahmini
            },
        });
    }
    eski_plan.or(zayif_ipucu)
}

/// Pencerelerin türetilmiş işaretleri (idempotent; her yayında çağrılır):
/// - Kullanılmamış oturum penceresi (`5s`, kullanım 0, sıfırlama yok) `aktif: false`
///   ("Başlamadı"); kullanım ya da sıfırlama gelince işaret kalkar.
/// - Standart olmayan süreli pencerede etiket yoksa görünen süre (`480` dk → `"8 saatlik"`).
pub fn pencere_isaretlerini_guncelle(havuz: &mut HavuzAnlik) {
    for (ad, p) in &mut havuz.pencereler {
        let baslamadi = ad == "5s" && !p.tasindi && p.sifirlama.is_none() && p.kullanilan <= 0.0;
        if baslamadi {
            p.aktif = Some(false);
        } else if p.aktif == Some(false) {
            p.aktif = None;
        }
        if p.etiket.is_none() && !kadran_model::standart_pencere_mi(ad) {
            p.etiket = kadran_model::pencere_suresi_etiketi(p.uzunluk_dk);
        }
    }
}

/// Ultra etiketi ile işleyen 5 sa penceresi çeliştiğinde gösterilen plan.
fn dogrulama_bekleyen_ultra(kaynak: PlanKaynagi) -> PlanBilgisi {
    PlanBilgisi {
        kod: "ultra".to_string(),
        gorunen: "Ultra · doğrulama bekleniyor".to_string(),
        kaynak,
        guven: PlanGuveni::Tahmini,
    }
}

/// Sıfırlama saati geçmiş pencereleri sıfırlanmış (`kullanilan: 0.0`, `Hesap`) kabul eder.
/// Pencere işaretlerini de ([`pencere_isaretlerini_guncelle`]) tazeler.
pub fn suresi_dolan_pencereleri_hesapla(havuz: &mut HavuzAnlik, simdi: UtcZaman) -> bool {
    let mut degisti = false;
    for (pencere_ad, olcum) in &mut havuz.pencereler {
        if let Some(sifirlama) = olcum.sifirlama
            && simdi.fark_sn(sifirlama) >= 0
        {
            olcum.kullanilan = 0.0;
            olcum.kalan = 1.0;
            olcum.sifirlama = None;
            degisti = true;
            let not = format!("{pencere_ad}: sıfırlama saati geçti, hesaplandı");
            if !havuz.notlar.contains(&not) {
                havuz.notlar.push(not);
            }
        }
    }
    if degisti {
        if let Some(kaynak) = &mut havuz.kaynak {
            kaynak.tur = KaynakTuru::Hesap;
            kaynak.guven = GuvenEtiketi::Tahmini;
            kaynak.yas_sn = 0;
        }
        havuz.hesapla_etkin_durum();
    }
    pencere_isaretlerini_guncelle(havuz);
    degisti
}

fn claude_yuku_ayristir(
    ham: Value,
    simdi: UtcZaman,
) -> Result<AyristirilmisClaude, ClaudeKopruHatasi> {
    let obj = ham
        .as_object()
        .ok_or_else(|| ClaudeKopruHatasi::GecersizBicim("JSON nesnesi bekleniyordu".to_string()))?;

    let havuz_id = obj
        .get("havuz")
        .or_else(|| obj.get("havuz_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("claude_max")
        .to_string();
    if !kopru_havuz_kimligi_gecerli_mi(&havuz_id) {
        return Err(ClaudeKopruHatasi::GecersizBicim(format!(
            "havuz kimliği claude_[a-z0-9_]{{1,32}} kalıbına uymuyor: {}",
            havuz_id.chars().take(40).collect::<String>()
        )));
    }

    let kaynak_str = obj
        .get("kaynak")
        .or_else(|| obj.get("source"))
        .and_then(Value::as_str)
        .unwrap_or("oauth_usage")
        .to_ascii_lowercase();

    // Kısmi yük (statusLine, yanıt rate-limit başlıkları) yalnız o anki pencereleri taşır;
    // geri kalanı (varsayılan `oauth_usage`, `get_usage`) yetkili tam yüktür.
    let (kaynak_turu, varsayilan_hassasiyet, yetkili) = if kaynak_str.contains("status") {
        (KaynakTuru::Statusline, 1.0, false)
    } else if kaynak_str.contains("ratelimit")
        || kaynak_str.contains("header")
        || kaynak_str.contains("yanit")
    {
        (KaynakTuru::ModKoprusu, 1.0, false)
    } else {
        (KaynakTuru::ModKoprusu, 0.1, true)
    };
    let hassasiyet = obj
        .get("hassasiyet")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(varsayilan_hassasiyet);

    let okuma = match obj.get("okuma").filter(|v| !v.is_null()) {
        None => simdi,
        Some(v) => {
            let z = zaman_coz(v).ok_or_else(|| {
                ClaudeKopruHatasi::GecersizZaman(format!("okuma ayrıştırılamadı: {v}"))
            })?;
            // Gelecekteki okuma havuzu hiç bayatlatmaz; çok eski okuma zaten bayattır.
            if z.fark_sn(simdi) > OKUMA_GELECEK_TOLERANSI_SN || simdi.fark_sn(z) > OKUMA_EN_ESKI_SN
            {
                return Err(ClaudeKopruHatasi::GecersizZaman(format!(
                    "okuma aralık dışı ([şimdi - 1sa, şimdi + 60sn]): {}",
                    z.to_iso_z()
                )));
            }
            z
        }
    };

    let mut plan_turu = obj
        .get("plan_turu")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    if plan_turu.is_none()
        && let Some(plan_val) = obj.get("plan")
    {
        plan_turu = plan_val
            .get("status")
            .or_else(|| plan_val.get("name"))
            .or_else(|| plan_val.get("type"))
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .or_else(|| plan_val.as_str().map(ToString::to_string));
    }

    let olagan_kullanim = obj.get("olagan_kullanim").and_then(Value::as_bool);

    let mut pencereler = BTreeMap::new();
    let mut alt_sayaclar = BTreeMap::new();
    // Bozuk tek pencere tüm yükü düşürmez: atlanır ve not düşülür; hiç geçerli pencere
    // kalmazsa ilk hata döner.
    let mut ilk_hata: Option<ClaudeKopruHatasi> = None;
    let mut atlanan = Vec::new();
    let mut ekle = |ad: Option<&str>,
                    sinif: Option<ClaudePencereSinifi>,
                    val: &Value,
                    pencereler: &mut BTreeMap<String, PencereOlcum>,
                    alt_sayaclar: &mut BTreeMap<String, AltSayac>| {
        let sonuc = match (sinif, ad) {
            (Some(sinif), _) => sinifli_ekle(sinif, val, simdi, pencereler, alt_sayaclar),
            (None, Some(ad)) => pencere_veya_alt_ekle(ad, val, simdi, pencereler, alt_sayaclar),
            (None, None) => Err(ClaudeKopruHatasi::GecersizBicim(
                "pencere adı (label/kind) eksik".to_string(),
            )),
        };
        if let Err(e) = sonuc {
            atlanan.push(format!("{}: atlandı ({e})", ad.unwrap_or("?")));
            ilk_hata.get_or_insert(e);
        }
    };

    if let Some(p_obj) = obj.get("pencereler").and_then(Value::as_object) {
        for (anahtar, val) in p_obj {
            ekle(Some(anahtar), None, val, &mut pencereler, &mut alt_sayaclar);
        }
    }

    if let Some(win_arr) = obj.get("windows").and_then(Value::as_array) {
        for item in win_arr {
            let label = item
                .get("label")
                .or_else(|| item.get("kind"))
                .or_else(|| item.get("name"))
                .and_then(Value::as_str);
            ekle(label, None, item, &mut pencereler, &mut alt_sayaclar);
        }
    }

    // Yeni kullanım yanıtı `limits[]` (`kind`: `session` / `weekly_all` / `weekly_scoped`)
    // taşıyorsa yetkili kaynak odur: aynı yükteki `five_hour` / `seven_day*` geçilir.
    let mut limitler_yetkili = false;
    if let Some(lim_arr) = obj.get("limits").and_then(Value::as_array) {
        limitler_yetkili = lim_arr.iter().any(|i| limit_sinifi(i).is_some());
        for item in lim_arr {
            let kind = item
                .get("kind")
                .or_else(|| item.get("label"))
                .and_then(Value::as_str);
            ekle(
                kind,
                limit_sinifi(item),
                item,
                &mut pencereler,
                &mut alt_sayaclar,
            );
        }
    }

    // Doğrudan Anthropic OAuth üst düzey anahtarları: sabit liste yerine kullanım oranı ya da
    // sıfırlama taşıyan HER nesne (`five_hour`, `seven_day`, `seven_day_<model>`,
    // `five_hour_<model>`, yeni biçimler). Sağlayıcı yeni bir model sayacı çıkarınca kod
    // değişmeden alt sayaç olur.
    for (ham_ad, val) in obj {
        if UST_DUZEY_PENCERE_DISI.contains(&ham_ad.as_str()) || !pencere_nesnesi_mi(val) {
            continue;
        }
        if limitler_yetkili {
            let y = yilan_bicimi(ham_ad);
            if y.starts_with("five_hour") || y.starts_with("seven_day") {
                continue;
            }
        }
        ekle(Some(ham_ad), None, val, &mut pencereler, &mut alt_sayaclar);
    }

    if pencereler.is_empty() {
        return Err(ilk_hata.unwrap_or(ClaudeKopruHatasi::EksikPencere));
    }
    // `limits[]` sağlayıcının tam limit listesidir: yükte olmayan pencere artık yok demektir.
    let yetkili = yetkili || limitler_yetkili;

    let bakiye = obj
        .get("extraUsage")
        .or_else(|| obj.get("extra_usage"))
        .and_then(ekstra_kullanim_coz);

    Ok(AyristirilmisClaude {
        havuz_id,
        kaynak_turu,
        yetkili,
        hassasiyet,
        okuma,
        pencereler,
        alt_sayaclar,
        bakiye,
        plan_turu,
        olagan_kullanim,
        atlanan,
    })
}

/// Üst düzeyde pencere sayılmayan nesneler (ek kullanım bakiyesi `utilization` taşır).
const UST_DUZEY_PENCERE_DISI: [&str; 10] = [
    "pencereler",
    "windows",
    "limits",
    "extraUsage",
    "extra_usage",
    "plan",
    "rate_limits",
    "rateLimits",
    "model",
    "okuma",
];

/// Üst düzeyde kullanım oranı ya da sıfırlama alanı taşıyan nesne mi?
fn pencere_nesnesi_mi(val: &Value) -> bool {
    val.as_object().is_some_and(|o| {
        [
            "utilization",
            "resets_at",
            "resetsAt",
            "percent",
            "used_percentage",
            "percentUsed",
            "percent_used",
        ]
        .iter()
        .any(|k| o.contains_key(*k))
    })
}

fn pencere_veya_alt_ekle(
    ham_ad: &str,
    val: &Value,
    simdi: UtcZaman,
    pencereler: &mut BTreeMap<String, PencereOlcum>,
    alt_sayaclar: &mut BTreeMap<String, AltSayac>,
) -> Result<(), ClaudeKopruHatasi> {
    sinifli_ekle(
        pencere_ad_sinifla(ham_ad),
        val,
        simdi,
        pencereler,
        alt_sayaclar,
    )
}

/// `limits[]` öğesinin sınıfı: `session` → `5s`, `weekly_all` → `hafta`, `weekly_scoped` →
/// model alt sayacı (`scope.model.display_name`, ebeveyn `hafta`). Başka tür `None`.
fn limit_sinifi(item: &Value) -> Option<ClaudePencereSinifi> {
    let tur = item
        .get("kind")
        .and_then(Value::as_str)?
        .trim()
        .to_ascii_lowercase();
    match tur.as_str() {
        "session" => Some(ClaudePencereSinifi::AnaPencere {
            ad: "5s".to_string(),
            uzunluk_dk: 300,
            etiket: None,
        }),
        "weekly_all" => Some(ClaudePencereSinifi::AnaPencere {
            ad: "hafta".to_string(),
            uzunluk_dk: 10_080,
            etiket: None,
        }),
        "weekly_scoped" => {
            let model = item.get("scope").and_then(|s| s.get("model"));
            let gorunen = model
                .and_then(|m| {
                    m.get("display_name")
                        .or_else(|| m.get("displayName"))
                        .or_else(|| m.get("name"))
                        .or_else(|| m.get("id"))
                })
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|g| !g.is_empty() && g.len() <= 64)
                .unwrap_or("scoped");
            Some(ClaudePencereSinifi::AltSayac {
                ad: slug(gorunen),
                ebeveyn: Some("hafta".to_string()),
                uzunluk_dk: Some(10_080),
                etiket: format!("Weekly · {gorunen}"),
            })
        }
        _ => None,
    }
}

fn sinifli_ekle(
    sinif: ClaudePencereSinifi,
    val: &Value,
    simdi: UtcZaman,
    pencereler: &mut BTreeMap<String, PencereOlcum>,
    alt_sayaclar: &mut BTreeMap<String, AltSayac>,
) -> Result<(), ClaudeKopruHatasi> {
    let kullanilan = oran_coz(val)?;
    let kalan = (1.0 - kullanilan).clamp(0.0, 1.0);
    let sifirlama = val
        .get("resetsAt")
        .or_else(|| val.get("resets_at"))
        .or_else(|| val.get("sifirlama"))
        .and_then(|v| {
            if v.is_null() {
                None
            } else {
                Some(zaman_dogrula(v, simdi))
            }
        })
        .transpose()?;

    // Geçmiş sıfırlama: pencere o anda sıfırlanmış demektir (önbellekli statusline'ın eski
    // oturum penceresi); kullanılan 0 sayılır.
    let (kullanilan, kalan, sifirlama) = match sifirlama {
        Some(Sifirlama::Gecti) => (0.0, 1.0, None),
        Some(Sifirlama::Gelecek(z)) => (kullanilan, kalan, Some(z)),
        None => (kullanilan, kalan, None),
    };

    match sinif {
        ClaudePencereSinifi::AnaPencere {
            ad,
            uzunluk_dk,
            etiket,
        } => {
            pencereler.insert(
                ad,
                PencereOlcum {
                    aktif: None,
                    uzunluk_dk,
                    kullanilan,
                    kalan,
                    sifirlama,
                    etiket,
                    tasindi: false,
                    olcum_zamani: None,
                },
            );
        }
        ClaudePencereSinifi::AltSayac {
            ad,
            ebeveyn,
            uzunluk_dk,
            etiket,
        } => {
            alt_sayaclar.insert(
                ad,
                AltSayac {
                    kullanilan,
                    kalan: Some(kalan),
                    uzunluk_dk,
                    sifirlama,
                    etiket: Some(etiket),
                    ebeveyn,
                    ilk_gorulme: None,
                    tasindi: false,
                    olcum_zamani: None,
                },
            );
        }
    }
    Ok(())
}

enum ClaudePencereSinifi {
    AnaPencere {
        ad: String,
        uzunluk_dk: u64,
        etiket: Option<String>,
    },
    AltSayac {
        ad: String,
        ebeveyn: Option<String>,
        uzunluk_dk: Option<u64>,
        etiket: String,
    },
}

/// `fiveHour` → `five_hour` (camelCase anahtarlar snake_case kuralına iner).
fn yilan_bicimi(ham: &str) -> String {
    let mut s = String::new();
    for c in ham.trim().chars() {
        if c.is_ascii_uppercase() {
            if !s.is_empty() {
                s.push('_');
            }
            s.push(c.to_ascii_lowercase());
        } else {
            s.push(c);
        }
    }
    s
}

/// Model adını görünen biçime getirir (`fable` → `Fable`, `oauth_apps` → `Oauth Apps`).
fn baslik_harfi(ad: &str) -> String {
    ad.split(['_', ' '])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(ilk) => ilk.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pencere/alt sayaç sınıflandırması (genel kural, model adı sabit kodlanmaz):
/// - anahtar biçimi: `five_hour` → `5s`; `seven_day` → `hafta`; `seven_day_<x>` → alt sayaç `<x>`
///   (ebeveyn `hafta`, etiket `Weekly · <X>`); `five_hour_<x>` → alt sayaç (ebeveyn `5s`).
/// - etiket biçimi (get_usage `windows[].label`): `5-hour limit` → `5s`; `Weekly · all models`
///   ya da `Current week (all models)` → `hafta`; `Weekly · <Model>` / `Current week (<Model>
///   only)` → alt sayaç `slug(model)` (ebeveyn `hafta`, etiket ham).
/// - başka biçim → [`pencere_anahtari`]; süre çıkarılamazsa alt sayaç (ebeveyn yok).
fn pencere_ad_sinifla(ham: &str) -> ClaudePencereSinifi {
    let yilan = yilan_bicimi(ham);
    let anahtar_kurali = [
        ("seven_day", "hafta", 10080u64, "Weekly"),
        ("five_hour", "5s", 300, "5-hour"),
    ];
    for (onek, pencere, dk, gorunen) in anahtar_kurali {
        if yilan == onek {
            return ClaudePencereSinifi::AnaPencere {
                ad: pencere.to_string(),
                uzunluk_dk: dk,
                etiket: None,
            };
        }
        if let Some(model) = yilan.strip_prefix(onek).and_then(|r| r.strip_prefix('_'))
            && !model.is_empty()
        {
            return ClaudePencereSinifi::AltSayac {
                ad: slug(model),
                ebeveyn: Some(pencere.to_string()),
                uzunluk_dk: Some(dk),
                etiket: format!("{gorunen} · {}", baslik_harfi(model)),
            };
        }
    }

    let temiz = ham.trim();
    let (taban, nitelik) = if let Some((t, n)) = temiz.split_once('·') {
        (t.trim(), Some(n.trim()))
    } else if let Some((t, n)) = temiz.split_once('(') {
        (t.trim(), Some(n.trim_end_matches(')').trim()))
    } else {
        (temiz, None)
    };
    let model = nitelik
        .map(|n| {
            let k = n.to_lowercase();
            k.strip_suffix(" only")
                .or_else(|| k.strip_suffix(" models"))
                .unwrap_or(&k)
                .trim()
                .to_string()
        })
        .filter(|m| !m.is_empty() && !matches!(m.as_str(), "all" | "all models" | "tüm modeller"));
    let (pencere, dk) = pencere_anahtari(taban, None);
    match model {
        Some(m) => ClaudePencereSinifi::AltSayac {
            ad: slug(&m),
            ebeveyn: (dk > 0).then_some(pencere),
            uzunluk_dk: (dk > 0).then_some(dk),
            etiket: temiz.to_string(),
        },
        None if dk > 0 => ClaudePencereSinifi::AnaPencere {
            ad: pencere,
            uzunluk_dk: dk,
            etiket: (temiz.len() > 6 || temiz.contains(' ')).then(|| temiz.to_string()),
        },
        None => ClaudePencereSinifi::AltSayac {
            ad: slug(temiz),
            ebeveyn: None,
            uzunluk_dk: None,
            etiket: temiz.to_string(),
        },
    }
}

fn oran_coz(val: &Value) -> Result<f64, ClaudeKopruHatasi> {
    if let Some(k) = val.get("kullanilan").and_then(Value::as_f64) {
        if !k.is_finite() || !(0.0..=1.0).contains(&k) {
            return Err(ClaudeKopruHatasi::GecersizYuzde(format!("{k}")));
        }
        return Ok(k);
    }

    if let Some(y) = val
        .get("used_percentage")
        .or_else(|| val.get("percentUsed"))
        .or_else(|| val.get("percent_used"))
        .or_else(|| val.get("utilization"))
        .or_else(|| val.get("percent"))
        .or_else(|| val.get("yuzde"))
        .and_then(Value::as_f64)
    {
        if !y.is_finite() || !(0.0..=100.0).contains(&y) {
            return Err(ClaudeKopruHatasi::GecersizYuzde(format!("{y}%")));
        }
        return Ok((y / 100.0).clamp(0.0, 1.0));
    }

    if let Some(kalan_oran) = val.get("kalan").and_then(Value::as_f64) {
        if !kalan_oran.is_finite() || !(0.0..=1.0).contains(&kalan_oran) {
            return Err(ClaudeKopruHatasi::GecersizYuzde(format!(
                "kalan {kalan_oran}"
            )));
        }
        return Ok((1.0 - kalan_oran).clamp(0.0, 1.0));
    }

    Err(ClaudeKopruHatasi::GecersizYuzde(
        "kullanilan / used_percentage / percentUsed / utilization alanı eksik".to_string(),
    ))
}

/// Doğrulanmış sıfırlama anı.
enum Sifirlama {
    Gelecek(UtcZaman),
    /// Sıfırlama son 8 gün içinde geçmiş: pencere sıfırlanmış sayılır.
    Gecti,
}

fn zaman_dogrula(val: &Value, simdi: UtcZaman) -> Result<Sifirlama, ClaudeKopruHatasi> {
    let z = zaman_coz(val)
        .ok_or_else(|| ClaudeKopruHatasi::GecersizZaman(format!("zaman ayrıştırılamadı: {val}")))?;
    let en_eski = simdi.ekle_sn(-300);
    let gecmis_siniri = simdi.ekle_sn(-8 * 86_400);
    let en_yeni = simdi.ekle_sn(8 * 86_400);
    if z.fark_sn(en_yeni) > 0 || z.fark_sn(gecmis_siniri) < 0 {
        return Err(ClaudeKopruHatasi::GecersizZaman(format!(
            "resets_at aralık dışı ([şimdi - 8gün, şimdi + 8gün]): {}",
            z.to_iso_z()
        )));
    }
    if z.fark_sn(en_eski) < 0 {
        return Ok(Sifirlama::Gecti);
    }
    Ok(Sifirlama::Gelecek(z))
}

fn zaman_coz(val: &Value) -> Option<UtcZaman> {
    match val {
        Value::String(s) => UtcZaman::parse_tarih_veya_zaman(s).ok(),
        Value::Number(n) => {
            let ts = n.as_i64()?;
            let sn = if ts > 10_000_000_000 { ts / 1000 } else { ts };
            UtcZaman::from_unix_timestamp(sn)
        }
        _ => None,
    }
}

fn ekstra_kullanim_coz(val: &Value) -> Option<BakiyeBilgisi> {
    let etkin = val
        .get("isEnabled")
        .or_else(|| val.get("is_enabled"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let limit = val
        .get("monthlyLimit")
        .or_else(|| val.get("monthly_limit"))
        .and_then(Value::as_f64);
    let used = val
        .get("usedCredits")
        .or_else(|| val.get("used_credits"))
        .and_then(Value::as_f64);

    if let (Some(limit), Some(used)) = (limit, used) {
        let kalan = (limit - used).max(0.0);
        return Some(BakiyeBilgisi {
            para_birimi: "USD".to_string(),
            toplam: kalan,
            hibe: None,
            yuklenen: Some(limit),
            kullanilabilir: Some(etkin && kalan > 0.0),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).unwrap()
    }

    #[test]
    fn get_usage_yukunu_cozer_ve_baglayici_pencere_secer() {
        let simdi = z("2026-11-15T18:00:00Z");
        let yuk = json!({
            "plan": { "status": "max_20x" },
            "windows": [
                { "label": "Current session", "percentUsed": 16, "resetsAt": "2026-11-15T22:00:00Z" },
                { "label": "Current week (all models)", "percentUsed": 64, "resetsAt": "2026-11-20T07:00:00Z" }
            ],
            "extraUsage": { "isEnabled": true, "monthlyLimit": 50.0, "usedCredits": 12.5 }
        });

        let (havuz, uygulandi) = claude_havuzu_guncelle(None, yuk, simdi).unwrap();
        assert!(uygulandi);
        assert_eq!(havuz.durum, Durum::Ok);
        assert_eq!(havuz.baglayici_pencere.as_deref(), Some("hafta"));
        assert!((havuz.etkin_kalan.unwrap() - 0.36).abs() < 1e-6);
        assert!((havuz.pencereler["5s"].kalan - 0.84).abs() < 1e-6);
        assert_eq!(havuz.bakiye.as_ref().unwrap().toplam, 37.5);
    }

    #[test]
    fn geri_gitti_algilanir_ve_oauth_hassasiyeti_korunur() {
        let simdi = z("2026-11-15T18:00:00Z");
        let oauth_yuk = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 41.3, "resets_at": "2026-11-15T22:00:00Z" },
            "seven_day": { "utilization": 36.2, "resets_at": "2026-11-20T07:00:00Z" }
        });
        let (ilk, u1) = claude_havuzu_guncelle(None, oauth_yuk, simdi).unwrap();
        assert!(u1);

        // 30 sn sonra kaba yanit_ratelimits gelirse ezmez
        let kaba_yuk = json!({
            "kaynak": "yanit_ratelimits",
            "limits": [
                { "kind": "5h", "percentUsed": 41, "resetsAt": "2026-11-15T22:00:00Z" },
                { "kind": "7d", "percentUsed": 36, "resetsAt": "2026-11-20T07:00:00Z" }
            ]
        });
        let (korunan, u2) =
            claude_havuzu_guncelle(Some(&ilk), kaba_yuk, simdi.ekle_sn(30)).unwrap();
        assert!(!u2);
        assert!((korunan.pencereler["5s"].kullanilan - 0.413).abs() < 1e-6);

        // Aynı dönemde düşüş gösteren yeni oauth verisi `geri gitti` notu ekler
        let dusuk_oauth = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 35.0, "resets_at": "2026-11-15T22:00:00Z" },
            "seven_day": { "utilization": 36.2, "resets_at": "2026-11-20T07:00:00Z" }
        });
        let (guncel, u3) =
            claude_havuzu_guncelle(Some(&korunan), dusuk_oauth, simdi.ekle_sn(60)).unwrap();
        assert!(u3);
        assert!(guncel.notlar.iter().any(|n| n.contains("geri gitti")));
    }

    #[test]
    fn suresi_dolan_pencere_hesaplanir_ve_gecersiz_yuzde_reddedilir() {
        let simdi = z("2026-11-15T18:00:00Z");
        let gecersiz =
            json!({ "five_hour": { "utilization": 105.0, "resets_at": "2026-11-15T20:00:00Z" } });
        assert!(claude_havuzu_guncelle(None, gecersiz, simdi).is_err());

        // Son 8 gün içinde geçmiş sıfırlama: pencere sıfırlanmış sayılır (önbellekli statusline).
        let eski_zaman =
            json!({ "five_hour": { "utilization": 20.0, "resets_at": "2026-11-10T20:00:00Z" } });
        let (sifirlanmis, _) = claude_havuzu_guncelle(None, eski_zaman, simdi).unwrap();
        assert_eq!(sifirlanmis.pencereler["5s"].kalan, 1.0);
        assert!(sifirlanmis.pencereler["5s"].sifirlama.is_none());
        let cok_eski =
            json!({ "five_hour": { "utilization": 20.0, "resets_at": "2026-10-01T20:00:00Z" } });
        assert!(claude_havuzu_guncelle(None, cok_eski, simdi).is_err());

        let gecerli = json!({
            "five_hour": { "utilization": 85.0, "resets_at": "2026-11-15T19:00:00Z" }
        });
        let (mut havuz, _) = claude_havuzu_guncelle(None, gecerli, simdi).unwrap();
        let degisti = suresi_dolan_pencereleri_hesapla(&mut havuz, z("2026-11-15T19:05:00Z"));
        assert!(degisti);
        assert_eq!(havuz.pencereler["5s"].kalan, 1.0);
        assert_eq!(havuz.kaynak.as_ref().unwrap().tur, KaynakTuru::Hesap);
    }

    /// Claude Code statusLine stdin'inin gerçek şeması (`rate_limits.*.used_percentage` 0-100,
    /// `resets_at` epoch sn); `statusline_kota_yuku` kaynağı `statusline` olarak işaretler.
    #[test]
    fn statusline_gercek_semasi_kabul_edilir_ve_hassasiyet_bir() {
        let simdi = z("2026-11-15T18:00:00Z");
        let resets = simdi.ekle_sn(3 * 3600).as_offset().unix_timestamp();
        let haftalik = simdi.ekle_sn(4 * 86_400).as_offset().unix_timestamp();
        let stdin = json!({
            "model": { "display_name": "Opus" },
            "rate_limits": {
                "five_hour": { "used_percentage": 41, "resets_at": resets },
                "seven_day": { "used_percentage": 23.5, "resets_at": haftalik }
            }
        });
        let yuk = crate::bagla::statusline_kota_yuku(&stdin).expect("yük");
        let (havuz, uygulandi) = claude_havuzu_guncelle(None, yuk, simdi).expect("kabul");
        assert!(uygulandi);
        assert!((havuz.pencereler["5s"].kullanilan - 0.41).abs() < 1e-9);
        assert!((havuz.pencereler["hafta"].kullanilan - 0.235).abs() < 1e-9);
        let kaynak = havuz.kaynak.as_ref().unwrap();
        assert_eq!(kaynak.tur, KaynakTuru::Statusline);
        assert_eq!(kaynak.hassasiyet, Some(1.0));
    }

    #[test]
    fn bozuk_tek_pencere_digerini_dusurmez() {
        let simdi = z("2026-11-15T18:00:00Z");
        let yuk = json!({
            "kaynak": "statusline",
            "five_hour": { "used_percentage": 30, "resets_at": simdi.ekle_sn(3600).to_iso_z() },
            "seven_day": { "resets_at": simdi.ekle_sn(86_400).to_iso_z() }
        });
        let (havuz, _) = claude_havuzu_guncelle(None, yuk, simdi).expect("5s uygulanır");
        assert!(havuz.pencereler.contains_key("5s"));
        assert!(!havuz.pencereler.contains_key("hafta"));
        assert!(havuz.notlar.iter().any(|n| n.contains("atlandı")));
    }

    #[test]
    fn kismi_yuk_eski_haftalik_pencereyi_korur() {
        let simdi = z("2026-11-15T18:00:00Z");
        let tam = json!({
            "five_hour": { "utilization": 30, "resets_at": simdi.ekle_sn(3600).to_iso_z() },
            "seven_day": { "utilization": 100, "resets_at": simdi.ekle_sn(3 * 86_400).to_iso_z() },
            "seven_day_opus": { "utilization": 50, "resets_at": simdi.ekle_sn(3 * 86_400).to_iso_z() },
            "extraUsage": { "isEnabled": true, "monthlyLimit": 50.0, "usedCredits": 10.0 }
        });
        let (ilk, _) = claude_havuzu_guncelle(None, tam, simdi).unwrap();
        assert_eq!(ilk.kullanilabilir, Some(false));

        // Kısmi yük: statusLine yalnız 5 sa penceresini taşır.
        let kismi = json!({
            "kaynak": "statusline",
            "five_hour": { "utilization": 35, "resets_at": simdi.ekle_sn(3600).to_iso_z() },
            "seven_day": null
        });
        let (yeni, uygulandi) =
            claude_havuzu_guncelle(Some(&ilk), kismi, simdi.ekle_sn(300)).unwrap();
        assert!(uygulandi);
        assert_eq!(yeni.pencereler["hafta"].kalan, 0.0, "haftalık %0 korunur");
        assert!(yeni.pencereler["hafta"].tasindi, "taşınan işaretli");
        assert!(!yeni.pencereler["5s"].tasindi);
        assert_eq!(yeni.baglayici_pencere.as_deref(), Some("hafta"));
        assert_eq!(yeni.etkin_kalan, Some(0.0));
        assert_eq!(yeni.kullanilabilir, Some(false));
        assert!(yeni.alt_sayaclar["opus"].tasindi);
        assert!(yeni.bakiye.is_some());
        // `tasindi` yalnız true iken serileştirilir.
        let json = serde_json::to_value(&yeni).unwrap();
        assert_eq!(json["pencereler"]["hafta"]["tasindi"], true);
        assert!(json["pencereler"]["5s"].get("tasindi").is_none());

        // Haftalık sıfırlama geçtiyse eski pencere taşınmaz.
        let sonra = simdi.ekle_sn(3 * 86_400 + 60);
        let yuk = json!({
            "kaynak": "yanit_ratelimits",
            "five_hour": { "utilization": 5, "resets_at": sonra.ekle_sn(3600).to_iso_z() }
        });
        let (gec, _) = claude_havuzu_guncelle(Some(&ilk), yuk, sonra).unwrap();
        assert!(!gec.pencereler.contains_key("hafta"));
    }

    /// Kısmi yükle zincirleme taşıma asıl ölçümden en çok 6 sa sürer; not gerçek yaşı yazar.
    #[test]
    fn tasima_asil_olcumden_en_cok_alti_saat_surer() {
        let t0 = z("2026-12-02T08:00:00Z");
        let tam = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 20, "resets_at": "2026-12-02T12:00:00Z" },
            "seven_day": { "utilization": 40, "resets_at": "2026-12-06T07:00:00Z" },
            "seven_day_fable": { "utilization": 30, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (mut havuz, _) = claude_havuzu_guncelle(None, tam, t0).unwrap();
        assert!(havuz.alt_sayaclar.contains_key("fable"));
        // Saatte bir yalnız 5 sa penceresini taşıyan kısmi yük (her biri yeni 5 sa dönemi).
        for saat in 1..=7_i64 {
            let t = t0.ekle_sn(saat * 3600);
            let yuk = json!({
                "kaynak": "statusline",
                "five_hour": { "utilization": 5, "resets_at": t.ekle_sn(4 * 3600).to_iso_z() }
            });
            havuz = claude_havuzu_guncelle(Some(&havuz), yuk, t).unwrap().0;
            if saat <= 6 {
                let h = &havuz.pencereler["hafta"];
                assert!(h.tasindi);
                assert_eq!(h.olcum_zamani, Some(t0), "yaş zincirde sıfırlanmaz");
                assert!(havuz.alt_sayaclar["fable"].tasindi);
                let beklenen = format!("({} dk önce)", saat * 60);
                assert!(
                    havuz.notlar.iter().any(|n| n.contains(&beklenen)),
                    "{:?}",
                    havuz.notlar
                );
            } else {
                assert!(!havuz.pencereler.contains_key("hafta"), "6 sa sonra düşer");
                assert!(!havuz.alt_sayaclar.contains_key("fable"));
            }
        }
        // Serileştirmede olcum_zamani yalnız taşınan öğede.
        let json = serde_json::to_value(&havuz).unwrap();
        assert!(json["pencereler"]["5s"].get("olcum_zamani").is_none());
    }

    /// `seven_day_<model>` alt sayacı "Weekly · <Model>" etiketiyle gelir.
    #[test]
    fn model_bazli_haftalik_alt_sayac_olur() {
        let yuk = json!({
            "kaynak": "oauth_usage",
            "seven_day": { "utilization": 40, "resets_at": "2026-12-06T07:00:00Z" },
            "seven_day_fable": { "utilization": 30, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (h, _) = claude_havuzu_guncelle(None, yuk, z("2026-12-02T08:00:00Z")).unwrap();
        let a = &h.alt_sayaclar["fable"];
        assert_eq!(a.etiket.as_deref(), Some("Weekly · Fable"));
        assert!((a.kullanilan - 0.30).abs() < 1e-9);
        assert!(!h.pencereler.contains_key("fable"));
    }

    #[test]
    fn plan_bilgisi_yukten_bicimden_ve_profil_ipucundan_cikar() {
        let ipucu = ClaudeProfilIpucu::json_den(
            r#"{ "numStartups": 3, "oauthAccount": { "emailAddress": "gizli@ornek.test",
                 "organizationType": "claude_max",
                 "organizationRateLimitTier": "default_claude_max_20x" },
                 "projects": { "C:/x": { "history": ["istem metni"] } } }"#,
        )
        .expect("ipucu");
        assert_eq!(
            ipucu.hiz_kademesi.as_deref(),
            Some("default_claude_max_20x")
        );
        assert!(
            !format!("{ipucu:?}").contains("gizli"),
            "yalnız plan alanları tutulur"
        );

        let hs = "2026-12-06T07:00:00Z";
        // Max: yetkili yükte 5 sa var → plan 5 sa'li; kademe profilden.
        let t0 = z("2026-12-01T18:40:00Z");
        let max_yuk = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 90, "resets_at": "2026-12-01T20:49:59Z" },
            "seven_day": { "utilization": 98, "resets_at": hs }
        });
        let (max, _) = claude_havuzu_guncelle_ipuclu(None, max_yuk, t0, Some(&ipucu)).unwrap();
        let p = max.plan.as_ref().expect("plan");
        assert_eq!((p.kod.as_str(), p.gorunen.as_str()), ("max_20x", "Max 20x"));
        assert_eq!(p.kaynak, PlanKaynagi::ProfilOnbellegi);

        // Ultra: 5 sa yok, haftalık arttı → 5 sa'siz plan (bayat profil max_20x dese de).
        let u1 =
            json!({ "kaynak": "oauth_usage", "seven_day": { "utilization": 0, "resets_at": hs } });
        let (h1, _) =
            claude_havuzu_guncelle_ipuclu(Some(&max), u1, z("2026-12-01T18:55:00Z"), Some(&ipucu))
                .unwrap();
        // Plan kırılması (düşüş) kanıt değil: önceki (5 sa'li) plan korunur.
        assert_eq!(h1.plan.as_ref().map(|p| p.kod.as_str()), Some("max_20x"));
        let u2 =
            json!({ "kaynak": "oauth_usage", "seven_day": { "utilization": 1, "resets_at": hs } });
        let (h2, _) =
            claude_havuzu_guncelle_ipuclu(Some(&h1), u2, z("2026-12-01T19:10:00Z"), Some(&ipucu))
                .unwrap();
        let p = h2.plan.as_ref().expect("ultra");
        assert_eq!((p.kod.as_str(), p.kaynak), ("ultra", PlanKaynagi::Tahmin));
        assert!(p.bes_saatsiz_mi());
        assert!(!h2.pencereler.contains_key("5s"));
        // Boşta (artış yok) ve kısmi yükte plan korunur.
        let u3 =
            json!({ "kaynak": "oauth_usage", "seven_day": { "utilization": 1, "resets_at": hs } });
        let (h3, _) =
            claude_havuzu_guncelle_ipuclu(Some(&h2), u3, z("2026-12-01T19:20:00Z"), Some(&ipucu))
                .unwrap();
        assert_eq!(h3.plan.as_ref().map(|p| p.kod.as_str()), Some("ultra"));

        // Yükte plan alanı varsa o kazanır.
        let u4 = json!({ "kaynak": "oauth_usage", "plan": "Ultra",
                         "seven_day": { "utilization": 2, "resets_at": hs } });
        let (h4, _) =
            claude_havuzu_guncelle_ipuclu(Some(&h3), u4, z("2026-12-01T19:30:00Z"), None).unwrap();
        let p = h4.plan.as_ref().unwrap();
        assert_eq!(
            (p.kod.as_str(), p.kaynak),
            ("ultra", PlanKaynagi::KullanimYaniti)
        );
        let json = serde_json::to_value(&h4).unwrap();
        assert_eq!(json["plan"]["kaynak"], "kullanim_yaniti");
        assert_eq!(json["plan"]["gorunen"], "Ultra");

        // İpucu da kanıt da yoksa alan yazılmaz.
        let (yok, _) = claude_havuzu_guncelle(
            None,
            json!({ "kaynak": "oauth_usage", "seven_day": { "utilization": 5, "resets_at": hs } }),
            z("2026-12-01T19:30:00Z"),
        )
        .unwrap();
        assert!(serde_json::to_value(&yok).unwrap().get("plan").is_none());
    }

    /// 2026-12-01 18:51 vakası: Max → Ultra geçişinde 5 sa penceresi kalkar. Yetkili yükte 5s
    /// yoksa taşınmaz; sıfırlaması hesaplanmış (`None`) pencere hiçbir yükle taşınmaz.
    #[test]
    fn ultra_gecisinde_hayalet_5s_tasinmaz() {
        let simdi = z("2026-12-01T18:49:00Z");
        let max_yuk = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 98, "resets_at": "2026-12-01T20:49:59Z" },
            "seven_day": { "utilization": 90, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (max, _) = claude_havuzu_guncelle(None, max_yuk, simdi).unwrap();
        assert_eq!(max.baglayici_pencere.as_deref(), Some("5s"));

        // 18:55: Ultra, yetkili yükte yalnız haftalık (%0, yeni limit).
        let ultra_yuk = json!({
            "kaynak": "oauth_usage",
            "seven_day": { "utilization": 0, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let t1 = z("2026-12-01T18:55:00Z");
        let (ultra, uygulandi) = claude_havuzu_guncelle(Some(&max), ultra_yuk, t1).unwrap();
        assert!(uygulandi);
        assert!(
            !ultra.pencereler.contains_key("5s"),
            "hayalet 5s taşınmamalı"
        );
        assert_eq!(ultra.baglayici_pencere.as_deref(), Some("hafta"));
        assert_eq!(ultra.etkin_kalan, Some(1.0));
        assert!(!ultra.notlar.iter().any(|n| n.contains("taşındı")));

        // Eski köprü havuzunda hesaplanmış (sıfırlaması geçmiş) 5s: kısmi yük de taşımaz.
        let mut eski = max.clone();
        assert!(suresi_dolan_pencereleri_hesapla(
            &mut eski,
            z("2026-12-01T20:51:00Z")
        ));
        assert!(eski.pencereler["5s"].sifirlama.is_none());
        let kismi = json!({
            "kaynak": "statusline",
            "seven_day": { "used_percentage": 1, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (sonra, _) =
            claude_havuzu_guncelle(Some(&eski), kismi, z("2026-12-01T20:52:00Z")).unwrap();
        assert!(!sonra.pencereler.contains_key("5s"));
    }

    #[test]
    fn okuma_ve_havuz_kimligi_dogrulanir() {
        let simdi = z("2026-11-15T18:00:00Z");
        let pencere = json!({ "utilization": 10, "resets_at": simdi.ekle_sn(3600).to_iso_z() });
        let gelecek = json!({ "okuma": "2099-01-01T00:00:00Z", "five_hour": pencere.clone() });
        assert!(claude_havuzu_guncelle(None, gelecek, simdi).is_err());
        let eski =
            json!({ "okuma": simdi.ekle_sn(-7200).to_iso_z(), "five_hour": pencere.clone() });
        assert!(claude_havuzu_guncelle(None, eski, simdi).is_err());
        let yakin = json!({ "okuma": simdi.ekle_sn(30).to_iso_z(), "five_hour": pencere.clone() });
        assert!(claude_havuzu_guncelle(None, yakin, simdi).is_ok());

        let sahte = json!({ "havuz": "codex_plus", "five_hour": pencere.clone() });
        assert!(claude_havuzu_guncelle(None, sahte, simdi).is_err());
        let uzun =
            json!({ "havuz": format!("claude_{}", "a".repeat(40)), "five_hour": pencere.clone() });
        assert!(claude_havuzu_guncelle(None, uzun, simdi).is_err());
        let iyi = json!({ "havuz": "claude_pro", "five_hour": pencere });
        assert!(claude_havuzu_guncelle(None, iyi, simdi).is_ok());
    }

    #[test]
    fn yeni_model_sayaclari_kod_degismeden_alt_sayac_olur() {
        let simdi = z("2026-11-20T10:00:00Z");
        let sifir = simdi.ekle_sn(3 * 86_400).to_iso_z();
        let get_usage = json!({
            "windows": [
                { "label": "5-hour limit", "percentUsed": 20, "resetsAt": simdi.ekle_sn(3600).to_iso_z() },
                { "label": "Weekly · all models", "percentUsed": 40, "resetsAt": sifir },
                { "label": "Weekly · Fable", "percentUsed": 70, "resetsAt": sifir },
                { "label": "Weekly · Nova", "percentUsed": 10, "resetsAt": sifir }
            ]
        });
        let (h, _) = claude_havuzu_guncelle(None, get_usage, simdi).unwrap();
        assert_eq!(h.pencereler.len(), 2);
        assert!((h.pencereler["hafta"].kullanilan - 0.4).abs() < 1e-9);
        assert!((h.pencereler["5s"].kullanilan - 0.2).abs() < 1e-9);
        for (ad, etiket) in [("fable", "Weekly · Fable"), ("nova", "Weekly · Nova")] {
            let alt = &h.alt_sayaclar[ad];
            assert_eq!(alt.ebeveyn.as_deref(), Some("hafta"), "{ad}");
            assert_eq!(alt.etiket.as_deref(), Some(etiket));
            assert_eq!(alt.uzunluk_dk, Some(10080));
        }

        let oauth = json!({
            "five_hour": { "utilization": 5, "resets_at": simdi.ekle_sn(3600).to_iso_z() },
            "seven_day": { "utilization": 30, "resets_at": sifir },
            "seven_day_fable": { "utilization": 55, "resets_at": sifir },
            "seven_day_zephyr": { "utilization": 12, "resets_at": sifir },
            "five_hour_nova": { "percent": 9, "resets_at": simdi.ekle_sn(3600).to_iso_z() },
            "seven_day_oauth_apps": null,
            "extra_usage": { "is_enabled": true, "monthly_limit": 50.0, "used_credits": 5.0, "utilization": 10 }
        });
        let (o, _) = claude_havuzu_guncelle(None, oauth, simdi).unwrap();
        assert_eq!(o.pencereler.len(), 2, "extra_usage pencere sayılmaz");
        assert_eq!(
            o.alt_sayaclar["fable"].etiket.as_deref(),
            Some("Weekly · Fable")
        );
        assert_eq!(o.alt_sayaclar["fable"].ebeveyn.as_deref(), Some("hafta"));
        assert!(o.alt_sayaclar.contains_key("zephyr"));
        assert_eq!(o.alt_sayaclar["nova"].ebeveyn.as_deref(), Some("5s"));
        assert!(o.bakiye.is_some());
    }

    /// `limits[]` (session / weekly_all / weekly_scoped) yetkilidir; aynı yükteki eski
    /// `five_hour` / `seven_day` alanları yok sayılır.
    #[test]
    fn limits_dizisi_yetkili_ve_eski_alanlari_gecer() {
        let simdi = z("2026-12-02T10:00:00Z");
        let yuk = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 77, "resets_at": "2026-12-02T12:00:00Z" },
            "seven_day": { "utilization": 99, "resets_at": "2026-12-06T07:00:00Z" },
            "limits": [
                { "kind": "session", "utilization": 12, "resets_at": "2026-12-02T13:00:00Z" },
                { "kind": "weekly_all", "utilization": 40, "resets_at": "2026-12-06T07:00:00Z" },
                { "kind": "weekly_scoped", "utilization": 55, "resets_at": "2026-12-06T07:00:00Z",
                  "scope": { "model": { "display_name": "Fable" } } }
            ]
        });
        let (h, _) = claude_havuzu_guncelle(None, yuk, simdi).unwrap();
        assert!((h.pencereler["5s"].kullanilan - 0.12).abs() < 1e-9);
        assert!((h.pencereler["hafta"].kullanilan - 0.40).abs() < 1e-9);
        let fable = &h.alt_sayaclar["fable"];
        assert!((fable.kullanilan - 0.55).abs() < 1e-9);
        assert_eq!(fable.ebeveyn.as_deref(), Some("hafta"));
        assert_eq!(fable.etiket.as_deref(), Some("Weekly · Fable"));
        assert_eq!(h.pencereler.len(), 2);

        // limits[] tam listedir: sonraki yükte 5 sa yoksa taşınmaz.
        let yuk2 = json!({
            "limits": [ { "kind": "weekly_all", "utilization": 41, "resets_at": "2026-12-06T07:00:00Z" } ]
        });
        let (h2, _) = claude_havuzu_guncelle(Some(&h), yuk2, simdi.ekle_sn(120)).unwrap();
        assert!(!h2.pencereler.contains_key("5s"));
    }

    #[test]
    fn kullanilmamis_5s_baslamadi_ve_bilinmeyen_sure_etiketlenir() {
        let simdi = z("2026-12-02T10:00:00Z");
        let yuk = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 0, "resets_at": null },
            "seven_day": { "utilization": 10, "resets_at": "2026-12-06T07:00:00Z" },
            "pencereler": { "8h": { "kullanilan": 0.2, "sifirlama": "2026-12-02T15:00:00Z" } }
        });
        let (h, _) = claude_havuzu_guncelle(None, yuk, simdi).unwrap();
        assert_eq!(h.pencereler["5s"].aktif, Some(false));
        assert_eq!(h.pencereler["hafta"].aktif, None);
        let (ad, sekiz) = h
            .pencereler
            .iter()
            .find(|(_, p)| p.uzunluk_dk == 480)
            .expect("8 saatlik pencere");
        assert!(!kadran_model::standart_pencere_mi(ad));
        assert_eq!(sekiz.etiket.as_deref(), Some("8 saatlik"));

        // Kullanım başlayınca işaret kalkar.
        let yuk2 = json!({
            "kaynak": "oauth_usage",
            "five_hour": { "utilization": 3, "resets_at": "2026-12-02T15:00:00Z" },
            "seven_day": { "utilization": 10, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (h2, _) = claude_havuzu_guncelle(Some(&h), yuk2, simdi.ekle_sn(300)).unwrap();
        assert_eq!(h2.pencereler["5s"].aktif, None);

        // Sıfırlaması geçen 5 sa "başlamadı"ya döner.
        let mut h3 = h2.clone();
        suresi_dolan_pencereleri_hesapla(&mut h3, z("2026-12-02T15:01:00Z"));
        assert_eq!(h3.pencereler["5s"].aktif, Some(false));
    }

    #[test]
    fn ultra_etiketi_ile_isleyen_5s_dogrulama_bekler() {
        let simdi = z("2026-12-02T10:00:00Z");
        // Yük Ultra diyor ama 5 sa penceresi işliyor: çelişki.
        let yuk = json!({
            "kaynak": "oauth_usage",
            "plan": "ultra",
            "five_hour": { "utilization": 20, "resets_at": "2026-12-02T13:00:00Z" },
            "seven_day": { "utilization": 10, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (h, _) = claude_havuzu_guncelle(None, yuk, simdi).unwrap();
        let p = h.plan.as_ref().expect("plan");
        assert_eq!(p.kod, "ultra");
        assert_eq!(p.gorunen, "Ultra · doğrulama bekleniyor");
        assert_eq!(p.guven, PlanGuveni::Tahmini);

        // Ultra ve kullanılmamış (başlamamış) 5 sa: çelişki yok.
        let yuk2 = json!({
            "kaynak": "oauth_usage",
            "plan": "ultra",
            "five_hour": { "utilization": 0, "resets_at": null },
            "seven_day": { "utilization": 10, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (h2, _) = claude_havuzu_guncelle(None, yuk2, simdi).unwrap();
        assert_eq!(h2.plan.as_ref().unwrap().gorunen, "Ultra");

        // Önceki plan Ultra iken kısmi yük eski 5 sa'yi taşımaz.
        let mut eski = h.clone();
        eski.plan = h2.plan.clone();
        let kismi = json!({
            "kaynak": "statusline",
            "seven_day": { "used_percentage": 11, "resets_at": "2026-12-06T07:00:00Z" }
        });
        let (h3, _) = claude_havuzu_guncelle(Some(&eski), kismi, simdi.ekle_sn(200)).unwrap();
        assert!(!h3.pencereler.contains_key("5s"));
    }

    #[test]
    fn kira_yoneticisi_iki_dakikada_ikinci_sohbeti_engeller() {
        let simdi = z("2026-11-15T18:00:00Z");
        let mut kira = KiraYoneticisi::default();

        let ilk = kira.talep_et("sohbet-1", None, simdi);
        assert!(ilk.verildi);
        assert_eq!(ilk.kalan_sn, 120);

        let ikinci = kira.talep_et("sohbet-2", None, simdi.ekle_sn(45));
        assert!(!ikinci.verildi);
        assert_eq!(ikinci.sahip, "sohbet-1");
        assert_eq!(ikinci.kalan_sn, 75);

        // Aynı sohbet yenileyebilir
        let yenile = kira.talep_et("sohbet-1", None, simdi.ekle_sn(50));
        assert!(yenile.verildi);

        // Kira bitince sohbet-2 alabilir
        let sonraki = kira.talep_et("sohbet-2", None, simdi.ekle_sn(175));
        assert!(sonraki.verildi);
        assert_eq!(sonraki.sahip, "sohbet-2");
    }
}
