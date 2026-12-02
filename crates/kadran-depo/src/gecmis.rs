use std::path::Path;

use kadran_model::{AnlikV2, KaynakTuru, UtcZaman};
use rusqlite::{Connection, OptionalExtension, params};

use crate::DepoHatasi;
use crate::atomik::kullanici_dacl_uygula;

/// Veritabanından okunan tek bir pencere örneği.
#[derive(Debug, Clone, PartialEq)]
pub struct GecmisOrnegi {
    pub havuz: String,
    pub pencere: String,
    pub zaman: UtcZaman,
    pub kullanilan: f64,
    pub kalan: f64,
    pub sifirlama: Option<UtcZaman>,
    pub kaynak: String,
    pub hassasiyet: Option<f64>,
}

/// `tahmin_izi` tablosunun tek satırı: belli bir anda verilmiş tahminin özeti (kapı için).
#[derive(Debug, Clone, PartialEq)]
pub struct TahminIziSatiri {
    /// `"<havuz>/<sayaç>"` (ör. `claude_max/hafta`, `claude_max/alt:fable`).
    pub akis: String,
    pub tahmin_zamani: UtcZaman,
    pub sifirlama: UtcZaman,
    pub bitis_p50: Option<UtcZaman>,
    pub biter_mi: bool,
    pub sifirlamada_p50: Option<f64>,
    pub guven: f64,
    pub yontem: String,
}

/// Olay listesi satırı: `(zaman, havuz, pencere)`.
pub type OlayOzeti = (UtcZaman, Option<String>, Option<String>);

/// Ultra göçünün sınırı: Claude 5 saatlik pencere bu andan sonra yoktur.
pub const ULTRA_GECIS_ANI: &str = "2026-12-01T18:50:00Z";
const ULTRA_GOC_ADI: &str = "2026-12-01-claude-ultra-hayalet-5s";

/// SQLite (WAL) tabanlı yerel okuma geçmişi ve bildirim olay deposu (`plan.md §4.4`).
pub struct GecmisDeposu {
    conn: Connection,
}

fn ts(z: UtcZaman) -> i64 {
    z.as_offset().unix_timestamp()
}

fn zaman_ts(t: i64) -> UtcZaman {
    UtcZaman::from_unix_timestamp(t).unwrap_or_else(UtcZaman::simdi)
}

