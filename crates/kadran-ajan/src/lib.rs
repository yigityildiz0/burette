//! Codex, Antigravity ve Claude Code oturumlarının canlı ajan ağacını okuyan,
//! normalize eden olay okuyucusu.
//!
//! Kaynaklar salt okunur ve kilitlenmeden yoklanır (Codex durum veritabanı + rollout JSONL,
//! Antigravity özet SQLite'ı + konuşma dökümleri, Claude Code oturum
//! kayıtları + dökümleri). Çıktı [`AjanAnlik`]: yalnız tür, sayı, zaman, karma kimlik ve
//! ayrıştırılmış model kimliği; istem/yanıt metni, başlık, komut satırı ve dosya yolu yoktur.
//! Yeni model adları ve platform ajanları kod güncellemesi gerektirmez: model kimliği sabit
//! listeye dayanmadan ayrıştırılır ([`model_ayristir`]). Servis bu crate'i yoklama döngüsünde
//! çalıştırıp `GET /v1/ajanlar` ve `ajanlar.json` olarak yayınlar.

pub mod agy_transkript;
pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod codex_db;
pub mod esnek;
pub mod kayit;
pub mod kuyruk;
pub mod model;
pub mod model_kimlik;
pub mod siniflandir;
pub mod surec;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use kadran_model::UtcZaman;

pub use antigravity::AntigravityOkuyucu;
pub use claude::ClaudeOkuyucu;
pub use codex::CodexOkuyucu;
pub use kayit::{AjanKaydi, Kurallar};
pub use kuyruk::KuyrukSinirlari;
pub use model::{
    AJAN_SEMA_SURUMU, Ajan, AjanAnlik, AjanDurumu, AjanSayilari, Etkinlik, HataTuru, KaynakDurumu,
    KaynakOzeti, Platform, kimlik_karma, oturum_karma,
};
pub use model_kimlik::{ModelBilgisi, model_ayristir};

/// Bir kaynağın tek yoklama sonucu.
#[derive(Debug, Clone, Default)]
pub struct OkumaSonucu {
    pub durum: KaynakDurumu,
    pub kayitlar: Vec<AjanKaydi>,
}

impl OkumaSonucu {
    pub fn durum(durum: KaynakDurumu) -> Self {
        Self {
            durum,
            kayitlar: Vec::new(),
        }
    }
}

/// Okuyucu yapılandırması. `None` / boş kaynak kapalıdır.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Yapilandirma {
    /// `<CODEX_HOME>\sessions`; durum veritabanı (`state_<n>.sqlite`) bir üst klasörde aranır.
    pub codex_oturum_koku: Option<PathBuf>,
    /// Antigravity `conversation_summaries.db` yolları; dökümler yanlarındaki `brain` klasöründe.
    pub agy_ozet_db: Vec<PathBuf>,
    /// Claude Code ana klasörü (`~\.claude`: `sessions\`, `projects\`).
    pub claude_koku: Option<PathBuf>,
    pub kurallar: Kurallar,
}

/// Kullanıcı ev klasörü (`USERPROFILE`, yoksa `HOME`); kodda sabit kullanıcı yolu yoktur.
pub fn ev_dizini() -> Option<PathBuf> {
    ["USERPROFILE", "HOME"]
        .iter()
        .filter_map(std::env::var_os)
        .find(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// `CODEX_HOME` ya da `<ev>\.codex`.
pub fn varsayilan_codex_dizini(ev: &Path) -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| ev.join(".codex"))
}

/// Antigravity CLI (birincil) ve masaüstü uygulamasının özet veritabanı varsayılan yolları.
pub fn varsayilan_agy_ozet_db(ev: &Path) -> Vec<PathBuf> {
    ["antigravity-cli", "antigravity"]
        .iter()
        .map(|d| ev.join(".gemini").join(d).join("conversation_summaries.db"))
        .collect()
}

/// `CLAUDE_CONFIG_DIR` ya da `<ev>\.claude`.
pub fn varsayilan_claude_dizini(ev: &Path) -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| ev.join(".claude"))
}

