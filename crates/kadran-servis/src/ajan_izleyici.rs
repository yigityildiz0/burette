//! Ajan olay okuyucusunu (`kadran-ajan`) servis içinde yoklayan görev.
//!
//! Her turda okuyucu `spawn_blocking` içinde çalışır (dosya/SQLite G/Ç'si async döngüyü tutmaz).
//! İçerik değişince `sira` artar ve `%LOCALAPPDATA%\Kadran\ajanlar.json` atomik yazılır; içerik
//! aynıysa dosya yalnız kalp atışı aralığında tazelenir. Uykudan dönüşte bir sonraki tur her şeyi
//! zamana göre yeniden değerlendirir (bitiş/askı kararları olay zamanından hesaplanır).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use kadran_ajan::{AjanAnlik, AjanOkuyucu, KAYNAKLAR, Kurallar, Platform, Yapilandirma};

use crate::etkinlik::DegisimIzleyici;
use kadran_depo::{AjanAyari, KadranYollar, atomik_yaz_json_hafif};
use kadran_model::UtcZaman;
use tokio::sync::watch;

use crate::durum::PaylasilanServisDurumu;

/// İçerik değişmese de `ajanlar.json` en geç bu aralıkla yeniden yazılır (tüketici tazeliği görür).
const KALP_ATISI_SN: i64 = 15;

fn yol_cevir(metin: &str) -> PathBuf {
    PathBuf::from(metin.trim())
}

/// Ayarlardan okuyucu yapılandırması üretir; boş yol alanları varsayılan konumlara çözülür.
pub fn yapilandirma_olustur(ayar: &AjanAyari) -> Yapilandirma {
    let kurallar = Kurallar {
        bitis_bekleme_sn: ayar.bitis_bekleme_sn.clamp(5, 3600) as i64,
        askida_sn: ayar.askida_sn.clamp(30, 86_400) as i64,
        pencere_sn: ayar.pencere_sn.clamp(300, 7 * 86_400) as i64,
    };
    if !ayar.etkin {
        return Yapilandirma {
            kurallar,
            ..Default::default()
        };
    }
    let ev = kadran_ajan::ev_dizini();

    let codex_oturum_koku = ayar.codex.then(|| {
        ayar.codex_dizini
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(yol_cevir)
            .or_else(|| ev.as_deref().map(kadran_ajan::varsayilan_codex_dizini))
            .map(|d| d.join("sessions"))
    });

    let agy_ozet_db = if ayar.antigravity {
        let ortam: Vec<PathBuf> = kadran_depo::ortam_degiskeni("KADRAN_AGY_OZET_DB")
            .map(|v| {
                v.split(';')
                    .filter(|p| !p.trim().is_empty())
                    .map(yol_cevir)
                    .collect()
            })
            .unwrap_or_default();
        if !ortam.is_empty() {
            ortam
        } else if !ayar.agy_ozet_db.is_empty() {
            ayar.agy_ozet_db.iter().map(|s| yol_cevir(s)).collect()
        } else {
            ev.as_deref()
                .map(kadran_ajan::varsayilan_agy_ozet_db)
                .unwrap_or_default()
        }
    } else {
        Vec::new()
    };

    // Claude Code oturumları (`claude_dis`): Piksel Ofis kendi oturumunu `oturum` karmasıyla ayıklar.
    let claude_koku = ayar.claude.then(|| {
        ayar.claude_dizini
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(yol_cevir)
            .or_else(|| ev.as_deref().map(kadran_ajan::varsayilan_claude_dizini))
    });

    Yapilandirma {
        codex_oturum_koku: codex_oturum_koku.flatten(),
        agy_ozet_db,
        claude_koku: claude_koku.flatten(),
        kurallar,
    }
}

/// Tek tur: okuyucuyu çalıştırır, durumu günceller, gerekiyorsa dosyayı yazar.
/// `son_yazim` dosyanın en son yazıldığı an; yazılırsa güncellenir.
pub async fn tur_calistir(
    okuyucu: AjanOkuyucu,
    durum: &PaylasilanServisDurumu,
    yollar: Option<&KadranYollar>,
    son_yazim: &mut Option<UtcZaman>,
) -> AjanOkuyucu {
    tur_calistir_secili(okuyucu, durum, yollar, son_yazim, KAYNAKLAR.to_vec()).await
}

