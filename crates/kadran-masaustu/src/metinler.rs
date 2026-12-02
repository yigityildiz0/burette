//! Rust tarafındaki kullanıcıya görünen metinler (tepsi menüsü ve tepsi ipucu) için tr/en sözlüğü.
//!
//! Arayüz 11 dil sunar; tepsi için yalnız Türkçe ve İngilizce bulunur. Türkçe dışındaki her dil
//! kodu (`de`, `ja`, `pt-BR` ...) İngilizceye düşer. Sözlük saftır (Tauri gerektirmez), test
//! edilebilir.

/// Tepsi metinlerinin dili.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TepsiDili {
    #[default]
    Tr,
    En,
}

impl TepsiDili {
    /// Ayarlardaki dil kodundan tepsi dilini seçer: `tr` Türkçe, diğer her şey İngilizce.
    pub fn koddan(kod: &str) -> Self {
        if kod == "tr" { Self::Tr } else { Self::En }
    }
}

/// Tepsi çubukları ve ipucunda gösterilecek yüzde yönü (`kalan` varsayılan).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DegerYonu {
    #[default]
    Kalan,
    Kullanilan,
}

impl DegerYonu {
    /// Ayarlardaki değer yönünden (`kalan` / `kullanilan`) enum seçer; bilinmeyen değerde `Kalan`.
    pub fn koddan(kod: &str) -> Self {
        if kod == "kullanilan" {
            Self::Kullanilan
        } else {
            Self::Kalan
        }
    }
}

/// Tepsi menüsü öğelerinin metinleri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuMetinleri {
    pub acilir: &'static str,
    pub pencere: &'static str,
    pub serit: &'static str,
    pub serit_gecirgen: &'static str,
    pub yenile: &'static str,
    pub servis_baslat: &'static str,
    pub otomatik_baslat: &'static str,
    pub cikis: &'static str,
}

pub fn menu_metinleri(dil: TepsiDili) -> MenuMetinleri {
    match dil {
        TepsiDili::Tr => MenuMetinleri {
            acilir: "Açılır Pencere",
            pencere: "Genişlet (Pencere)",
            serit: "Şerit Modu",
            serit_gecirgen: "Şerit Tıklama Geçirgen",
            yenile: "Yenile",
            servis_baslat: "Servisi Başlat",
            otomatik_baslat: "Otomatik Başlat",
            cikis: "Çıkış",
        },
        TepsiDili::En => MenuMetinleri {
            acilir: "Quick View",
            pencere: "Expand (Window)",
            serit: "Strip Mode",
            serit_gecirgen: "Strip Click-Through",
            yenile: "Refresh",
            servis_baslat: "Start Service",
            otomatik_baslat: "Start with Windows",
            cikis: "Exit",
        },
    }
}

pub fn ipucu_servis_calismiyor(dil: TepsiDili) -> &'static str {
    match dil {
        TepsiDili::Tr => "Kadran · Servis çalışmıyor",
        TepsiDili::En => "Kadran · Service not running",
    }
}

pub fn ipucu_veri_bekleniyor(dil: TepsiDili) -> &'static str {
    match dil {
        TepsiDili::Tr => "Kadran · Servis bağlı (veri bekleniyor)",
        TepsiDili::En => "Kadran · Service connected (waiting for data)",
    }
}

pub fn ipucu_veri_yok(dil: TepsiDili) -> &'static str {
    match dil {
        TepsiDili::Tr => "Kadran · veri yok",
        TepsiDili::En => "Kadran · no data",
    }
}

fn yuzde_metni(dil: TepsiDili, yuzde: u32, yon: DegerYonu) -> String {
    match (dil, yon) {
        (TepsiDili::Tr, DegerYonu::Kalan) => format!("%{yuzde} kalan"),
        (TepsiDili::Tr, DegerYonu::Kullanilan) => format!("%{yuzde} kullanıldı"),
        (TepsiDili::En, DegerYonu::Kalan) => format!("{yuzde}% left"),
        (TepsiDili::En, DegerYonu::Kullanilan) => format!("{yuzde}% used"),
    }
}