/// Tüm kaynaklar varsayılan konumlarında açık yapılandırma (ölçüm aracı ve testler için).
pub fn varsayilan_yapilandirma() -> Yapilandirma {
    let ev = ev_dizini();
    Yapilandirma {
        codex_oturum_koku: ev
            .as_deref()
            .map(|e| varsayilan_codex_dizini(e).join("sessions")),
        agy_ozet_db: ev
            .as_deref()
            .map(varsayilan_agy_ozet_db)
            .unwrap_or_default(),
        claude_koku: ev.as_deref().map(varsayilan_claude_dizini),
        kurallar: Kurallar::default(),
    }
}

/// Üç kaynağı birleştiren okuyucu. Durumludur: dosya ofsetleri ve önbellek turlar arasında korunur.
#[derive(Debug)]
pub struct AjanOkuyucu {
    codex: Option<CodexOkuyucu>,
    agy: Option<AntigravityOkuyucu>,
    claude: Option<ClaudeOkuyucu>,
    kurallar: Kurallar,
    /// Kaynak başına son yoklama sonucu ([`KAYNAKLAR`] sırasıyla). Bir turda atlanan kaynak
    /// için yeniden kullanılır.
    son: [Option<OkumaSonucu>; 3],
}

/// Kaynakların sabit sırası (`AjanOkuyucu::tara_secili` ve önbellek dizini).
pub const KAYNAKLAR: [Platform; 3] = [Platform::Codex, Platform::Antigravity, Platform::ClaudeDis];

impl AjanOkuyucu {
    pub fn yeni(y: Yapilandirma) -> Self {
        Self {
            codex: y.codex_oturum_koku.map(CodexOkuyucu::yeni),
            agy: (!y.agy_ozet_db.is_empty()).then(|| AntigravityOkuyucu::yeni(y.agy_ozet_db)),
            claude: y.claude_koku.map(ClaudeOkuyucu::yeni),
            kurallar: y.kurallar,
            son: Default::default(),
        }
    }

    /// Claude Code okuyucusunun son turda okuduğu bayt (ölçüm için).
    pub fn claude_okunan_bayt(&self) -> u64 {
        self.claude
            .as_ref()
            .map_or(0, ClaudeOkuyucu::son_okunan_bayt)
    }

    /// Claude Code okuyucusunda bütçe yüzünden ertelenen ilk okuma var mı.
    pub fn claude_bekleyen_var(&self) -> bool {
        self.claude
            .as_ref()
            .is_some_and(ClaudeOkuyucu::bekleyen_var)
    }

    /// Tüm kaynakları bir kez yoklar ve normalize anlık üretir (`sira` 0; yayıncı atar).
    ///
    /// Her kaynak ayrı yalıtılır: birinde beklenmeyen bir panik o kaynağı yalnız bu tur için
    /// `okunamadi` yapar; diğer kaynaklar ve okuyucunun durumu (ofsetler, önbellekler) korunur.
    /// Paniğe yol açan satır ofset ilerlediği için sonraki turda yeniden okunmaz.
    pub fn tara(&mut self, simdi: UtcZaman) -> AjanAnlik {
        self.tara_secili(simdi, |_| true)
    }

