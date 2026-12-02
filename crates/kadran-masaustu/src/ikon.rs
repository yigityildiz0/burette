//! Kadran tepsi ikonu (`tiny-skia`, 16 px mantıksal, DPI ölçekli) ve ipucu metni üretimi.
//!
//! Kurallar (kadran-mimari §6): tek kota penceresi varsa tek kalın çubuk; iki şerit yalnız aynı
//! sağlayıcının iki penceresi (kısa + uzun) için; bayat veri %55 opak; servis bağlantısı kopuksa
//! nokta, okuma hatasında ünlem rozeti. Başlamamış pencere (`aktif: false`, ör. boştaki 5 saatlik)
//! ve model alt pencereleri (`alt:*`) çubuğa girmez: Ultra'da 5s yoksa yalnız haftalık çizilir.
//! Renkler Kadran logosundan: rahatta tema zıttı nötr, dikkatte amber, kaçında mercan.

use kadran_model::{AnlikV2, Durum, HavuzAnlik, PencereOlcum, UtcZaman};
use tauri::image::Image;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};

use crate::metinler::{self, DegerYonu, TepsiDili};

/// Hafta ve daha uzun pencere eşiği (dakika).
const HAFTA_DK: u64 = 10_080;

/// Tek bir çubuk/şerit: seçilen yöndeki oran ve renk bandı için kullanılan oran.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Serit {
    /// Çubuk doluluğu (değer yönüne göre kalan ya da kullanılan), `0..=1`.
    pub oran: f64,
    /// Kullanılan oranı (renk bandı yönden bağımsızdır), `0..=1`.
    pub kullanilan: f64,
}

/// Tepsi ikonu için özetlenmiş görünüm verisi. Eşitse ikon yeniden çizilmez.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TepsiVerisi {
    pub servis_calisiyor: bool,
    /// Kısa pencere önce; 0 (veri yok), 1 (tek kalın çubuk) ya da 2 (aynı havuzun iki penceresi).
    pub seritler: Vec<Serit>,
    pub bayat: bool,
    /// Gösterilebilir kota yok ve en az bir havuz okuma hatasında.
    pub hata: bool,
    pub deger_yonu: DegerYonu,
}

/// Çubuğa girebilecek pencere: süresi bilinen, başlamış, model alt penceresi olmayan.
pub fn cubuk_penceresi_mi(anahtar: &str, olcum: &PencereOlcum) -> bool {
    olcum.uzunluk_dk > 0 && olcum.aktif != Some(false) && !anahtar.starts_with("alt:")
}

/// Havuzun çubuğa girebilecek pencereleri arasında en az kalanı (yoksa `None`).
fn havuz_en_dar(h: &HavuzAnlik) -> Option<(&str, &PencereOlcum)> {
    h.pencereler
        .iter()
        .filter(|(k, o)| cubuk_penceresi_mi(k, o))
        .min_by(|a, b| a.1.kalan.total_cmp(&b.1.kalan))
        .map(|(k, o)| (k.as_str(), o))
}

/// Kullanım sayacı olmayan (kota) havuzlar arasından tepside gösterilecek adayları seçer: taze havuz
/// varsa yalnız tazeler, yoksa bayatlar. İkinci değer "yalnız bayat veri var" bayrağıdır.
fn aday_havuzlar(anlik: &AnlikV2) -> (Vec<&HavuzAnlik>, bool) {
    let kota = || anlik.havuzlar.values().filter(|h| !h.kullanim_sayaci_mi());
    let ok: Vec<_> = kota().filter(|h| h.durum == Durum::Ok).collect();
    if !ok.is_empty() {
        return (ok, false);
    }
    let bayat: Vec<_> = kota().filter(|h| h.durum == Durum::Bayat).collect();
    let yalniz_bayat = !bayat.is_empty();
    (bayat, yalniz_bayat)
}

/// `AnlikV2`'den tepsi verisini çıkarır: en dar havuzu seçer, onun kısa ve uzun pencerelerinden
/// şeritleri üretir (iki sağlayıcının penceresi tek ikonda karışmaz).
pub fn tepsi_verisi_cikar(
    anlik: Option<&AnlikV2>,
    servis_calisiyor: bool,
    deger_yonu: DegerYonu,
) -> TepsiVerisi {
    let mut veri = TepsiVerisi {
        servis_calisiyor,
        deger_yonu,
        ..TepsiVerisi::default()
    };
    if !servis_calisiyor {
        return veri;
    }
    let Some(anlik) = anlik else {
        return veri;
    };
    let (adaylar, yalniz_bayat) = aday_havuzlar(anlik);
    let secilen = adaylar
        .iter()
        .filter_map(|h| havuz_en_dar(h).map(|(_, o)| (*h, o.kalan)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| h);

    let Some(havuz) = secilen else {
        veri.hata = anlik
            .havuzlar
            .values()
            .any(|h| !h.kullanim_sayaci_mi() && h.durum == Durum::Hata);
        return veri;
    };
    let en_dar = |kisa: bool| {
        havuz
            .pencereler
            .iter()
            .filter(|(k, o)| cubuk_penceresi_mi(k, o) && (o.uzunluk_dk < HAFTA_DK) == kisa)
            .map(|(_, o)| o)
            .min_by(|a, b| a.kalan.total_cmp(&b.kalan))
    };
    let serit = |o: &PencereOlcum| {
        let kalan = o.kalan.clamp(0.0, 1.0);
        let kullanilan = o.kullanilan.clamp(0.0, 1.0);
        Serit {
            oran: match deger_yonu {
                DegerYonu::Kalan => kalan,
                DegerYonu::Kullanilan => kullanilan,
            },
            kullanilan,
        }
    };
    veri.seritler = [en_dar(true), en_dar(false)]
        .into_iter()
        .flatten()
        .map(serit)
        .collect();
    veri.bayat = yalniz_bayat;
    veri
}

/// Görev çubuğu (sistem) teması: ikon rengi buna göre seçilir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GorevCubuguTemasi {
    Koyu,
    Acik,
}