/// Claude 5 saatlik pencere özeti; `sifirlanma` yerel `HH:MM`.
pub fn ipucu_claude_5s(
    dil: TepsiDili,
    yuzde: u32,
    yon: DegerYonu,
    sifirlanma: Option<&str>,
    en_dar_mi: bool,
) -> String {
    let deger = yuzde_metni(dil, yuzde, yon);
    let mut metin = match dil {
        TepsiDili::Tr => format!("Claude 5s: {deger}"),
        TepsiDili::En => format!("Claude 5h: {deger}"),
    };
    if en_dar_mi {
        metin.push_str(match dil {
            TepsiDili::Tr => " (en dar)",
            TepsiDili::En => " (tightest)",
        });
    }
    if let Some(saat) = sifirlanma {
        match dil {
            TepsiDili::Tr => metin.push_str(&format!(" · {saat} sıfırlanır")),
            TepsiDili::En => metin.push_str(&format!(" · resets {saat}")),
        }
    }
    metin
}

/// En dar havuz özeti; `pencere` boşsa pencere adı yazılmaz.
pub fn ipucu_havuz(
    dil: TepsiDili,
    etiket: &str,
    pencere: &str,
    yuzde: u32,
    yon: DegerYonu,
) -> String {
    let ad = if pencere.is_empty() {
        etiket.to_string()
    } else {
        format!("{etiket} {pencere}")
    };
    let deger = yuzde_metni(dil, yuzde, yon);
    match dil {
        TepsiDili::Tr => format!("En dar: {ad}: {deger}"),
        TepsiDili::En => format!("Tightest: {ad}: {deger}"),
    }
}

/// Bağlayıcı pencere kodunun (`5dk`, `1s`, `5s`, `gun`, `hafta`, `ay`, `<N>dk`) kısa gösterimi;
/// bilinmeyen kod olduğu gibi.
pub fn pencere_kisa(dil: TepsiDili, kod: &str) -> String {
    let sabit = match (dil, kod) {
        (TepsiDili::Tr, "5s") => "5s",
        (TepsiDili::En, "5s") => "5h",
        (TepsiDili::Tr, "1s") => "1s",
        (TepsiDili::En, "1s") => "1h",
        (TepsiDili::Tr, "5dk") => "5dk",
        (TepsiDili::En, "5dk") => "5m",
        (TepsiDili::Tr, "hafta") => "hafta",
        (TepsiDili::En, "hafta") => "week",
        (TepsiDili::Tr, "gun") => "gün",
        (TepsiDili::En, "gun") => "day",
        (TepsiDili::Tr, "ay") => "ay",
        (TepsiDili::En, "ay") => "month",
        _ => "",
    };
    if !sabit.is_empty() {
        return sabit.to_string();
    }
    // Dinamik süre anahtarı (`480dk`): saat ya da dakika olarak.
    if let Some(dk) = kod.strip_suffix("dk").and_then(|n| n.parse::<u64>().ok()) {
        return match (dil, dk % 60 == 0) {
            (TepsiDili::Tr, true) => format!("{}s", dk / 60),
            (TepsiDili::En, true) => format!("{}h", dk / 60),
            (TepsiDili::Tr, false) => format!("{dk}dk"),
            (TepsiDili::En, false) => format!("{dk}m"),
        };
    }
    kod.to_string()
}

/// Tepsi menüsü bilgi satırı: servis kapalı.
pub fn menu_servis_calismiyor(dil: TepsiDili) -> &'static str {
    match dil {
        TepsiDili::Tr => "Servis çalışmıyor",
        TepsiDili::En => "Service not running",
    }
}

/// Tepsi menüsü bilgi satırı: servis bağlı, ilk veri bekleniyor.
pub fn menu_veri_bekleniyor(dil: TepsiDili) -> &'static str {
    match dil {
        TepsiDili::Tr => "Veri bekleniyor…",
        TepsiDili::En => "Waiting for data…",
    }
}

/// Tepsi menüsü bilgi satırı: gösterilecek kota yok.
pub fn menu_veri_yok(dil: TepsiDili) -> &'static str {
    match dil {
        TepsiDili::Tr => "Gösterilecek kota yok",
        TepsiDili::En => "No quota to show",
    }
}