impl GecmisDeposu {
    /// Var olan veritabanını salt okunur açar (`query_only`, tablo oluşturmaz, yazanı
    /// engellemez). Tanı araçları (`kadran tahmin-sina`) içindir.
    pub fn salt_okunur_ac(yol: &Path) -> Result<Self, DepoHatasi> {
        use rusqlite::OpenFlags;
        let conn = Connection::open_with_flags(
            yol,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.pragma_update(None, "busy_timeout", 2000)?;
        conn.pragma_update(None, "query_only", true)?;
        Ok(Self { conn })
    }

    /// Verilen dosya yolunda `gecmis.sqlite` veritabanını WAL modunda açar ve tabloları hazırlar.
    pub fn ac(yol: &Path) -> Result<Self, DepoHatasi> {
        if let Some(ebeveyn) = yol.parent() {
            std::fs::create_dir_all(ebeveyn)?;
            let _ = kullanici_dacl_uygula(ebeveyn);
        }
        let conn = Connection::open(yol)?;
        let depo = Self { conn };
        depo.hazirla(true)?;
        let _ = kullanici_dacl_uygula(yol);
        Ok(depo)
    }

    /// Birim testleri için bellek içi SQLite deposu açar.
    pub fn bellekte() -> Result<Self, DepoHatasi> {
        let conn = Connection::open_in_memory()?;
        let depo = Self { conn };
        depo.hazirla(false)?;
        Ok(depo)
    }

    fn hazirla(&self, wal_etkin: bool) -> Result<(), DepoHatasi> {
        if wal_etkin {
            self.conn.pragma_update(None, "journal_mode", "WAL")?;
            self.conn.pragma_update(None, "synchronous", "NORMAL")?;
        }
        self.conn.pragma_update(None, "busy_timeout", 5000)?;
        // WAL dosyası büyüyüp sabit kalmasın: kontrol noktasından sonra en çok 1 MiB tutulur.
        self.conn
            .pragma_update(None, "journal_size_limit", 1_048_576)?;
        // Negatif değer KiB'dir: bağlantı başına 512 KiB sayfa önbelleği.
        self.conn.pragma_update(None, "cache_size", -512)?;
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS ornekler (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                havuz TEXT NOT NULL,
                pencere TEXT NOT NULL,
                zaman INTEGER NOT NULL,
                kullanilan REAL NOT NULL,
                kalan REAL NOT NULL,
                sifirlama INTEGER,
                kaynak TEXT NOT NULL,
                hassasiyet REAL
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_ornekler_tekil
                ON ornekler (havuz, pencere, zaman);
            CREATE INDEX IF NOT EXISTS idx_ornekler_sorgu
                ON ornekler (havuz, pencere, zaman DESC);

            CREATE TABLE IF NOT EXISTS olaylar (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                zaman INTEGER NOT NULL,
                tur TEXT NOT NULL,
                havuz TEXT,
                pencere TEXT,
                anahtar TEXT,
                detay TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_olaylar_anahtar
                ON olaylar (anahtar, zaman DESC);

            CREATE TABLE IF NOT EXISTS gocler (
                ad TEXT PRIMARY KEY,
                zaman INTEGER NOT NULL,
                detay TEXT
            );

            CREATE TABLE IF NOT EXISTS tahmin_izi (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                akis TEXT NOT NULL,
                tahmin_zamani INTEGER NOT NULL,
                sifirlama INTEGER NOT NULL,
                bitis_p50 INTEGER,
                biter_mi INTEGER NOT NULL,
                sifirlamada_p50 REAL,
                guven REAL NOT NULL,
                yontem TEXT NOT NULL
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_tahmin_izi_tekil
                ON tahmin_izi (akis, tahmin_zamani);
            "#,
        )?;
        Ok(())
    }

    /// Bir kez çalışan, kayıtlı (idempotent) göç: 5 saatlik penceresi olmayan plana (Claude
    /// Ultra) geçişte köprü taşımasıyla yazılmış hayalet `claude_max/5s` satırlarını siler ve
    /// `olaylar`'a `plan_degisti` yazar. Göç `gocler` tablosuna işlenir; sonraki açılışlarda
    /// dokunmaz. Uygulandıysa silinen satır sayısını (koşul tutmadıysa `0`), daha önce
    /// uygulanmışsa `None` döndürür.
    ///
    /// Silme yalnız iki koşul birlikte tutarsa yapılır (başka kullanıcının gerçek 5s geçmişi
    /// silinmesin):
    /// 1. [`ULTRA_GECIS_ANI`]'ndan bir gün önce ya da sonra `claude_max/hafta`'da plan kırılması
    ///    var (aynı sıfırlamada ≥ 5 puan düşüş, sıfırlama anı dışında).
    /// 2. Kırılmadan sonraki 5s satırları donmuş: sıfırlamasız ya da hepsi tek bir sıfırlamaya
    ///    (kırılmadan en geç 5 sa 10 dk sonra) bağlı. 5 sa'li planda pencere kayar ve yeni
    ///    sıfırlamalar görülür.
    pub fn goc_ultra_hayalet_5s(&mut self, simdi: UtcZaman) -> Result<Option<usize>, DepoHatasi> {
        let gecis = UtcZaman::parse_tarih_veya_zaman(ULTRA_GECIS_ANI)
            .map_err(|e| DepoHatasi::GecersizYol(format!("göç zamanı: {e}")))?;
        let tx = self.conn.transaction()?;
        let uygulandi: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM gocler WHERE ad = ?1",
                params![ULTRA_GOC_ADI],
                |r| r.get(0),
            )
            .optional()?;
        if uygulandi.is_some() {
            return Ok(None);
        }

        // 1. Haftalık plan kırılması.
        let kirilma: Option<i64> = {
            let mut stmt = tx.prepare(
                "SELECT zaman, kullanilan, sifirlama FROM ornekler \
                 WHERE havuz = 'claude_max' AND pencere = 'hafta' AND zaman >= ?1 AND zaman <= ?2 \
                 ORDER BY zaman",
            )?;
            let satirlar = stmt.query_map(
                params![ts(gecis) - 86_400, (ts(gecis) + 86_400).min(ts(simdi))],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, f64>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                    ))
                },
            )?;
            let mut onceki: Option<(f64, i64)> = None;
            let mut bulunan = None;
            for satir in satirlar {
                let (zaman, kullanilan, sifirlama) = satir?;
                let Some(sif) = sifirlama else { continue };
                if let Some((u0, s0)) = onceki
                    && (sif - s0).abs() <= 600
                    && u0 - kullanilan >= 0.05
                    && sif - zaman > 300
                {
                    bulunan = Some(zaman);
                    break;
                }
                onceki = Some((kullanilan, sif));
            }
            bulunan
        };

        // 2. Kırılmadan sonra 5s donmuş mu?
        let hayalet_bas = match kirilma {
            Some(k) => {
                let mut stmt = tx.prepare(
                    "SELECT DISTINCT (sifirlama + 30) / 60 FROM ornekler \
                     WHERE havuz = 'claude_max' AND pencere = '5s' AND zaman >= ?1 \
                     AND sifirlama IS NOT NULL",
                )?;
                let dakikalar: Vec<i64> = stmt
                    .query_map(params![k], |r| r.get(0))?
                    .collect::<Result<_, _>>()?;
                let tek_sifirlama = match (dakikalar.iter().min(), dakikalar.iter().max()) {
                    (Some(a), Some(b)) => (b - a) * 60 <= 600 && b * 60 <= k + 5 * 3600 + 600,
                    _ => true,
                };
                tek_sifirlama.then_some(k)
            }
            None => None,
        };