/// `HKCU\...\Themes\Personalize\SystemUsesLightTheme` (1 = açık görev çubuğu). Okunamazsa koyu
/// (Windows 11 varsayılanı). Her güncellemede okunur: tema değişimi bir sonraki yenilemede yansır.
pub fn gorev_cubugu_temasi() -> GorevCubuguTemasi {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let deger: Option<u32> = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()
        .and_then(|k| k.get_value("SystemUsesLightTheme").ok());
    tema_kayit_degerinden(deger)
}

/// Kayıt değerinden tema (saf).
pub fn tema_kayit_degerinden(deger: Option<u32>) -> GorevCubuguTemasi {
    match deger {
        Some(1) => GorevCubuguTemasi::Acik,
        _ => GorevCubuguTemasi::Koyu,
    }
}

/// Kullanım oranının görsel bandı: renk yalnız dikkat ve kaçın bandında kullanılır.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IkonBandi {
    Rahat,
    Dikkat,
    Kacin,
}

/// Kullanılan oranından band (≥ %85 kaçın, ≥ %70 dikkat).
pub fn ikon_bandi(kullanilan: f64) -> IkonBandi {
    if kullanilan >= 0.85 {
        IkonBandi::Kacin
    } else if kullanilan >= 0.70 {
        IkonBandi::Dikkat
    } else {
        IkonBandi::Rahat
    }
}

/// Çubuğun dolgu rengi (RGBA). Rahat bantta tema ile zıt nötr ton (logonun açık grisi / grafit),
/// dikkatte logonun amberi, kaçında mercanı (açık temada kontrast için koyulaştırılmış).
/// Servis kapalı: nötr gri.
pub fn dolgu_rengi(kullanilan: f64, servis_calisiyor: bool, tema: GorevCubuguTemasi) -> [u8; 4] {
    let koyu = tema == GorevCubuguTemasi::Koyu;
    if !servis_calisiyor {
        return if koyu {
            [150, 156, 166, 255]
        } else {
            [110, 116, 126, 255]
        };
    }
    match (ikon_bandi(kullanilan), koyu) {
        (IkonBandi::Rahat, true) => [243, 244, 246, 255],
        (IkonBandi::Rahat, false) => [35, 38, 46, 255],
        (IkonBandi::Dikkat, true) => [255, 196, 106, 255],
        (IkonBandi::Dikkat, false) => [184, 112, 0, 255],
        (IkonBandi::Kacin, true) => [255, 107, 87, 255],
        (IkonBandi::Kacin, false) => [208, 58, 40, 255],
    }
}

/// Boş çubuk izi: temanın zıt tonunda yarı saydam (her iki temada okunur, arka plan kapsülü yok).
fn iz_rengi(tema: GorevCubuguTemasi) -> [u8; 4] {
    match tema {
        GorevCubuguTemasi::Koyu => [255, 255, 255, 72],
        GorevCubuguTemasi::Acik => [0, 0, 0, 60],
    }
}

fn boya(rgba: [u8; 4]) -> Paint<'static> {
    let mut p = Paint {
        anti_alias: false,
        ..Paint::default()
    };
    p.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
    p
}

/// 16 birimlik mantıksal ızgarada dikdörtgen doldurur (`[x, y, genişlik, yükseklik]`).
fn dikdortgen(pixmap: &mut Pixmap, xywh: [f32; 4], rgba: [u8; 4], tf: Transform) {
    if let Some(r) = Rect::from_xywh(xywh[0], xywh[1], xywh[2], xywh[3]) {
        pixmap.fill_rect(r, &boya(rgba), tf, None);
    }
}

/// Bayat veride tüm ikonun opaklığı (§6: %55).
pub const BAYAT_OPAKLIK: f32 = 0.55;