/// Pencerenin menüde görünen uzun adı (`Haftalık`, `5 saatlik`; `Weekly`, `5-hour`). Anahtar
/// bilinmiyorsa süreden türetilir.
pub fn pencere_uzun(dil: TepsiDili, anahtar: &str, uzunluk_dk: u64) -> String {
    let dk = match anahtar {
        "5s" => 300,
        "1s" => 60,
        "5dk" => 5,
        "gun" => 1440,
        "hafta" => 10_080,
        "ay" => 43_200,
        _ => uzunluk_dk,
    };
    let sabit = match (dil, dk) {
        (TepsiDili::Tr, 10_080) => "Haftalık",
        (TepsiDili::En, 10_080) => "Weekly",
        (TepsiDili::Tr, 1440) => "Günlük",
        (TepsiDili::En, 1440) => "Daily",
        (TepsiDili::Tr, 60) => "Saatlik",
        (TepsiDili::En, 60) => "Hourly",
        (TepsiDili::Tr, 40_320..=44_640) => "Aylık",
        (TepsiDili::En, 40_320..=44_640) => "Monthly",
        _ => "",
    };
    if !sabit.is_empty() {
        return sabit.to_string();
    }
    match (dil, dk) {
        (_, 0) => String::new(),
        (TepsiDili::Tr, d) if d % 60 == 0 => format!("{} saatlik", d / 60),
        (TepsiDili::En, d) if d % 60 == 0 => format!("{}-hour", d / 60),
        (TepsiDili::Tr, d) => format!("{d} dakikalık"),
        (TepsiDili::En, d) => format!("{d}-min"),
    }
}

/// Sıfırlamaya kalan sürenin kısa gösterimi (`4 g 11 sa`, `3 sa 20 dk`, `12 dk`; `4d 11h`).
pub fn sure_kisa(dil: TepsiDili, saniye: i64) -> String {
    let dk_toplam = (saniye.max(0) + 59) / 60;
    let (gun, saat, dk) = (dk_toplam / 1440, (dk_toplam % 1440) / 60, dk_toplam % 60);
    match dil {
        TepsiDili::Tr if gun > 0 => format!("{gun} g {saat} sa"),
        TepsiDili::Tr if saat > 0 => format!("{saat} sa {dk} dk"),
        TepsiDili::Tr => format!("{dk} dk"),
        TepsiDili::En if gun > 0 => format!("{gun}d {saat}h"),
        TepsiDili::En if saat > 0 => format!("{saat}h {dk}m"),
        TepsiDili::En => format!("{dk}m"),
    }
}

/// Bir kota satırının parçaları.
#[derive(Debug, Clone, Copy)]
pub struct KotaSatiriParcalari<'a> {
    pub etiket: &'a str,
    pub pencere: &'a str,
    pub yuzde: u32,
    pub yon: DegerYonu,
    /// Sıfırlamaya kalan saniye (yoksa ya da geçmişse yazılmaz).
    pub sifirlamaya_sn: Option<i64>,
    pub bayat: bool,
}

/// Menü kota satırı: `Claude · Haftalık %61 kalan · 4 g 11 sa` (bayatsa `· bayat`).
pub fn kota_satiri(dil: TepsiDili, p: &KotaSatiriParcalari<'_>) -> String {
    let deger = yuzde_metni(dil, p.yuzde, p.yon);
    let mut metin = if p.pencere.is_empty() {
        format!("{} · {deger}", p.etiket)
    } else {
        format!("{} · {} {deger}", p.etiket, p.pencere)
    };
    if let Some(sn) = p.sifirlamaya_sn.filter(|s| *s > 0) {
        metin.push_str(" · ");
        metin.push_str(&sure_kisa(dil, sn));
    }
    if p.bayat {
        metin.push_str(match dil {
            TepsiDili::Tr => " · bayat",
            TepsiDili::En => " · stale",
        });
    }
    metin
}

/// Okunamayan havuz satırı.
pub fn kota_hata_satiri(dil: TepsiDili, etiket: &str) -> String {
    match dil {
        TepsiDili::Tr => format!("{etiket} · okunamadı"),
        TepsiDili::En => format!("{etiket} · read failed"),
    }
}

