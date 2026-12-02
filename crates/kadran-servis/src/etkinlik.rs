//! Etkinlik güdümlü yoklama ve güç bilinçli çalışma (`kadran-mimari.md §2`).
//!
//! - [`DegisimIzleyici`]: dizin ağacı değişim bildirimi (`FindFirstChangeNotificationW`). Dosya
//!   açılmaz, içerik okunmaz; yalnız "bu ağaçta bir şey yazıldı mı" sorusu çekirdekte beklenir ve
//!   bloklamadan sorgulanır. Boştayken hiç CPU harcamaz.
//! - Süreç düzeyi tasarruf: EcoQoS (`ProcessPowerThrottling`), `BELOW_NORMAL` öncelik, seyrek
//!   çalışma kümesi kırpma; ağır tek seferlik işler için arka plan iş parçacığı kipi.
//! - Pil algısı (`GetSystemPowerStatus`): pildeyken yoklama aralıkları iki katına çıkar.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FindCloseChangeNotification, FindFirstChangeNotificationW,
    FindNextChangeNotification,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetCurrentThread,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetPriorityClass,
    SetProcessInformation, SetProcessWorkingSetSize, SetThreadPriority,
    THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};
use windows::core::HSTRING;

/// Açılamayan (henüz olmayan) dizin en çok bu aralıkla yeniden denenir.
const YENIDEN_ACMA_ARALIGI: Duration = Duration::from_secs(600);

/// Değişim bildirimi tutamacı (iş parçacıkları arasında taşınabilir çekirdek nesnesi).
struct Tutamac(HANDLE);

// SAFETY: Değişim bildirimi tutamacı bir çekirdek nesnesidir; herhangi bir iş parçacığından
// beklenebilir ve kapatılabilir. Tutamaç yalnız `&mut self` ile kullanılır.
unsafe impl Send for Tutamac {}
unsafe impl Sync for Tutamac {}

impl Drop for Tutamac {
    fn drop(&mut self) {
        // SAFETY: tutamaç `FindFirstChangeNotificationW`'den geldi ve yalnız burada kapatılır.
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}

fn tutamac_ac(yol: &Path) -> Option<Tutamac> {
    if !yol.is_dir() {
        return None;
    }
    let filtre = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_SIZE
        | FILE_NOTIFY_CHANGE_LAST_WRITE;
    let ad = HSTRING::from(yol.as_os_str());
    // SAFETY: geçerli, NUL sonlu yol; dönen tutamaç `Tutamac` tarafından kapatılır.
    unsafe { FindFirstChangeNotificationW(&ad, true, filtre) }
        .ok()
        .filter(|h| !h.is_invalid())
        .map(Tutamac)
}

struct Izlenen {
    yol: PathBuf,
    tutamac: Option<Tutamac>,
    son_acma_denemesi: Option<Instant>,
}

/// Bir dizin kümesinin (alt ağaçlarıyla) değişim izleyicisi.
pub struct DegisimIzleyici {
    dizinler: Vec<Izlenen>,
    son_degisim: Option<Instant>,
}

impl DegisimIzleyici {
    /// Var olmayan dizinler sessizce atlanır ve ara ara yeniden denenir.
    pub fn yeni(dizinler: impl IntoIterator<Item = PathBuf>) -> Self {
        let simdi = Instant::now();
        let dizinler = dizinler
            .into_iter()
            .map(|yol| Izlenen {
                tutamac: tutamac_ac(&yol),
                son_acma_denemesi: Some(simdi),
                yol,
            })
            .collect();
        Self {
            dizinler,
            son_degisim: None,
        }
    }

    /// Şu an açık (izlenen) dizin sayısı.
    pub fn izlenen_sayisi(&self) -> usize {
        self.dizinler.iter().filter(|d| d.tutamac.is_some()).count()
    }

    /// Bekleyen bildirimleri bloklamadan toplar. Son çağrıdan beri bir değişim olduysa `true`.
    /// Yeni açılan (önceden olmayan) dizin de değişim sayılır.
    pub fn yokla(&mut self) -> bool {
        let simdi = Instant::now();
        let mut degisti = false;
        for d in &mut self.dizinler {
            match &d.tutamac {
                Some(t) => {
                    // SAFETY: geçerli tutamaç; 0 ms bekleme yalnız durumu sorgular.
                    let sinyal =
                        unsafe { windows::Win32::System::Threading::WaitForSingleObject(t.0, 0) };
                    if sinyal == WAIT_OBJECT_0 {
                        degisti = true;
                        // SAFETY: aynı tutamaç yeniden kurulur; başarısızsa (dizin silindi) bırakılır.
                        if unsafe { FindNextChangeNotification(t.0) }.is_err() {
                            d.tutamac = None;
                            d.son_acma_denemesi = Some(simdi);
                        }
                    }
                }
                None => {
                    let zamani = d
                        .son_acma_denemesi
                        .is_none_or(|s| simdi.duration_since(s) >= YENIDEN_ACMA_ARALIGI);
                    if zamani {
                        d.son_acma_denemesi = Some(simdi);
                        d.tutamac = tutamac_ac(&d.yol);
                        degisti |= d.tutamac.is_some();
                    }
                }
            }
        }
        if degisti {
            self.son_degisim = Some(simdi);
        }
        degisti
    }

