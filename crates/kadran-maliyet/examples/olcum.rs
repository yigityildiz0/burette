//! Bu makinedeki gerçek günlüklerde salt okuma ölçüm: ilk dizinleme süresi, tepe bellek, artımlı
//! tur süresi ve bulunan toplam token. Yalnız sayı yazar (yol, model dışı metin ya da içerik yok).
//! Durum geçici klasörde tutulur ve sonunda silinir.
//!
//! `cargo run -p kadran-maliyet --release --example olcum [-- <azami_bayt_mib> <azami_sure_ms>]`

use std::time::{Duration, Instant};

use kadran_maliyet::{MaliyetAyari, MaliyetTarayici, TurButcesi};
use time::{OffsetDateTime, UtcOffset};

#[cfg(windows)]
fn tepe_bellek_mib() -> (f64, f64) {
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut s = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: Geçerli süreç sözde tutamacı ve doğru boyutlu yapı.
    let tamam = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut s, s.cb) }.as_bool();
    if !tamam {
        return (f64::NAN, f64::NAN);
    }
    let mib = |b: usize| b as f64 / (1024.0 * 1024.0);
    (mib(s.PeakWorkingSetSize), mib(s.PeakPagefileUsage))
}

#[cfg(not(windows))]
fn tepe_bellek_mib() -> (f64, f64) {
    (f64::NAN, f64::NAN)
}

fn main() {
    let mut arg = std::env::args().skip(1);
    let bayt_mib: u64 = arg.next().and_then(|a| a.parse().ok()).unwrap_or(64);
    let sure_ms: u64 = arg.next().and_then(|a| a.parse().ok()).unwrap_or(300);
    // `OLCUM_DURUM` verilirse durum o dosyada tutulur ve silinmez (çapraz kontrol için).
    let tut = std::env::var_os("OLCUM_DURUM").map(std::path::PathBuf::from);
    let durum = tut.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!(
            "kadran-maliyet-olcum-{}.sqlite",
            std::process::id()
        ))
    });
    let _ = std::fs::remove_file(&durum);
    let mut ayar = MaliyetAyari::varsayilan(Some(durum.clone()));
    ayar.butce = TurButcesi {
        azami_bayt: bayt_mib * 1024 * 1024,
        azami_sure: Duration::from_millis(sure_ms),
    };
    let mut t = MaliyetTarayici::yeni(ayar).expect("tarayıcı");

    let bas = Instant::now();
    let mut turlar = 0u32;
    let mut bayt = 0u64;
    let mut istek = 0u64;
    let mut tekrar = 0u64;
    let mut en_uzun_tur = 0u64;
    let mut hatali = 0usize;
    let mut yavas: Vec<(u64, u64, usize, bool)> = Vec::new();
    let mut dev = 0u64;
    let aday = loop {
        let r = t.tur(OffsetDateTime::now_utc()).expect("tur");
        turlar += 1;
        bayt += r.okunan_bayt;
        istek += r.yeni_istek;
        tekrar += r.tekrar_atlanan;
        en_uzun_tur = en_uzun_tur.max(r.sure_ms);
        yavas.push((r.sure_ms, r.okunan_bayt, r.islenen_dosya, r.tam_tarama));
        hatali += r.hatali_dosya;
        dev += r.atlanan_dev_satir;
        if r.bitti {
            break r.aday_dosya;
        }
    };
    let ilk = bas.elapsed();
    yavas.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (ms, bayt, dosya, tam) in yavas.iter().take(3) {
        println!(
            "yavaş tur: {ms} ms, {:.1} MiB, {dosya} dosya, tam tarama {tam}",
            *bayt as f64 / 1048576.0
        );
    }
    let (tepe_ws, tepe_ozel) = tepe_bellek_mib();
    println!(
        "butce: {bayt_mib} MiB / {sure_ms} ms\nilk dizinleme: {:.2} sn, {turlar} tur, en uzun tur {en_uzun_tur} ms",
        ilk.as_secs_f64()
    );
    println!(
        "okunan: {:.1} MiB, aday dosya {aday}, hatalı {hatali}, atlanan dev satır {dev}",
        bayt as f64 / 1048576.0
    );
    println!(
        "hız: {:.0} MiB/sn; sayılan istek {istek}, elenen tekrar {tekrar}",
        bayt as f64 / 1048576.0 / ilk.as_secs_f64().max(1e-9)
    );
    println!(
        "tepe bellek (ilk dizinleme sonrası): çalışma kümesi {tepe_ws:.1} MiB, özel {tepe_ozel:.1} MiB"
    );

    let mut artimli = Vec::new();
    for _ in 0..5 {
        let a = Instant::now();
        let r = t.tur(OffsetDateTime::now_utc()).expect("tur");
        artimli.push((
            a.elapsed().as_secs_f64() * 1000.0,
            r.islenen_dosya,
            r.tam_tarama,
        ));
    }
    for (ms, dosya, tam) in &artimli {
        println!("artımlı tur: {ms:.1} ms, işlenen dosya {dosya}, tam tarama {tam}");
    }
    let a = Instant::now();
    let ozet = t
        .ozet(
            OffsetDateTime::now_utc(),
            UtcOffset::from_hms(3, 0, 0).unwrap(),
        )
        .expect("özet");
    println!("özet süresi: {:.1} ms", a.elapsed().as_secs_f64() * 1000.0);
    for (ad, p) in &ozet.platformlar {
        let modeller: Vec<String> = p
            .model_paylari
            .iter()
            .take(4)
            .map(|m| format!("{} {:.0}%", m.gorunen, m.pay * 100.0))
            .collect();
        println!(
            "{ad}: kaynak {}, bugün ${:.2} / {} token, 30 gün ${:.2} / {} token ({} istek), son istek {:?} token, fiyatsız {} token, ilk {}; modeller: {}",
            p.kaynak_bulundu,
            p.bugun_usd,
            p.token_bugun,
            p.gun30_usd,
            p.token_30,
            p.istek_30,
            p.son_istek_token,
            p.fiyati_bilinmeyen_token,
            p.ilk_dizinleme_tamam,
            modeller.join(", ")
        );
    }
    if std::env::var_os("OLCUM_GUNLUK").is_some() {
        for (ad, p) in &ozet.platformlar {
            let g: Vec<String> = p.gunluk.iter().map(|g| g.token.to_string()).collect();
            println!("{ad} gunluk: {}", g.join(" "));
        }
    }
    if let Ok((kova, gorulen, dosya)) = t.durum_boyutu() {
        let boy = std::fs::metadata(&durum).map(|m| m.len()).unwrap_or(0);
        println!(
            "durum: {kova} kova, {gorulen} tekrar anahtarı, {dosya} dosya satırı, {:.1} MiB",
            boy as f64 / 1048576.0
        );
    }
    let (tepe_ws, tepe_ozel) = tepe_bellek_mib();
    println!("tepe bellek (son): çalışma kümesi {tepe_ws:.1} MiB, özel {tepe_ozel:.1} MiB");
    drop(t);
    if tut.is_some() {
        return;
    }
    for ek in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ek}", durum.display()));
    }
}
