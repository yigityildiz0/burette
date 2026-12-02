//! Konak süreci güç ve bellek davranışı: tepsi kipinde (etkileşimli pencere yokken) EcoQoS
//! (`ProcessPowerThrottling`) + `BELOW_NORMAL` öncelik ve boşta çalışma kümesi kırpma; pencere
//! açılınca normal kipe dönüş. WebView sıcak/soğuk kararı için kurulu RAM ölçümü de buradadır.
//!
//! WebView2 alt süreçleri (msedgewebview2) ayrı süreçtir; burada yalnız konak etkilenir. Soğuk
//! politikada (RAM < 8 GB) gizli WebView'ler zaten yok edilir.

use std::time::Duration;

use crate::durum::MasaustuDurum;

/// Görünürlük bit maskesi (`MasaustuDurum::arayuz_gorunur`).
pub const GORUNUR_ACILIR: u8 = 1;
pub const GORUNUR_PENCERE: u8 = 2;
pub const GORUNUR_SERIT: u8 = 4;
/// Kullanıcının etkileşimde olduğu yüzeyler (şerit pasif gösterimdir, tepsi kipini bozmaz).
pub const ETKILESIMLI: u8 = GORUNUR_ACILIR | GORUNUR_PENCERE;

/// Pencere etiketinin görünürlük biti.
pub fn gorunurluk_biti(etiket: &str) -> u8 {
    match etiket {
        "acilir" => GORUNUR_ACILIR,
        "pencere" => GORUNUR_PENCERE,
        "serit" => GORUNUR_SERIT,
        _ => 0,
    }
}

/// Tepsi kipine geçtikten sonra çalışma kümesi kırpmadan önce beklenen süre (geri açılışta
/// sayfa hatası fırtınası olmasın).
pub const KIRPMA_BEKLEMESI: Duration = Duration::from_secs(10);

/// Sıcak tutma eşiği: kurulu RAM bu değer ve üstündeyse gizli WebView'ler yok edilmez.
pub const SICAK_TUTMA_ESIGI_KB: u64 = 8 * 1024 * 1024;

/// Kurulu RAM'e göre sıcak tutma kararı (saf): bilinmiyorsa soğuk (güvenli taraf).
pub fn sicak_tutulmali_mi(kurulu_kb: Option<u64>) -> bool {
    kurulu_kb.is_some_and(|kb| kb >= SICAK_TUTMA_ESIGI_KB)
}

/// Kurulu fiziksel RAM (KB). Önce `GetPhysicallyInstalledSystemMemory` (takılı modüller; "8 GB"
/// makine tam 8 GB döner), olmazsa işletim sisteminin gördüğü toplam (biraz daha az) + %3 pay.
pub fn kurulu_ram_kb() -> Option<u64> {
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{
            GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
        };
        let mut kb = 0u64;
        // SAFETY: Çağrı yalnız verilen u64'e yazar.
        if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) }.is_ok() && kb > 0 {
            return Some(kb);
        }
        let mut durum = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `dwLength` doldurulmuş yapı yalnız okunur/yazılır.
        if unsafe { GlobalMemoryStatusEx(&mut durum) }.is_ok() && durum.ullTotalPhys > 0 {
            return Some(durum.ullTotalPhys / 1024 * 103 / 100);
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Tepsi kipini uygular (`true`: EcoQoS + BELOW_NORMAL) ya da kaldırır (normal öncelik, kısma yok).
pub fn tepsi_kipi_uygula(tepsi: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{
            BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, NORMAL_PRIORITY_CLASS,
            PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetPriorityClass,
            SetProcessInformation,
        };
        let durum = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if tepsi {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        // SAFETY: Sözde tutamaç (`GetCurrentProcess`) kapatılmaz; yapı boyutu doğru verilir.
        unsafe {
            let surec = GetCurrentProcess();
            if let Err(err) = SetProcessInformation(
                surec,
                ProcessPowerThrottling,
                (&raw const durum).cast(),
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            ) {
                tracing::debug!(%err, "EcoQoS ayarlanamadı (eski Windows olabilir)");
            }
            let oncelik = if tepsi {
                BELOW_NORMAL_PRIORITY_CLASS
            } else {
                NORMAL_PRIORITY_CLASS
            };
            if let Err(err) = SetPriorityClass(surec, oncelik) {
                tracing::debug!(%err, "Süreç önceliği ayarlanamadı");
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = tepsi;
    }
}

/// Konak sürecinin çalışma kümesini boşaltır (sayfalar gerekince geri yüklenir).
pub fn calisma_kumesini_kirp() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        // SAFETY: `usize::MAX` çifti belgelenmiş "çalışma kümesini boşalt" çağrısıdır.
        if let Err(err) =
            unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) }
        {
            tracing::debug!(%err, "Çalışma kümesi kırpılamadı");
        }
    }
}

/// Görünürlük sinyalini izler: etkileşimli pencere yokken tepsi kipi + 10 sn sonra kırpma,
/// pencere açılınca normal kip. Zamanlayıcı yalnız geçişte kurulur (boşta uyanma yok).
pub fn guc_izleyici_baslat(durum: MasaustuDurum) {
    tauri::async_runtime::spawn(async move {
        let mut rx = durum.arayuz_gorunur.subscribe();
        let mut son_kip: Option<bool> = None;
        loop {
            let tepsi = *rx.borrow_and_update() & ETKILESIMLI == 0;
            if son_kip != Some(tepsi) {
                tepsi_kipi_uygula(tepsi);
                son_kip = Some(tepsi);
                if tepsi {
                    tokio::select! {
                        _ = tokio::time::sleep(KIRPMA_BEKLEMESI) => calisma_kumesini_kirp(),
                        sonuc = rx.changed() => {
                            if sonuc.is_err() {
                                return;
                            }
                            continue;
                        }
                    }
                }
            }
            if rx.changed().await.is_err() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sicak_tutma_esigi_8_gb() {
        assert!(!sicak_tutulmali_mi(None));
        assert!(!sicak_tutulmali_mi(Some(4 * 1024 * 1024)));
        assert!(!sicak_tutulmali_mi(Some(8 * 1024 * 1024 - 1)));
        assert!(sicak_tutulmali_mi(Some(8 * 1024 * 1024)));
        assert!(sicak_tutulmali_mi(Some(32 * 1024 * 1024)));
        // Gerçek ölçüm çökmeden bir değer döndürür.
        assert!(kurulu_ram_kb().is_some_and(|kb| kb > 0));
    }

    #[test]
    fn gorunurluk_bitleri_ve_etkilesim() {
        assert_eq!(gorunurluk_biti("acilir") & ETKILESIMLI, GORUNUR_ACILIR);
        assert_eq!(gorunurluk_biti("pencere") & ETKILESIMLI, GORUNUR_PENCERE);
        assert_eq!(gorunurluk_biti("serit") & ETKILESIMLI, 0);
        assert_eq!(gorunurluk_biti("baska"), 0);
    }

    #[test]
    fn tepsi_kipi_ve_kirpma_cokmez() {
        tepsi_kipi_uygula(true);
        calisma_kumesini_kirp();
        tepsi_kipi_uygula(false);
    }
}
