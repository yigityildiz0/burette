//! Yerel yapay zekâ kodlama günlüklerinden token ve API-eşdeğeri maliyet özeti.
//!
//! Claude Code (`~/.claude/projects/**/*.jsonl`, alt ajan ve iş akışı dökümleri dahil) ve Codex
//! (`~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`) günlüklerini **salt okur**, kilitlemez,
//! değişmemiş dosyayı açmaz. Okunan kullanım 15 dakikalık kovalara (platform × model × katman)
//! toplanır ve SQLite durum dosyasında tutulur; 35 günden eskisi budanır. Özet istendiğinde
//! kovalar kullanıcının yerel gününe göre gruplanır ve fiyat tablosuyla $'a çevrilir.
//!
//! Gizlilik: istem, yanıt, araç girdisi, dosya yolu ya da içerik saklanmaz, çıktıya yazılmaz.
//! Durumda yalnız sayılar, model adı, zaman, yol karması ve ileti kimliği karması bulunur.
//!
//! Kaynak sınırı: tur başına bayt/süre bütçesi ([`TurButcesi`]); büyük dosya sabit tamponla
//! akışla okunur. İlk dizinleme [`TurSonucu::bitti`] `true` olana kadar ardışık turlarla biter.
//!
//! ```no_run
//! use kadran_maliyet::{MaliyetAyari, MaliyetTarayici};
//! let mut t = MaliyetTarayici::yeni(MaliyetAyari::varsayilan(Some("maliyet.sqlite".into()))).unwrap();
//! loop {
//!     let simdi = time::OffsetDateTime::now_utc();
//!     if t.tur(simdi).unwrap().bitti {
//!         break;
//!     }
//! }
//! let ozet = t.ozet(time::OffsetDateTime::now_utc(), time::UtcOffset::from_hms(3, 0, 0).unwrap()).unwrap();
//! println!("{}", serde_json::to_string(&ozet).unwrap());
//! ```

mod claude;
mod codex;
mod depo;
mod fiyat;
mod model;
mod okuyucu;
mod ozet;
mod sayac;
mod tarama;
mod toplayici;

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use time::{OffsetDateTime, UtcOffset};

use crate::depo::{Depo, DosyaDurumu, KovaAnahtari};
use crate::fiyat::Fiyatlar;
use crate::okuyucu::{Butce, Konum, satirlari_oku};
use crate::sayac::Sayac;
use crate::tarama::{Aday, Sinirlar, claude_tara, codex_tara, tek_aday, yol_karmasi};
use crate::toplayici::{Bulucular, CEYREK_SN, SonIstek, Toplayici};

pub use crate::fiyat::{
    ANTHROPIC_FIYAT_KAYNAGI, FIYAT_ERISIM_TARIHI, FiyatTablosu, KatmanFiyati, ModelFiyati,
    OPENAI_FIYAT_KAYNAGI, UzunBaglam,
};
pub use crate::model::model_anahtari;
pub use crate::okuyucu::TurButcesi;
pub use crate::ozet::{
    API_DEGERI_NOTU, DONEM_GUN, GRAFIK_GUN, GunlukOzet, MALIYET_SEMA_SURUMU, MaliyetOzeti,
    ModelPayi, PlatformOzeti, TokenDokumu,
};
pub use crate::sayac::Platform;

const GUN_SN: i64 = 86_400;
/// Değişim zamanı bundan eski dosya ve klasör taranmaz.
const TARAMA_GUN: i64 = 32;
/// Bundan eski kayıt sayılmaz, kovası budanır.
const SAKLAMA_GUN: i64 = 35;
/// Tam tarama aralığı.
const TAM_TARAMA_SN: i64 = 30 * 60;
/// Bu kadar yakın zamanda değişmiş Claude dosyalarında canlı dosya bilgisi kullanılır.
const SICAK_SN: i64 = 24 * 3600;
/// Budama en çok bu aralıkla (ve yalnız zaten yazılan bir turda) yapılır.
const BUDAMA_ARALIK_SN: i64 = 6 * 3600;