    /// [`Self::tara`] gibi; yalnız `sec` doğru dönen kaynaklar yoklanır, diğerlerinin son sonucu
    /// yeniden kullanılır (hiç yoklanmamış kaynak her durumda yoklanır). Zaman kuralları
    /// ([`anlik_derle`]) her turda tüm kaynaklara `simdi` ile uygulanır.
    pub fn tara_secili(&mut self, simdi: UtcZaman, sec: impl Fn(Platform) -> bool) -> AjanAnlik {
        let k = self.kurallar;
        let mut sonuclar: Vec<(Platform, Option<OkumaSonucu>)> = Vec::with_capacity(4);
        for (i, platform) in KAYNAKLAR.into_iter().enumerate() {
            let yokla = sec(platform) || self.son[i].is_none();
            let sonuc = if yokla {
                let yeni = match platform {
                    Platform::Codex => self
                        .codex
                        .as_mut()
                        .map(|o| yalitilmis(|| o.tara(simdi, &k))),
                    Platform::Antigravity => {
                        self.agy.as_mut().map(|o| yalitilmis(|| o.tara(simdi, &k)))
                    }
                    Platform::ClaudeDis => self
                        .claude
                        .as_mut()
                        .map(|o| yalitilmis(|| o.tara(simdi, &k))),
                };
                // Kapalı kaynak (`None`) önbelleğe girmez; her turda yine `None` döner.
                self.son[i] = yeni.clone();
                yeni
            } else {
                self.son[i].clone()
            };
            sonuclar.push((platform, sonuc));
        }
        anlik_derle(sonuclar, simdi, &k)
    }
}

/// Bir kaynağın yoklamasını panikten yalıtır; panikte kaynak bu tur `okunamadi` döner.
fn yalitilmis(tara: impl FnOnce() -> OkumaSonucu) -> OkumaSonucu {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(tara))
        .unwrap_or_else(|_| OkumaSonucu::durum(KaynakDurumu::Okunamadi))
}

/// Ebeveyn zincirinin tepesi (kök oturum). Ebeveyn listede yoksa bilinen en üst kimlik kök
/// sayılır; döngüye karşı en çok 64 adım.
fn kok_bul(kimlik: &str, ebeveynler: &HashMap<String, Option<String>>) -> String {
    let mut simdiki = kimlik.to_string();
    for _ in 0..64 {
        match ebeveynler.get(&simdiki) {
            Some(Some(e)) if *e != simdiki => simdiki = e.clone(),
            Some(_) => break,
            // Ebeveyn bu anlıkta yok (bitmiş/pencere dışı): bilinen en üst kimlik.
            None => break,
        }
    }
    simdiki
}