/// [`tur_calistir`] gibi; yalnız `secili` kaynaklar yoklanır, diğerlerinin son sonucu kullanılır.
async fn tur_calistir_secili(
    okuyucu: AjanOkuyucu,
    durum: &PaylasilanServisDurumu,
    yollar: Option<&KadranYollar>,
    son_yazim: &mut Option<UtcZaman>,
    secili: Vec<Platform>,
) -> AjanOkuyucu {
    let simdi = UtcZaman::simdi();
    let sonuc = tokio::task::spawn_blocking(move || {
        let mut o = okuyucu;
        let anlik = o.tara_secili(simdi, |p| secili.contains(&p));
        (o, anlik)
    })
    .await;
    let (okuyucu, anlik) = match sonuc {
        Ok(x) => x,
        Err(_) => {
            tracing::warn!("ajan okuyucusu bu turda tamamlanamadı; yeniden kuruluyor");
            let ayar = durum.ayarlar_kopya().ajan.clone();
            return AjanOkuyucu::yeni(yapilandirma_olustur(&ayar));
        }
    };
    yayinla(durum, yollar, anlik, son_yazim);
    okuyucu
}

fn yayinla(
    durum: &PaylasilanServisDurumu,
    yollar: Option<&KadranYollar>,
    anlik: AjanAnlik,
    son_yazim: &mut Option<UtcZaman>,
) {
    let zaman = anlik.zaman;
    let (degisti, guncel) = durum.ajanlar_guncelle(anlik);
    let kalp = son_yazim.is_none_or(|s| zaman.fark_sn(s) >= KALP_ATISI_SN);
    if let Some(y) = yollar
        && (degisti || kalp)
    {
        // Sık değişen, yeniden üretilebilen dosya: fsync'siz atomik yazım (okuyucu yarım dosya
        // görmez; güç kesintisinde son birkaç tur kaybolabilir).
        match atomik_yaz_json_hafif(&y.ajanlar_dosyasi(), &*guncel) {
            Ok(()) => *son_yazim = Some(zaman),
            Err(_) => tracing::warn!("ajanlar.json yazılamadı; sonraki turda yeniden denenecek"),
        }
    }
}

/// Bir kaynağın dizin ağaçları (değişim bildirimi için): Codex oturumları, agy özet
/// veritabanlarının klasörleri (dökümler yanlarında) ve Claude Code klasörleri.
fn kaynak_dizinleri(y: &Yapilandirma, platform: Platform) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match platform {
        Platform::Codex => y.codex_oturum_koku.iter().cloned().collect(),
        Platform::Antigravity => y
            .agy_ozet_db
            .iter()
            .filter_map(|d| d.parent().map(PathBuf::from))
            .collect(),
        Platform::ClaudeDis => y.claude_koku.iter().cloned().collect(),
    };
    v.sort();
    v.dedup();
    v
}

/// Kaynak başına değişim izleme ve tarama zamanı. Etkin bir Claude oturumu `~/.claude`'u sürekli
/// yazarken yalnız Claude kaynağı sık yoklanır; Codex, agy ve orkestra kendi ağaçları değişmedikçe
/// ve listede ajanları yokken en geç [`BOSTA_TARAMA`]'da bir yoklanır.
struct KaynakIzi {
    platform: Platform,
    izleyici: DegisimIzleyici,
    son_tarama: Option<std::time::Instant>,
}

fn kaynak_izleri(y: &Yapilandirma) -> Vec<KaynakIzi> {
    KAYNAKLAR
        .into_iter()
        .map(|platform| KaynakIzi {
            platform,
            izleyici: DegisimIzleyici::yeni(kaynak_dizinleri(y, platform)),
            son_tarama: None,
        })
        .collect()
}

/// Bu turda yoklanacak kaynak mı (saf): ağacı değiştiyse, listede o kaynağın ajanı varsa,
/// boşta tarama süresi dolduysa ya da izlenebilen dizini yoksa.
fn kaynak_taranmali(
    degisti: bool,
    listede_ajan: bool,
    son_tarama: Option<std::time::Instant>,
    izlenen: usize,
) -> bool {
    degisti
        || listede_ajan
        || izlenen == 0
        || son_tarama.is_none_or(|t| t.elapsed() >= BOSTA_TARAMA)
}

