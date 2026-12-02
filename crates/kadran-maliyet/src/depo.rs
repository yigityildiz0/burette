//! Kalıcı durum (SQLite): dosya başına okuma konumu, 15 dakikalık token kovaları, Claude tekrar
//! anahtarları ve küçük meta değerler. Yalnız sayı, model anahtarı, zaman ve yol karması tutulur;
//! yol, istem, yanıt ya da araç girdisi asla yazılmaz.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::sayac::{Platform, Sayac};

const SEMA_SURUMU: &str = "1";

/// Kova anahtarı: (platform, model anahtarı, 15 dk dilimi, katman bayrakları).
pub(crate) type KovaAnahtari = (Platform, String, i64, u8);

/// Bir günlük dosyasının okuma durumu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DosyaDurumu {
    pub platform: Platform,
    /// Son tam okumada gözlenen boy ve değişim zamanı (değişmemiş dosya açılmasın diye).
    pub boy: u64,
    pub degisim_ns: i64,
    pub olusma_ns: Option<i64>,
    pub ofset: u64,
    pub atla: bool,
    /// Son okumada gözlenen boyun sonuna ulaşıldı.
    pub tamam: bool,
    /// Claude: son sayılan ileti anahtarı (art arda tekrar eden satırlar için).
    pub son_anahtar: Option<i64>,
    /// Codex: son `turn_context` modeli.
    pub model: Option<String>,
    /// Codex: son `total_token_usage` (giriş, önbellek okuma, önbellek yazma, çıktı, akıl yürütme).
    pub onceki: Option<[u64; 5]>,
    pub kirli: bool,
}

impl DosyaDurumu {
    pub fn yeni(platform: Platform) -> Self {
        Self {
            platform,
            boy: 0,
            degisim_ns: 0,
            olusma_ns: None,
            ofset: 0,
            atla: false,
            tamam: false,
            son_anahtar: None,
            model: None,
            onceki: None,
            kirli: true,
        }
    }

    /// Dosya kesildi ya da değiştirildi: baştan okunur.
    pub fn sifirla(&mut self) {
        *self = Self {
            olusma_ns: self.olusma_ns,
            ..Self::yeni(self.platform)
        };
    }
}

pub(crate) struct Depo {
    db: Connection,
    islem: bool,
}

fn onceki_metni(d: &[u64; 5]) -> String {
    d.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
}

fn onceki_coz(m: &str) -> Option<[u64; 5]> {
    let mut d = [0u64; 5];
    let mut parcalar = m.split(',');
    for v in &mut d {
        *v = parcalar.next()?.parse().ok()?;
    }
    parcalar.next().is_none().then_some(d)
}

