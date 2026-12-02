//! Codex durum veritabanı katmanı: birincil kaynak `<codex>\state_<n>.sqlite` → `threads`,
//! tur durumu `thread_history_<n>.sqlite` → `thread_turns`.
//!
//! Yeni Codex sürümlerinde oturumların çoğu yalnız SQLite'ta durur (rollout dosyalarının çoğu
//! sıkıştırılmış ya da silinmiş); rollout dosyasının değişim zamanı da açık tutamaç yüzünden
//! dakikalarca geride kalabilir. Bu yüzden:
//! - Hangi konuların (thread) izleneceğine `threads.updated_at_ms` karar verir (dosya zamanı değil).
//! - Veritabanı `SQLITE_OPEN_READ_ONLY` + `query_only` + kısa `busy_timeout` ile açılır;
//!   `immutable` KULLANILMAZ (WAL'daki son yazımlar görünsün). Her sorgu kısa tek işlemdir,
//!   bağlantı tur sonunda kapanır (checkpoint engellenmez, dosya yeniden adlandırılabilir).
//! - Seçilen sütunlar beyaz listedir: `title`, `preview`, `first_user_message`, `cwd`, `name`,
//!   `agent_path` hiç sorgulanmaz. Hata JSON'u yalnız bellekte türe çevrilir.
//! - Rollout yolu `\\?\` önekinden arındırılır; yalnız Codex klasörü altındaki `rollout-*.jsonl`
//!   açılır (yol veritabanından gelse de `auth.json` gibi dosyalar okunmaz).
//! - Sürüm numarası sabit değildir: en yüksek `state_<n>.sqlite` / `thread_history_<n>.sqlite`
//!   kullanılır.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use kadran_model::UtcZaman;
use rusqlite::types::Value as SqlDeger;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::codex::{kok_adi, rollout_adi_mi, satir_isle};
use crate::kayit::{AjanKaydi, Kurallar};
use crate::kuyruk::{JsonlKuyruk, KuyrukSinirlari};
use crate::model::{AjanDurumu, Etkinlik, HataTuru, Platform, kisa_ad, model_kimligi};
use crate::siniflandir::hata_turu_metinden;

const MIB: u64 = 1024 * 1024;
/// Veritabanı dosyalarının yeniden keşif aralığı.
const KESIF_SN: i64 = 60;
/// Aranan en yüksek şema numarası (`state_64.sqlite`'a kadar).
const AZAMI_SURUM: u32 = 64;
/// Tur başına rollout dosyalarından okunacak en çok bayt.
const ROLLOUT_BUTCESI: u64 = 32 * MIB;
/// En çok bu kadar konu izlenir.
const AZAMI_KONU: usize = 500;
/// Pencerede konu yokken veritabanı bu aralıkla sorgulanır (boşta maliyet).
const BOSTA_SORGU_SN: i64 = 10;

/// Rollout okuma sınırları: ilk satır (oturum başı) + en çok son 4 MiB.
const ROLLOUT_SINIRLARI: KuyrukSinirlari = KuyrukSinirlari {
    tur_azami_bayt: 8 * MIB,
    ilk_tam_okuma_siniri: 8 * MIB,
    ilk_son_bolum: 4 * MIB,
    ilk_satir_azami: 4 * MIB,
    yarim_satir_tavani: 8 * MIB,
};

/// `\\?\C:\…` ve `\\?\UNC\…` öneklerini kaldırır.
pub fn yol_normallestir(ham: &str) -> PathBuf {
    let s = ham.trim();
    if let Some(r) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{r}"))
    } else if let Some(r) = s.strip_prefix(r"\\?\") {
        PathBuf::from(r)
    } else {
        PathBuf::from(s)
    }
}

/// Karşılaştırma anahtarı: küçük harf, ters bölü, önek yok.
pub fn yol_anahtari(yol: &Path) -> String {
    let s = yol.to_string_lossy().replace('/', "\\");
    let s = s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s);
    s.trim_end_matches('\\').to_lowercase()
}

/// `yol`, `kok` altında mı (büyük/küçük harf duyarsız, `..` içermez).
fn kok_altinda_mi(yol: &Path, kok: &Path) -> bool {
    let y = yol_anahtari(yol);
    let k = yol_anahtari(kok);
    !y.contains("\\..\\")
        && y.len() > k.len()
        && y.starts_with(&k)
        && y.as_bytes()[k.len()] == b'\\'
}