    /// Son görülen değişimden beri geçen süre (hiç görülmediyse `None`).
    pub fn son_degisimden_beri(&self) -> Option<Duration> {
        self.son_degisim.map(|s| s.elapsed())
    }

    /// Son `pencere` içinde değişim görüldü mü (önce [`yokla`](Self::yokla)r).
    pub fn etkin_mi(&mut self, pencere: Duration) -> bool {
        self.yokla();
        self.son_degisimden_beri().is_some_and(|d| d <= pencere)
    }
}

/// Bilgisayar pilden mi çalışıyor? Bilinmiyorsa `false`.
pub fn pilde_mi() -> bool {
    let mut durum = SYSTEM_POWER_STATUS::default();
    // SAFETY: yerel yapıya yazılır.
    unsafe { GetSystemPowerStatus(&mut durum) }.is_ok() && durum.ACLineStatus == 0
}

/// Servis sürecini enerji tasarrufu kipine alır: EcoQoS (Windows 11'de verimli çekirdek ve düşük
/// saat; Windows 10'da yok sayılır) ve `BELOW_NORMAL` öncelik (alt süreçler de devralır).
/// Başarısızlık sessizdir: servis normal kipte çalışmayı sürdürür.
pub fn sureci_tasarrufa_al() -> (bool, bool) {
    let durum = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    };
    // SAFETY: geçerli yapı ve boyutu; sözde tutamaç kapatılmaz.
    let ecoqos = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const durum).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .is_ok();
    // SAFETY: geçerli sözde tutamaç ve öncelik sınıfı.
    let oncelik =
        unsafe { SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS) }.is_ok();
    (ecoqos, oncelik)
}

/// Çalışma kümesini kırpar (sayfalar bekleme listesine; gerekirse ucuz yumuşak hatayla döner).
/// Yalnız seyrek, boşta çağrılır.
pub fn calisma_kumesini_kirp() {
    // SAFETY: (-1, -1) belgelenmiş "kırp" isteğidir; sözde tutamaç kapatılmaz.
    let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

/// Ağır tek seferlik iş (ilk maliyet dizinlemesi) için iş parçacığı arka plan kipi: düşük CPU,
/// G/Ç ve bellek önceliği. Bırakılınca (aynı iş parçacığında) normale döner; havuzlanan
/// `spawn_blocking` iş parçacığı kipte kalmaz.
pub struct ArkaPlanKipi {
    etkin: bool,
    /// `Send` değil: kip açıldığı iş parçacığında kapanmalı.
    _ayni_is_parcacigi: std::marker::PhantomData<*const ()>,
}

impl ArkaPlanKipi {
    pub fn baslat() -> Self {
        // SAFETY: yalnız çağıran iş parçacığının önceliğini değiştirir.
        let etkin =
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) }.is_ok();
        Self {
            etkin,
            _ayni_is_parcacigi: std::marker::PhantomData,
        }
    }
}

impl Drop for ArkaPlanKipi {
    fn drop(&mut self) {
        if self.etkin {
            // SAFETY: `baslat` ile aynı iş parçacığında (değer `Send` değil) geri alınır.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
        }
    }
}

/// Yerel saat farkı (UTC'ye göre, dakikaya yuvarlanmış). Okunamazsa `UTC`.
pub fn yerel_saat_farki() -> time::UtcOffset {
    use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
    // SAFETY: salt okuma.
    let (yerel, utc) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let dk = |s: &windows::Win32::Foundation::SYSTEMTIME| -> Option<i64> {
        let ay = time::Month::try_from(s.wMonth as u8).ok()?;
        let tarih = time::Date::from_calendar_date(i32::from(s.wYear), ay, s.wDay as u8).ok()?;
        Some(tarih.to_julian_day() as i64 * 1440 + i64::from(s.wHour) * 60 + i64::from(s.wMinute))
    };
    match (dk(&yerel), dk(&utc)) {
        (Some(y), Some(u)) => {
            let fark_sn = ((y - u).clamp(-18 * 60, 18 * 60) * 60) as i32;
            time::UtcOffset::from_whole_seconds(fark_sn).unwrap_or(time::UtcOffset::UTC)
        }
        _ => time::UtcOffset::UTC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degisim_izleyici_yazimi_gorur_ve_olmayan_dizini_atlar() {
        let kok = std::env::temp_dir().join(format!("kadran-degisim-{}", std::process::id()));
        let alt = kok.join("alt");
        std::fs::create_dir_all(&alt).unwrap();
        let mut iz = DegisimIzleyici::yeni([kok.clone(), kok.join("yok")]);
        assert_eq!(iz.izlenen_sayisi(), 1);
        assert!(!iz.yokla(), "başlangıçta değişim yok");
        std::fs::write(alt.join("oturum.jsonl"), b"{}\n").unwrap();
        // Bildirim eşzamansız gelir: kısa süre bekle.
        let mut goruldu = false;
        for _ in 0..50 {
            if iz.yokla() {
                goruldu = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(goruldu, "alt ağaçtaki yazım görülmeli");
        assert!(iz.etkin_mi(Duration::from_secs(300)));
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn yerel_saat_farki_makul_aralikta() {
        let f = yerel_saat_farki();
        assert!(f.whole_hours().abs() <= 14);
    }

    #[test]
    fn arka_plan_kipi_ac_kapa_paniklemez() {
        let k = ArkaPlanKipi::baslat();
        drop(k);
        let _ = pilde_mi();
    }
}