fn i(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn u(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

impl Depo {
    /// `yol` yoksa bellek içi veritabanı (testler).
    pub fn ac(yol: Option<&Path>) -> rusqlite::Result<Self> {
        let db = match yol {
            Some(y) => {
                if let Some(ust) = y.parent().filter(|p| !p.as_os_str().is_empty()) {
                    let _ = std::fs::create_dir_all(ust);
                }
                Connection::open(y)?
            }
            None => Connection::open_in_memory()?,
        };
        db.busy_timeout(Duration::from_secs(2))?;
        let _: String = db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA cache_size=-2048;")?;
        let mut depo = Self { db, islem: false };
        depo.sema_kur()?;
        Ok(depo)
    }

    fn sema_kur(&mut self) -> rusqlite::Result<()> {
        self.db.execute_batch(
            "CREATE TABLE IF NOT EXISTS maliyet_meta(
                 anahtar TEXT PRIMARY KEY, deger TEXT NOT NULL) WITHOUT ROWID;",
        )?;
        let surum = self.meta_oku("sema_surumu")?;
        if surum.as_deref() != Some(SEMA_SURUMU) {
            // Eski ya da bilinmeyen şema: türetilmiş veridir, silinip yeniden dizinlenir.
            self.db.execute_batch(
                "DROP TABLE IF EXISTS maliyet_dosya;
                 DROP TABLE IF EXISTS maliyet_kova;
                 DROP TABLE IF EXISTS maliyet_gorulen;
                 DELETE FROM maliyet_meta;",
            )?;
        }
        self.db.execute_batch(
            "CREATE TABLE IF NOT EXISTS maliyet_dosya(
                 karma INTEGER PRIMARY KEY,
                 platform INTEGER NOT NULL,
                 boy INTEGER NOT NULL,
                 degisim_ns INTEGER NOT NULL,
                 olusma_ns INTEGER,
                 ofset INTEGER NOT NULL,
                 atla INTEGER NOT NULL,
                 tamam INTEGER NOT NULL,
                 son_anahtar INTEGER,
                 model TEXT,
                 onceki TEXT);
             CREATE TABLE IF NOT EXISTS maliyet_kova(
                 platform INTEGER NOT NULL,
                 model TEXT NOT NULL,
                 ceyrek INTEGER NOT NULL,
                 katman INTEGER NOT NULL,
                 giris INTEGER NOT NULL,
                 cikti INTEGER NOT NULL,
                 yazma_5dk INTEGER NOT NULL,
                 yazma_1sa INTEGER NOT NULL,
                 okuma INTEGER NOT NULL,
                 akil INTEGER NOT NULL,
                 istek INTEGER NOT NULL,
                 arama INTEGER NOT NULL,
                 PRIMARY KEY(platform, model, ceyrek, katman)) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS maliyet_gorulen(
                 anahtar INTEGER PRIMARY KEY,
                 ceyrek INTEGER NOT NULL);",
        )?;
        if surum.as_deref() != Some(SEMA_SURUMU) {
            self.meta_yaz("sema_surumu", SEMA_SURUMU)?;
        }
        Ok(())
    }

    pub fn islem_acik(&self) -> bool {
        self.islem
    }

    pub fn islem_baslat(&mut self) -> rusqlite::Result<()> {
        if !self.islem {
            self.db.execute_batch("BEGIN IMMEDIATE")?;
            self.islem = true;
        }
        Ok(())
    }

    pub fn islem_bitir(&mut self) -> rusqlite::Result<()> {
        if self.islem {
            self.db.execute_batch("COMMIT")?;
            self.islem = false;
        }
        Ok(())
    }

    pub fn geri_al(&mut self) {
        if self.islem {
            let _ = self.db.execute_batch("ROLLBACK");
            self.islem = false;
        }
    }

    pub fn meta_oku(&self, anahtar: &str) -> rusqlite::Result<Option<String>> {
        self.db
            .query_row(
                "SELECT deger FROM maliyet_meta WHERE anahtar = ?1",
                [anahtar],
                |r| r.get(0),
            )
            .optional()
    }

    pub fn meta_yaz(&self, anahtar: &str, deger: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO maliyet_meta(anahtar, deger) VALUES(?1, ?2)
             ON CONFLICT(anahtar) DO UPDATE SET deger = excluded.deger",
            params![anahtar, deger],
        )?;
        Ok(())
    }

    /// Claude ileti anahtarını kaydeder; daha önce görülmüşse `false` (açık işlem içinde çağrılır).
    pub fn gorulen_ekle(&self, anahtar: i64, ceyrek: i64) -> rusqlite::Result<bool> {
        let mut s = self.db.prepare_cached(
            "INSERT OR IGNORE INTO maliyet_gorulen(anahtar, ceyrek) VALUES(?1, ?2)",
        )?;
        Ok(s.execute(params![anahtar, ceyrek])? == 1)
    }

    pub fn kovalari_yaz(&self, kovalar: &HashMap<KovaAnahtari, Sayac>) -> rusqlite::Result<()> {
        let mut s = self.db.prepare_cached(
            "INSERT INTO maliyet_kova(platform, model, ceyrek, katman, giris, cikti, yazma_5dk,
                 yazma_1sa, okuma, akil, istek, arama)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(platform, model, ceyrek, katman) DO UPDATE SET
                 giris = giris + excluded.giris,
                 cikti = cikti + excluded.cikti,
                 yazma_5dk = yazma_5dk + excluded.yazma_5dk,
                 yazma_1sa = yazma_1sa + excluded.yazma_1sa,
                 okuma = okuma + excluded.okuma,
                 akil = akil + excluded.akil,
                 istek = istek + excluded.istek,
                 arama = arama + excluded.arama",
        )?;
        for ((platform, model, ceyrek, katman), k) in kovalar {
            s.execute(params![
                platform.kod(),
                model,
                ceyrek,
                katman,
                i(k.giris),
                i(k.cikti),
                i(k.yazma_5dk),
                i(k.yazma_1sa),
                i(k.okuma),
                i(k.akil),
                i(k.istek),
                i(k.arama),
            ])?;
        }
        Ok(())
    }

    /// `sinir_ceyrek` ve sonrasındaki kovalar.
    pub fn kovalari_oku(&self, sinir_ceyrek: i64) -> rusqlite::Result<Vec<(KovaAnahtari, Sayac)>> {
        let mut s = self.db.prepare_cached(
            "SELECT platform, model, ceyrek, katman, giris, cikti, yazma_5dk, yazma_1sa, okuma,
                    akil, istek, arama
             FROM maliyet_kova WHERE ceyrek >= ?1",
        )?;
        let satirlar = s.query_map([sinir_ceyrek], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                Sayac {
                    giris: u(r.get(4)?),
                    cikti: u(r.get(5)?),
                    yazma_5dk: u(r.get(6)?),
                    yazma_1sa: u(r.get(7)?),
                    okuma: u(r.get(8)?),
                    akil: u(r.get(9)?),
                    istek: u(r.get(10)?),
                    arama: u(r.get(11)?),
                },
            ))
        })?;
        let mut sonuc = Vec::new();
        for satir in satirlar {
            let (p, model, ceyrek, katman, sayac) = satir?;
            if let Some(p) = Platform::koddan(p) {
                sonuc.push(((p, model, ceyrek, katman.clamp(0, 255) as u8), sayac));
            }
        }
        Ok(sonuc)
    }

    pub fn dosyalari_yukle(&self) -> rusqlite::Result<HashMap<u64, DosyaDurumu>> {
        let mut s = self.db.prepare(
            "SELECT karma, platform, boy, degisim_ns, olusma_ns, ofset, atla, tamam, son_anahtar,
                    model, onceki FROM maliyet_dosya",
        )?;
        let satirlar = s.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                DosyaDurumu {
                    platform: Platform::Claude,
                    boy: u(r.get(2)?),
                    degisim_ns: r.get(3)?,
                    olusma_ns: r.get(4)?,
                    ofset: u(r.get(5)?),
                    atla: r.get::<_, i64>(6)? != 0,
                    tamam: r.get::<_, i64>(7)? != 0,
                    son_anahtar: r.get(8)?,
                    model: r.get(9)?,
                    onceki: r
                        .get::<_, Option<String>>(10)?
                        .as_deref()
                        .and_then(onceki_coz),
                    kirli: false,
                },
            ))
        })?;
        let mut sonuc = HashMap::new();
        for satir in satirlar {
            let (karma, p, mut d) = satir?;
            if let Some(p) = Platform::koddan(p) {
                d.platform = p;
                sonuc.insert(karma as u64, d);
            }
        }
        Ok(sonuc)
    }

    pub fn dosya_yaz(&self, karma: u64, d: &DosyaDurumu) -> rusqlite::Result<()> {
        let mut s = self.db.prepare_cached(
            "INSERT OR REPLACE INTO maliyet_dosya(karma, platform, boy, degisim_ns, olusma_ns,
                 ofset, atla, tamam, son_anahtar, model, onceki)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?;
        s.execute(params![
            karma as i64,
            d.platform.kod(),
            i(d.boy),
            d.degisim_ns,
            d.olusma_ns,
            i(d.ofset),
            i64::from(d.atla),
            i64::from(d.tamam),
            d.son_anahtar,
            d.model,
            d.onceki.as_ref().map(onceki_metni),
        ])?;
        Ok(())
    }

    pub fn dosya_sil(&self, karma: u64) -> rusqlite::Result<()> {
        self.db
            .prepare_cached("DELETE FROM maliyet_dosya WHERE karma = ?1")?
            .execute([karma as i64])?;
        Ok(())
    }

    /// `sinir_ceyrek`ten eski kova ve tekrar anahtarlarını siler.
    pub fn buda(&self, sinir_ceyrek: i64) -> rusqlite::Result<()> {
        self.db
            .execute("DELETE FROM maliyet_kova WHERE ceyrek < ?1", [sinir_ceyrek])?;
        self.db.execute(
            "DELETE FROM maliyet_gorulen WHERE ceyrek < ?1",
            [sinir_ceyrek],
        )?;
        Ok(())
    }

    /// Tanı için satır sayıları: (kova, görülen anahtar, dosya).
    pub fn satir_sayilari(&self) -> rusqlite::Result<(u64, u64, u64)> {
        let say = |t: &str| -> rusqlite::Result<u64> {
            self.db
                .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| {
                    r.get::<_, i64>(0)
                })
                .map(u)
        };
        Ok((
            say("maliyet_kova")?,
            say("maliyet_gorulen")?,
            say("maliyet_dosya")?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onceki_metni_gidis_donus() {
        let d = [1, 2, 3, 4, 5];
        assert_eq!(onceki_coz(&onceki_metni(&d)), Some(d));
        assert_eq!(onceki_coz("1,2"), None);
        assert_eq!(onceki_coz("1,2,3,4,5,6"), None);
    }

    #[test]
    fn kova_birikir_gorulen_tekrar_yakalar_buda_siler() {
        let mut d = Depo::ac(None).unwrap();
        d.islem_baslat().unwrap();
        assert!(d.gorulen_ekle(7, 100).unwrap());
        assert!(!d.gorulen_ekle(7, 100).unwrap());
        let mut k = HashMap::new();
        let a = (Platform::Claude, "claude-opus-5-5".to_string(), 100, 0u8);
        k.insert(
            a.clone(),
            Sayac {
                giris: 5,
                istek: 1,
                ..Sayac::default()
            },
        );
        d.kovalari_yaz(&k).unwrap();
        d.kovalari_yaz(&k).unwrap();
        d.islem_bitir().unwrap();
        let oku = d.kovalari_oku(0).unwrap();
        assert_eq!(oku.len(), 1);
        assert_eq!(oku[0].0, a);
        assert_eq!((oku[0].1.giris, oku[0].1.istek), (10, 2));
        d.buda(101).unwrap();
        assert!(d.kovalari_oku(0).unwrap().is_empty());
        assert_eq!(d.satir_sayilari().unwrap(), (0, 0, 0));
    }
}
