//! Yalnız `127.0.0.1` servis API'si için en küçük HTTP/1.1 istemcisi.
//!
//! Masaüstü konağı yalnız aynı makinedeki servise düz HTTP ile bağlanır; TLS, HTTP/2, vekil
//! sunucu, yönlendirme ve bağlantı havuzu gerekmez. `reqwest` (rustls + h2 + hyper) yerine bu
//! modül kullanılarak ikili küçülür. Her istek `Connection: close` ile tek bağlantıda yapılır,
//! yanıt sonuna dek okunur (boyut sınırlı); `chunked` ve `Content-Length` gövdeleri çözülür.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Yanıt gövdesi üst sınırı (anlık ve geçmiş yanıtları bunun çok altındadır).
const AZAMI_YANIT_BAYT: u64 = 16 * 1024 * 1024;

/// Ayrıştırılmış HTTP yanıtı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YerelYanit {
    pub durum: u16,
    pub govde: Vec<u8>,
}

impl YerelYanit {
    pub fn basarili_mi(&self) -> bool {
        (200..300).contains(&self.durum)
    }
}

/// İstek tanımı (yol, sorgu dahil; `/v1/...`).
#[derive(Debug, Clone, Copy)]
pub struct YerelIstek<'a> {
    pub port: u16,
    pub yontem: &'a str,
    pub yol: &'a str,
    pub jeton: &'a str,
    /// `If-None-Match` başlığı (uzun yoklama).
    pub etag: Option<&'a str>,
    /// JSON gövde.
    pub govde: Option<&'a [u8]>,
    pub zaman_asimi: Duration,
}

/// Başlık değerine satır sonu / denetim karakteri sızmasın (başlık enjeksiyonu).
fn baslik_guvenli_mi(deger: &str) -> bool {
    deger
        .bytes()
        .all(|b| b == b'\t' || (b' '..=b'~').contains(&b))
}

/// İstek baytlarını üretir (saf; test edilir).
pub fn istek_baytlari(istek: &YerelIstek<'_>) -> Result<Vec<u8>, String> {
    let yontem_gecerli =
        !istek.yontem.is_empty() && istek.yontem.bytes().all(|b| b.is_ascii_uppercase());
    if !yontem_gecerli
        || !istek.yol.starts_with('/')
        || !baslik_guvenli_mi(istek.yol)
        || istek.yol.contains(' ')
        || !baslik_guvenli_mi(istek.jeton)
        || istek.etag.is_some_and(|e| !baslik_guvenli_mi(e))
    {
        return Err("gecersiz_yerel_istek".to_string());
    }
    let mut metin = format!(
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nAccept: application/json\r\nConnection: close\r\n",
        istek.yontem, istek.yol, istek.port, istek.jeton
    );
    if let Some(etag) = istek.etag {
        metin.push_str(&format!("If-None-Match: {etag}\r\n"));
    }
    let govde = istek.govde.unwrap_or_default();
    if istek.govde.is_some() {
        metin.push_str("Content-Type: application/json\r\n");
    }
    if istek.govde.is_some() || istek.yontem != "GET" {
        metin.push_str(&format!("Content-Length: {}\r\n", govde.len()));
    }
    metin.push_str("\r\n");
    let mut baytlar = metin.into_bytes();
    baytlar.extend_from_slice(govde);
    Ok(baytlar)
}

fn alt_dizi_bul(samanlik: &[u8], igne: &[u8]) -> Option<usize> {
    samanlik.windows(igne.len()).position(|p| p == igne)
}

/// `Transfer-Encoding: chunked` gövdesini çözer.
fn parcali_coz(mut veri: &[u8]) -> Result<Vec<u8>, String> {
    let mut cikti = Vec::new();
    loop {
        let satir_sonu = alt_dizi_bul(veri, b"\r\n").ok_or("chunked_bozuk")?;
        let boy_metni = std::str::from_utf8(&veri[..satir_sonu]).map_err(|_| "chunked_bozuk")?;
        let boy_metni = boy_metni.split(';').next().unwrap_or_default().trim();
        let boy = usize::from_str_radix(boy_metni, 16).map_err(|_| "chunked_bozuk")?;
        veri = &veri[satir_sonu + 2..];
        if boy == 0 {
            return Ok(cikti);
        }
        if veri.len() < boy + 2 {
            return Err("chunked_eksik".to_string());
        }
        cikti.extend_from_slice(&veri[..boy]);
        veri = &veri[boy + 2..];
    }
}

/// Ham yanıtı ayrıştırır (saf; test edilir).
pub fn yanit_ayristir(ham: &[u8]) -> Result<YerelYanit, String> {
    let baslik_sonu = alt_dizi_bul(ham, b"\r\n\r\n").ok_or("http_yanit_eksik")?;
    let baslik = std::str::from_utf8(&ham[..baslik_sonu]).map_err(|_| "http_baslik_bozuk")?;
    let mut satirlar = baslik.split("\r\n");
    let durum_satiri = satirlar.next().unwrap_or_default();
    let mut parcalar = durum_satiri.split_whitespace();
    if !parcalar.next().is_some_and(|s| s.starts_with("HTTP/1.")) {
        return Err("http_surum_beklenmedik".to_string());
    }
    let durum: u16 = parcalar
        .next()
        .and_then(|d| d.parse().ok())
        .ok_or("http_durum_bozuk")?;
    let mut parcali = false;
    let mut uzunluk: Option<usize> = None;
    for satir in satirlar {
        let Some((ad, deger)) = satir.split_once(':') else {
            continue;
        };
        let deger = deger.trim();
        if ad.eq_ignore_ascii_case("transfer-encoding") {
            parcali = deger.to_ascii_lowercase().contains("chunked");
        } else if ad.eq_ignore_ascii_case("content-length") {
            uzunluk = deger.parse().ok();
        }
    }
    let govde_ham = &ham[baslik_sonu + 4..];
    let govde = if parcali {
        parcali_coz(govde_ham)?
    } else if let Some(n) = uzunluk {
        if govde_ham.len() < n {
            return Err("http_govde_eksik".to_string());
        }
        govde_ham[..n].to_vec()
    } else {
        govde_ham.to_vec()
    };
    Ok(YerelYanit { durum, govde })
}

