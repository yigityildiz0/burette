//! Kilitlemeden artımlı JSONL okuma (tail). Windows'ta `std::fs::File::open` okuma/yazma/silme
//! paylaşımına açık açar; yazan süreç engellenmez. Yarım (satır sonu gelmemiş) satır tamponda bekler.
//!
//! Sınırlar [`KuyrukSinirlari`] ile parametrelidir: tek çağrıda okunacak bayt, ilk okumada yalnız
//! kuyruğun okunacağı boy ve yarım satır tamponunun tavanı. Dosya kimliği (Windows'ta birim seri
//! numarası + `nFileIndex`, Unix'te aygıt + inode) değişirse (aynı adla yeniden oluşturma, döndürme)
//! okuyucu baştan başlar.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Okuma sınırları (bayt).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KuyrukSinirlari {
    /// Tek çağrıda en çok okunacak bayt (kalan sonraki çağrıda okunur).
    pub tur_azami_bayt: u64,
    /// İlk okumada bu boydan büyük dosyanın yalnız [`Self::ilk_son_bolum`] kadar sonu okunur.
    pub ilk_tam_okuma_siniri: u64,
    /// Büyük dosyada ilk okumada sondan okunacak bölüm.
    pub ilk_son_bolum: u64,
    /// Büyük dosyada ilk satır (oturum başı) için okunacak en çok bayt; 0 ise ilk satır okunmaz.
    pub ilk_satir_azami: u64,
    /// Satır sonu gelmeden tamponda birikebilecek en çok bayt; aşan satır atlanır.
    pub yarim_satir_tavani: u64,
}

const MIB: u64 = 1024 * 1024;

impl Default for KuyrukSinirlari {
    /// Codex rollout okuyucusunun öteden beri kullandığı sınırlar.
    fn default() -> Self {
        Self {
            tur_azami_bayt: 32 * MIB,
            ilk_tam_okuma_siniri: 256 * MIB,
            ilk_son_bolum: 32 * MIB,
            ilk_satir_azami: 4 * MIB,
            yarim_satir_tavani: 8 * MIB,
        }
    }
}

impl KuyrukSinirlari {
    /// Yalnız kuyruğa bakan okuyucu: ilk görüşte en çok `son_bolum` okunur, ilk satır okunmaz.
    pub const fn yalniz_kuyruk(son_bolum: u64, tur_azami: u64) -> Self {
        Self {
            tur_azami_bayt: tur_azami,
            ilk_tam_okuma_siniri: son_bolum,
            ilk_son_bolum: son_bolum,
            ilk_satir_azami: 0,
            yarim_satir_tavani: 8 * MIB,
        }
    }
}

/// Bir okuma turunun sonucu.
#[derive(Debug, Default)]
pub struct KuyrukOkuma {
    pub satirlar: Vec<String>,
    /// Dosya küçüldü ya da değiştirildi; çağıran durumu sıfırlamalı.
    pub sifirlandi: bool,
}

/// Tek dosya için artımlı okuyucu.
#[derive(Debug)]
pub struct JsonlKuyruk {
    yol: PathBuf,
    sinirlar: KuyrukSinirlari,
    ofset: u64,
    artik: Vec<u8>,
    /// Sonraki satır sonuna kadar gelen baytlar atılır (ortadan başlama ya da tavanı aşan satır).
    atla: bool,
    /// Son okumada görülen dosya boyu.
    son_boy: u64,
    /// Dosya kimliği (aynı adla yeni dosya ayırt edilir).
    kimlik: Option<u128>,
    /// Tavanı aştığı için atlanan satır sayısı (tanı için).
    atlanan_satir: u64,
}

impl JsonlKuyruk {
    pub fn yeni(yol: impl Into<PathBuf>) -> Self {
        Self::sinirli(yol, KuyrukSinirlari::default())
    }

    pub fn sinirli(yol: impl Into<PathBuf>, sinirlar: KuyrukSinirlari) -> Self {
        Self {
            yol: yol.into(),
            sinirlar,
            ofset: 0,
            artik: Vec::new(),
            atla: false,
            son_boy: 0,
            kimlik: None,
            atlanan_satir: 0,
        }
    }

    /// Son okumada tur sınırı yüzünden okunmamış bayt kaldı mı.
    pub fn bekleyen_var(&self) -> bool {
        self.ofset < self.son_boy
    }

    /// Okunmayı bekleyen bayt (son görülen boya göre).
    pub fn bekleyen_bayt(&self) -> u64 {
        self.son_boy.saturating_sub(self.ofset)
    }

    /// Son okumada (açık tutamaç üzerinden) görülen dosya boyu.
    pub fn son_boy(&self) -> u64 {
        self.son_boy
    }

