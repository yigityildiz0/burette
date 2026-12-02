//! Ajan tarayıcısını gerçek varsayılan dizinlere karşı salt okuma çalıştırır ve yalnız sayıları
//! yazar (kimlik, ad, rol, yol, başlık yok): platform başına ajan ve durum sayısı, görünen model
//! adları, soğuk (ilk görüş, bütçe turları dahil) ve sıcak tur süreleri, kaynak başına süre.
//!
//! ```text
//! cargo run --release -p kadran-ajan --example ajan_olc [-- --pencere-sa 24]
//! ```
//! `--pencere-sa`: izleme penceresi (saat; varsayılan servisle aynı 2). Hiçbir dosya yazmaz.
//! Sonda 3 sn bekler (dış ölçüm aracı tepe belleği okuyabilsin).

use std::collections::BTreeMap;
use std::time::Instant;

use kadran_ajan::{AjanAnlik, AjanOkuyucu, Yapilandirma, varsayilan_yapilandirma};
use kadran_model::UtcZaman;

/// Soğuk turlar (bütçe bitene dek) ve 20 sıcak tur; (anlık, soğuk ms, soğuk tur, sıcak medyan ms,
/// sıcak en çok ms).
fn olc(y: Yapilandirma) -> (AjanAnlik, f64, usize, f64, f64) {
    let mut okuyucu = AjanOkuyucu::yeni(y);
    let bas = Instant::now();
    let mut tur = 0;
    let mut anlik = loop {
        let a = okuyucu.tara(UtcZaman::simdi());
        tur += 1;
        if !okuyucu.claude_bekleyen_var() || tur >= 50 {
            break a;
        }
    };
    let soguk = bas.elapsed().as_secs_f64() * 1000.0;
    let mut sureler = Vec::new();
    for _ in 0..20 {
        let b = Instant::now();
        anlik = okuyucu.tara(UtcZaman::simdi());
        sureler.push(b.elapsed().as_secs_f64() * 1000.0);
    }
    sureler.sort_by(f64::total_cmp);
    let medyan = sureler[sureler.len() / 2];
    let azami = sureler.last().copied().unwrap_or(0.0);
    (anlik, soguk, tur, medyan, azami)
}

fn main() {
    let mut y = varsayilan_yapilandirma();
    let argumanlar: Vec<String> = std::env::args().collect();
    if let Some(i) = argumanlar.iter().position(|a| a == "--pencere-sa")
        && let Some(sa) = argumanlar.get(i + 1).and_then(|s| s.parse::<i64>().ok())
    {
        y.kurallar.pencere_sn = sa.clamp(1, 24 * 14) * 3600;
    }
    println!("pencere: {} sa", y.kurallar.pencere_sn / 3600);

    let (anlik, soguk, soguk_tur, medyan, azami) = olc(y.clone());

    println!("kaynaklar:");
    for (k, o) in &anlik.kaynaklar {
        println!("  {k}: {:?}, {} ajan", o.durum, o.ajan);
    }
    let mut durumlar: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut modeller: BTreeMap<String, usize> = BTreeMap::new();
    let mut alt = 0;
    let mut model_bilgili = 0;
    let mut oturumlu = 0;
    for a in &anlik.ajanlar {
        *durumlar
            .entry(format!(
                "{:?} {}",
                a.platform,
                if a.alt_ajan { "alt" } else { "ana" }
            ))
            .or_default()
            .entry(format!("{:?}", a.durum))
            .or_default() += 1;
        if let Some(b) = &a.model_bilgi {
            model_bilgili += 1;
            let efor = b
                .efor
                .as_deref()
                .map(|e| format!(" ({e})"))
                .unwrap_or_default();
            *modeller
                .entry(format!("{:?}: {}{efor}", a.platform, b.gorunen))
                .or_default() += 1;
        }
        alt += usize::from(a.alt_ajan);
        oturumlu += usize::from(a.oturum.is_some());
    }
    println!(
        "ajan: {} (alt ajan {alt}, model_bilgi {model_bilgili}, oturum {oturumlu})",
        anlik.ajanlar.len()
    );
    for (p, d) in &durumlar {
        println!("  {p}: {d:?}");
    }
    println!("görünen modeller:");
    for (m, n) in &modeller {
        println!("  {m}: {n}");
    }
    println!(
        "hepsi: soğuk {soguk:.1} ms ({soguk_tur} tur), sıcak tur medyan {medyan:.2} ms, en çok {azami:.2} ms"
    );

    // Kaynak başına (yalnız o kaynak açık).
    let tek = |f: &dyn Fn(&mut Yapilandirma)| {
        let mut t = Yapilandirma {
            kurallar: y.kurallar,
            ..Default::default()
        };
        f(&mut t);
        t
    };
    let kaynaklar: [(&str, Yapilandirma); 3] = [
        (
            "codex",
            tek(&|t| t.codex_oturum_koku = y.codex_oturum_koku.clone()),
        ),
        (
            "antigravity",
            tek(&|t| t.agy_ozet_db = y.agy_ozet_db.clone()),
        ),
        (
            "claude_dis",
            tek(&|t| t.claude_koku = y.claude_koku.clone()),
        ),
    ];
    for (ad, yk) in kaynaklar {
        let (a, soguk, tur, medyan, azami) = olc(yk);
        println!(
            "  {ad}: {} ajan, soğuk {soguk:.1} ms ({tur} tur), sıcak medyan {medyan:.2} ms, en çok {azami:.2} ms",
            a.ajanlar.len()
        );
    }

    // Yayın süzgecinden önce (bitmiş olanlar dahil) okunan kayıtların model adları: gerçek
    // veride ayrıştırıcının doğruluğunu görmek için.
    println!("süzgeç öncesi kayıtlar (pencere içinde okunan, bitmişler dahil):");
    let k = y.kurallar;
    let mut ham: Vec<(String, Vec<kadran_ajan::AjanKaydi>)> = Vec::new();
    if let Some(c) = &y.codex_oturum_koku {
        let s = kadran_ajan::CodexOkuyucu::yeni(c).tara(UtcZaman::simdi(), &k);
        ham.push(("codex".into(), s.kayitlar));
    }
    if !y.agy_ozet_db.is_empty() {
        let s = kadran_ajan::AntigravityOkuyucu::yeni(y.agy_ozet_db.clone())
            .tara(UtcZaman::simdi(), &k);
        ham.push(("antigravity".into(), s.kayitlar));
    }
    for (ad, kayitlar) in ham {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        let mut alt = 0;
        for r in &kayitlar {
            alt += usize::from(r.alt_ajan || r.ebeveyn_yerel.is_some());
            let g = r
                .model
                .as_deref()
                .and_then(kadran_ajan::model_ayristir)
                .map(|b| {
                    let efor = r.efor.clone().or(b.efor).unwrap_or_default();
                    format!("{} [{efor}]", b.gorunen)
                })
                .unwrap_or_else(|| "(model yok)".into());
            *m.entry(g).or_default() += 1;
        }
        println!("  {ad}: {} kayıt (alt {alt})", kayitlar.len());
        for (g, n) in m {
            println!("    {g}: {n}");
        }
    }
    std::thread::sleep(std::time::Duration::from_secs(3));
}
