//! Kilitlemeden, sabit tamponla artımlı JSONL satır okuma.
//!
//! Windows'ta `File::open` okuma/yazma/silme paylaşımına açık açar; yazan süreç engellenmez.
//! Tampona tamamen sığan satırlar kopyalanmadan işlenir; yalnız tampon sınırını aşan satır ayrı
//! bir satır tamponunda birleştirilir. [`SATIR_TAVANI`]'nı aşan satır (dev araç çıktısı) satır
//! sonuna kadar atlanır, bellek sabit kalır. Tur bütçesi yalnız satır sınırında denetlenir: yarım
//! kalan satırın tekrar tekrar baştan okunup hiç bitmemesi (canlı kilit) olmaz.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::time::{Duration, Instant};

/// Tek satır için en çok tamponlanacak bayt; aşan satır atlanır. Asistan satırları çıktı token
/// sınırı yüzünden bunun çok altındadır; aşanlar dev araç sonucu satırlarıdır.
#[cfg(not(test))]
pub(crate) const SATIR_TAVANI: usize = 16 * 1024 * 1024;
/// Testte küçük (dev satır testi hızlı kalsın).
#[cfg(test)]
pub(crate) const SATIR_TAVANI: usize = 1024 * 1024;
/// Okuma tamponu.
const OKUMA_TAMPONU: usize = 256 * 1024;
/// Satır tamponu bu kapasiteyi aşarsa iş bitince bırakılır.
const TAMPON_TUTMA_SINIRI: usize = 1024 * 1024;

/// Bir tur için bayt ve süre bütçesi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurButcesi {
    /// Tur başına en çok okunacak bayt.
    pub azami_bayt: u64,
    /// Tur başına en çok süre (yaklaşık; satır sınırında denetlenir).
    pub azami_sure: Duration,
}

impl Default for TurButcesi {
    /// 64 MiB ya da 300 ms (hangisi önce dolarsa).
    fn default() -> Self {
        Self {
            azami_bayt: 64 * 1024 * 1024,
            azami_sure: Duration::from_millis(300),
        }
    }
}

/// Çalışan bütçe.
#[derive(Debug)]
pub(crate) struct Butce {
    kalan_bayt: u64,
    bitis: Instant,
}

impl Butce {
    pub fn yeni(b: TurButcesi, baslangic: Instant) -> Self {
        Self {
            kalan_bayt: b.azami_bayt,
            bitis: baslangic + b.azami_sure,
        }
    }

    pub fn bitti(&self) -> bool {
        self.kalan_bayt == 0 || Instant::now() >= self.bitis
    }

    fn harca(&mut self, n: u64) {
        self.kalan_bayt = self.kalan_bayt.saturating_sub(n);
    }
}

/// Dosyadaki okuma konumu: `ofset` son tamamlanan satırın sonu (ya da `atla` iken tüketilen
/// baytın sonu); `atla` tavanı aşan satırın ortasında olunduğunu bildirir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Konum {
    pub ofset: u64,
    pub atla: bool,
}

#[derive(Debug, Default)]
pub(crate) struct OkumaSonucu {
    pub okunan: u64,
    /// Gözlenen boyun sonuna ulaşıldı (kalan yalnız yarım satır olabilir).
    pub sona_ulasti: bool,
    pub atlanan_dev_satir: u64,
}