/// İsteği gönderir ve yanıtı döndürür. Bağlanamama, zaman aşımı ve bozuk yanıt `Err` olur
/// (çağıran Named Pipe yedeğine düşer).
pub async fn gonder(istek: YerelIstek<'_>) -> Result<YerelYanit, String> {
    let baytlar = istek_baytlari(&istek)?;
    let is = async {
        let mut akim = TcpStream::connect(("127.0.0.1", istek.port))
            .await
            .map_err(|e| format!("yerel_baglanti: {e}"))?;
        let _ = akim.set_nodelay(true);
        akim.write_all(&baytlar)
            .await
            .map_err(|e| format!("yerel_yazma: {e}"))?;
        let mut ham = Vec::with_capacity(8 * 1024);
        (&mut akim)
            .take(AZAMI_YANIT_BAYT)
            .read_to_end(&mut ham)
            .await
            .map_err(|e| format!("yerel_okuma: {e}"))?;
        yanit_ayristir(&ham)
    };
    tokio::time::timeout(istek.zaman_asimi, is)
        .await
        .map_err(|_| format!("yerel_zaman_asimi ({} ms)", istek.zaman_asimi.as_millis()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ornek<'a>() -> YerelIstek<'a> {
        YerelIstek {
            port: 4321,
            yontem: "GET",
            yol: "/v1/anlik?bekle=3&sure=20",
            jeton: "abc",
            etag: Some("\"3\""),
            govde: None,
            zaman_asimi: Duration::from_secs(1),
        }
    }

    #[test]
    fn istek_basliklari_dogru_ve_enjeksiyona_kapali() {
        let metin = String::from_utf8(istek_baytlari(&ornek()).unwrap()).unwrap();
        assert!(metin.starts_with("GET /v1/anlik?bekle=3&sure=20 HTTP/1.1\r\n"));
        assert!(metin.contains("Authorization: Bearer abc\r\n"));
        assert!(metin.contains("If-None-Match: \"3\"\r\n"));
        assert!(metin.contains("Connection: close\r\n"));
        assert!(!metin.contains("Content-Length"));
        assert!(metin.ends_with("\r\n\r\n"));

        let post = YerelIstek {
            yontem: "POST",
            etag: None,
            govde: Some(br#"{"a":1}"#),
            ..ornek()
        };
        let metin = String::from_utf8(istek_baytlari(&post).unwrap()).unwrap();
        assert!(metin.contains("Content-Length: 7\r\n") && metin.ends_with("\r\n\r\n{\"a\":1}"));
        let bos_post = YerelIstek {
            yontem: "POST",
            etag: None,
            ..ornek()
        };
        assert!(
            String::from_utf8(istek_baytlari(&bos_post).unwrap())
                .unwrap()
                .contains("Content-Length: 0\r\n")
        );

        for kotu in [
            YerelIstek {
                jeton: "a\r\nX: y",
                ..ornek()
            },
            YerelIstek {
                yol: "/v1/a b",
                ..ornek()
            },
            YerelIstek {
                yol: "v1",
                ..ornek()
            },
            YerelIstek {
                yontem: "get",
                ..ornek()
            },
        ] {
            assert!(istek_baytlari(&kotu).is_err(), "{kotu:?}");
        }
    }

    #[test]
    fn yanit_uzunluklu_parcali_ve_govdesiz_cozulur() {
        let y = yanit_ayristir(b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello").unwrap();
        assert_eq!((y.durum, y.govde.as_slice()), (200, &b"hello"[..]));
        assert!(y.basarili_mi());

        let y = yanit_ayristir(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n5;x=1\r\npedia\r\n0\r\n\r\n",
        )
        .unwrap();
        assert_eq!(y.govde, b"Wikipedia");

        let y = yanit_ayristir(b"HTTP/1.1 304 Not Modified\r\netag: \"3\"\r\n\r\n").unwrap();
        assert_eq!(y.durum, 304);
        assert!(y.govde.is_empty() && !y.basarili_mi());

        assert!(yanit_ayristir(b"HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\nkisa").is_err());
        assert!(yanit_ayristir(b"SSH-2.0\r\n\r\n").is_err());
        assert!(yanit_ayristir(b"HTTP/1.1 200").is_err());
    }

    #[tokio::test]
    async fn kapali_porta_baglanamama_hata_doner() {
        // Rastgele boş bir port: dinleyici açıp kapatarak bulunur.
        let dinleyici = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = dinleyici.local_addr().unwrap().port();
        drop(dinleyici);
        let sonuc = gonder(YerelIstek { port, ..ornek() }).await;
        assert!(sonuc.is_err());
    }
}