/// Tarayıcı hatası.
#[derive(Debug, thiserror::Error)]
pub enum MaliyetHatasi {
    #[error("maliyet durum veritabanı: {0}")]
    Veritabani(#[from] rusqlite::Error),
}

/// Tarayıcı ayarı.
#[derive(Debug, Clone)]
pub struct MaliyetAyari {
    /// Claude yapılandırma kökü (`~/.claude`); dökümler `<kök>/projects` altında. `None`: atla.
    pub claude_kok: Option<PathBuf>,
    /// Codex kökü (`CODEX_HOME` ya da `~/.codex`); rollout'lar `<kök>/sessions` altında. `None`: atla.
    pub codex_kok: Option<PathBuf>,
    /// Kalıcı durum (SQLite) dosyası. `None`: bellek içi (yalnız test/deneme).
    pub durum_yolu: Option<PathBuf>,
    pub fiyatlar: FiyatTablosu,
    pub butce: TurButcesi,
}

fn ortam_yolu(ad: &str) -> Option<PathBuf> {
    std::env::var_os(ad)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

fn ev_dizini() -> Option<PathBuf> {
    ortam_yolu("USERPROFILE").or_else(|| ortam_yolu("HOME"))
}

impl MaliyetAyari {
    /// Kökleri ortamdan çözer: Claude `CLAUDE_CONFIG_DIR` → `~/.claude`; Codex `CODEX_HOME` →
    /// `~/.codex`. Varsayılan fiyat tablosu ve bütçe.
    pub fn varsayilan(durum_yolu: Option<PathBuf>) -> Self {
        Self {
            claude_kok: ortam_yolu("CLAUDE_CONFIG_DIR")
                .or_else(|| ev_dizini().map(|e| e.join(".claude"))),
            codex_kok: ortam_yolu("CODEX_HOME").or_else(|| ev_dizini().map(|e| e.join(".codex"))),
            durum_yolu,
            fiyatlar: FiyatTablosu::varsayilan(),
            butce: TurButcesi::default(),
        }
    }
}

/// Bir turun sonucu (yalnız sayılar).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TurSonucu {
    /// Pencere içindeki (son 32 gün) aday dosya sayısı.
    pub aday_dosya: usize,
    /// Bu turda açılıp okunan dosya.
    pub islenen_dosya: usize,
    pub okunan_bayt: u64,
    /// Bu turda sayılan yeni istek.
    pub yeni_istek: u64,
    /// Tekrar olduğu için sayılmayan satır.
    pub tekrar_atlanan: u64,
    /// Bütçe yüzünden sonraki turlara kalan bayt.
    pub bekleyen_bayt: u64,
    /// Bekleyen iş yok (ilk dizinleme ya da birikmiş iş bitti).
    pub bitti: bool,
    /// Kalıcı durum değişti (özet yeniden üretilmeli).
    pub degisti: bool,
    pub tam_tarama: bool,
    /// Açılamayan/okunamayan dosya.
    pub hatali_dosya: usize,
    /// Satır tavanını aştığı için atlanan satır.
    pub atlanan_dev_satir: u64,
    pub sure_ms: u64,
}

/// Artımlı maliyet tarayıcısı. Tek iş parçacığından kullanılır (servis `spawn_blocking` ile).
pub struct MaliyetTarayici {
    claude_projeler: Option<PathBuf>,
    codex_oturumlar: Option<PathBuf>,
    depo: Depo,
    fiyat: Fiyatlar,
    butce: TurButcesi,
    bul: Bulucular,
    dosyalar: HashMap<u64, DosyaDurumu>,
    /// Ucuz taramanın ulaşmadığı, son tam taramada bulunan dosyalar.
    ek_adaylar: Vec<(Platform, PathBuf)>,
    son_tam_tarama: Option<i64>,
    son_budama: i64,
    son_istek: [Option<SonIstek>; 2],
    ilk_tamam: [bool; 2],
    kaynak_var: [bool; 2],
    satir: Vec<u8>,
}

fn son_istek_coz(m: &str) -> Option<SonIstek> {
    let (z, t) = m.split_once(',')?;
    Some(SonIstek {
        zaman_sn: z.parse().ok()?,
        token: t.parse().ok()?,
    })
}

impl MaliyetTarayici {
    pub fn yeni(ayar: MaliyetAyari) -> Result<Self, MaliyetHatasi> {
        let depo = Depo::ac(ayar.durum_yolu.as_deref())?;
        let dosyalar = depo.dosyalari_yukle()?;
        let mut son_istek = [None, None];
        let mut ilk_tamam = [false, false];
        for p in Platform::HEPSI {
            son_istek[p.indeks()] = depo
                .meta_oku(&format!("son_istek_{}", p.ad()))?
                .as_deref()
                .and_then(son_istek_coz);
            ilk_tamam[p.indeks()] =
                depo.meta_oku(&format!("ilk_tamam_{}", p.ad()))?.as_deref() == Some("1");
        }
        let son_budama = depo
            .meta_oku("son_budama")?
            .and_then(|m| m.parse().ok())
            .unwrap_or(0);
        Ok(Self {
            claude_projeler: ayar.claude_kok.map(|k| k.join("projects")),
            codex_oturumlar: ayar.codex_kok.map(|k| k.join("sessions")),
            depo,
            fiyat: Fiyatlar::yeni(ayar.fiyatlar),
            butce: ayar.butce,
            bul: Bulucular::yeni(),
            dosyalar,
            ek_adaylar: Vec::new(),
            son_tam_tarama: None,
            son_budama,
            son_istek,
            ilk_tamam,
            kaynak_var: [false, false],
            satir: Vec::new(),
        })
    }

