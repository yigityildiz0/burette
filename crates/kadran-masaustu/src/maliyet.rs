//! Maliyet özeti (`maliyet.json`, `kadran-maliyet` biçimi) okuma ve görünürken hafif yoklama.
//!
//! Dosyayı servisteki maliyet tarayıcısı yazar; masaüstü yalnız okur. İçerik tipine bağlanmamak
//! için `serde_json::Value` olarak aktarılır (biçimin tek kaynağı `kadran-maliyet`). Pencere
//! gizliyken hiçbir yoklama yapılmaz; görünürken 30 sn'de bir yalnız dosya meta verisine
//! (değişme zamanı + boyut) bakılır, değiştiyse okunur ve `maliyet_degisti` yayılır.

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use crate::durum::MasaustuDurum;

/// Görünürken meta veri yoklama aralığı.
pub const MALIYET_YOKLAMA: Duration = Duration::from_secs(30);
/// Bozuk/şişmiş dosyaya karşı okuma üst sınırı.
const AZAMI_MALIYET_BAYT: u64 = 4 * 1024 * 1024;

/// Dosya meta verisi parmak izi (değişme zamanı + boyut); dosya yoksa `None`.
pub fn parmak_izi(yol: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(yol).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// `maliyet.json` içeriği; dosya yoksa, çok büyükse ya da JSON değilse `Value::Null`.
pub fn maliyet_dosyasini_oku(yol: &Path) -> Value {
    match std::fs::metadata(yol) {
        Ok(m) if m.len() <= AZAMI_MALIYET_BAYT => {}
        _ => return Value::Null,
    }
    std::fs::read(yol)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .unwrap_or(Value::Null)
}

/// Ön yüz komutu: maliyet özetini döndürür (yoksa `null`; arayüz bölümü gizler).
#[tauri::command]
pub async fn maliyet_oku(durum: State<'_, MasaustuDurum>) -> Result<Value, String> {
    let yol = durum.istemci.yollar().maliyet_dosyasi();
    tauri::async_runtime::spawn_blocking(move || maliyet_dosyasini_oku(&yol))
        .await
        .map_err(|e| e.to_string())
}

/// Görünür pencere varken 30 sn'de bir `maliyet.json` parmak izine bakar; değiştiyse
/// `maliyet_degisti` olayını içerikle yayar. Gizliyken görünürlük sinyalini bekler (uyanma yok).
pub fn maliyet_izleyici_baslat(app: AppHandle, durum: MasaustuDurum) {
    tauri::async_runtime::spawn(async move {
        let yol = durum.istemci.yollar().maliyet_dosyasi();
        let mut gorunur = durum.arayuz_gorunur.subscribe();
        // İlk görünürlükte taban kaydedilir (arayüz açılışta kendisi `maliyet_oku` çağırır).
        let mut bilinen: Option<Option<(SystemTime, u64)>> = None;
        loop {
            if gorunur.wait_for(|m| *m != 0).await.is_err() {
                return;
            }
            let yol_k = yol.clone();
            let iz = tauri::async_runtime::spawn_blocking(move || parmak_izi(&yol_k))
                .await
                .ok()
                .flatten();
            match bilinen {
                None => bilinen = Some(iz),
                Some(eski) if eski != iz => {
                    bilinen = Some(iz);
                    let yol_k = yol.clone();
                    if let Ok(deger) =
                        tauri::async_runtime::spawn_blocking(move || maliyet_dosyasini_oku(&yol_k))
                            .await
                    {
                        let _ = app.emit("maliyet_degisti", deger);
                    }
                }
                Some(_) => {}
            }
            // Gizlenince hemen uyumaya döner; görünürken 30 sn sonra yeniden bakar.
            tokio::select! {
                _ = tokio::time::sleep(MALIYET_YOKLAMA) => {}
                sonuc = gorunur.wait_for(|m| *m == 0) => {
                    if sonuc.is_err() {
                        return;
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn olmayan_ya_da_bozuk_dosya_null_doner() {
        let kok = std::env::temp_dir().join(format!("kadran-maliyet-test-{}", std::process::id()));
        std::fs::create_dir_all(&kok).unwrap();
        let yol = kok.join("maliyet.json");
        assert_eq!(maliyet_dosyasini_oku(&yol), Value::Null);
        assert!(parmak_izi(&yol).is_none());

        std::fs::write(&yol, b"{bozuk").unwrap();
        assert_eq!(maliyet_dosyasini_oku(&yol), Value::Null);

        std::fs::write(&yol, br#"{"surum":1,"platformlar":{}}"#).unwrap();
        let deger = maliyet_dosyasini_oku(&yol);
        assert_eq!(deger["surum"], 1);
        let iz1 = parmak_izi(&yol).expect("parmak izi");

        std::fs::write(&yol, br#"{"surum":1,"platformlar":{"claude":{}}}"#).unwrap();
        let iz2 = parmak_izi(&yol).expect("parmak izi");
        assert_ne!(iz1, iz2, "boyut değişince parmak izi değişmeli");
        let _ = std::fs::remove_dir_all(&kok);
    }
}