/// Kaynak sonuçlarını tekilleştirir, kök oturumu çözer, kurallara göre süzer ve sıralar.
pub fn anlik_derle(
    sonuclar: impl IntoIterator<Item = (Platform, Option<OkumaSonucu>)>,
    simdi: UtcZaman,
    kurallar: &Kurallar,
) -> AjanAnlik {
    let mut anlik = AjanAnlik::bos(simdi);
    for (platform, sonuc) in sonuclar {
        let Some(sonuc) = sonuc else {
            anlik.kaynaklar.insert(
                platform.kod().to_string(),
                KaynakOzeti {
                    durum: KaynakDurumu::Kapali,
                    ajan: 0,
                },
            );
            continue;
        };
        let mut tekil: BTreeMap<String, AjanKaydi> = BTreeMap::new();
        for k in sonuc.kayitlar {
            match tekil.get(&k.yerel_kimlik) {
                Some(var) if var.son_etkinlik >= k.son_etkinlik => {}
                _ => {
                    tekil.insert(k.yerel_kimlik.clone(), k);
                }
            }
        }
        let ebeveynler: HashMap<String, Option<String>> = tekil
            .iter()
            .map(|(k, v)| (k.clone(), v.ebeveyn_yerel.clone()))
            .collect();
        for k in tekil.values_mut() {
            if k.oturum_yerel.is_none() {
                k.oturum_yerel = Some(kok_bul(&k.yerel_kimlik, &ebeveynler));
            }
        }
        let gorunen: Vec<Ajan> = tekil
            .values()
            .filter_map(|k| k.yayin(simdi, kurallar))
            .collect();
        anlik.kaynaklar.insert(
            platform.kod().to_string(),
            KaynakOzeti {
                durum: sonuc.durum,
                ajan: gorunen.len(),
            },
        );
        anlik.ajanlar.extend(gorunen);
    }
    anlik.ajanlar.sort_by(|a, b| {
        (a.platform, a.baslama.unwrap_or(a.son_etkinlik), &a.kimlik).cmp(&(
            b.platform,
            b.baslama.unwrap_or(b.son_etkinlik),
            &b.kimlik,
        ))
    });
    anlik
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secili_tarama_atlanan_kaynagin_son_sonucunu_kullanir() {
        let kok = std::env::temp_dir().join(format!("ajan-secili-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kok);
        std::fs::create_dir_all(kok.join("projects")).unwrap();
        let y = Yapilandirma {
            claude_koku: Some(kok.clone()),
            ..Yapilandirma::default()
        };
        let mut o = AjanOkuyucu::yeni(y);
        let durum = |a: &AjanAnlik| a.kaynaklar.get(Platform::ClaudeDis.kod()).map(|k| k.durum);
        let ilk = o.tara(UtcZaman::simdi());
        assert_eq!(durum(&ilk), Some(KaynakDurumu::Izleniyor));
        std::fs::remove_dir_all(&kok).unwrap();
        // Atlanan kaynak: son sonuç (izleniyor) yeniden kullanılır, dizin yoklanmaz.
        let atlanan = o.tara_secili(UtcZaman::simdi(), |_| false);
        assert_eq!(durum(&atlanan), Some(KaynakDurumu::Izleniyor));
        // Seçilen kaynak yeniden yoklanır.
        let secilen = o.tara_secili(UtcZaman::simdi(), |p| p == Platform::ClaudeDis);
        assert_eq!(durum(&secilen), Some(KaynakDurumu::Bulunamadi));
    }

    #[test]
    fn kaynak_panigi_yalitilir_okunamadi_doner() {
        let sonuc = yalitilmis(|| panic!("deneme paniği"));
        assert_eq!(sonuc.durum, KaynakDurumu::Okunamadi);
        assert!(sonuc.kayitlar.is_empty());
        let sonuc = yalitilmis(|| OkumaSonucu::durum(KaynakDurumu::Izleniyor));
        assert_eq!(sonuc.durum, KaynakDurumu::Izleniyor);
    }

    #[test]
    fn kok_oturum_zincirden_cozulur_dongu_kilitlemez() {
        let mut e: HashMap<String, Option<String>> = HashMap::new();
        e.insert("kok".into(), None);
        e.insert("a".into(), Some("kok".into()));
        e.insert("b".into(), Some("a".into()));
        e.insert("yetim".into(), Some("listede-yok".into()));
        e.insert("d1".into(), Some("d2".into()));
        e.insert("d2".into(), Some("d1".into()));
        assert_eq!(kok_bul("b", &e), "kok");
        assert_eq!(kok_bul("kok", &e), "kok");
        assert_eq!(kok_bul("yetim", &e), "listede-yok");
        let d = kok_bul("d1", &e);
        assert!(d == "d1" || d == "d2");
    }

    #[test]
    fn alt_ajan_ve_ana_ajan_ayni_oturum_karmasini_tasir() {
        let simdi = UtcZaman::simdi();
        let mut kok = AjanKaydi::yeni(Platform::Codex, "kok-thread", simdi);
        kok.basladi(simdi);
        let mut alt = AjanKaydi::yeni(Platform::Codex, "alt-thread", simdi);
        alt.ebeveyn_yerel = Some("kok-thread".into());
        alt.basladi(simdi);
        let anlik = anlik_derle(
            [(
                Platform::Codex,
                Some(OkumaSonucu {
                    durum: KaynakDurumu::Izleniyor,
                    kayitlar: vec![kok, alt],
                }),
            )],
            simdi,
            &Kurallar::default(),
        );
        assert_eq!(anlik.ajanlar.len(), 2);
        let beklenen = oturum_karma(Platform::Codex, "kok-thread");
        assert!(
            anlik
                .ajanlar
                .iter()
                .all(|a| a.oturum.as_deref() == Some(beklenen.as_str()))
        );
        let alt = anlik.ajanlar.iter().find(|a| a.ebeveyn.is_some()).unwrap();
        assert!(alt.alt_ajan);
        assert!(
            !anlik
                .ajanlar
                .iter()
                .find(|a| a.ebeveyn.is_none())
                .unwrap()
                .alt_ajan
        );
    }
}