    /// Etkin fiyat tablosu.
    pub fn fiyatlar(&self) -> &FiyatTablosu {
        self.fiyat.tablo()
    }

    /// Fiyat tablosunu değiştirir (kalıcı veriyi etkilemez; özet yeni fiyatla hesaplanır).
    pub fn fiyatlari_degistir(&mut self, tablo: FiyatTablosu) {
        self.fiyat = Fiyatlar::yeni(tablo);
    }

    /// Tur başına bütçeyi değiştirir.
    pub fn butceyi_degistir(&mut self, butce: TurButcesi) {
        self.butce = butce;
    }

    /// Tanı: kalıcı durumdaki (kova, tekrar anahtarı, dosya) satır sayıları.
    pub fn durum_boyutu(&self) -> Result<(u64, u64, u64), MaliyetHatasi> {
        Ok(self.depo.satir_sayilari()?)
    }

    /// Artımlı tur: değişen günlükleri bütçe içinde okur, kovaları günceller. İlk dizinlemede
    /// [`TurSonucu::bitti`] `true` olana kadar art arda çağrılmalıdır.
    pub fn tur(&mut self, simdi: OffsetDateTime) -> Result<TurSonucu, MaliyetHatasi> {
        let sonuc = self.tur_ic(simdi);
        if sonuc.is_err() {
            // Yarım kalan işlem geri alınır; bellekteki konumlar kalıcı durumla eşitlenir.
            self.depo.geri_al();
            self.dosyalar = self.depo.dosyalari_yukle().unwrap_or_default();
        }
        sonuc
    }