/// DPI ölçek çarpanına ve görev çubuğu temasına göre 16 px mantıksal tepsi ikonunu düz
/// (unpremultiplied) RGBA olarak çizer.
pub fn tepsi_ikonu_ciz_rgba(
    veri: &TepsiVerisi,
    olcek_faktoru: f64,
    tema: GorevCubuguTemasi,
) -> (Vec<u8>, u32, u32) {
    let olcek = olcek_faktoru.clamp(1.0, 4.0);
    let boyut = (16.0 * olcek).round().clamp(16.0, 64.0) as u32;
    let mut pixmap = Pixmap::new(boyut, boyut).unwrap_or_else(|| Pixmap::new(16, 16).unwrap());
    let sx = boyut as f32 / 16.0;
    let tf = Transform::from_scale(sx, sx);

    let kopuk = !veri.servis_calisiyor;
    let rozet = kopuk || veri.hata;
    // Rozet varken çubuklar kısalır, sağda rozete yer kalır.
    let (x0, genislik) = if rozet { (1.0, 10.0) } else { (1.0, 14.0) };
    let iz = iz_rengi(tema);
    // (y, yükseklik): tek kalın çubuk ya da iki şerit.
    let yerlesim: &[(f32, f32)] = if veri.seritler.len() >= 2 {
        &[(2.0, 5.0), (9.0, 5.0)]
    } else {
        &[(4.0, 8.0)]
    };
    for (i, (y, h)) in yerlesim.iter().copied().enumerate() {
        dikdortgen(&mut pixmap, [x0, y, genislik, h], iz, tf);
        if kopuk {
            continue;
        }
        if let Some(s) = veri.seritler.get(i) {
            let oran = s.oran.clamp(0.0, 1.0) as f32;
            let w = (genislik * oran).max(1.5);
            let renk = dolgu_rengi(s.kullanilan, true, tema);
            dikdortgen(&mut pixmap, [x0, y, w, h], renk, tf);
        }
    }

    if kopuk {
        // Bağlantı kopuk: sağda nötr nokta.
        let mut pb = PathBuilder::new();
        pb.push_circle(13.5, 8.0, 2.0);
        if let Some(yol) = pb.finish() {
            let mut p = boya(dolgu_rengi(0.0, false, tema));
            p.anti_alias = true;
            pixmap.fill_path(&yol, &p, FillRule::Winding, tf, None);
        }
    } else if veri.hata {
        // Okuma hatası: sağda ünlem (kaçın rengi).
        let renk = dolgu_rengi(1.0, true, tema);
        dikdortgen(&mut pixmap, [12.5, 2.5, 2.0, 7.5], renk, tf);
        dikdortgen(&mut pixmap, [12.5, 11.5, 2.0, 2.0], renk, tf);
    }

    let opaklik = if veri.bayat { BAYAT_OPAKLIK } else { 1.0 };
    let mut rgba = Vec::with_capacity((boyut * boyut * 4) as usize);
    for px in pixmap.pixels() {
        let c = px.demultiply();
        rgba.push(c.red());
        rgba.push(c.green());
        rgba.push(c.blue());
        rgba.push((c.alpha() as f32 * opaklik).round() as u8);
    }
    (rgba, boyut, boyut)
}

/// Tauri tepsi ikonu nesnesini verilen temayla oluşturur.
pub fn tepsi_ikonu_olustur(
    veri: &TepsiVerisi,
    olcek_faktoru: f64,
    tema: GorevCubuguTemasi,
) -> Image<'static> {
    let (rgba, w, h) = tepsi_ikonu_ciz_rgba(veri, olcek_faktoru, tema);
    Image::new_owned(rgba, w, h)
}

/// Tepsi menüsündeki canlı kota satırı: tıklanabilir satır açılır pencereyi açar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KotaSatiri {
    pub kimlik: String,
    pub metin: String,
    pub tiklanabilir: bool,
}

/// Menüde en fazla bu kadar kota satırı gösterilir.
pub const AZAMI_KOTA_SATIRI: usize = 6;

/// Tepsi menüsü için canlı kota satırları (en dar üstte), ör.
/// `Claude · Haftalık %61 kalan · 4 g 11 sa`. Servis kapalıysa ya da veri yoksa tek bilgi satırı.
pub fn kota_satirlari(
    anlik: Option<&AnlikV2>,
    servis_calisiyor: bool,
    dil: TepsiDili,
    deger_yonu: DegerYonu,
    simdi: UtcZaman,
) -> Vec<KotaSatiri> {
    let bilgi = |metin: &str| {
        vec![KotaSatiri {
            kimlik: "kota_bilgi".to_string(),
            metin: metin.to_string(),
            tiklanabilir: false,
        }]
    };
    if !servis_calisiyor {
        return bilgi(metinler::menu_servis_calismiyor(dil));
    }
    let Some(anlik) = anlik else {
        return bilgi(metinler::menu_veri_bekleniyor(dil));
    };
    let mut satirlar: Vec<(f64, KotaSatiri)> = Vec::new();
    for (id, h) in &anlik.havuzlar {
        if h.kullanim_sayaci_mi() || !matches!(h.durum, Durum::Ok | Durum::Bayat) {
            continue;
        }
        let Some((anahtar, o)) = havuz_en_dar(h) else {
            continue;
        };
        let oran = match deger_yonu {
            DegerYonu::Kalan => o.kalan,
            DegerYonu::Kullanilan => o.kullanilan,
        }
        .clamp(0.0, 1.0);
        let kalan_sn = o
            .sifirlama
            .map(|z| (z.as_offset() - simdi.as_offset()).whole_seconds());
        let metin = metinler::kota_satiri(
            dil,
            &metinler::KotaSatiriParcalari {
                etiket: &h.etiket,
                pencere: &metinler::pencere_uzun(dil, anahtar, o.uzunluk_dk),
                yuzde: (oran * 100.0).round() as u32,
                yon: deger_yonu,
                sifirlamaya_sn: kalan_sn,
                bayat: h.durum == Durum::Bayat,
            },
        );
        satirlar.push((
            o.kalan,
            KotaSatiri {
                kimlik: format!("kota:{id}"),
                metin,
                tiklanabilir: true,
            },
        ));
    }
    satirlar.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut sonuc: Vec<KotaSatiri> = satirlar
        .into_iter()
        .take(AZAMI_KOTA_SATIRI)
        .map(|(_, s)| s)
        .collect();
    // Okunamayan havuzlar en altta (kota satırlarının yerini almaz).
    for (id, h) in &anlik.havuzlar {
        if sonuc.len() >= AZAMI_KOTA_SATIRI {
            break;
        }
        if !h.kullanim_sayaci_mi() && h.durum == Durum::Hata {
            sonuc.push(KotaSatiri {
                kimlik: format!("kota:{id}"),
                metin: metinler::kota_hata_satiri(dil, &h.etiket),
                tiklanabilir: true,
            });
        }
    }
    if sonuc.is_empty() {
        return bilgi(metinler::menu_veri_yok(dil));
    }
    sonuc
}