    /// Dosya en az bir kez okundu mu.
    pub fn okundu_mu(&self) -> bool {
        self.ofset > 0 || self.son_boy > 0
    }

    pub fn yol(&self) -> &Path {
        &self.yol
    }

    /// Tavanı aştığı için atlanan satır sayısı.
    pub fn atlanan_satir(&self) -> u64 {
        self.atlanan_satir
    }

    /// Yarım satır tamponunun şu anki boyu (test ve bellek denetimi için).
    pub fn tampon_boyu(&self) -> usize {
        self.artik.len()
    }

    fn sifirla(&mut self) {
        self.ofset = 0;
        self.artik = Vec::new();
        self.atla = false;
    }

    /// Yeni tamamlanmış satırları döndürür.
    pub fn oku(&mut self) -> io::Result<KuyrukOkuma> {
        let mut sonuc = KuyrukOkuma::default();
        self.oku_isle(|satir| match satir {
            Some(satir) => sonuc.satirlar.push(satir.to_string()),
            None => sonuc.sifirlandi = true,
        })?;
        Ok(sonuc)
    }

    /// Her satırı kopyalamadan hemen işler; `None` dosyanın sıfırlandığını bildirir.
    /// Bellekte tüm tur yerine yalnız tek satır ve 64 KiB G/Ç tamponu tutulur.
    pub fn oku_isle(&mut self, isle: impl FnMut(Option<&str>)) -> io::Result<()> {
        let mut butce = u64::MAX;
        self.oku_isle_butceli(&mut butce, isle)
    }

    /// [`Self::oku_isle`] gibi; en çok `butce` bayt okur ve okunanı bütçeden düşer (tur başına
    /// toplam bayt sınırı için). Bütçe sıfırsa dosya açılmaz.
    pub fn oku_isle_butceli(
        &mut self,
        butce: &mut u64,
        mut isle: impl FnMut(Option<&str>),
    ) -> io::Result<()> {
        if *butce == 0 {
            return Ok(());
        }
        let mut dosya = File::open(&self.yol)?;
        let kimlik = dosya_kimligi(&dosya);
        if let (Some(eski), Some(yeni)) = (self.kimlik, kimlik)
            && eski != yeni
        {
            self.sifirla();
            isle(None);
        }
        if kimlik.is_some() {
            self.kimlik = kimlik;
        }
        let boy = dosya.metadata()?.len();
        self.son_boy = boy;

        if boy < self.ofset {
            self.sifirla();
            isle(None);
        }
        if boy == self.ofset {
            return Ok(());
        }

        let s = self.sinirlar;
        if self.ofset == 0 && boy > s.ilk_tam_okuma_siniri {
            // İlk satır (oturum başı, isteğe bağlı) + son bölüm.
            if s.ilk_satir_azami > 0 {
                let mut bas = Vec::new();
                let okunan = BufReader::with_capacity(
                    64 * 1024,
                    (&mut dosya).take(s.ilk_satir_azami.min(*butce)),
                )
                .read_until(b'\n', &mut bas)?;
                *butce = butce.saturating_sub(okunan as u64);
                if let Some(son) = bas.iter().position(|b| *b == b'\n') {
                    let satir = satir_metni(&bas[..son]);
                    if !satir.trim().is_empty() {
                        isle(Some(&satir));
                    }
                }
            }
            self.ofset = boy - s.ilk_son_bolum.min(boy);
            // Başlangıç bir satır başına denk geliyorsa o satır atılmaz.
            self.atla = !onceki_bayt_satir_sonu(&mut dosya, self.ofset)?;
        }

        dosya.seek(SeekFrom::Start(self.ofset))?;
        let okunacak = (boy - self.ofset).min(s.tur_azami_bayt).min(*butce);
        let mut okuyucu = BufReader::with_capacity(64 * 1024, dosya.take(okunacak));
        let mut tuketilen: u64 = 0;
        loop {
            let tampon = okuyucu.fill_buf()?;
            if tampon.is_empty() {
                break;
            }
            let n = tampon.len();
            match tampon.iter().position(|b| *b == b'\n') {
                Some(i) => {
                    if self.atla {
                        self.atla = false;
                    } else {
                        self.artik.extend_from_slice(&tampon[..i]);
                        let satir = satir_metni(&self.artik);
                        if !satir.trim().is_empty() {
                            isle(Some(&satir));
                        }
                    }
                    self.artik.clear();
                    // Tek büyük satır yüzünden her izlenen dosya MiB'larca kapasite tutmasın.
                    if self.artik.capacity() > 64 * 1024 {
                        self.artik = Vec::new();
                    }
                    okuyucu.consume(i + 1);
                    tuketilen += i as u64 + 1;
                }
                None => {
                    if !self.atla {
                        if (self.artik.len() + n) as u64 > s.yarim_satir_tavani {
                            // Tavanı aşan satır: satır sonuna kadar atlanır, tampon bırakılır.
                            self.artik = Vec::new();
                            self.atla = true;
                            self.atlanan_satir += 1;
                        } else {
                            self.artik.extend_from_slice(tampon);
                        }
                    }
                    okuyucu.consume(n);
                    tuketilen += n as u64;
                }
            }
        }
        self.ofset += tuketilen;
        *butce = butce.saturating_sub(tuketilen);
        Ok(())
    }
}

