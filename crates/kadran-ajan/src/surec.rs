//! Süreç canlılığı: PID + oluşturma zamanı eşleşmesi. PID yeniden kullanılabildiği için yalnız
//! PID'nin var olması yetmez; Claude Code `sessions\<pid>.json` içindeki `procStart` (Windows
//! FILETIME, 1601'den beri 100 ns, ondalık metin) sürecin gerçek oluşturma zamanıyla karşılaştırılır.

/// Oluşturma zamanı farkı bu kadar 100 ns'yi (1 ms) aşmazsa aynı süreç sayılır.
const ZAMAN_TOLERANSI: u64 = 10_000;

/// `Some(true)`: süreç yaşıyor ve (verildiyse) oluşturma zamanı tutuyor. `Some(false)`: süreç yok,
/// bitmiş ya da PID başka bir sürece geçmiş. `None`: bu platformda ya da izin yüzünden bilinemedi.
pub fn surec_canli(pid: u32, olusturma: Option<u64>) -> Option<bool> {
    if pid == 0 {
        return Some(false);
    }
    canli_platform(pid, olusturma)
}

#[cfg(windows)]
fn canli_platform(pid: u32, olusturma: Option<u64>) -> Option<bool> {
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME,
    };
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const STILL_ACTIVE: u32 = 259;

    // SAFETY: Yalnız verilen PID'nin çıkış kodu ve zamanları sorgulanır; tutamaç hemen kapatılır.
    unsafe {
        let tutamac = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(t) => t,
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Some(false),
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => return None,
            // Geçici ya da bilinmeyen hata canlılık hakkında bilgi vermez (oturum "bitti" sayılmasın).
            Err(_) => return None,
        };
        let mut kod: u32 = 0;
        let cikis_ok = GetExitCodeProcess(tutamac, &mut kod).is_ok();
        let mut olus = FILETIME::default();
        let mut bitis = FILETIME::default();
        let mut cekirdek = FILETIME::default();
        let mut kullanici = FILETIME::default();
        let zaman_ok = GetProcessTimes(
            tutamac,
            &mut olus,
            &mut bitis,
            &mut cekirdek,
            &mut kullanici,
        )
        .is_ok();
        let _ = CloseHandle(tutamac);
        if !cikis_ok {
            return None;
        }
        if kod != STILL_ACTIVE {
            return Some(false);
        }
        match olusturma {
            None => Some(true),
            Some(beklenen) if zaman_ok => {
                let gercek = (u64::from(olus.dwHighDateTime) << 32) | u64::from(olus.dwLowDateTime);
                Some(gercek.abs_diff(beklenen) <= ZAMAN_TOLERANSI)
            }
            Some(_) => None,
        }
    }
}

#[cfg(not(windows))]
fn canli_platform(_pid: u32, _olusturma: Option<u64>) -> Option<bool> {
    None
}

/// Geçerli sürecin oluşturma zamanı (FILETIME, 100 ns); Windows dışında `None`. Claude Code'un
/// `procStart` alanıyla aynı birimdir (testlerde sahte oturum kaydı üretmek için de kullanılır).
pub fn kendi_olusturma_zamani() -> Option<u64> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let mut olus = FILETIME::default();
        let mut d = FILETIME::default();
        let mut c = FILETIME::default();
        let mut k = FILETIME::default();
        // SAFETY: Sözde tutamaç kapatılmaz; yalnız zaman okunur.
        unsafe { GetProcessTimes(GetCurrentProcess(), &mut olus, &mut d, &mut c, &mut k) }.ok()?;
        Some((u64::from(olus.dwHighDateTime) << 32) | u64::from(olus.dwLowDateTime))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn kendi_sureci_canli_yanlis_zaman_ve_olmayan_pid_degil() {
        let pid = std::process::id();
        let olus = kendi_olusturma_zamani().unwrap();
        assert_eq!(surec_canli(pid, Some(olus)), Some(true));
        assert_eq!(surec_canli(pid, None), Some(true));
        // PID yeniden kullanımı: zaman tutmuyorsa canlı sayılmaz.
        assert_eq!(surec_canli(pid, Some(olus - 10_000_000)), Some(false));
        assert_eq!(surec_canli(0, None), Some(false));
        // Windows PID'leri 4'ün katıdır; tek sayı hiçbir sürece ait olamaz.
        assert_eq!(surec_canli(0x7fff_fff1, None), Some(false));
    }
}