        let silinen = match hayalet_bas {
            Some(bas) => tx.execute(
                "DELETE FROM ornekler WHERE havuz = 'claude_max' AND pencere = '5s' \
                 AND zaman >= ?1 AND zaman <= ?2",
                params![bas, ts(simdi)],
            )?,
            None => 0,
        };
        if let Some(bas) = hayalet_bas {
            let detay = format!(
                "5 saatlik penceresi olmayan plan: hayalet 5s satırları silindi ({silinen})"
            );
            tx.execute(
                "INSERT INTO olaylar (zaman, tur, havuz, pencere, anahtar, detay) \
                 VALUES (?1, 'plan_degisti', 'claude_max', '5s', ?2, ?3)",
                params![
                    bas,
                    format!("plan_degisti/claude_max/goc-{ULTRA_GOC_ADI}"),
                    detay
                ],
            )?;
        }
        let goc_detay = match (kirilma, hayalet_bas) {
            (None, _) => "plan kırılması yok; dokunulmadı".to_string(),
            (Some(_), None) => "5s penceresi sürüyor (5 sa'li plan); dokunulmadı".to_string(),
            (Some(_), Some(_)) => silinen.to_string(),
        };
        tx.execute(
            "INSERT INTO gocler (ad, zaman, detay) VALUES (?1, ?2, ?3)",
            params![ULTRA_GOC_ADI, ts(simdi), goc_detay],
        )?;
        tx.commit()?;
        Ok(Some(silinen))
    }

    /// Tahmin izi satırı yazar; aynı `(akis, tahmin_zamani)` varsa dokunmaz.
    pub fn tahmin_izi_yaz(&self, iz: &TahminIziSatiri) -> Result<usize, DepoHatasi> {
        Ok(self.conn.execute(
            "INSERT OR IGNORE INTO tahmin_izi \
             (akis, tahmin_zamani, sifirlama, bitis_p50, biter_mi, sifirlamada_p50, guven, yontem) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                iz.akis,
                ts(iz.tahmin_zamani),
                ts(iz.sifirlama),
                iz.bitis_p50.map(ts),
                iz.biter_mi,
                iz.sifirlamada_p50,
                iz.guven,
                iz.yontem
            ],
        )?)
    }

    /// Bir akışın `baslangic` sonrası tahmin izleri (zamana göre artan). Tablo yoksa (eski,
    /// salt okunur açılmış veritabanı) boş döner.
    pub fn tahmin_izi_oku(
        &self,
        akis: &str,
        baslangic: UtcZaman,
    ) -> Result<Vec<TahminIziSatiri>, DepoHatasi> {
        let mut stmt = match self.conn.prepare(
            "SELECT akis, tahmin_zamani, sifirlama, bitis_p50, biter_mi, sifirlamada_p50, guven, yontem \
             FROM tahmin_izi WHERE akis = ?1 AND tahmin_zamani >= ?2 ORDER BY tahmin_zamani ASC",
        ) {
            Ok(s) => s,
            Err(rusqlite::Error::SqliteFailure(_, Some(m))) if m.contains("no such table") => {
                return Ok(Vec::new());
            }
            Err(e) => return Err(e.into()),
        };
        let satirlar = stmt.query_map(params![akis, ts(baslangic)], |r| {
            let bitis: Option<i64> = r.get(3)?;
            Ok(TahminIziSatiri {
                akis: r.get(0)?,
                tahmin_zamani: zaman_ts(r.get(1)?),
                sifirlama: zaman_ts(r.get(2)?),
                bitis_p50: bitis.map(zaman_ts),
                biter_mi: r.get(4)?,
                sifirlamada_p50: r.get(5)?,
                guven: r.get(6)?,
                yontem: r.get(7)?,
            })
        })?;
        let mut sonuc = Vec::new();
        for s in satirlar {
            sonuc.push(s?);
        }
        Ok(sonuc)
    }

    /// `baslangic` sonrası örneği olan `(havuz, pencere)` çiftleri.
    pub fn akis_listesi(&self, baslangic: UtcZaman) -> Result<Vec<(String, String)>, DepoHatasi> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT havuz, pencere FROM ornekler WHERE zaman >= ?1 ORDER BY havuz, pencere",
        )?;
        let satirlar = stmt.query_map(params![ts(baslangic)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut sonuc = Vec::new();
        for s in satirlar {
            sonuc.push(s?);
        }
        Ok(sonuc)
    }

    /// Akış tohumu: `baslangic` sonrasının en yeni `limit` örneği (≤ 60 000), zamana göre artan.
    pub fn akis_ornekleri(
        &self,
        havuz: &str,
        pencere: &str,
        baslangic: UtcZaman,
        limit: usize,
    ) -> Result<Vec<GecmisOrnegi>, DepoHatasi> {
        self.ornek_sorgula(havuz, pencere, baslangic, limit.clamp(1, 60_000))
    }

    /// Belirli türdeki olayların `(zaman, havuz, pencere)` listesi (`baslangic` sonrası).
    pub fn olay_listesi(
        &self,
        tur: &str,
        baslangic: UtcZaman,
    ) -> Result<Vec<OlayOzeti>, DepoHatasi> {
        let mut stmt = self.conn.prepare(
            "SELECT zaman, havuz, pencere FROM olaylar WHERE tur = ?1 AND zaman >= ?2 ORDER BY zaman",
        )?;
        let satirlar = stmt.query_map(params![tur, ts(baslangic)], |r| {
            Ok((zaman_ts(r.get(0)?), r.get(1)?, r.get(2)?))
        })?;
        let mut sonuc = Vec::new();
        for s in satirlar {
            sonuc.push(s?);
        }
        Ok(sonuc)
    }

    /// Anlık v2 belgesindeki tüm havuz pencerelerini ve alt sayaçlarını (`alt:<ad>`) tek işlemde
    /// kaydeder.
    ///
    /// Yalnız gerçek ölçümler geçmişe girer: kaynağı `hesap` olan (sıfırlama saati geçince
    /// sentetik `%0` yapılmış) havuzlar ve önceki okumadan taşınan (`tasindi`) pencere/alt
    /// sayaçlar yazılmaz. Örnek anahtarı `(havuz, pencere, kaynak.okuma)` olduğundan taşınan ya
    /// da hesaplanmış değer her yeni okumada aynı değeri yeni satır olarak çoğaltırdı.
    pub fn anlik_kaydet(&mut self, anlik: &AnlikV2) -> Result<usize, DepoHatasi> {
        let tx = self.conn.transaction()?;
        let mut eklenen = 0usize;

        for (havuz_id, havuz) in &anlik.havuzlar {
            if havuz
                .kaynak
                .as_ref()
                .is_some_and(|k| k.tur == KaynakTuru::Hesap)
            {
                continue;
            }
            let okuma_zamani = havuz
                .kaynak
                .as_ref()
                .map(|k| k.okuma)
                .unwrap_or(anlik.zaman)
                .as_offset()
                .unix_timestamp();
            let kaynak_str = havuz
                .kaynak
                .as_ref()
                .map(|k| kaynak_turu_metin(k.tur))
                .unwrap_or("bilinmiyor");
            let hassasiyet = havuz.kaynak.as_ref().and_then(|k| k.hassasiyet);

            let pencereler = havuz
                .pencereler
                .iter()
                .filter(|(_, p)| !p.tasindi)
                .map(|(ad, p)| (ad.clone(), p.kullanilan, p.kalan, p.sifirlama));
            let alt_sayaclar = havuz
                .alt_sayaclar
                .iter()
                .filter(|(_, a)| !a.tasindi && a.kullanilan.is_finite())
                .map(|(ad, a)| {
                    let kullanilan = a.kullanilan.clamp(0.0, 1.0);
                    (
                        format!("alt:{ad}"),
                        kullanilan,
                        a.kalan.unwrap_or(1.0 - kullanilan),
                        a.sifirlama,
                    )
                });
            for (pencere_ad, kullanilan, kalan, sifirlama) in pencereler.chain(alt_sayaclar) {
                let sifirlama_ts = sifirlama.map(|z| z.as_offset().unix_timestamp());
                let satir = tx.execute(
                    r#"
                    INSERT INTO ornekler (havuz, pencere, zaman, kullanilan, kalan, sifirlama, kaynak, hassasiyet)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                    ON CONFLICT(havuz, pencere, zaman) DO UPDATE SET
                        kullanilan = excluded.kullanilan,
                        kalan = excluded.kalan,
                        sifirlama = excluded.sifirlama,
                        kaynak = excluded.kaynak,
                        hassasiyet = excluded.hassasiyet
                    WHERE excluded.kaynak <> 'hesap'
                    "#,
                    params![
                        havuz_id,
                        pencere_ad,
                        okuma_zamani,
                        kullanilan,
                        kalan,
                        sifirlama_ts,
                        kaynak_str,
                        hassasiyet
                    ],
                )?;
                eklenen += satir;
            }
        }

        tx.commit()?;
        Ok(eklenen)
    }

    /// `[baslangic, bitis]` aralığını en fazla `en_fazla` eşit dilime bölüp her dilimin en yüksek
    /// kullanımlı örneğini kronolojik sırada döndürür. "Son N örnek" yerine tüm aralığı kapsar:
    /// sık yazılan (statusline) havuzda 30 günlük grafik son birkaç saate daralmaz.
    pub fn pencere_ornekleri_seyrek(
        &self,
        havuz: &str,
        pencere: &str,
        baslangic: UtcZaman,
        bitis: UtcZaman,
        en_fazla: usize,
    ) -> Result<Vec<GecmisOrnegi>, DepoHatasi> {
        let dilim_sayisi = en_fazla.clamp(1, 10_000) as i64;
        let baslangic_ts = baslangic.as_offset().unix_timestamp();
        let aralik = bitis.fark_sn(baslangic).max(1);
        let dilim_sn = aralik / dilim_sayisi + 1;

        // SQLite: tek MAX() toplamında çıplak sütunlar en yüksek satırdan gelir.
        let mut stmt = self.conn.prepare(
            r#"
            SELECT havuz, pencere, zaman, MAX(kullanilan), kalan, sifirlama, kaynak, hassasiyet
            FROM ornekler
            WHERE havuz = ?1 AND pencere = ?2 AND zaman >= ?3
            GROUP BY (zaman - ?3) / ?4
            ORDER BY zaman ASC
            LIMIT ?5
            "#,
        )?;
        let rows = stmt.query_map(
            params![havuz, pencere, baslangic_ts, dilim_sn, dilim_sayisi],
            |row| {
                let zaman_ts: i64 = row.get(2)?;
                let sifirlama_ts: Option<i64> = row.get(5)?;
                Ok(GecmisOrnegi {
                    havuz: row.get(0)?,
                    pencere: row.get(1)?,
                    zaman: UtcZaman::from_unix_timestamp(zaman_ts).unwrap_or_else(UtcZaman::simdi),
                    kullanilan: row.get(3)?,
                    kalan: row.get(4)?,
                    sifirlama: sifirlama_ts.and_then(UtcZaman::from_unix_timestamp),
                    kaynak: row.get(6)?,
                    hassasiyet: row.get(7)?,
                })
            },
        )?;
        let mut sonuc = Vec::new();
        for item in rows {
            sonuc.push(item?);
        }
        Ok(sonuc)
    }

    /// Belirli bir havuz ve pencerenin son örneklerini kronolojik artan sırada döndürür (`limit <= 10_000`).
    pub fn pencere_ornekleri(
        &self,
        havuz: &str,
        pencere: &str,
        baslangic: UtcZaman,
        limit: usize,
    ) -> Result<Vec<GecmisOrnegi>, DepoHatasi> {
        self.ornek_sorgula(havuz, pencere, baslangic, limit.clamp(1, 10_000))
    }

    fn ornek_sorgula(
        &self,
        havuz: &str,
        pencere: &str,
        baslangic: UtcZaman,
        sinir: usize,
    ) -> Result<Vec<GecmisOrnegi>, DepoHatasi> {
        let sinir = sinir as i64;
        let baslangic_ts = baslangic.as_offset().unix_timestamp();

        let mut stmt = self.conn.prepare(
            r#"
            SELECT havuz, pencere, zaman, kullanilan, kalan, sifirlama, kaynak, hassasiyet
            FROM (
                SELECT havuz, pencere, zaman, kullanilan, kalan, sifirlama, kaynak, hassasiyet
                FROM ornekler
                WHERE havuz = ?1 AND pencere = ?2 AND zaman >= ?3
                ORDER BY zaman DESC
                LIMIT ?4
            )
            ORDER BY zaman ASC
            "#,
        )?;

        let rows = stmt.query_map(params![havuz, pencere, baslangic_ts, sinir], |row| {
            let zaman_ts: i64 = row.get(2)?;
            let sifirlama_ts: Option<i64> = row.get(5)?;
            Ok(GecmisOrnegi {
                havuz: row.get(0)?,
                pencere: row.get(1)?,
                zaman: UtcZaman::from_unix_timestamp(zaman_ts).unwrap_or_else(UtcZaman::simdi),
                kullanilan: row.get(3)?,
                kalan: row.get(4)?,
                sifirlama: sifirlama_ts.and_then(UtcZaman::from_unix_timestamp),
                kaynak: row.get(6)?,
                hassasiyet: row.get(7)?,
            })
        })?;

        let mut sonuc = Vec::new();
        for item in rows {
            sonuc.push(item?);
        }
        Ok(sonuc)
    }

    /// Tekilleştirme anahtarının olay tablosunda kayıtlı olup olmadığını kontrol eder.
    pub fn olay_var_mi(&self, anahtar: &str) -> Result<bool, DepoHatasi> {
        let bulundu: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM olaylar WHERE anahtar = ?1 LIMIT 1",
                params![anahtar],
                |row| row.get(0),
            )
            .optional()?;
        Ok(bulundu.is_some())
    }

    /// Belirtilen tekilleştirme anahtarlı olayı kaydeder.
    pub fn olay_kaydet(
        &self,
        zaman: UtcZaman,
        tur: &str,
        havuz: Option<&str>,
        pencere: Option<&str>,
        anahtar: Option<&str>,
        detay: Option<&str>,
    ) -> Result<(), DepoHatasi> {
        self.conn.execute(
            r#"
            INSERT INTO olaylar (zaman, tur, havuz, pencere, anahtar, detay)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                zaman.as_offset().unix_timestamp(),
                tur,
                havuz,
                pencere,
                anahtar,
                detay
            ],
        )?;
        Ok(())
    }

    /// Son 24 saatte belirtilen tür ve havuz için kaç olay kaydedildiğini döndürür.
    pub fn son_24_saat_olay_sayisi(
        &self,
        tur: &str,
        havuz: &str,
        simdi: UtcZaman,
    ) -> Result<u64, DepoHatasi> {
        let sinir = simdi.ekle_sn(-86400).as_offset().unix_timestamp();
        let sayi: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM olaylar WHERE tur = ?1 AND havuz = ?2 AND zaman >= ?3",
            params![tur, havuz, sinir],
            |row| row.get(0),
        )?;
        Ok(sayi.max(0) as u64)
    }

    /// `saklama_gun` günden eski ham örnekleri temizler (`plan.md §4.4`: 90 gün).
    pub fn eski_verileri_temizle(
        &self,
        simdi: UtcZaman,
        saklama_gun: u64,
    ) -> Result<usize, DepoHatasi> {
        let kesim = simdi
            .ekle_sn(-((saklama_gun as i64) * 86400))
            .as_offset()
            .unix_timestamp();
        let silinen = self
            .conn
            .execute("DELETE FROM ornekler WHERE zaman < ?1", params![kesim])?;
        // Bildirim tekilleştirme kayıtları da süresiz büyümesin.
        let _ = self
            .conn
            .execute("DELETE FROM olaylar WHERE zaman < ?1", params![kesim])?;
        let _ = self.conn.execute(
            "DELETE FROM tahmin_izi WHERE tahmin_zamani < ?1",
            params![kesim],
        )?;
        // WAL'ı ana dosyaya işleyip kes: günde bir çalıştığı için maliyeti önemsizdir.
        let _ = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        Ok(silinen)
    }
}