/// `ofset`ten önceki bayt satır sonu mu (ofset 0 ise doğru).
fn onceki_bayt_satir_sonu(dosya: &mut File, ofset: u64) -> io::Result<bool> {
    if ofset == 0 {
        return Ok(true);
    }
    dosya.seek(SeekFrom::Start(ofset - 1))?;
    let mut b = [0u8; 1];
    let n = dosya.read(&mut b)?;
    Ok(n == 1 && b[0] == b'\n')
}

fn satir_metni(bayt: &[u8]) -> std::borrow::Cow<'_, str> {
    let b = bayt.strip_suffix(b"\r").unwrap_or(bayt);
    String::from_utf8_lossy(b)
}

/// Açık dosyanın kimliği: Windows'ta birim seri numarası + `nFileIndexHigh/Low`
/// (`GetFileInformationByHandle`), Unix'te aygıt + inode. Alınamazsa `None`.
pub fn dosya_kimligi(dosya: &File) -> Option<u128> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let mut bilgi = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: Tutamaç `dosya` yaşadığı sürece geçerlidir; yalnız bilgi okunur.
        unsafe { GetFileInformationByHandle(HANDLE(dosya.as_raw_handle()), &mut bilgi) }.ok()?;
        Some(
            (u128::from(bilgi.dwVolumeSerialNumber) << 64)
                | (u128::from(bilgi.nFileIndexHigh) << 32)
                | u128::from(bilgi.nFileIndexLow),
        )
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = dosya.metadata().ok()?;
        Some((u128::from(m.dev()) << 64) | u128::from(m.ino()))
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = dosya;
        None
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn gecici(ad: &str) -> PathBuf {
        let kok = std::env::temp_dir().join(format!("kadran-ajan-{ad}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kok);
        std::fs::create_dir_all(&kok).unwrap();
        kok
    }

    #[test]
    fn buyuk_jsonl_turlar_arasinda_satir_kaybetmez_kapasite_tutmaz() {
        let kok = gecici("akis");
        let yol = kok.join("akis.jsonl");
        let satir = "x".repeat(8190) + "\n";
        let adet = 4200;
        let mut dosya = std::io::BufWriter::new(File::create(&yol).unwrap());
        for _ in 0..adet {
            dosya.write_all(satir.as_bytes()).unwrap();
        }
        dosya.flush().unwrap();
        drop(dosya);
        let mut kuyruk = JsonlKuyruk::yeni(&yol);
        let mut sayi = 0;
        loop {
            kuyruk
                .oku_isle(|s| {
                    let s = s.expect("dosya sıfırlanmadı");
                    assert_eq!(s.len(), 8190);
                    sayi += 1;
                })
                .unwrap();
            if !kuyruk.bekleyen_var() {
                break;
            }
        }
        assert_eq!(sayi, adet);
        assert!(kuyruk.artik.is_empty());
        assert!(kuyruk.artik.capacity() <= 64 * 1024);
        std::fs::remove_dir_all(kok).unwrap();
    }

    #[test]
    fn yarim_satir_bekler_kesilen_dosya_sifirlanir() {
        let kok = gecici("kuyruk");
        let yol = kok.join("a.jsonl");
        std::fs::write(&yol, b"{\"a\":1}\n{\"b\":").unwrap();
        let mut k = JsonlKuyruk::yeni(&yol);
        let o = k.oku().unwrap();
        assert_eq!(o.satirlar, vec!["{\"a\":1}".to_string()]);

        // Yazan süreç dosyayı açık tutarken de okunabilir (paylaşım).
        let mut yazan = std::fs::OpenOptions::new().append(true).open(&yol).unwrap();
        yazan.write_all(b"2}\r\n").unwrap();
        let o = k.oku().unwrap();
        assert_eq!(o.satirlar, vec!["{\"b\":2}".to_string()]);
        assert!(k.oku().unwrap().satirlar.is_empty());
        drop(yazan);

        std::fs::write(&yol, b"{\"c\":3}\n").unwrap();
        let o = k.oku().unwrap();
        assert!(o.sifirlandi);
        assert_eq!(o.satirlar, vec!["{\"c\":3}".to_string()]);
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn ilk_okumada_yalniz_kuyruk_okunur_ilk_yarim_satir_atilir() {
        let kok = gecici("yalniz-kuyruk");
        let yol = kok.join("buyuk.jsonl");
        let mut d = std::io::BufWriter::new(File::create(&yol).unwrap());
        for i in 0..20_000u32 {
            writeln!(d, "{{\"i\":{i},\"dolgu\":\"{}\"}}", "y".repeat(100)).unwrap();
        }
        d.flush().unwrap();
        drop(d);
        let boy = std::fs::metadata(&yol).unwrap().len();
        assert!(boy > 2 * MIB);
        let mut k = JsonlKuyruk::sinirli(&yol, KuyrukSinirlari::yalniz_kuyruk(64 * 1024, MIB));
        let mut satirlar = Vec::new();
        let mut butce = u64::MAX;
        k.oku_isle_butceli(&mut butce, |s| satirlar.push(s.unwrap().to_string()))
            .unwrap();
        // Yalnız son 64 KiB okundu; her satır tam ve son satır dosyanın sonuncusu.
        assert_eq!(u64::MAX - butce, 64 * 1024);
        assert!(satirlar.len() < 600 && satirlar.len() > 100);
        for s in &satirlar {
            serde_json::from_str::<serde_json::Value>(s).expect("tam satır");
        }
        assert!(satirlar.last().unwrap().starts_with("{\"i\":19999,"));
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn tavani_asan_satir_atlanir_sonraki_satirlar_okunur_bellek_sinirli() {
        let kok = gecici("tavan");
        let yol = kok.join("dev.jsonl");
        let sinir = KuyrukSinirlari {
            yarim_satir_tavani: 256 * 1024,
            tur_azami_bayt: 128 * 1024,
            ..KuyrukSinirlari::default()
        };
        let mut d = File::create(&yol).unwrap();
        d.write_all(b"{\"once\":1}\n").unwrap();
        d.write_all(&vec![b'z'; 1024 * 1024]).unwrap();
        d.write_all(b"\n{\"sonra\":2}\n").unwrap();
        drop(d);
        let mut k = JsonlKuyruk::sinirli(&yol, sinir);
        let mut satirlar = Vec::new();
        let mut azami_tampon = 0;
        loop {
            k.oku_isle(|s| satirlar.push(s.unwrap().to_string()))
                .unwrap();
            azami_tampon = azami_tampon.max(k.tampon_boyu());
            if !k.bekleyen_var() {
                break;
            }
        }
        assert_eq!(satirlar, vec!["{\"once\":1}", "{\"sonra\":2}"]);
        assert_eq!(k.atlanan_satir(), 1);
        assert!(
            azami_tampon as u64 <= 256 * 1024,
            "tampon tavanı aştı: {azami_tampon}"
        );
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn butce_tukenince_kalan_sonraki_turda_okunur() {
        let kok = gecici("butce");
        let yol = kok.join("b.jsonl");
        let mut d = File::create(&yol).unwrap();
        for i in 0..100 {
            writeln!(d, "{{\"n\":{i}}}").unwrap();
        }
        drop(d);
        let mut k = JsonlKuyruk::yeni(&yol);
        let mut sayi = 0;
        let mut butce = 100;
        k.oku_isle_butceli(&mut butce, |_| sayi += 1).unwrap();
        assert_eq!(butce, 0);
        assert!(k.bekleyen_var() && sayi < 100);
        // Bütçe sıfırken dosya açılmaz, ilerleme yok.
        k.oku_isle_butceli(&mut butce, |_| sayi += 1).unwrap();
        let mut butce = u64::MAX;
        k.oku_isle_butceli(&mut butce, |_| sayi += 1).unwrap();
        assert_eq!(sayi, 100);
        assert!(!k.bekleyen_var());
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn ayni_adla_yeniden_olusturulan_dosya_sifirlanir() {
        let kok = gecici("kimlik");
        let yol = kok.join("k.jsonl");
        std::fs::write(&yol, b"{\"a\":1}\n{\"a\":2}\n").unwrap();
        let mut k = JsonlKuyruk::yeni(&yol);
        assert_eq!(k.oku().unwrap().satirlar.len(), 2);
        // Aynı boyda ama farklı dosya (sil + yeniden oluştur + büyüt).
        std::fs::remove_file(&yol).unwrap();
        std::fs::write(&yol, b"{\"b\":1}\n{\"b\":2}\n{\"b\":3}\n").unwrap();
        let o = k.oku().unwrap();
        if dosya_kimligi(&File::open(&yol).unwrap()).is_some() {
            assert!(o.sifirlandi, "dosya kimliği değişti, baştan okunmalı");
            assert_eq!(o.satirlar.len(), 3);
        }
        let _ = std::fs::remove_dir_all(&kok);
    }
}