/// Verilen saat dilimi farkıyla `HH:MM` üretir (saf; test edilebilir).
pub fn saat_hh_mm_dilimle(zaman: UtcZaman, ofset: time::UtcOffset) -> String {
    let dt = zaman.as_offset().to_offset(ofset);
    format!("{:02}:{:02}", dt.hour(), dt.minute())
}

/// Yerel saatle (o tarihteki yaz saati dahil) `HH:MM`; yerel dilim çözülemezse UTC + `Z`.
fn saat_hh_mm(zaman: UtcZaman) -> String {
    match time::UtcOffset::local_offset_at(zaman.as_offset()) {
        Ok(ofset) => saat_hh_mm_dilimle(zaman, ofset),
        Err(_) => format!("{}Z", saat_hh_mm_dilimle(zaman, time::UtcOffset::UTC)),
    }
}

/// Tepsi ikonu fare üstüne gelince gösterilen özet ipucu metnini (Windows 127 karakter sınırı içinde)
/// seçilen tepsi dilinde ve değer yönünde üretir.
pub fn ipucu_metni_olustur(
    anlik: Option<&AnlikV2>,
    servis_calisiyor: bool,
    dil: TepsiDili,
    deger_yonu: DegerYonu,
) -> String {
    if !servis_calisiyor {
        return metinler::ipucu_servis_calismiyor(dil).to_string();
    }
    let Some(anlik) = anlik else {
        return metinler::ipucu_veri_bekleniyor(dil).to_string();
    };

    // En dar havuzu bul: çubuğun hangi havuzu yansıttığını açıkça bildirir.
    let mut en_dar: Option<(&str, &kadran_model::HavuzAnlik, f64)> = None;
    // Yalnız ölçülmüş kalanı olan kota havuzları: kullanım sayacı ya da kalanı bilinmeyen havuz için
    // yüzde uydurulmaz.
    for (id, h) in &anlik.havuzlar {
        if h.durum != Durum::Ok || h.kullanim_sayaci_mi() {
            continue;
        }
        let Some(kalan) = h.etkin_kalan else {
            continue;
        };
        if en_dar.is_none_or(|(_, _, ek)| kalan < ek) {
            en_dar = Some((id.as_str(), h, kalan));
        }
    }

    let claude_5s_en_dar = en_dar.is_some_and(|(id, h, _)| {
        id == "claude_max" && h.baglayici_pencere.as_deref() == Some("5s")
    });

    let mut parcalar = Vec::new();
    if let Some(cl) = anlik.havuzlar.get("claude_max")
        && cl.durum == Durum::Ok
        && let Some(p5) = cl.pencereler.get("5s")
    {
        let oran = match deger_yonu {
            DegerYonu::Kalan => p5.kalan,
            DegerYonu::Kullanilan => p5.kullanilan,
        }
        .clamp(0.0, 1.0);
        let yuzde = (oran * 100.0).round() as u32;
        let sifirlanma = p5.sifirlama.map(saat_hh_mm);
        parcalar.push(metinler::ipucu_claude_5s(
            dil,
            yuzde,
            deger_yonu,
            sifirlanma.as_deref(),
            claude_5s_en_dar,
        ));
    }

    if let Some((_, dar, kalan)) = en_dar
        && !claude_5s_en_dar
    {
        let p_kisa = dar
            .baglayici_pencere
            .as_deref()
            .map_or(String::new(), |kod| metinler::pencere_kisa(dil, kod));
        let oran = match deger_yonu {
            DegerYonu::Kalan => kalan,
            DegerYonu::Kullanilan => 1.0 - kalan,
        }
        .clamp(0.0, 1.0);
        let yuzde = (oran * 100.0).round() as u32;
        parcalar.push(metinler::ipucu_havuz(
            dil,
            &dar.etiket,
            &p_kisa,
            yuzde,
            deger_yonu,
        ));
    }

    let ham = if !parcalar.is_empty() {
        parcalar.join(" | ")
    } else if anlik.havuzlar.is_empty() {
        metinler::ipucu_veri_yok(dil).to_string()
    } else {
        metinler::ipucu_havuz_sayisi(dil, anlik.havuzlar.len())
    };

    // NOTIFYICONDATAW.szTip 128 UTF-16 kodu (127 char + NUL) ile sınırlıdır.
    ham.chars().take(120).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use kadran_model::{HavuzAnlik, PencereOlcum};

    use super::*;

    fn ornek_anlik_cift(u5: f64, uhafta: f64) -> AnlikV2 {
        let simdi = UtcZaman::parse_tarih_veya_zaman("2026-11-15T20:00:00Z").unwrap();
        let mut pencereler = BTreeMap::new();
        pencereler.insert(
            "5s".to_string(),
            PencereOlcum {
                aktif: None,
                kullanilan: u5,
                kalan: 1.0 - u5,
                sifirlama: Some(simdi.ekle_sn(3600)),
                uzunluk_dk: 300,
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        pencereler.insert(
            "hafta".to_string(),
            PencereOlcum {
                aktif: None,
                kullanilan: uhafta,
                kalan: 1.0 - uhafta,
                sifirlama: Some(simdi.ekle_sn(86400)),
                uzunluk_dk: 10080,
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        let mut claude = HavuzAnlik {
            tempo: Default::default(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "claude".to_string(),
            etiket: "Claude".to_string(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: None,
            pencereler,
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: None,
            ek: None,
            hata: None,
            notlar: Vec::new(),
            kesif: None,
            etkin_kalan_zincir: None,
            plan: None,
        };
        claude.hesapla_etkin_durum();

        let mut havuzlar = BTreeMap::new();
        havuzlar.insert("claude_max".to_string(), claude);
        AnlikV2::yeni(simdi, 10, havuzlar)
    }

    /// OpenCode benzeri kullanım sayacı havuzu: pencere/yüzde yok, `ek.kullanim` dolu, durum `Ok`.
    fn sayac_havuzu() -> HavuzAnlik {
        let mut h = HavuzAnlik {
            tempo: Default::default(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "opencode".to_string(),
            etiket: "OpenCode".to_string(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: None,
            pencereler: BTreeMap::new(),
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: None,
            ek: Some(kadran_model::EkBilgi {
                kullanim: Some(kadran_model::KullanimSayaci {
                    kota_yok: true,
                    oturum_24s: 2,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            hata: None,
            notlar: Vec::new(),
            kesif: None,
            etkin_kalan_zincir: None,
            plan: None,
        };
        h.hesapla_etkin_durum();
        h
    }

    #[test]
    fn kullanim_sayaci_bayat_kota_verisini_taze_gostermez() {
        let mut anlik = ornek_anlik_cift(0.45, 0.90);
        anlik.havuzlar.get_mut("claude_max").unwrap().durum = Durum::Bayat;
        anlik
            .havuzlar
            .insert("opencode".to_string(), sayac_havuzu());
        let veri_kalan = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kalan);
        assert!(
            veri_kalan.bayat,
            "yalnız sayaç Ok iken kota verisi bayat çizilmeli"
        );
        assert!((veri_kalan.seritler[0].oran - 0.55).abs() < 1e-6);

        let veri_kul = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kullanilan);
        assert!((veri_kul.seritler[0].oran - 0.45).abs() < 1e-6);
    }

    #[test]
    fn ipucu_sayac_havuzuna_uydurma_yuzde_yazmaz() {
        let mut anlik = ornek_anlik_cift(0.45, 0.90);
        anlik.havuzlar.get_mut("claude_max").unwrap().durum = Durum::Hata;
        anlik
            .havuzlar
            .insert("opencode".to_string(), sayac_havuzu());
        for dil in [TepsiDili::Tr, TepsiDili::En] {
            let ipucu = ipucu_metni_olustur(Some(&anlik), true, dil, DegerYonu::Kalan);
            assert!(!ipucu.contains("OpenCode"), "{ipucu}");
            assert!(!ipucu.contains('%'), "{ipucu}");
        }
        // Kota havuzu okunuyorsa sayaç en dar havuz seçilmez.
        let mut anlik = ornek_anlik_cift(0.58, 0.88);
        anlik
            .havuzlar
            .insert("opencode".to_string(), sayac_havuzu());
        let ipucu = ipucu_metni_olustur(Some(&anlik), true, TepsiDili::Tr, DegerYonu::Kalan);
        assert!(
            ipucu.contains("Claude 5s: %42 kalan") && !ipucu.contains("OpenCode"),
            "{ipucu}"
        );
    }

    #[test]
    fn tepsi_ikonu_dpi_olcegine_gore_boyut_uretir() {
        let anlik = ornek_anlik_cift(0.45, 0.90);
        let veri = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kalan);
        assert!(veri.servis_calisiyor);
        assert_eq!(
            veri.seritler.len(),
            2,
            "aynı havuzun iki penceresi iki şerit"
        );
        assert!((veri.seritler[0].oran - 0.55).abs() < 1e-6);
        assert!((veri.seritler[1].oran - 0.10).abs() < 1e-6);

        let koyu = GorevCubuguTemasi::Koyu;
        let (rgba1, w1, h1) = tepsi_ikonu_ciz_rgba(&veri, 1.0, koyu);
        assert_eq!((w1, h1), (16, 16));
        assert_eq!(rgba1.len(), 16 * 16 * 4);

        let (rgba15, w15, h15) = tepsi_ikonu_ciz_rgba(&veri, 1.5, koyu);
        assert_eq!((w15, h15), (24, 24));
        assert_eq!(rgba15.len(), 24 * 24 * 4);

        let (rgba2, w2, h2) = tepsi_ikonu_ciz_rgba(&veri, 2.0, koyu);
        assert_eq!((w2, h2), (32, 32));
        assert_eq!(rgba2.len(), 32 * 32 * 4);

        // %125 / %175 / %250 ölçekleri (plan §9.1: DPI'ya göre ayrı çizim)
        for tema in [GorevCubuguTemasi::Koyu, GorevCubuguTemasi::Acik] {
            for (olcek, beklenen) in [(1.25, 20u32), (1.75, 28), (2.5, 40)] {
                let (rgba, w, h) = tepsi_ikonu_ciz_rgba(&veri, olcek, tema);
                assert_eq!((w, h), (beklenen, beklenen), "ölçek {olcek} {tema:?}");
                assert_eq!(rgba.len(), (beklenen * beklenen * 4) as usize);
                assert!(rgba.chunks(4).any(|p| p[3] > 0), "boş ikon çizilmemeli");
            }
        }
    }

    fn bagil_parlaklik(c: [u8; 4]) -> f64 {
        (0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64) / 255.0
    }

    fn notr_mu(c: &[u8]) -> bool {
        let (r, g, b) = (c[0] as i32, c[1] as i32, c[2] as i32);
        (r - g).abs() <= 16 && (g - b).abs() <= 16 && (r - b).abs() <= 16
    }

    #[test]
    fn tema_kayit_degeri_acik_ve_koyuya_cevrilir() {
        assert_eq!(tema_kayit_degerinden(Some(1)), GorevCubuguTemasi::Acik);
        assert_eq!(tema_kayit_degerinden(Some(0)), GorevCubuguTemasi::Koyu);
        assert_eq!(tema_kayit_degerinden(None), GorevCubuguTemasi::Koyu);
        // Gerçek kayıt okuması çökmeden bir tema döndürür.
        let _ = gorev_cubugu_temasi();
    }

    #[test]
    fn renk_yalniz_dikkat_ve_kacin_bandinda_ve_temaya_gore_kontrastli() {
        assert_eq!(ikon_bandi(0.69), IkonBandi::Rahat);
        assert_eq!(ikon_bandi(0.70), IkonBandi::Dikkat);
        assert_eq!(ikon_bandi(0.85), IkonBandi::Kacin);
        for tema in [GorevCubuguTemasi::Koyu, GorevCubuguTemasi::Acik] {
            let rahat = dolgu_rengi(0.30, true, tema);
            assert!(notr_mu(&rahat), "rahat bant renksiz olmalı: {tema:?}");
            let dikkat = dolgu_rengi(0.75, true, tema);
            let kacin = dolgu_rengi(0.95, true, tema);
            assert!(!notr_mu(&dikkat) && !notr_mu(&kacin), "{tema:?}");
            assert!(kacin[0] > kacin[2] + 100, "kaçın kırmızı: {tema:?}");
            assert!(
                dikkat[0] > dikkat[2] + 100 && dikkat[1] > kacin[1],
                "{tema:?}"
            );
            assert!(notr_mu(&dolgu_rengi(0.95, false, tema)), "kapalı gri");
        }
        // Koyu görev çubuğunda açık, açık görev çubuğunda koyu nötr ton.
        assert!(bagil_parlaklik(dolgu_rengi(0.3, true, GorevCubuguTemasi::Koyu)) > 0.8);
        assert!(bagil_parlaklik(dolgu_rengi(0.3, true, GorevCubuguTemasi::Acik)) < 0.2);
    }

    #[test]
    fn cizilen_ikon_rahatta_renksiz_kacinda_kirmizi_tema_degisince_farkli() {
        let serit = |kalan: f64| Serit {
            oran: kalan,
            kullanilan: 1.0 - kalan,
        };
        let rahat = TepsiVerisi {
            servis_calisiyor: true,
            seritler: vec![serit(0.6), serit(0.8)],
            deger_yonu: DegerYonu::Kalan,
            ..TepsiVerisi::default()
        };
        let kacin = TepsiVerisi {
            seritler: vec![serit(0.05), serit(0.8)],
            ..rahat.clone()
        };
        for olcek in [1.0, 1.25, 1.75, 2.5] {
            for tema in [GorevCubuguTemasi::Koyu, GorevCubuguTemasi::Acik] {
                let (px, _, _) = tepsi_ikonu_ciz_rgba(&rahat, olcek, tema);
                assert!(
                    px.chunks(4).filter(|p| p[3] > 0).all(notr_mu),
                    "rahat ikonda renkli piksel olmamalı ({olcek}, {tema:?})"
                );
                let (px, _, _) = tepsi_ikonu_ciz_rgba(&kacin, olcek, tema);
                assert!(
                    px.chunks(4)
                        .any(|p| p[3] == 255 && p[0] as i32 - p[2] as i32 > 100),
                    "kaçın ikonda kırmızı piksel olmalı ({olcek}, {tema:?})"
                );
            }
            let (koyu, _, _) = tepsi_ikonu_ciz_rgba(&rahat, olcek, GorevCubuguTemasi::Koyu);
            let (acik, _, _) = tepsi_ikonu_ciz_rgba(&rahat, olcek, GorevCubuguTemasi::Acik);
            assert_ne!(koyu, acik, "tema çizimi değiştirmeli ({olcek})");
        }

        // Kullanılan kipinde ters yönde aynı bantlar korunur.
        let kacin_kullanilan = TepsiVerisi {
            servis_calisiyor: true,
            seritler: vec![
                Serit {
                    oran: 0.95,
                    kullanilan: 0.95,
                },
                Serit {
                    oran: 0.20,
                    kullanilan: 0.20,
                },
            ],
            deger_yonu: DegerYonu::Kullanilan,
            ..TepsiVerisi::default()
        };
        let (px, _, _) = tepsi_ikonu_ciz_rgba(&kacin_kullanilan, 1.0, GorevCubuguTemasi::Koyu);
        assert!(
            px.chunks(4)
                .any(|p| p[3] == 255 && p[0] as i32 - p[2] as i32 > 100),
            "kullanılan kipinde %95 kırmızı olmalı"
        );
    }

    #[test]
    fn ipucu_saati_yerel_dilimle_bicimlenir_utc_z_yazmaz() {
        let z = UtcZaman::parse_tarih_veya_zaman("2026-11-15T18:10:00Z").unwrap();
        let istanbul = time::UtcOffset::from_hms(3, 0, 0).unwrap();
        assert_eq!(saat_hh_mm_dilimle(z, istanbul), "21:10");
        let yaz_saati = time::UtcOffset::from_hms(2, 0, 0).unwrap();
        assert_eq!(saat_hh_mm_dilimle(z, yaz_saati), "20:10");
        assert_eq!(saat_hh_mm_dilimle(z, time::UtcOffset::UTC), "18:10");
    }

    #[test]
    fn ipucu_metni_servis_durumuna_ve_limiti_gore_uretilir() {
        assert!(
            ipucu_metni_olustur(None, false, TepsiDili::Tr, DegerYonu::Kalan)
                .contains("çalışmıyor")
        );
        // Claude 5s %20 kullanıldı -> %80 kalan, hafta %10 kullanıldı -> %90 kalan (en dar Claude 5s).
        let anlik = ornek_anlik_cift(0.20, 0.10);
        let ipucu_kalan = ipucu_metni_olustur(Some(&anlik), true, TepsiDili::Tr, DegerYonu::Kalan);
        assert!(
            ipucu_kalan.contains("Claude 5s: %80 kalan (en dar)"),
            "{ipucu_kalan}"
        );
        assert!(ipucu_kalan.chars().count() <= 120);

        let ipucu_kul =
            ipucu_metni_olustur(Some(&anlik), true, TepsiDili::Tr, DegerYonu::Kullanilan);
        assert!(
            ipucu_kul.contains("Claude 5s: %20 kullanıldı (en dar)"),
            "{ipucu_kul}"
        );
    }

    #[test]
    fn ipucu_metni_ingilizce_ve_diger_dillerde_ingilizce_uretilir() {
        assert!(
            ipucu_metni_olustur(None, false, TepsiDili::En, DegerYonu::Kalan)
                .contains("not running")
        );
        let anlik = ornek_anlik_cift(0.20, 0.88);
        assert!(
            ipucu_metni_olustur(Some(&anlik), false, TepsiDili::En, DegerYonu::Kalan)
                .contains("not running")
        );
        for kod in ["en", "de", "ja", "pt-BR", "zh-Hans"] {
            let ipucu =
                ipucu_metni_olustur(Some(&anlik), true, TepsiDili::koddan(kod), DegerYonu::Kalan);
            assert!(ipucu.contains("Claude 5h: 80% left"), "{kod}: {ipucu}");
            assert!(
                ipucu.contains("Tightest: Claude week: 12% left"),
                "{kod}: {ipucu}"
            );
            assert!(!ipucu.contains("%80"), "{kod}: {ipucu}");
            assert!(ipucu.chars().count() <= 120);
        }
        let tr = ipucu_metni_olustur(
            Some(&anlik),
            true,
            TepsiDili::koddan("tr"),
            DegerYonu::Kalan,
        );
        assert!(tr.contains("Claude 5s: %80 kalan"), "{tr}");
        assert!(tr.contains("En dar: Claude hafta: %12 kalan"), "{tr}");
    }

    #[test]
    fn ipucu_baska_havuz_en_darsa_onu_acikca_soyler() {
        let mut anlik = ornek_anlik_cift(0.20, 0.10);
        let simdi = anlik.zaman;
        let mut codex_pencere = BTreeMap::new();
        codex_pencere.insert(
            "hafta".to_string(),
            PencereOlcum {
                aktif: None,
                kullanilan: 0.60,
                kalan: 0.40,
                sifirlama: Some(simdi.ekle_sn(86_400)),
                uzunluk_dk: 10080,
                etiket: None,
                tasindi: false,
                olcum_zamani: None,
            },
        );
        let mut codex = HavuzAnlik {
            tempo: Default::default(),
            hata_sayaci: None,
            durum_sayfasi: None,
            platform: "codex".to_string(),
            etiket: "Codex".to_string(),
            durum: Durum::Ok,
            etkin_kalan: None,
            baglayici_pencere: None,
            kullanilabilir: None,
            kaynak: None,
            pencereler: codex_pencere,
            alt_sayaclar: BTreeMap::new(),
            tahmin: BTreeMap::new(),
            baski: None,
            bakiye: None,
            ek: None,
            hata: None,
            notlar: Vec::new(),
            kesif: None,
            etkin_kalan_zincir: None,
            plan: None,
        };
        codex.hesapla_etkin_durum();
        anlik.havuzlar.insert("codex_plus".to_string(), codex);

        let tr_kalan = ipucu_metni_olustur(Some(&anlik), true, TepsiDili::Tr, DegerYonu::Kalan);
        assert!(tr_kalan.contains("Claude 5s: %80 kalan"), "{tr_kalan}");
        assert!(
            tr_kalan.contains("En dar: Codex hafta: %40 kalan"),
            "{tr_kalan}"
        );

        let en_kul = ipucu_metni_olustur(Some(&anlik), true, TepsiDili::En, DegerYonu::Kullanilan);
        assert!(en_kul.contains("Claude 5h: 20% used"), "{en_kul}");
        assert!(
            en_kul.contains("Tightest: Codex week: 60% used"),
            "{en_kul}"
        );

        let veri = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kalan);
        // En dar havuz Codex (yalnız haftalık): iki sağlayıcı tek ikonda karışmaz, tek kalın çubuk.
        assert_eq!(veri.seritler.len(), 1, "{veri:?}");
        assert!((veri.seritler[0].oran - 0.40).abs() < 1e-9);
    }

    fn pencere(kullanilan: f64, uzunluk_dk: u64, aktif: Option<bool>) -> PencereOlcum {
        PencereOlcum {
            aktif,
            kullanilan,
            kalan: 1.0 - kullanilan,
            sifirlama: None,
            uzunluk_dk,
            etiket: None,
            tasindi: false,
            olcum_zamani: None,
        }
    }

    #[test]
    fn ultra_ve_baslamamis_5s_tek_kalin_cubuk_cizer_alt_pencere_katilmaz() {
        // Ultra: 5s yok, haftalık + model alt penceresi (alt:fable, %100 dolu) var.
        let mut anlik = ornek_anlik_cift(0.20, 0.39);
        let claude = anlik.havuzlar.get_mut("claude_max").unwrap();
        claude.pencereler.remove("5s");
        claude
            .pencereler
            .insert("alt:fable".to_string(), pencere(1.0, 10_080, None));
        let veri = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kalan);
        assert_eq!(veri.seritler.len(), 1, "{veri:?}");
        assert!((veri.seritler[0].oran - 0.61).abs() < 1e-9);

        // Max: 5s var ama başlamadı (aktif:false) → yalnız haftalık.
        let mut anlik = ornek_anlik_cift(0.0, 0.39);
        anlik
            .havuzlar
            .get_mut("claude_max")
            .unwrap()
            .pencereler
            .get_mut("5s")
            .unwrap()
            .aktif = Some(false);
        let veri = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kalan);
        assert_eq!(veri.seritler.len(), 1, "{veri:?}");

        // Tek çubuk ile iki şerit farklı çizilir.
        let iki = tepsi_verisi_cikar(Some(&ornek_anlik_cift(0.2, 0.39)), true, DegerYonu::Kalan);
        let tema = GorevCubuguTemasi::Koyu;
        assert_ne!(
            tepsi_ikonu_ciz_rgba(&veri, 1.0, tema).0,
            tepsi_ikonu_ciz_rgba(&iki, 1.0, tema).0
        );
    }

    #[test]
    fn bayat_yuzde_55_opak_kopuk_nokta_hata_unlem() {
        let mut anlik = ornek_anlik_cift(0.2, 0.3);
        anlik.havuzlar.get_mut("claude_max").unwrap().durum = Durum::Bayat;
        let bayat = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kalan);
        assert!(bayat.bayat);
        let tema = GorevCubuguTemasi::Koyu;
        let (px, _, _) = tepsi_ikonu_ciz_rgba(&bayat, 1.0, tema);
        let en_opak = px.chunks(4).map(|p| p[3]).max().unwrap();
        assert_eq!(en_opak, (255.0 * BAYAT_OPAKLIK).round() as u8);

        // Servis kopuk: sağ bölgede (x ≥ 12) nokta, çubuk kısalır.
        let kopuk = tepsi_verisi_cikar(Some(&anlik), false, DegerYonu::Kalan);
        let (px, w, _) = tepsi_ikonu_ciz_rgba(&kopuk, 1.0, tema);
        let sag_opak = |px: &[u8]| {
            px.chunks(4)
                .enumerate()
                .any(|(i, p)| (i as u32 % w) >= 12 && p[3] > 200)
        };
        assert!(sag_opak(&px), "kopuk noktası çizilmeli");

        // Okuma hatası: gösterilecek kota yok, havuz hatada → kırmızı ünlem.
        let mut anlik = ornek_anlik_cift(0.2, 0.3);
        anlik.havuzlar.get_mut("claude_max").unwrap().durum = Durum::Hata;
        let hata = tepsi_verisi_cikar(Some(&anlik), true, DegerYonu::Kalan);
        assert!(hata.hata && hata.seritler.is_empty(), "{hata:?}");
        let (px, w, _) = tepsi_ikonu_ciz_rgba(&hata, 1.0, tema);
        assert!(
            px.chunks(4).enumerate().any(|(i, p)| (i as u32 % w) >= 12
                && p[3] == 255
                && p[0] as i32 - p[2] as i32 > 100),
            "hata ünlemi kırmızı olmalı"
        );
    }

    #[test]
    fn menu_kota_satirlari_en_dar_ustte_ve_durum_satirlari() {
        let mut anlik = ornek_anlik_cift(0.20, 0.10);
        let simdi = anlik.zaman;
        let mut codex = anlik.havuzlar["claude_max"].clone();
        codex.etiket = "Codex".to_string();
        codex.platform = "codex".to_string();
        codex.pencereler.clear();
        let mut hafta = pencere(0.60, 10_080, None);
        hafta.sifirlama = Some(simdi.ekle_sn(4 * 86_400 + 11 * 3600));
        codex.pencereler.insert("hafta".to_string(), hafta);
        anlik.havuzlar.insert("codex_plus".to_string(), codex);
        let mut hatali = anlik.havuzlar["claude_max"].clone();
        hatali.etiket = "Antigravity".to_string();
        hatali.durum = Durum::Hata;
        anlik.havuzlar.insert("agy".to_string(), hatali);

        let satirlar = kota_satirlari(Some(&anlik), true, TepsiDili::Tr, DegerYonu::Kalan, simdi);
        assert_eq!(satirlar.len(), 3, "{satirlar:?}");
        assert_eq!(satirlar[0].metin, "Codex · Haftalık %40 kalan · 4 g 11 sa");
        assert_eq!(satirlar[0].kimlik, "kota:codex_plus");
        assert!(
            satirlar[1]
                .metin
                .starts_with("Claude · 5 saatlik %80 kalan · 1 sa")
        );
        assert_eq!(satirlar[2].metin, "Antigravity · okunamadı");
        assert!(satirlar.iter().all(|s| s.tiklanabilir));

        let kapali = kota_satirlari(Some(&anlik), false, TepsiDili::En, DegerYonu::Kalan, simdi);
        assert_eq!(kapali.len(), 1);
        assert!(!kapali[0].tiklanabilir);
        assert_eq!(kapali[0].metin, "Service not running");
        let bos = kota_satirlari(None, true, TepsiDili::Tr, DegerYonu::Kalan, simdi);
        assert_eq!(bos[0].metin, "Veri bekleniyor…");
    }
}