/// `dizin` içinde en yüksek numaralı `<on_ek>_<n>.sqlite`.
fn en_yeni_db(dizin: &Path, on_ek: &str) -> Option<PathBuf> {
    (1..=AZAMI_SURUM)
        .rev()
        .map(|n| dizin.join(format!("{on_ek}_{n}.sqlite")))
        .find(|y| y.is_file())
}

fn salt_okunur_ac(yol: &Path) -> rusqlite::Result<Connection> {
    let c = Connection::open_with_flags(
        yol,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    c.busy_timeout(Duration::from_millis(250))?;
    c.pragma_update(None, "query_only", true)?;
    Ok(c)
}

fn sutunlar(c: &Connection, tablo: &str) -> rusqlite::Result<Vec<String>> {
    let mut s = c.prepare(&format!("PRAGMA table_info({tablo})"))?;
    let v = s
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

fn metin(v: &SqlDeger) -> Option<String> {
    match v {
        SqlDeger::Text(t) if !t.trim().is_empty() => Some(t.clone()),
        SqlDeger::Integer(i) => Some(i.to_string()),
        _ => None,
    }
}

fn sayi(v: &SqlDeger) -> Option<i64> {
    match v {
        SqlDeger::Integer(i) => Some(*i),
        SqlDeger::Real(r) if r.is_finite() => Some(*r as i64),
        SqlDeger::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
}

fn ms_zamani(ms: i64) -> Option<UtcZaman> {
    UtcZaman::from_unix_timestamp(ms.div_euclid(1000))
}

/// `threads` satırının beyaz listedeki alanları.
#[derive(Debug, Clone, Default)]
pub(crate) struct KonuSatiri {
    pub id: String,
    pub rollout: Option<String>,
    pub model: Option<String>,
    pub efor: Option<String>,
    pub kaynak_turu: Option<String>,
    pub kaynak: Option<String>,
    pub rol: Option<String>,
    pub takma: Option<String>,
    pub baslatan: Option<String>,
    pub olusma_ms: Option<i64>,
    pub guncelleme_ms: i64,
    pub arsiv: bool,
}

/// İstenen sütunlar; yoksa `NULL` seçilir (ileri uyum).
const KONU_SUTUNLARI: [&str; 11] = [
    "id",
    "rollout_path",
    "model",
    "reasoning_effort",
    "thread_source",
    "source",
    "agent_role",
    "agent_nickname",
    "originator",
    "created_at_ms",
    "archived",
];

/// `threads` tablosundan `alt_sinir_ms` sonrasında güncellenen konuları okur.
pub(crate) fn konulari_oku(db: &Path, alt_sinir_ms: i64) -> rusqlite::Result<Vec<KonuSatiri>> {
    let c = salt_okunur_ac(db)?;
    let mevcut = sutunlar(&c, "threads")?;
    let var = |s: &str| mevcut.iter().any(|m| m == s);
    if !var("id") {
        return Ok(Vec::new());
    }
    let zaman = if var("updated_at_ms") {
        "`updated_at_ms`"
    } else if var("updated_at") {
        "(`updated_at` * 1000)"
    } else {
        return Ok(Vec::new());
    };
    let olusma = |s: &str| {
        if s == "created_at_ms" && !var(s) && var("created_at") {
            "(`created_at` * 1000)".to_string()
        } else if var(s) {
            format!("`{s}`")
        } else {
            "NULL".to_string()
        }
    };
    let secim = KONU_SUTUNLARI
        .iter()
        .map(|s| olusma(s))
        .collect::<Vec<_>>()
        .join(", ");
    let sorgu = format!(
        "SELECT {secim}, {zaman} FROM threads WHERE {zaman} >= ?1 ORDER BY {zaman} DESC LIMIT {AZAMI_KONU}"
    );
    let mut s = c.prepare(&sorgu)?;
    let satirlar = s.query_map([alt_sinir_ms], |r| {
        let mut d = Vec::with_capacity(KONU_SUTUNLARI.len() + 1);
        for i in 0..=KONU_SUTUNLARI.len() {
            d.push(r.get::<_, SqlDeger>(i)?);
        }
        Ok(d)
    })?;
    let mut sonuc = Vec::new();
    for d in satirlar.flatten() {
        let Some(id) = metin(&d[0]).filter(|i| i.len() <= 128) else {
            continue;
        };
        let Some(guncelleme_ms) = sayi(&d[11]) else {
            continue;
        };
        sonuc.push(KonuSatiri {
            id,
            rollout: metin(&d[1]),
            model: metin(&d[2]),
            efor: metin(&d[3]),
            kaynak_turu: metin(&d[4]),
            kaynak: metin(&d[5]),
            rol: metin(&d[6]),
            takma: metin(&d[7]),
            baslatan: metin(&d[8]),
            olusma_ms: sayi(&d[9]),
            guncelleme_ms,
            arsiv: sayi(&d[10]).is_some_and(|a| a != 0),
        });
    }
    Ok(sonuc)
}

/// Konunun son turunun özeti (`thread_turns`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TurOzeti {
    pub durum: String,
    pub baslama_sn: Option<i64>,
    pub bitis_sn: Option<i64>,
    pub hata: Option<HataTuru>,
}

/// Hata JSON'unu (`{"message", "codexErrorInfo"}`) yalnız bellekte türe çevirir.
fn hata_json_turu(ham: &str) -> HataTuru {
    let ipucu = match serde_json::from_str::<Value>(ham) {
        Ok(v) => {
            let bilgi = v.get("codexErrorInfo").map(|b| match b {
                Value::String(s) => s.clone(),
                Value::Object(o) => o.keys().cloned().collect::<Vec<_>>().join(" "),
                _ => String::new(),
            });
            let ileti = v
                .get("message")
                .and_then(Value::as_str)
                .map(|m| m.chars().take(512).collect::<String>());
            format!(
                "{} {}",
                bilgi.unwrap_or_default(),
                ileti.unwrap_or_default()
            )
        }
        Err(_) => ham.chars().take(512).collect(),
    };
    hata_turu_metinden(&ipucu)
}

fn turlari_oku(db: &Path, konular: &[&str]) -> rusqlite::Result<HashMap<String, TurOzeti>> {
    let c = salt_okunur_ac(db)?;
    let mevcut = sutunlar(&c, "thread_turns")?;
    let var = |s: &str| mevcut.iter().any(|m| m == s);
    if !var("thread_id") || !var("status") {
        return Ok(HashMap::new());
    }
    let sec = |s: &str| {
        if var(s) {
            format!("`{s}`")
        } else {
            "NULL".to_string()
        }
    };
    let hata = if var("error_json") {
        "CASE WHEN `status` = 'failed' THEN `error_json` END"
    } else {
        "NULL"
    };
    let sira = if var("rollout_ordinal") {
        "`rollout_ordinal` DESC, "
    } else {
        ""
    };
    let sorgu = format!(
        "SELECT `status`, {}, {}, {hata} FROM thread_turns WHERE `thread_id` = ?1 ORDER BY {sira}{} DESC LIMIT 1",
        sec("started_at"),
        sec("completed_at"),
        sec("started_at"),
    );
    let mut s = c.prepare(&sorgu)?;
    let mut sonuc = HashMap::new();
    for k in konular {
        let satir = s.query_row([k], |r| {
            Ok((
                r.get::<_, SqlDeger>(0)?,
                r.get::<_, SqlDeger>(1)?,
                r.get::<_, SqlDeger>(2)?,
                r.get::<_, SqlDeger>(3)?,
            ))
        });
        if let Ok((durum, bas, bit, hata)) = satir
            && let Some(durum) = metin(&durum)
        {
            sonuc.insert(
                k.to_string(),
                TurOzeti {
                    durum,
                    baslama_sn: sayi(&bas),
                    bitis_sn: sayi(&bit),
                    hata: metin(&hata).map(|h| hata_json_turu(&h)),
                },
            );
        }
    }
    Ok(sonuc)
}

#[derive(Debug)]
struct RolloutIzi {
    kuyruk: JsonlKuyruk,
    ajan: Option<AjanKaydi>,
}

/// Bir turun DB katmanı sonucu.
#[derive(Debug, Default)]
pub(crate) struct DbSonucu {
    pub kayitlar: Vec<AjanKaydi>,
    /// Bu katmanın izlediği rollout dosyaları ([`yol_anahtari`]); klasör taraması bunları atlar.
    pub izlenen: HashSet<String>,
    /// Veritabanı bu tur okunamadı (önceki sonuç kullanıldı).
    pub okunamadi: bool,
}

/// Codex durum veritabanını yoklayan katman.
#[derive(Debug)]
pub(crate) struct CodexDbKatmani {
    kok: PathBuf,
    durum_db: Option<PathBuf>,
    gecmis_db: Option<PathBuf>,
    son_kesif: Option<UtcZaman>,
    izler: BTreeMap<String, RolloutIzi>,
    tur_onbellek: HashMap<String, (i64, Option<TurOzeti>)>,
    son_konular: Vec<KonuSatiri>,
    son_sorgu: Option<UtcZaman>,
    /// Son sorgudaki veritabanı ve WAL imzası `(boy, değişim)`: değişmediyse sorgu atlanır.
    son_imza: Option<DbImzasi>,
}

/// İmza değişmese de veritabanının yeniden sorgulandığı en uzun aralık (sn).
const IMZA_TAZELEME_SN: i64 = 10;

type DbImzasi = [(u64, Option<std::time::SystemTime>); 2];

/// Veritabanı ve `-wal` dosyasının `(boy, değişim)` imzası (dosya yoksa `(0, None)`).
fn db_imzasi(db: &Path) -> DbImzasi {
    let bilgi = |y: &Path| {
        std::fs::metadata(y)
            .map(|m| (m.len(), m.modified().ok()))
            .unwrap_or((0, None))
    };
    let mut wal = db.as_os_str().to_owned();
    wal.push("-wal");
    [bilgi(db), bilgi(Path::new(&wal))]
}

impl CodexDbKatmani {
    /// `kok`: Codex ana klasörü (`CODEX_HOME` / `~\.codex`).
    pub fn yeni(kok: impl Into<PathBuf>) -> Self {
        Self {
            kok: kok.into(),
            durum_db: None,
            gecmis_db: None,
            son_kesif: None,
            izler: BTreeMap::new(),
            tur_onbellek: HashMap::new(),
            son_konular: Vec::new(),
            son_sorgu: None,
            son_imza: None,
        }
    }

    /// Veritabanı yoksa `None` (eski Codex: yalnız klasör taraması).
    pub fn tara(&mut self, simdi: UtcZaman, kurallar: &Kurallar) -> Option<DbSonucu> {
        let kesif = self
            .son_kesif
            .is_none_or(|t| !(0..KESIF_SN).contains(&simdi.fark_sn(t)));
        if kesif {
            self.durum_db = en_yeni_db(&self.kok, "state");
            self.gecmis_db = en_yeni_db(&self.kok, "thread_history");
            self.son_kesif = Some(simdi);
        }
        let db = self.durum_db.clone()?;
        // Pencerede konu yokken (Codex boşta) veritabanı her tur açılmaz.
        if !kesif
            && self.son_konular.is_empty()
            && self
                .son_sorgu
                .is_some_and(|t| (0..BOSTA_SORGU_SN).contains(&simdi.fark_sn(t)))
        {
            return Some(DbSonucu::default());
        }
        let alt_sinir_ms = simdi
            .ekle_sn(-kurallar.pencere_sn)
            .as_offset()
            .unix_timestamp()
            * 1000;
        let mut sonuc = DbSonucu::default();
        // Veritabanı (ve WAL) değişmediyse konu listesi aynıdır: bağlantı açılmaz, sorgu atlanır.
        let imza = db_imzasi(&db);
        // NTFS, açık tutulan dosyanın dizin kaydındaki değişim zamanını geciktirebilir: imza
        // aynı kalsa da en çok `IMZA_TAZELEME_SN`'de bir sorgulanır.
        let degismedi = !kesif
            && self.son_imza.as_ref() == Some(&imza)
            && self
                .son_sorgu
                .is_some_and(|t| (0..IMZA_TAZELEME_SN).contains(&simdi.fark_sn(t)));
        let konular = if degismedi {
            self.son_konular.retain(|k| k.guncelleme_ms >= alt_sinir_ms);
            Ok(self.son_konular.clone())
        } else {
            self.son_sorgu = Some(simdi);
            konulari_oku(&db, alt_sinir_ms)
        };
        let konular = match konular {
            Ok(k) => {
                if !degismedi {
                    self.son_imza = Some(imza);
                }
                self.son_konular = k.clone();
                k
            }
            Err(_) => {
                self.son_imza = None;
                // Geçici kilit / taşıma: önceki konu listesiyle devam edilir.
                self.son_konular.retain(|k| k.guncelleme_ms >= alt_sinir_ms);
                sonuc.okunamadi = true;
                self.son_konular.clone()
            }
        };
        let konular: Vec<KonuSatiri> = konular.into_iter().filter(|k| !k.arsiv).collect();

        // Rollout kuyrukları: yalnız güvenli yol.
        let mut gecerli: HashSet<String> = HashSet::new();
        let mut butce = ROLLOUT_BUTCESI;
        for k in &konular {
            let Some(yol) = k.rollout.as_deref().map(yol_normallestir) else {
                continue;
            };
            let ad_uygun = yol
                .file_name()
                .and_then(|a| a.to_str())
                .is_some_and(rollout_adi_mi);
            if !ad_uygun || !kok_altinda_mi(&yol, &self.kok) || !yol.is_file() {
                continue;
            }
            gecerli.insert(k.id.clone());
            sonuc.izlenen.insert(yol_anahtari(&yol));
            let iz = self
                .izler
                .entry(k.id.clone())
                .or_insert_with(|| RolloutIzi {
                    kuyruk: JsonlKuyruk::sinirli(&yol, ROLLOUT_SINIRLARI),
                    ajan: None,
                });
            let RolloutIzi { kuyruk, ajan } = iz;
            for _ in 0..8 {
                let okuma = kuyruk.oku_isle_butceli(&mut butce, |satir| match satir {
                    Some(satir) => satir_isle(ajan, satir, &yol),
                    None => *ajan = None,
                });
                if okuma.is_err() || !kuyruk.bekleyen_var() || butce == 0 {
                    break;
                }
            }
        }
        self.izler.retain(|id, _| gecerli.contains(id));

        // Rollout'u olmayan konular için son tur durumu (değişince yeniden sorgulanır).
        let eksik: Vec<&str> = konular
            .iter()
            .filter(|k| !gecerli.contains(&k.id))
            .filter(|k| {
                self.tur_onbellek
                    .get(&k.id)
                    .is_none_or(|(ms, _)| *ms != k.guncelleme_ms)
            })
            .map(|k| k.id.as_str())
            .collect();
        if !eksik.is_empty()
            && let Some(gdb) = &self.gecmis_db
        {
            match turlari_oku(gdb, &eksik) {
                Ok(turlar) => {
                    for k in konular.iter().filter(|k| eksik.contains(&k.id.as_str())) {
                        self.tur_onbellek
                            .insert(k.id.clone(), (k.guncelleme_ms, turlar.get(&k.id).cloned()));
                    }
                }
                Err(_) => sonuc.okunamadi = true,
            }
        }
        let canli: HashSet<&str> = konular.iter().map(|k| k.id.as_str()).collect();
        self.tur_onbellek
            .retain(|id, _| canli.contains(id.as_str()));

        for k in &konular {
            let iz = self.izler.get(&k.id).and_then(|i| i.ajan.as_ref());
            let tur = self.tur_onbellek.get(&k.id).and_then(|(_, t)| t.as_ref());
            if let Some(a) = kayit_kur(k, iz, tur) {
                sonuc.kayitlar.push(a);
            }
        }
        Some(sonuc)
    }
}

/// `source` sütunundaki `{"subagent":{"thread_spawn":{…}}}` nesnesi.
fn dogum_bilgisi(kaynak: Option<&str>) -> Option<Value> {
    let k = kaynak?.trim();
    if !k.starts_with('{') || k.len() > 64 * 1024 {
        return None;
    }
    let v: Value = serde_json::from_str(k).ok()?;
    v.get("subagent")?.get("thread_spawn").cloned()
}

/// Veritabanı satırı (kimlik, ağaç, model) + rollout kuyruğu (canlı durum, etkinlik) ya da son
/// tur özeti → tek kayıt.
pub(crate) fn kayit_kur(
    k: &KonuSatiri,
    iz: Option<&AjanKaydi>,
    tur: Option<&TurOzeti>,
) -> Option<AjanKaydi> {
    let son = ms_zamani(k.guncelleme_ms)?;
    let mut a = iz
        .cloned()
        .unwrap_or_else(|| AjanKaydi::yeni(Platform::Codex, k.id.clone(), son));
    a.platform = Platform::Codex;
    a.yerel_kimlik = k.id.clone();

    let dogum = dogum_bilgisi(k.kaynak.as_deref());
    let alan = |ad: &str| {
        dogum
            .as_ref()
            .and_then(|d| d.get(ad))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let ebeveyn = alan("parent_thread_id").filter(|e| !e.is_empty() && *e != k.id);
    let alt = k.kaynak_turu.as_deref() == Some("subagent") || ebeveyn.is_some();
    a.ebeveyn_yerel = ebeveyn.or(a.ebeveyn_yerel.take().filter(|_| alt));
    a.derinlik = dogum
        .as_ref()
        .and_then(|d| d.get("depth"))
        .and_then(Value::as_u64)
        .map(|d| d.min(64) as u32)
        .unwrap_or(u32::from(a.ebeveyn_yerel.is_some()));
    a.alt_ajan = alt;
    let rol = k
        .rol
        .clone()
        .or_else(|| alan("agent_role"))
        .and_then(|r| kisa_ad(&r));
    let takma = k
        .takma
        .clone()
        .or_else(|| alan("agent_nickname"))
        .and_then(|r| kisa_ad(&r));
    a.rol = rol.clone();
    a.ad = if alt {
        takma.or(rol).unwrap_or_else(|| "Alt ajan".to_string())
    } else {
        kok_adi(
            k.kaynak
                .as_deref()
                .filter(|s| !s.starts_with('{'))
                .unwrap_or(""),
            k.baslatan.as_deref().unwrap_or(""),
        )
        .to_string()
    };
    // Rollout'taki son `turn_context` daha tazedir; yoksa veritabanı sütunu.
    if a.model.is_none() {
        a.model = k.model.as_deref().and_then(model_kimligi);
    }
    if a.efor.is_none() {
        a.efor = k.efor.as_deref().and_then(model_kimligi);
    }
    if let Some(o) = k.olusma_ms.and_then(ms_zamani)
        && a.baslama.is_none_or(|b| o < b)
    {
        a.baslama = Some(o);
    }
    if son > a.son_etkinlik {
        a.son_etkinlik = son;
    }

    if iz.is_none() {
        match tur {
            Some(t) => {
                let bas = t.baslama_sn.and_then(UtcZaman::from_unix_timestamp);
                let bit = t
                    .bitis_sn
                    .and_then(UtcZaman::from_unix_timestamp)
                    .unwrap_or(son);
                match t.durum.to_ascii_lowercase().as_str() {
                    "inprogress" | "in_progress" | "running" | "active" => {
                        a.basladi(bas.unwrap_or(son));
                        a.son_etkinlik = a.son_etkinlik.max(son);
                        a.etkinlik = Some(Etkinlik::Dusunme);
                    }
                    "failed" | "error" => a.bitir(
                        bit,
                        AjanDurumu::Hata,
                        Some(t.hata.unwrap_or(HataTuru::Bilinmiyor)),
                    ),
                    "interrupted" | "cancelled" | "canceled" | "aborted" => {
                        a.bitir(bit, AjanDurumu::Iptal, None)
                    }
                    _ => a.bitir(bit, AjanDurumu::Bitti, None),
                }
            }
            None => a.bitir(son, AjanDurumu::Bitti, None),
        }
    }
    Some(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uzun_yol_oneki_ve_kok_denetimi() {
        assert_eq!(
            yol_normallestir(r"\\?\C:\Users\x\.codex\sessions\a.jsonl"),
            PathBuf::from(r"C:\Users\x\.codex\sessions\a.jsonl")
        );
        assert_eq!(
            yol_normallestir(r"\\?\UNC\sunucu\pay\a.jsonl"),
            PathBuf::from(r"\\sunucu\pay\a.jsonl")
        );
        let kok = Path::new(r"C:\Users\x\.codex");
        assert!(kok_altinda_mi(
            &yol_normallestir(r"\\?\c:\users\X\.CODEX\sessions\2026\rollout-a.jsonl"),
            kok
        ));
        assert!(!kok_altinda_mi(
            Path::new(r"C:\Users\x\.codex2\rollout-a.jsonl"),
            kok
        ));
        assert!(!kok_altinda_mi(
            Path::new(r"C:\Users\x\.codex\..\gizli\rollout-a.jsonl"),
            kok
        ));
        assert!(!kok_altinda_mi(kok, kok));
    }

    #[test]
    fn hata_json_kodu_turu_verir() {
        assert_eq!(
            hata_json_turu(r#"{"message":"x","codexErrorInfo":"usageLimitExceeded"}"#),
            HataTuru::HizSiniri
        );
        assert_eq!(
            hata_json_turu(
                r#"{"message":"stream disconnected","codexErrorInfo":{"responseStreamDisconnected":{}}}"#
            ),
            HataTuru::Ag
        );
        assert_eq!(hata_json_turu("bozuk"), HataTuru::Bilinmiyor);
    }
}