/// `dosya`yı `konum`dan `boy`a kadar okur, her tam satırı `isle`ye verir ve `konum`u ilerletir.
/// Yarım kalan son satır işlenmez; `konum.ofset` onun başında kalır (sonraki turda yeniden okunur).
/// Bütçe tükenmiş olsa da en az bir parça okunur (ilerleme garantisi). Okuma hatasında da `konum`
/// işlenen son satırın sonuna getirilir (işlenen satır ikinci kez sayılmasın).
pub(crate) fn satirlari_oku(
    mut dosya: File,
    boy: u64,
    konum: &mut Konum,
    satir: &mut Vec<u8>,
    butce: &mut Butce,
    isle: &mut dyn FnMut(&[u8]),
) -> io::Result<OkumaSonucu> {
    let mut sonuc = OkumaSonucu::default();
    if boy <= konum.ofset {
        sonuc.sona_ulasti = true;
        return Ok(sonuc);
    }
    dosya.seek(SeekFrom::Start(konum.ofset))?;
    let mut okuyucu = BufReader::with_capacity(OKUMA_TAMPONU, dosya.take(boy - konum.ofset));
    let mut tuketilen = konum.ofset;
    let mut satir_basi = konum.ofset;
    let mut atla = konum.atla;
    satir.clear();
    let mut hata = None;
    let mut ilk_parca = true;
    loop {
        // Bütçe önceki parçada bitti ve satır yarımsa: yalnız o satır tamamlanıp durulur.
        let yalniz_yarim_satir = !ilk_parca && butce.bitti();
        ilk_parca = false;
        let parca = match okuyucu.fill_buf() {
            Ok(p) => p,
            Err(e) => {
                hata = Some(e);
                break;
            }
        };
        if parca.is_empty() {
            sonuc.sona_ulasti = true;
            break;
        }
        let n = parca.len();
        let mut bas = 0;
        let mut dur = false;
        while let Some(i) = memchr::memchr(b'\n', &parca[bas..]) {
            let son = bas + i;
            if atla {
                atla = false;
            } else if satir.is_empty() {
                isle(&parca[bas..son]);
            } else if satir.len() + i > SATIR_TAVANI {
                satir.clear();
                sonuc.atlanan_dev_satir += 1;
            } else {
                satir.extend_from_slice(&parca[bas..son]);
                isle(satir);
                satir.clear();
            }
            bas = son + 1;
            if yalniz_yarim_satir {
                dur = true;
                break;
            }
        }
        if bas > 0 {
            satir_basi = tuketilen + bas as u64;
        }
        let tuket = if dur {
            bas
        } else {
            let artik = &parca[bas..];
            if !artik.is_empty() && !atla {
                if satir.len() + artik.len() > SATIR_TAVANI {
                    satir.clear();
                    atla = true;
                    sonuc.atlanan_dev_satir += 1;
                } else {
                    satir.extend_from_slice(artik);
                }
            }
            n
        };
        okuyucu.consume(tuket);
        tuketilen += tuket as u64;
        sonuc.okunan += tuket as u64;
        butce.harca(tuket as u64);
        if dur || (satir.is_empty() && butce.bitti()) {
            break;
        }
    }
    if atla {
        *konum = Konum {
            ofset: tuketilen,
            atla: true,
        };
    } else {
        *konum = Konum {
            ofset: satir_basi,
            atla: false,
        };
    }
    satir.clear();
    if satir.capacity() > TAMPON_TUTMA_SINIRI {
        *satir = Vec::new();
    }
    match hata {
        Some(e) => Err(e),
        None => Ok(sonuc),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn gecici(ad: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "kadran-maliyet-okuyucu-{ad}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn oku(
        yol: &std::path::Path,
        konum: &mut Konum,
        butce: TurButcesi,
    ) -> (Vec<String>, OkumaSonucu) {
        let dosya = File::open(yol).unwrap();
        let boy = dosya.metadata().unwrap().len();
        let mut satirlar = Vec::new();
        let mut tampon = Vec::new();
        let mut b = Butce::yeni(butce, Instant::now());
        let s = satirlari_oku(dosya, boy, konum, &mut tampon, &mut b, &mut |s| {
            satirlar.push(String::from_utf8_lossy(s).into_owned())
        })
        .unwrap();
        (satirlar, s)
    }

    #[test]
    fn yarim_satir_bekler_sonra_tamamlanir() {
        let d = gecici("yarim");
        let yol = d.join("a.jsonl");
        std::fs::write(&yol, b"{\"a\":1}\n{\"b\":").unwrap();
        let mut konum = Konum::default();
        let (s, r) = oku(&yol, &mut konum, TurButcesi::default());
        assert_eq!(s, vec!["{\"a\":1}"]);
        assert!(r.sona_ulasti);
        assert_eq!(konum.ofset, 8);
        // Yazan dosyayı açık tutarken okunabilir.
        let mut yazan = std::fs::OpenOptions::new().append(true).open(&yol).unwrap();
        yazan.write_all(b"2}\n").unwrap();
        let (s, _) = oku(&yol, &mut konum, TurButcesi::default());
        assert_eq!(s, vec!["{\"b\":2}"]);
        drop(yazan);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn butce_satir_sinirinda_durur_kayip_ve_tekrar_yok() {
        let d = gecici("butce");
        let yol = d.join("b.jsonl");
        let mut f = std::io::BufWriter::new(File::create(&yol).unwrap());
        for i in 0..50_000u32 {
            writeln!(f, "{{\"n\":{i},\"dolgu\":\"{}\"}}", "x".repeat(40)).unwrap();
        }
        f.flush().unwrap();
        drop(f);
        let mut konum = Konum::default();
        let mut hepsi = Vec::new();
        let mut tur = 0;
        loop {
            tur += 1;
            let (s, r) = oku(
                &yol,
                &mut konum,
                TurButcesi {
                    azami_bayt: 300 * 1024,
                    azami_sure: Duration::from_secs(60),
                },
            );
            hepsi.extend(s);
            if r.sona_ulasti {
                break;
            }
        }
        assert!(tur > 3);
        assert_eq!(hepsi.len(), 50_000);
        for (i, s) in hepsi.iter().enumerate() {
            assert!(s.starts_with(&format!("{{\"n\":{i},")));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tavani_asan_satir_atlanir_bellek_sabit() {
        let d = gecici("tavan");
        let yol = d.join("dev.jsonl");
        let mut f = File::create(&yol).unwrap();
        f.write_all(b"{\"once\":1}\n").unwrap();
        f.write_all(&vec![b'z'; SATIR_TAVANI + 10]).unwrap();
        f.write_all(b"\n{\"sonra\":2}\n").unwrap();
        drop(f);
        let mut konum = Konum::default();
        let genis = TurButcesi {
            azami_bayt: u64::MAX,
            azami_sure: Duration::from_secs(120),
        };
        let (s, r) = oku(&yol, &mut konum, genis);
        assert!(s.iter().all(|x| x.len() < 64), "dev satır işlendi");
        assert_eq!(s, vec!["{\"once\":1}", "{\"sonra\":2}"]);
        assert_eq!(r.atlanan_dev_satir, 1);
        assert!(!konum.atla);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn crlf_ve_bos_satirlar_sorun_cikarmaz() {
        let d = gecici("crlf");
        let yol = d.join("c.jsonl");
        std::fs::write(&yol, b"{\"a\":1}\r\n\r\n{\"b\":2}\r\n").unwrap();
        let mut konum = Konum::default();
        let (s, _) = oku(&yol, &mut konum, TurButcesi::default());
        assert_eq!(s.len(), 3);
        assert!(serde_json::from_str::<serde_json::Value>(&s[0]).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }
}