pub fn ipucu_havuz_sayisi(dil: TepsiDili, sayi: usize) -> String {
    match dil {
        TepsiDili::Tr => format!("Kadran · {sayi} havuz"),
        TepsiDili::En => format!("Kadran · {sayi} pools"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kota_satiri_pencere_suresi_ve_bayatligi_yazar() {
        let p = KotaSatiriParcalari {
            etiket: "Claude",
            pencere: &pencere_uzun(TepsiDili::Tr, "hafta", 10_080),
            yuzde: 61,
            yon: DegerYonu::Kalan,
            sifirlamaya_sn: Some(4 * 86_400 + 11 * 3600),
            bayat: false,
        };
        assert_eq!(
            kota_satiri(TepsiDili::Tr, &p),
            "Claude · Haftalık %61 kalan · 4 g 11 sa"
        );
        let en = KotaSatiriParcalari {
            pencere: &pencere_uzun(TepsiDili::En, "5s", 300),
            yon: DegerYonu::Kullanilan,
            sifirlamaya_sn: Some(3 * 3600 + 20 * 60),
            bayat: true,
            ..p
        };
        assert_eq!(
            kota_satiri(TepsiDili::En, &en),
            "Claude · 5-hour 61% used · 3h 20m · stale"
        );
        let gecmis = KotaSatiriParcalari {
            sifirlamaya_sn: Some(-5),
            ..p
        };
        assert!(!kota_satiri(TepsiDili::Tr, &gecmis).contains(" dk"));
    }

    #[test]
    fn pencere_uzun_ad_ve_sure_kisa_bicimleri() {
        assert_eq!(pencere_uzun(TepsiDili::Tr, "5s", 300), "5 saatlik");
        assert_eq!(pencere_uzun(TepsiDili::Tr, "480dk", 480), "8 saatlik");
        assert_eq!(pencere_uzun(TepsiDili::Tr, "x", 5), "5 dakikalık");
        assert_eq!(pencere_uzun(TepsiDili::En, "ay", 0), "Monthly");
        assert_eq!(pencere_uzun(TepsiDili::Tr, "gun", 1440), "Günlük");
        assert_eq!(sure_kisa(TepsiDili::Tr, 12 * 60), "12 dk");
        assert_eq!(sure_kisa(TepsiDili::Tr, 1), "1 dk");
        assert_eq!(sure_kisa(TepsiDili::En, 86_400 + 60), "1d 0h");
    }

    #[test]
    fn dil_kodu_turkce_disinda_ingilizceye_duser() {
        assert_eq!(TepsiDili::koddan("tr"), TepsiDili::Tr);
        assert_eq!(TepsiDili::koddan("en"), TepsiDili::En);
        for kod in [
            "de", "fr", "es", "pt-BR", "ru", "ja", "ko", "zh-Hans", "zh-Hant", "", "xx",
        ] {
            assert_eq!(TepsiDili::koddan(kod), TepsiDili::En, "{kod}");
        }
        assert_eq!(TepsiDili::default(), TepsiDili::Tr);
        assert_eq!(DegerYonu::default(), DegerYonu::Kalan);
        assert_eq!(DegerYonu::koddan("kalan"), DegerYonu::Kalan);
        assert_eq!(DegerYonu::koddan("kullanilan"), DegerYonu::Kullanilan);
        assert_eq!(DegerYonu::koddan(""), DegerYonu::Kalan);
        assert_eq!(DegerYonu::koddan("bilinmiyor"), DegerYonu::Kalan);
    }

    #[test]
    fn menu_metinleri_iki_dilde_dolu_ve_farklidir() {
        let tr = menu_metinleri(TepsiDili::Tr);
        let en = menu_metinleri(TepsiDili::En);
        let tr_liste = [
            tr.acilir,
            tr.pencere,
            tr.serit,
            tr.serit_gecirgen,
            tr.yenile,
            tr.servis_baslat,
            tr.otomatik_baslat,
            tr.cikis,
        ];
        let en_liste = [
            en.acilir,
            en.pencere,
            en.serit,
            en.serit_gecirgen,
            en.yenile,
            en.servis_baslat,
            en.otomatik_baslat,
            en.cikis,
        ];
        for (t, e) in tr_liste.iter().zip(en_liste.iter()) {
            assert!(!t.is_empty() && !e.is_empty());
            assert_ne!(t, e, "çeviri aynı kalmış: {t}");
        }
        assert_eq!(tr.cikis, "Çıkış");
        assert_eq!(en.cikis, "Exit");
        // Menü kimlikleri değil metinler çevrilir; öğeler birbirinden ayrışmalı.
        for liste in [tr_liste, en_liste] {
            let mut sirali = liste.to_vec();
            sirali.sort_unstable();
            sirali.dedup();
            assert_eq!(sirali.len(), liste.len());
        }
    }

    #[test]
    fn ipucu_parcalari_iki_dilde_bicimlenir() {
        assert!(ipucu_servis_calismiyor(TepsiDili::Tr).contains("çalışmıyor"));
        assert!(ipucu_servis_calismiyor(TepsiDili::En).contains("not running"));
        assert!(ipucu_veri_bekleniyor(TepsiDili::Tr).contains("veri bekleniyor"));
        assert!(ipucu_veri_bekleniyor(TepsiDili::En).contains("waiting for data"));
        assert_eq!(ipucu_veri_yok(TepsiDili::Tr), "Kadran · veri yok");
        assert_eq!(ipucu_veri_yok(TepsiDili::En), "Kadran · no data");
        assert_eq!(
            ipucu_claude_5s(TepsiDili::Tr, 80, DegerYonu::Kalan, Some("21:10"), false),
            "Claude 5s: %80 kalan · 21:10 sıfırlanır"
        );
        assert_eq!(
            ipucu_claude_5s(TepsiDili::En, 80, DegerYonu::Kalan, Some("21:10"), false),
            "Claude 5h: 80% left · resets 21:10"
        );
        assert_eq!(
            ipucu_claude_5s(TepsiDili::Tr, 80, DegerYonu::Kalan, None, true),
            "Claude 5s: %80 kalan (en dar)"
        );
        assert_eq!(
            ipucu_claude_5s(TepsiDili::En, 80, DegerYonu::Kalan, None, true),
            "Claude 5h: 80% left (tightest)"
        );
        assert_eq!(
            ipucu_claude_5s(TepsiDili::Tr, 20, DegerYonu::Kullanilan, None, false),
            "Claude 5s: %20 kullanıldı"
        );
        assert_eq!(
            ipucu_claude_5s(TepsiDili::En, 20, DegerYonu::Kullanilan, None, false),
            "Claude 5h: 20% used"
        );
        assert_eq!(
            ipucu_havuz(TepsiDili::Tr, "Codex", "hafta", 0, DegerYonu::Kalan),
            "En dar: Codex hafta: %0 kalan"
        );
        assert_eq!(
            ipucu_havuz(TepsiDili::En, "Codex", "week", 100, DegerYonu::Kullanilan),
            "Tightest: Codex week: 100% used"
        );
        assert_eq!(
            ipucu_havuz(TepsiDili::En, "DeepSeek", "", 40, DegerYonu::Kalan),
            "Tightest: DeepSeek: 40% left"
        );
        assert_eq!(ipucu_havuz_sayisi(TepsiDili::Tr, 3), "Kadran · 3 havuz");
        assert_eq!(ipucu_havuz_sayisi(TepsiDili::En, 3), "Kadran · 3 pools");
    }

    #[test]
    fn pencere_kisaltmalari_dile_gore_cevrilir_bilinmeyen_korunur() {
        assert_eq!(pencere_kisa(TepsiDili::Tr, "5s"), "5s");
        assert_eq!(pencere_kisa(TepsiDili::En, "5s"), "5h");
        assert_eq!(pencere_kisa(TepsiDili::Tr, "gun"), "gün");
        assert_eq!(pencere_kisa(TepsiDili::En, "gun"), "day");
        assert_eq!(pencere_kisa(TepsiDili::Tr, "hafta"), "hafta");
        assert_eq!(pencere_kisa(TepsiDili::En, "hafta"), "week");
        assert_eq!(pencere_kisa(TepsiDili::En, "ay"), "month");
        assert_eq!(pencere_kisa(TepsiDili::En, "480dk"), "8h");
        assert_eq!(pencere_kisa(TepsiDili::Tr, "90dk"), "90dk");
        assert_eq!(pencere_kisa(TepsiDili::En, "1s"), "1h");
        assert_eq!(pencere_kisa(TepsiDili::En, "30d"), "30d");
    }
}