/// Değişim yokken ve listede süren ajan yokken tam tarama en geç bu aralıkla yapılır (zaman
/// kararları, bildirimi kaçan ağ sürücüleri).
const BOSTA_TARAMA: Duration = Duration::from_secs(60);
/// Süren ajan yokken uyanma aralığının alt sınırı.
const BOSTA_UYANMA: Duration = Duration::from_secs(5);

/// Servis kapanana dek ajan okuyucusunu yoklar. Etkinlik güdümlü: kaynak ağaçlarında değişim
/// bildirimi yoksa ve süren ajan yoksa tarama atlanır (yalnız kalp atışı tazelenir).
pub async fn ajan_izleyicisi_calistir(
    durum: Arc<PaylasilanServisDurumu>,
    yollar: Option<KadranYollar>,
    mut kapanis: watch::Receiver<bool>,
) {
    let mut ayar = durum.ayarlar_kopya().ajan.clone();
    let mut yapilandirma = yapilandirma_olustur(&ayar);
    let mut izler = kaynak_izleri(&yapilandirma);
    let mut okuyucu = AjanOkuyucu::yeni(yapilandirma.clone());
    let mut son_yazim: Option<UtcZaman> = None;
    loop {
        if *kapanis.borrow() {
            break;
        }
        let guncel = durum.ayarlar_kopya().ajan.clone();
        if guncel != ayar {
            ayar = guncel;
            yapilandirma = yapilandirma_olustur(&ayar);
            izler = kaynak_izleri(&yapilandirma);
            okuyucu = AjanOkuyucu::yeni(yapilandirma.clone());
        }
        let ajanlar = durum.ajanlar_kopya();
        let suren_ajan = ajanlar.ajanlar.iter().any(|a| !a.durum.bitmis_mi());
        let mut degisti = false;
        let mut secili: Vec<Platform> = Vec::new();
        for iz in &mut izler {
            let kaynak_degisti = iz.izleyici.yokla();
            degisti |= kaynak_degisti;
            let listede = ajanlar.ajanlar.iter().any(|a| a.platform == iz.platform);
            if kaynak_taranmali(
                kaynak_degisti,
                listede,
                iz.son_tarama,
                iz.izleyici.izlenen_sayisi(),
            ) {
                secili.push(iz.platform);
            }
        }
        drop(ajanlar);
        if !secili.is_empty() {
            let simdi = std::time::Instant::now();
            for iz in izler.iter_mut().filter(|iz| secili.contains(&iz.platform)) {
                iz.son_tarama = Some(simdi);
            }
            okuyucu =
                tur_calistir_secili(okuyucu, &durum, yollar.as_ref(), &mut son_yazim, secili).await;
        } else {
            // İçerik aynı: yalnız kalp atışı zamanı geldiyse `zaman` tazelenip yazılır.
            let mut ayni = (*durum.ajanlar_kopya()).clone();
            ayni.zaman = UtcZaman::simdi();
            yayinla(&durum, yollar.as_ref(), ayni, &mut son_yazim);
        }

        let taban = Duration::from_millis(ayar.yoklama_ms.clamp(500, 60_000));
        let bekle = if suren_ajan || degisti {
            taban
        } else {
            taban.max(BOSTA_UYANMA)
        };
        tokio::select! {
            _ = tokio::time::sleep(bekle) => {}
            _ = kapanis.changed() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kaynak_yalniz_degisimde_ajaninda_ya_da_bosta_suresi_dolunca_taranir() {
        let simdi = std::time::Instant::now();
        let az_once = Some(simdi);
        let cok_once = simdi.checked_sub(BOSTA_TARAMA);
        // Değişim yok, ajan yok, yakın zamanda tarandı, dizin izleniyor: atlanır.
        assert!(!kaynak_taranmali(false, false, az_once, 1));
        assert!(kaynak_taranmali(true, false, az_once, 1));
        assert!(kaynak_taranmali(false, true, az_once, 1));
        assert!(kaynak_taranmali(false, false, None, 1));
        assert!(kaynak_taranmali(false, false, az_once, 0));
        if cok_once.is_some() {
            assert!(kaynak_taranmali(false, false, cok_once, 1));
        }
        // Her kaynağın kendi dizini var; Claude ağacı Codex'i tetiklemez.
        let y = Yapilandirma {
            codex_oturum_koku: Some(PathBuf::from("a")),
            claude_koku: Some(PathBuf::from("b")),
            ..Yapilandirma::default()
        };
        assert_eq!(
            kaynak_dizinleri(&y, Platform::Codex),
            vec![PathBuf::from("a")]
        );
        assert_eq!(
            kaynak_dizinleri(&y, Platform::ClaudeDis),
            vec![PathBuf::from("b")]
        );
    }

    #[test]
    fn kapali_ayar_hic_kaynak_acmaz_ve_sinirlar_kirpilir() {
        let ayar = AjanAyari {
            etkin: false,
            ..Default::default()
        };
        let y = yapilandirma_olustur(&ayar);
        assert!(y.codex_oturum_koku.is_none() && y.agy_ozet_db.is_empty());
        assert!(y.claude_koku.is_none());

        let ayar = AjanAyari {
            codex: false,
            antigravity: true,
            claude: false,
            agy_ozet_db: vec!["X:\\ayar\\ozet.db".to_string()],
            bitis_bekleme_sn: 0,
            pencere_sn: 1,
            ..Default::default()
        };
        let y = yapilandirma_olustur(&ayar);
        assert!(y.codex_oturum_koku.is_none());
        if kadran_depo::ortam_degiskeni("KADRAN_AGY_OZET_DB").is_none() {
            assert_eq!(y.agy_ozet_db, vec![PathBuf::from("X:\\ayar\\ozet.db")]);
        }
        assert_eq!(y.kurallar.bitis_bekleme_sn, 5);
        assert_eq!(y.kurallar.pencere_sn, 300);
        assert!(y.claude_koku.is_none(), "claude kapalı");
    }

    #[test]
    fn claude_kaynagi_varsayilan_acik_dizin_ayardan_okunur() {
        let ayar = AjanAyari {
            claude_dizini: Some("  X:\\ayar\\.claude  ".to_string()),
            ..Default::default()
        };
        assert!(ayar.claude, "varsayılan açık");
        let y = yapilandirma_olustur(&ayar);
        assert_eq!(y.claude_koku, Some(PathBuf::from("X:\\ayar\\.claude")));
        // Boş dizin varsayılana çözülür (`CLAUDE_CONFIG_DIR` ya da `~\.claude`).
        let y = yapilandirma_olustur(&AjanAyari::default());
        if kadran_ajan::ev_dizini().is_some() {
            assert!(y.claude_koku.is_some());
        }
        // Eski ayar (alan yok) da açık kalır.
        let eski: AjanAyari = serde_json::from_str(r#"{"codex": false}"#).unwrap();
        assert!(eski.claude && !eski.codex);
    }

    #[tokio::test]
    async fn yeniden_baslatmada_ajan_sirasi_geri_gitmez() {
        let durum = PaylasilanServisDurumu::yeni(
            kadran_depo::Ayarlar::default(),
            None,
            "jeton",
            r"\\.\pipe\kadran-test-ajan-sira",
            None,
        );
        durum.ajan_sirasini_tohumla(14);
        // Boş başlangıç anlığı önceki "ajan-14" ile karışmaz.
        assert_eq!(durum.ajanlar_kopya().sira, 15);
        let okuyucu = AjanOkuyucu::yeni(Yapilandirma::default());
        let mut son_yazim = None;
        let _ = tur_calistir(okuyucu, &durum, None, &mut son_yazim).await;
        assert!(durum.ajanlar_kopya().sira >= 15, "sira geri gitmemeli");
        // Daha küçük ya da sıfır tohum mevcut sirayı düşürmez.
        durum.ajan_sirasini_tohumla(0);
        durum.ajan_sirasini_tohumla(3);
        assert!(durum.ajanlar_kopya().sira >= 15);
    }
}