fn kaynak_turu_metin(tur: KaynakTuru) -> &'static str {
    match tur {
        KaynakTuru::ModKoprusu => "mod_koprusu",
        KaynakTuru::Statusline => "statusline",
        KaynakTuru::CodexAppServer => "codex_app_server",
        KaynakTuru::RolloutYedek => "rollout_yedek",
        KaynakTuru::AgyUsage => "agy_usage",
        KaynakTuru::ResmiApi => "resmi_api",
        KaynakTuru::BakiyeApi => "bakiye_api",
        KaynakTuru::Hesap => "hesap",
        KaynakTuru::YerelGunluk => "yerel_gunluk",
        KaynakTuru::Bilinmiyor => "bilinmiyor",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use kadran_model::{Durum, GuvenEtiketi, HavuzAnlik, KaynakBilgisi, PencereOlcum};

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).expect("zaman")
    }

    fn ornek_anlik(okuma: UtcZaman, kullanilan: f64) -> AnlikV2 {
        let mut pencereler = BTreeMap::new();
        pencereler.insert(
            "5s".to_string(),
            PencereOlcum {
                aktif: None,
                uzunluk_dk: 300,
                kullanilan,
                kalan: 1.0 - kullanilan,
                sifirlama: Some(z("2026-11-15T23:00:00Z")),
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        let mut havuz = HavuzAnlik {
            tempo: Default::default(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "claude".into(),
            etiket: "Claude".into(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: Some(KaynakBilgisi {
                tur: KaynakTuru::ModKoprusu,
                guven: GuvenEtiketi::ResmiArayuz,
                okuma,
                yas_sn: 0,
                hassasiyet: Some(0.1),
            }),
            pencereler,
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: None,
            ek: None,
            hata: None,
            notlar: Vec::new(),
            kesif: None,
            etkin_kalan_zincir: None,
            plan: None,
        };
        havuz.hesapla_etkin_durum();
        let mut havuzlar = BTreeMap::new();
        havuzlar.insert("claude_max".to_string(), havuz);
        AnlikV2::yeni(okuma, 1, havuzlar)
    }

    #[test]
    fn tasinan_pencere_yazilmaz_alt_sayac_alt_onekiyle_yazilir() {
        let mut depo = GecmisDeposu::bellekte().expect("bellek");
        let t0 = z("2026-12-01T19:00:00Z");
        let mut anlik = ornek_anlik(t0, 0.98);
        let h = anlik.havuzlar.get_mut("claude_max").unwrap();
        h.pencereler.get_mut("5s").unwrap().tasindi = true;
        h.pencereler.insert(
            "hafta".to_string(),
            PencereOlcum {
                aktif: None,
                uzunluk_dk: 10_080,
                kullanilan: 0.02,
                kalan: 0.98,
                sifirlama: Some(z("2026-12-06T07:00:00Z")),
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        h.alt_sayaclar.insert(
            "fable".to_string(),
            kadran_model::AltSayac {
                kullanilan: 0.40,
                kalan: None,
                uzunluk_dk: Some(10_080),
                sifirlama: Some(z("2026-12-06T07:00:00Z")),
                etiket: Some("Weekly · Fable".to_string()),
                ebeveyn: Some("hafta".to_string()),
                ilk_gorulme: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        h.alt_sayaclar.insert(
            "eski".to_string(),
            kadran_model::AltSayac {
                kullanilan: 0.10,
                kalan: Some(0.9),
                uzunluk_dk: None,
                sifirlama: Some(z("2026-12-06T07:00:00Z")),
                etiket: None,
                ebeveyn: None,
                ilk_gorulme: None,
                tasindi: true,
                olcum_zamani: None,
            },
        );
        assert_eq!(depo.anlik_kaydet(&anlik).unwrap(), 2);
        let bas = t0.ekle_sn(-60);
        assert!(
            depo.pencere_ornekleri("claude_max", "5s", bas, 10)
                .unwrap()
                .is_empty(),
            "taşınan 5s geçmişe girmemeli"
        );
        let fable = depo
            .pencere_ornekleri("claude_max", "alt:fable", bas, 10)
            .unwrap();
        assert_eq!(fable.len(), 1);
        assert!((fable[0].kalan - 0.60).abs() < 1e-9);
        assert!(
            depo.pencere_ornekleri("claude_max", "alt:eski", bas, 10)
                .unwrap()
                .is_empty()
        );
        let akislar = depo.akis_listesi(bas).unwrap();
        assert!(akislar.contains(&("claude_max".to_string(), "alt:fable".to_string())));
    }

    /// Köprü havuzu: `bes` (kullanım, sıfırlama) varsa 5s, her zaman haftalık.
    fn kopru_anlik(okuma: &str, bes: Option<(f64, &str)>, hafta: (f64, &str)) -> AnlikV2 {
        let mut anlik = ornek_anlik(z(okuma), 0.0);
        let havuz = anlik.havuzlar.get_mut("claude_max").unwrap();
        havuz.pencereler.clear();
        let olcum = |uzunluk_dk, u: f64, s: &str| PencereOlcum {
            aktif: None,
            uzunluk_dk,
            kullanilan: u,
            kalan: 1.0 - u,
            sifirlama: Some(z(s)),
            etiket: None,
            tasindi: false,
            olcum_zamani: None,
        };
        if let Some((u, s)) = bes {
            havuz.pencereler.insert("5s".into(), olcum(300, u, s));
        }
        havuz
            .pencereler
            .insert("hafta".into(), olcum(10_080, hafta.0, hafta.1));
        anlik
    }

    #[test]
    fn ultra_gocu_hayalet_5s_satirlarini_bir_kez_siler() {
        let mut depo = GecmisDeposu::bellekte().expect("bellek");
        let hs = "2026-12-06T07:00:00Z";
        let bs = "2026-12-01T20:49:59Z";
        // 18:40 gerçek 5s (Max), 18:55 haftalık %99 → %0 (plan kırılması), sonra hayalet 5s.
        for (t, bes, hafta) in [
            ("2026-12-01T18:40:00Z", (0.97, bs), 0.99),
            ("2026-12-01T18:55:00Z", (0.98, bs), 0.0),
            ("2026-12-01T19:30:00Z", (0.98, bs), 0.03),
        ] {
            depo.anlik_kaydet(&kopru_anlik(t, Some(bes), (hafta, hs)))
                .unwrap();
        }
        let simdi = z("2026-12-01T22:30:00Z");
        assert_eq!(depo.goc_ultra_hayalet_5s(simdi).unwrap(), Some(2));
        let kalan = depo
            .pencere_ornekleri("claude_max", "5s", z("2026-12-01T00:00:00Z"), 10)
            .unwrap();
        assert_eq!(kalan.len(), 1);
        assert_eq!(kalan[0].zaman, z("2026-12-01T18:40:00Z"));
        let olaylar = depo
            .olay_listesi("plan_degisti", z("2026-12-01T00:00:00Z"))
            .unwrap();
        assert_eq!(olaylar.len(), 1);
        assert_eq!(olaylar[0].1.as_deref(), Some("claude_max"));

        // İkinci açılış: hiçbir şey değişmez; sonradan yazılan 5s satırı korunur.
        depo.anlik_kaydet(&kopru_anlik(
            "2026-12-02T10:00:00Z",
            Some((0.10, "2026-12-02T14:00:00Z")),
            (0.2, hs),
        ))
        .unwrap();
        assert_eq!(
            depo.goc_ultra_hayalet_5s(z("2026-12-02T11:00:00Z"))
                .unwrap(),
            None
        );
        assert_eq!(
            depo.pencere_ornekleri("claude_max", "5s", z("2026-12-01T00:00:00Z"), 10)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            depo.olay_listesi("plan_degisti", z("2026-12-01T00:00:00Z"))
                .unwrap()
                .len(),
            1
        );
    }

    /// 5 sa'li planda kalan (plan kırılması olmayan ya da 5s'i kayan) kullanıcının gerçek 5s
    /// geçmişi silinmez; göç yine bir kez işaretlenir.
    #[test]
    fn ultra_gocu_5s_li_planda_gercek_satirlara_dokunmaz() {
        let hs = "2026-12-06T07:00:00Z";
        // a) Plan kırılması yok.
        let mut depo = GecmisDeposu::bellekte().expect("bellek");
        for (t, bes, hafta) in [
            ("2026-12-01T18:40:00Z", (0.50, "2026-12-01T20:49:59Z"), 0.40),
            ("2026-12-01T22:40:00Z", (0.10, "2026-12-02T02:30:00Z"), 0.42),
        ] {
            depo.anlik_kaydet(&kopru_anlik(t, Some(bes), (hafta, hs)))
                .unwrap();
        }
        assert_eq!(
            depo.goc_ultra_hayalet_5s(z("2026-12-02T09:00:00Z"))
                .unwrap(),
            Some(0)
        );
        assert_eq!(
            depo.pencere_ornekleri("claude_max", "5s", z("2026-12-01T00:00:00Z"), 10)
                .unwrap()
                .len(),
            2
        );
        assert!(
            depo.goc_ultra_hayalet_5s(z("2026-12-02T10:00:00Z"))
                .unwrap()
                .is_none()
        );

        // b) Plan kırılması var (ör. kademe değişti) ama 5s penceresi kaymaya devam ediyor.
        let mut depo = GecmisDeposu::bellekte().expect("bellek");
        for (t, bes, hafta) in [
            ("2026-12-01T18:40:00Z", (0.90, "2026-12-01T20:49:59Z"), 0.80),
            ("2026-12-01T18:55:00Z", (0.30, "2026-12-01T20:49:59Z"), 0.20),
            ("2026-12-01T23:00:00Z", (0.05, "2026-12-02T03:30:00Z"), 0.21),
        ] {
            depo.anlik_kaydet(&kopru_anlik(t, Some(bes), (hafta, hs)))
                .unwrap();
        }
        assert_eq!(
            depo.goc_ultra_hayalet_5s(z("2026-12-02T09:00:00Z"))
                .unwrap(),
            Some(0)
        );
        assert_eq!(
            depo.pencere_ornekleri("claude_max", "5s", z("2026-12-01T00:00:00Z"), 10)
                .unwrap()
                .len(),
            3
        );
    }

    #[test]
    fn tahmin_izi_tekil_yazilir_ve_salt_okunur_okunur() {
        let kok = std::env::temp_dir().join(format!("kadran-iz-test-{}", std::process::id()));
        let db_yol = kok.join("gecmis.sqlite");
        let t = z("2026-12-01T20:00:00Z");
        let iz = TahminIziSatiri {
            akis: "claude_max/hafta".to_string(),
            tahmin_zamani: t,
            sifirlama: z("2026-12-06T07:00:00Z"),
            bitis_p50: None,
            biter_mi: false,
            sifirlamada_p50: Some(0.42),
            guven: 0.6,
            yontem: "profil_v2".to_string(),
        };
        {
            let mut depo = GecmisDeposu::ac(&db_yol).expect("ac");
            assert_eq!(depo.tahmin_izi_yaz(&iz).unwrap(), 1);
            assert_eq!(
                depo.tahmin_izi_yaz(&iz).unwrap(),
                0,
                "aynı an tekrar yazılmaz"
            );
            depo.anlik_kaydet(&ornek_anlik(t, 0.2)).unwrap();
            // Salt okunur bağlantı yazan açıkken okur, yazamaz.
            let okuyucu = GecmisDeposu::salt_okunur_ac(&db_yol).expect("salt okunur");
            let izler = okuyucu
                .tahmin_izi_oku("claude_max/hafta", t.ekle_sn(-1))
                .unwrap();
            assert_eq!(izler, vec![iz.clone()]);
            assert_eq!(
                okuyucu
                    .akis_ornekleri("claude_max", "5s", t.ekle_sn(-1), 10)
                    .unwrap()
                    .len(),
                1
            );
            assert!(okuyucu.tahmin_izi_yaz(&iz).is_err());
        }
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn sqlite_wal_dosyada_kayit_ve_sorgu_calisir() {
        let kok = std::env::temp_dir().join(format!("kadran-sqlite-test-{}", std::process::id()));
        let db_yol = kok.join("gecmis.sqlite");
        {
            let mut depo = GecmisDeposu::ac(&db_yol).expect("ac");
            let t0 = z("2026-11-15T18:00:00Z");
            depo.anlik_kaydet(&ornek_anlik(t0, 0.10)).expect("kayit1");
            depo.anlik_kaydet(&ornek_anlik(t0.ekle_sn(600), 0.25))
                .expect("kayit2");
            depo.anlik_kaydet(&ornek_anlik(t0.ekle_sn(1200), 0.40))
                .expect("kayit3");

            let liste = depo
                .pencere_ornekleri("claude_max", "5s", t0, 100)
                .expect("sorgu");
            assert_eq!(liste.len(), 3);
            // Seyrek sorgu tüm aralığı kapsar; dilim başına en yüksek kullanım.
            let seyrek = depo
                .pencere_ornekleri_seyrek("claude_max", "5s", t0, t0.ekle_sn(1200), 2)
                .expect("seyrek");
            assert_eq!(seyrek.len(), 2);
            assert!((seyrek[0].kullanilan - 0.25).abs() < 1e-9);
            assert!((seyrek[1].kullanilan - 0.40).abs() < 1e-9);
            assert!((liste[0].kullanilan - 0.10).abs() < 1e-9);
            assert!((liste[2].kullanilan - 0.40).abs() < 1e-9);
            assert_eq!(liste[0].hassasiyet, Some(0.1));

            depo.olay_kaydet(
                t0,
                "esik_gecisi",
                Some("claude_max"),
                Some("5s"),
                Some("claude_max/5s/2026-11-15T23:00:00Z"),
                Some("test"),
            )
            .expect("olay");
            assert!(
                depo.olay_var_mi("claude_max/5s/2026-11-15T23:00:00Z")
                    .expect("var mi")
            );
        }
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn hesaplanmis_havuz_gercek_son_okumayi_ezmez() {
        let mut depo = GecmisDeposu::bellekte().expect("bellek");
        let t0 = z("2026-11-15T22:00:00Z");
        let gercek = ornek_anlik(t0, 0.90);
        depo.anlik_kaydet(&gercek).expect("gercek");

        // Sıfırlama geçince aynı `okuma` damgasıyla sentetik %0 (kaynak = hesap) yayınlanır.
        let mut hesap = gercek.clone();
        let h = hesap.havuzlar.get_mut("claude_max").unwrap();
        let p = h.pencereler.get_mut("5s").unwrap();
        p.kullanilan = 0.0;
        p.kalan = 1.0;
        p.sifirlama = None;
        h.kaynak.as_mut().unwrap().tur = KaynakTuru::Hesap;
        assert_eq!(depo.anlik_kaydet(&hesap).expect("hesap"), 0);

        let liste = depo
            .pencere_ornekleri("claude_max", "5s", t0.ekle_sn(-60), 10)
            .expect("sorgu");
        assert_eq!(liste.len(), 1);
        assert!((liste[0].kullanilan - 0.90).abs() < 1e-9);
        assert_eq!(liste[0].kaynak, "mod_koprusu");
        assert!(liste[0].sifirlama.is_some());
    }

    #[test]
    fn eski_olaylar_da_temizlenir() {
        let depo = GecmisDeposu::bellekte().expect("bellek");
        let yeni = z("2026-11-15T18:00:00Z");
        depo.olay_kaydet(
            z("2026-01-01T00:00:00Z"),
            "esik",
            None,
            None,
            Some("eski"),
            None,
        )
        .unwrap();
        depo.olay_kaydet(yeni, "esik", None, None, Some("yeni"), None)
            .unwrap();
        depo.eski_verileri_temizle(yeni, 90).unwrap();
        assert!(!depo.olay_var_mi("eski").unwrap());
        assert!(depo.olay_var_mi("yeni").unwrap());
    }

    #[test]
    fn eski_veriler_temizlenir() {
        let mut depo = GecmisDeposu::bellekte().expect("bellek");
        let eski = z("2026-01-01T00:00:00Z");
        let yeni = z("2026-11-15T18:00:00Z");
        depo.anlik_kaydet(&ornek_anlik(eski, 0.2)).expect("eski");
        depo.anlik_kaydet(&ornek_anlik(yeni, 0.3)).expect("yeni");

        let silinen = depo.eski_verileri_temizle(yeni, 90).expect("temizle");
        assert_eq!(silinen, 1);

        let kalan = depo
            .pencere_ornekleri("claude_max", "5s", eski, 100)
            .expect("sorgu");
        assert_eq!(kalan.len(), 1);
        assert_eq!(kalan[0].zaman, yeni);
    }
}
