//! Antigravity konuşma dökümü okuyucusu:
//! `<kök>\brain\<konuşma>\.system_generated\logs\transcript.jsonl`.
//!
//! Özet veritabanı model ve etkinlik vermez; döküm verir. Yalnız `type`, `status`, `created_at`,
//! `model` (yalnız `PLANNER_RESPONSE` satırında; efor eki gömülü: `gemini-4-neon-xhigh`),
//! `tool_calls[].name`, `run_command` için `CommandLine` (yalnız bellekte etkinlik türüne çevrilir)
//! ve `error` (yalnız bellekte hata türüne çevrilir) okunur. `content`, `thinking`, `args`'ın geri
//! kalanı ve `media` ayrıştırılmaz. `daemon\hub_*.json` (CSRF belirteci içerir) hiçbir zaman açılmaz:
//! okuyucu yalnız `brain` altındaki adı sabit dosyaya bakar.
//!
//! Etkinlik: dökümün boyu son [`ETKIN_SN`] saniyede büyüdüyse konuşma çalışıyor sayılır (adım
//! `RUNNING` durumu etkinlik kanıtı değildir; bitmiş dökümlerde de kalır).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use kadran_model::UtcZaman;
use serde::Deserialize;

use crate::esnek::{EsnekDizi, EsnekMetin, EsnekNesne};
use crate::kayit::{AjanKaydi, olay_oncesi};
use crate::kuyruk::{JsonlKuyruk, KuyrukSinirlari};
use crate::model::{AjanDurumu, Etkinlik, Platform, model_kimligi};
use crate::siniflandir::{arac_adi_etkinligi, hata_turu_metinden};

const MIB: u64 = 1024 * 1024;
/// Döküm bu kadar saniye içinde büyüdüyse konuşma çalışıyor.
pub const ETKIN_SN: i64 = 60;
/// Klasörlerin tam dolaşma aralığı.
const TAM_TARAMA_SN: i64 = 60;
/// Tur başına dökümlerden okunacak en çok bayt.
const TUR_BUTCESI: u64 = 16 * MIB;
const AZAMI_DOSYA: usize = 512;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AgySatir {
    #[serde(rename = "type")]
    tur: EsnekMetin,
    status: EsnekMetin,
    created_at: EsnekMetin,
    model: EsnekMetin,
    tool_calls: EsnekDizi<AgyArac>,
    error: EsnekMetin,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AgyArac {
    name: EsnekMetin,
    args: EsnekNesne<AgyArgumanlar>,
}

/// Yalnız komut satırı (bellekte etkinlik türü için).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AgyArgumanlar {
    #[serde(rename = "CommandLine")]
    komut: EsnekMetin,
}

#[derive(Debug)]
struct Transkript {
    kimlik: String,
    kuyruk: JsonlKuyruk,
    kayit: AjanKaydi,
    /// Boyun en son büyüdüğü an (ilk görüşte dosyanın değişim zamanı).
    son_buyume: UtcZaman,
}