    fn tur_ic(&mut self, simdi: OffsetDateTime) -> Result<TurSonucu, MaliyetHatasi> {
        let baslangic = Instant::now();
        let simdi_sn = simdi.unix_timestamp();
        let tam = self
            .son_tam_tarama
            .is_none_or(|t| simdi_sn < t || simdi_sn - t >= TAM_TARAMA_SN);
        let eski_tarih = OffsetDateTime::from_unix_timestamp(simdi_sn - (TARAMA_GUN + 1) * GUN_SN)
            .map(|z| z.date())
            .unwrap_or(time::Date::MIN);
        let sinirlar = Sinirlar {
            eski_ns: (simdi_sn - TARAMA_GUN * GUN_SN).saturating_mul(1_000_000_000),
            sicak_ns: (simdi_sn - SICAK_SN).saturating_mul(1_000_000_000),
            eski_gun: (
                eski_tarih.year(),
                u32::from(u8::from(eski_tarih.month())),
                u32::from(eski_tarih.day()),
            ),
            tam,
        };

        let mut adaylar: Vec<Aday> = Vec::new();
        self.kaynak_var = [false, false];
        if let Some(k) = self.claude_projeler.as_deref().filter(|k| k.is_dir()) {
            self.kaynak_var[Platform::Claude.indeks()] = true;
            claude_tara(k, &sinirlar, &mut adaylar);
        }
        if let Some(k) = self.codex_oturumlar.as_deref().filter(|k| k.is_dir()) {
            self.kaynak_var[Platform::Codex.indeks()] = true;
            codex_tara(k, &sinirlar, &mut adaylar);
        }
        let mut silinecek: Vec<u64> = Vec::new();
        if tam {
            self.son_tam_tarama = Some(simdi_sn);
            self.ek_adaylar = adaylar
                .iter()
                .filter(|a| !a.ucuz_kapsar)
                .map(|a| (a.platform, a.yol.clone()))
                .collect();
            let bulunan: HashSet<u64> = adaylar.iter().map(|a| a.karma).collect();
            silinecek = self
                .dosyalar
                .keys()
                .filter(|k| !bulunan.contains(k))
                .copied()
                .collect();
        } else if !self.ek_adaylar.is_empty() {
            let bulunan: HashSet<u64> = adaylar.iter().map(|a| a.karma).collect();
            for (p, yol) in &self.ek_adaylar {
                if !bulunan.contains(&yol_karmasi(yol))
                    && let Some(a) = tek_aday(*p, yol, &sinirlar)
                {
                    adaylar.push(a);
                }
            }
        }

        let mut sonuc = TurSonucu {
            aday_dosya: adaylar.len(),
            tam_tarama: tam,
            ..TurSonucu::default()
        };
        let mut islenecek: Vec<&Aday> = adaylar
            .iter()
            .filter(|a| {
                self.dosyalar
                    .get(&a.karma)
                    .is_none_or(|d| !(d.tamam && d.boy == a.boy && d.degisim_ns == a.degisim_ns))
            })
            .collect();
        islenecek.sort_by_key(|a| std::cmp::Reverse(a.degisim_ns));

        let mut kovalar: HashMap<KovaAnahtari, Sayac> = HashMap::new();
        let mut butce = Butce::yeni(self.butce, baslangic);
        let mut bekleyen = [0u64; 2];
        let pencere_bas_sn = simdi_sn - SAKLAMA_GUN * GUN_SN;
        for aday in islenecek {
            // Tarama bütçeyi yemiş olsa da turda en az bir dosya ilerler.
            if butce.bitti() && sonuc.islenen_dosya > 0 {
                let ofset = self.dosyalar.get(&aday.karma).map_or(0, |d| d.ofset);
                bekleyen[aday.platform.indeks()] += aday.boy.saturating_sub(ofset);
                continue;
            }
            let Ok(dosya) = File::open(&aday.yol) else {
                sonuc.hatali_dosya += 1;
                continue;
            };
            let Ok(boy) = dosya.metadata().map(|m| m.len()) else {
                sonuc.hatali_dosya += 1;
                continue;
            };
            let durum = self
                .dosyalar
                .entry(aday.karma)
                .or_insert_with(|| DosyaDurumu::yeni(aday.platform));
            if durum.platform != aday.platform
                || boy < durum.ofset
                || matches!((durum.olusma_ns, aday.olusma_ns), (Some(a), Some(b)) if a != b)
            {
                durum.platform = aday.platform;
                durum.sifirla();
            }
            durum.olusma_ns = aday.olusma_ns.or(durum.olusma_ns);
            self.depo.islem_baslat()?;

            let mut toplayici = Toplayici {
                depo: &self.depo,
                fiyat: &self.fiyat,
                bul: &self.bul,
                pencere_bas_sn,
                kovalar: &mut kovalar,
                son_istek: &mut self.son_istek,
                yeni_istek: 0,
                tekrar: 0,
                hata: None,
            };
            let mut konum = Konum {
                ofset: durum.ofset,
                atla: durum.atla,
            };
            let platform = aday.platform;
            let okuma = {
                let mut isle = |satir: &[u8]| match platform {
                    Platform::Claude => claude::satir_isle(satir, &mut toplayici, durum),
                    Platform::Codex => codex::satir_isle(satir, &mut toplayici, durum),
                };
                satirlari_oku(
                    dosya,
                    boy,
                    &mut konum,
                    &mut self.satir,
                    &mut butce,
                    &mut isle,
                )
            };
            if let Some(e) = toplayici.hata.take() {
                return Err(e.into());
            }
            sonuc.yeni_istek += toplayici.yeni_istek;
            sonuc.tekrar_atlanan += toplayici.tekrar;
            sonuc.islenen_dosya += 1;
            durum.kirli = true;
            match okuma {
                Ok(o) => {
                    sonuc.okunan_bayt += o.okunan;
                    sonuc.atlanan_dev_satir += o.atlanan_dev_satir;
                    durum.ofset = konum.ofset;
                    durum.atla = konum.atla;
                    durum.tamam = o.sona_ulasti;
                    durum.boy = boy;
                    durum.degisim_ns = aday.degisim_ns;
                    if !o.sona_ulasti {
                        bekleyen[platform.indeks()] += boy.saturating_sub(konum.ofset);
                    }
                }
                Err(_) => {
                    // Okuma yarıda kesildi: konum işlenen son satırın sonundadır (ikinci kez
                    // sayılmaz); dosya sonraki turda kaldığı yerden yeniden denenir.
                    sonuc.hatali_dosya += 1;
                    durum.ofset = konum.ofset;
                    durum.atla = konum.atla;
                    durum.tamam = false;
                }
            }
        }

        let mut bayrak_degisti = false;
        for p in Platform::HEPSI {
            let i = p.indeks();
            sonuc.bekleyen_bayt += bekleyen[i];
            if bekleyen[i] == 0 && !self.ilk_tamam[i] {
                self.ilk_tamam[i] = true;
                bayrak_degisti = true;
                self.depo.islem_baslat()?;
                self.depo.meta_yaz(&format!("ilk_tamam_{}", p.ad()), "1")?;
            }
        }
        sonuc.bitti = sonuc.bekleyen_bayt == 0;

        // Kalıcı yazım: yalnız gerçekten değişen bir şey varsa (boşta diske yazma yok).
        if !silinecek.is_empty() {
            self.depo.islem_baslat()?;
            for k in &silinecek {
                self.dosyalar.remove(k);
                self.depo.dosya_sil(*k)?;
            }
        }
        if self.depo.islem_acik() {
            self.depo.kovalari_yaz(&kovalar)?;
            for (karma, d) in &mut self.dosyalar {
                if d.kirli {
                    self.depo.dosya_yaz(*karma, d)?;
                    d.kirli = false;
                }
            }
            for p in Platform::HEPSI {
                if let Some(s) = self.son_istek[p.indeks()] {
                    self.depo.meta_yaz(
                        &format!("son_istek_{}", p.ad()),
                        &format!("{},{}", s.zaman_sn, s.token),
                    )?;
                }
            }
            if simdi_sn - self.son_budama >= BUDAMA_ARALIK_SN || simdi_sn < self.son_budama {
                self.depo.buda(pencere_bas_sn.div_euclid(CEYREK_SN))?;
                self.son_budama = simdi_sn;
                self.depo.meta_yaz("son_budama", &simdi_sn.to_string())?;
            }
            self.depo.islem_bitir()?;
            sonuc.degisti = !kovalar.is_empty() || bayrak_degisti;
        }
        sonuc.sure_ms = u64::try_from(baslangic.elapsed().as_millis()).unwrap_or(u64::MAX);
        tracing::debug!(
            aday = sonuc.aday_dosya,
            islenen = sonuc.islenen_dosya,
            bayt = sonuc.okunan_bayt,
            istek = sonuc.yeni_istek,
            bekleyen = sonuc.bekleyen_bayt,
            sure_ms = sonuc.sure_ms,
            "maliyet turu"
        );
        Ok(sonuc)
    }

    /// Yerel güne göre özet. `yerel_saat_farki`: kullanıcının UTC farkı (ör. İstanbul +03:00);
    /// tüm 31 güne aynı fark uygulanır.
    pub fn ozet(
        &self,
        simdi: OffsetDateTime,
        yerel_saat_farki: UtcOffset,
    ) -> Result<MaliyetOzeti, MaliyetHatasi> {
        let fark_sn = i64::from(yerel_saat_farki.whole_seconds());
        let kovalar = self
            .depo
            .kovalari_oku(ozet::alt_sinir_ceyrek(simdi.unix_timestamp(), fark_sn))?;
        let girdi = |p: Platform| ozet::PlatformGirdisi {
            kaynak_bulundu: self.kaynak_var[p.indeks()],
            ilk_dizinleme_tamam: self.ilk_tamam[p.indeks()],
            son_istek: self.son_istek[p.indeks()],
        };
        Ok(ozet::hesapla(
            &kovalar,
            &self.fiyat,
            simdi,
            yerel_saat_farki,
            [girdi(Platform::Claude), girdi(Platform::Codex)],
        ))
    }
}