/// Konuşma kimliği güvenli mi (yol karakteri yok).
fn kimlik_gecerli(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn degisim_zamani(yol: &Path) -> Option<UtcZaman> {
    let t = std::fs::metadata(yol).and_then(|m| m.modified()).ok()?;
    let sn = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    UtcZaman::from_unix_timestamp(i64::try_from(sn).ok()?)
}

/// `brain` köklerindeki dökümleri yoklayan okuyucu.
#[derive(Debug)]
pub(crate) struct TranskriptOkuyucu {
    kokler: Vec<PathBuf>,
    dosyalar: BTreeMap<PathBuf, Transkript>,
    adaylar: Vec<(PathBuf, String, UtcZaman)>,
    son_tam_tarama: Option<UtcZaman>,
}

/// Bir konuşmanın döküm özeti.
#[derive(Debug, Clone)]
pub(crate) struct TranskriptOzeti {
    pub kayit: AjanKaydi,
    /// Döküm son [`ETKIN_SN`] içinde büyüdü.
    pub etkin: bool,
}

impl TranskriptOkuyucu {
    /// `kokler`: `brain` klasörleri.
    pub fn yeni(kokler: Vec<PathBuf>) -> Self {
        Self {
            kokler,
            dosyalar: BTreeMap::new(),
            adaylar: Vec::new(),
            son_tam_tarama: None,
        }
    }

    /// Dökümleri yoklar; konuşma kimliği → özet.
    pub fn tara(&mut self, simdi: UtcZaman, pencere_sn: i64) -> BTreeMap<String, TranskriptOzeti> {
        let tam = self
            .son_tam_tarama
            .is_none_or(|t| !(0..TAM_TARAMA_SN).contains(&simdi.fark_sn(t)));
        if tam {
            self.adaylar = self.tam_tarama(simdi, pencere_sn);
            self.son_tam_tarama = Some(simdi);
            let gecerli: HashSet<&PathBuf> = self.adaylar.iter().map(|(y, _, _)| y).collect();
            self.dosyalar.retain(|y, _| gecerli.contains(y));
        }
        let mut sira = self.adaylar.clone();
        sira.sort_by_key(|a| std::cmp::Reverse(a.2));
        sira.truncate(AZAMI_DOSYA);
        let mut butce = TUR_BUTCESI;
        for (yol, kimlik, degisim) in sira {
            let t = self
                .dosyalar
                .entry(yol.clone())
                .or_insert_with(|| Transkript {
                    kimlik: kimlik.clone(),
                    kuyruk: JsonlKuyruk::sinirli(
                        &yol,
                        KuyrukSinirlari::yalniz_kuyruk(2 * MIB, 8 * MIB),
                    ),
                    kayit: {
                        let mut k =
                            AjanKaydi::yeni(Platform::Antigravity, kimlik.clone(), olay_oncesi());
                        k.ad = "Antigravity".to_string();
                        k
                    },
                    son_buyume: degisim,
                });
            let onceki_boy = t.kuyruk.son_boy();
            let ilk = !t.kuyruk.okundu_mu();
            let Transkript { kuyruk, kayit, .. } = &mut *t;
            let sonuc = kuyruk.oku_isle_butceli(&mut butce, |satir| match satir {
                Some(s) => satir_isle(kayit, s),
                None => {
                    let mut yeni =
                        AjanKaydi::yeni(Platform::Antigravity, kimlik.clone(), olay_oncesi());
                    yeni.ad = "Antigravity".to_string();
                    *kayit = yeni;
                }
            });
            if sonuc.is_ok() && !ilk && t.kuyruk.son_boy() != onceki_boy {
                t.son_buyume = simdi;
            }
            if butce == 0 {
                break;
            }
        }
        self.dosyalar
            .values()
            .filter(|t| t.kuyruk.okundu_mu())
            .map(|t| {
                (
                    t.kimlik.clone(),
                    TranskriptOzeti {
                        kayit: t.kayit.clone(),
                        etkin: simdi.fark_sn(t.son_buyume) <= ETKIN_SN,
                    },
                )
            })
            .collect()
    }

    fn tam_tarama(&self, simdi: UtcZaman, pencere_sn: i64) -> Vec<(PathBuf, String, UtcZaman)> {
        let mut sonuc = Vec::new();
        for kok in &self.kokler {
            let Ok(okuyucu) = std::fs::read_dir(kok) else {
                continue;
            };
            for g in okuyucu.flatten() {
                let Some(kimlik) = g.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                if !kimlik_gecerli(&kimlik) || !g.file_type().is_ok_and(|t| t.is_dir()) {
                    continue;
                }
                let yol = g
                    .path()
                    .join(".system_generated")
                    .join("logs")
                    .join("transcript.jsonl");
                let Some(degisim) = degisim_zamani(&yol) else {
                    continue;
                };
                if simdi.fark_sn(degisim) <= pencere_sn {
                    sonuc.push((yol, kimlik, degisim));
                }
            }
        }
        sonuc
    }
}

/// Tek döküm satırı.
fn satir_isle(k: &mut AjanKaydi, satir: &str) {
    let Ok(s) = serde_json::from_str::<AgySatir>(satir) else {
        return;
    };
    let Some(z) = s
        .created_at
        .as_deref()
        .and_then(|t| UtcZaman::parse_tarih_veya_zaman(t).ok())
    else {
        return;
    };
    match s.tur.as_deref().unwrap_or("") {
        "USER_INPUT" => {
            k.basladi(z);
            k.etkinlik = Some(Etkinlik::Dusunme);
        }
        "PLANNER_RESPONSE" => {
            if let Some(m) = s.model.as_deref().and_then(model_kimligi) {
                k.model = Some(m);
            }
            let mut son: Option<Etkinlik> = None;
            for a in &s.tool_calls.0 {
                k.sayilar.arac += 1;
                let komut = a.args.0.as_ref().and_then(|g| g.komut.as_deref());
                let e = arac_adi_etkinligi(a.name.as_deref().unwrap_or(""), komut);
                if e == Etkinlik::AltAjan {
                    k.sayilar.alt_ajan += 1;
                }
                son = Some(e);
            }
            match son {
                Some(e) => k.etkinlik_isle(z, e),
                // Araç çağrısız yanıt turu kapatır.
                None => k.bitir(z, AjanDurumu::Bitti, None),
            }
        }
        "GENERIC" => {
            if s.status.as_deref() == Some("ERROR") {
                k.sayilar.arac_hatasi += 1;
            }
            k.zaman_isle(z);
        }
        "ERROR_MESSAGE" => {
            let ipucu = s.error.as_deref().unwrap_or("");
            k.tur_hatasi_isle(z, hata_turu_metinden(ipucu));
        }
        _ => k.zaman_isle(z),
    }
}

/// Özet veritabanı kaydını (ağaç, ad, adım) döküm özetiyle (model, efor, etkinlik, canlılık)
/// birleştirir.
pub(crate) fn birlestir(db: Option<&AjanKaydi>, tr: &TranskriptOzeti) -> AjanKaydi {
    let mut a = tr.kayit.clone();
    if let Some(d) = db {
        a.ebeveyn_yerel = d.ebeveyn_yerel.clone();
        a.derinlik = d.derinlik;
        a.ad = d.ad.clone();
        a.rol = d.rol.clone();
        a.sayilar.adim = d.sayilar.adim;
        if let Some(b) = d.baslama
            && a.baslama.is_none_or(|x| b < x)
        {
            a.baslama = Some(b);
        }
    }
    if a.durum.bitmis_mi() {
        // Döküm turun kapandığını açıkça gösteriyor; yeni büyüme yeni satırla gelir.
    } else if tr.etkin {
        a.durum = AjanDurumu::Calisiyor;
        a.bitis = None;
        if a.etkinlik.is_none() {
            a.etkinlik = Some(Etkinlik::Dusunme);
        }
    } else if let Some(d) = db
        && d.son_etkinlik >= a.son_etkinlik
    {
        // Özet veritabanı son adımdan sonra güncellendi: onun durumu (ör. boşta) geçerli.
        a.durum = d.durum;
        a.bitis = d.bitis;
        a.hata_turu = d.hata_turu;
    }
    if let Some(d) = db
        && d.son_etkinlik > a.son_etkinlik
    {
        a.son_etkinlik = d.son_etkinlik;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> UtcZaman {
        UtcZaman::parse_tarih_veya_zaman(s).unwrap()
    }

    #[test]
    fn dokum_satirlari_model_efor_ve_etkinlik() {
        let mut k = AjanKaydi::yeni(Platform::Antigravity, "c1", z("2026-12-01T10:00:00Z"));
        satir_isle(
            &mut k,
            r#"{"step_index":1,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","created_at":"2026-12-01T10:00:01Z","content":"GIZLI_ISTEM"}"#,
        );
        assert_eq!(k.durum, AjanDurumu::Calisiyor);
        satir_isle(
            &mut k,
            r#"{"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:02Z","model":"gemini-4-neon-xhigh","thinking":"GIZLI_DUSUNCE","tool_calls":[{"name":"run_command","args":{"CommandLine":"cargo build --gizli","Cwd":"C:\\Kullanici"}}]}"#,
        );
        assert_eq!(k.model.as_deref(), Some("gemini-4-neon-xhigh"));
        assert_eq!(k.etkinlik, Some(Etkinlik::Derleme));
        assert_eq!(k.sayilar.arac, 1);
        satir_isle(
            &mut k,
            r#"{"type":"GENERIC","status":"ERROR","created_at":"2026-12-01T10:00:03Z","error":"tool failed"}"#,
        );
        assert_eq!(k.sayilar.arac_hatasi, 1);
        satir_isle(
            &mut k,
            r#"{"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:04Z","model":"gemini-4-neon-xhigh","content":"GIZLI_YANIT"}"#,
        );
        assert_eq!(k.durum, AjanDurumu::Bitti);
        let y = k
            .yayin(z("2026-12-01T10:00:05Z"), &crate::Kurallar::default())
            .unwrap();
        assert_eq!(y.efor.as_deref(), Some("xhigh"));
        let b = y.model_bilgi.unwrap();
        assert_eq!(b.gorunen, "Gemini 4 Neon");
        assert_eq!(b.efor.as_deref(), Some("xhigh"));
    }

    #[test]
    fn birlestirme_etkinlik_ve_veritabani_onceligi() {
        let mut tr = AjanKaydi::yeni(Platform::Antigravity, "c1", z("2026-12-01T10:00:00Z"));
        tr.etkinlik_isle(z("2026-12-01T10:00:10Z"), Etkinlik::Okuma);
        let mut db = AjanKaydi::yeni(Platform::Antigravity, "c1", z("2026-12-01T10:00:20Z"));
        db.ebeveyn_yerel = Some("kok".into());
        db.derinlik = 1;
        db.ad = "research".into();
        db.bitir(z("2026-12-01T10:00:20Z"), AjanDurumu::Bitti, None);
        // Döküm büyüyor: veritabanı boşta dese de çalışıyor.
        let a = birlestir(
            Some(&db),
            &TranskriptOzeti {
                kayit: tr.clone(),
                etkin: true,
            },
        );
        assert_eq!(a.durum, AjanDurumu::Calisiyor);
        assert_eq!(a.ebeveyn_yerel.as_deref(), Some("kok"));
        assert_eq!(a.ad, "research");
        // Büyüme yok, veritabanı daha yeni: veritabanı durumu.
        let a = birlestir(
            Some(&db),
            &TranskriptOzeti {
                kayit: tr.clone(),
                etkin: false,
            },
        );
        assert_eq!(a.durum, AjanDurumu::Bitti);
        // Veritabanı kaydı yok: döküm durumu (askı kuralı yayında uygulanır).
        let a = birlestir(
            None,
            &TranskriptOzeti {
                kayit: tr,
                etkin: false,
            },
        );
        assert_eq!(a.durum, AjanDurumu::Calisiyor);
    }
}
