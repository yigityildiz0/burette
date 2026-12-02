//! Masaüstü uygulaması paylaşılan durumu ve tepsi görsel senkronizasyonu.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::sync::{Notify, watch};

use kadran_model::AnlikV2;
use serde::Serialize;
use tauri::AppHandle;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};

use crate::ikon;
use crate::metinler::{self, DegerYonu, TepsiDili};
use crate::servis_istemci::ServisIstemci;

pub const TEPSI_KIMLIK: &str = "kadran-tepsi";

#[derive(Clone)]
pub struct TepsiMenuOgeleri {
    /// Kök menü: canlı kota satırları en üste eklenir/çıkarılır.
    pub menu: Menu<tauri::Wry>,
    /// İlk "veri bekleniyor" satırı (ilk okumada canlı satırlarla değişir).
    pub bekleniyor: MenuItem<tauri::Wry>,
    pub acilir: MenuItem<tauri::Wry>,
    pub pencere: MenuItem<tauri::Wry>,
    pub serit_goster: CheckMenuItem<tauri::Wry>,
    pub serit_gecirgen: CheckMenuItem<tauri::Wry>,
    pub yenile: MenuItem<tauri::Wry>,
    pub servis_baslat: MenuItem<tauri::Wry>,
    pub otomatik_baslat: CheckMenuItem<tauri::Wry>,
    pub cikis: MenuItem<tauri::Wry>,
}

impl TepsiMenuOgeleri {
    /// Tüm menü öğesi metinlerini seçilen dilde yeniden yazar (kimlikler ve onay durumları kalır).
    pub fn metinleri_uygula(&self, dil: TepsiDili) {
        let m = metinler::menu_metinleri(dil);
        let _ = self.acilir.set_text(m.acilir);
        let _ = self.pencere.set_text(m.pencere);
        let _ = self.serit_goster.set_text(m.serit);
        let _ = self.serit_gecirgen.set_text(m.serit_gecirgen);
        let _ = self.yenile.set_text(m.yenile);
        let _ = self.servis_baslat.set_text(m.servis_baslat);
        let _ = self.otomatik_baslat.set_text(m.otomatik_baslat);
        let _ = self.cikis.set_text(m.cikis);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeritDurumu {
    pub gorunur: bool,
    pub ustte: bool,
    pub gecirgen: bool,
}

pub struct DurumIc {
    pub pencere_bosta_sn: u64,
    pub pencereler: std::collections::BTreeMap<String, crate::pencere::PencereOmru>,
    pub son_anlik: Option<AnlikV2>,
    pub servis_calisiyor: bool,
    pub son_tepsi_rect: Option<tauri::Rect>,
    pub son_acilir_gizlenme: Option<Instant>,
    pub pencere_ilk_gosterim: bool,
    pub serit_ilk_konum: bool,
    pub serit_gorunur: bool,
    pub serit_ustte: bool,
    pub serit_gecirgen: bool,
    pub olcek_faktoru: f64,
    pub tepsi_menu: Option<TepsiMenuOgeleri>,
    /// Ana pencere kapatılınca tepsiye küçült (aksi hâlde uygulamadan çık).
    pub tepsiye_kucult: bool,
    /// Tepsi menüsü ve ipucu dili (ayarlardaki dilden türetilir; `tr` dışı hep `en`).
    pub tepsi_dili: TepsiDili,
    /// Tepsi çubukları ve ipucundaki yüzde yönü (`kalan` varsayılan).
    pub deger_yonu: DegerYonu,
    /// Son çizilen ikon girdisi (veri, ölçek, tema): aynıysa ikon yeniden çizilmez.
    pub son_tepsi_cizimi: Option<(ikon::TepsiVerisi, f64, ikon::GorevCubuguTemasi)>,
    pub son_ipucu: Option<String>,
    /// Menünün başındaki canlı kota satırı öğeleri ve son yazılan metinleri.
    pub kota_ogeleri: Vec<MenuItem<tauri::Wry>>,
    pub son_kota_satirlari: Vec<ikon::KotaSatiri>,
    /// Kurulu fiziksel RAM ≥ 8 GB ise gizli WebView'ler sıcak tutulur (yok edilmez).
    pub sicak_tut: bool,
    /// Pencere görünür olunca istenen son servis yenilemesi (art arda açılışta sınırlama).
    pub son_gorunur_yenile: Option<Instant>,
}

impl Default for DurumIc {
    fn default() -> Self {
        Self {
            pencere_bosta_sn: 60,
            pencereler: Default::default(),
            son_anlik: None,
            servis_calisiyor: false,
            son_tepsi_rect: None,
            son_acilir_gizlenme: None,
            pencere_ilk_gosterim: false,
            serit_ilk_konum: false,
            serit_gorunur: false,
            serit_ustte: true,
            serit_gecirgen: false,
            olcek_faktoru: 1.0,
            tepsi_menu: None,
            tepsiye_kucult: true,
            tepsi_dili: TepsiDili::default(),
            deger_yonu: DegerYonu::default(),
            son_tepsi_cizimi: None,
            son_ipucu: None,
            kota_ogeleri: Vec::new(),
            son_kota_satirlari: Vec::new(),
            sicak_tut: false,
            son_gorunur_yenile: None,
        }
    }
}

#[derive(Clone)]
pub struct MasaustuDurum {
    pub istemci: ServisIstemci,
    pub ic: Arc<Mutex<DurumIc>>,
    /// Görünür WebView pencereleri bit maskesi (`guc::GORUNUR_*`). Maliyet yoklaması ve güç kipi
    /// bu sinyali bekler (hiçbir pencere görünmezken zamanlayıcı uyanması yok).
    pub arayuz_gorunur: Arc<watch::Sender<u8>>,
    /// Bir pencere gizlenince temizlik görevini uyandırır (yok etme süresi yeniden hesaplanır).
    pub temizlik_uyar: Arc<Notify>,
}

impl MasaustuDurum {
    pub fn yeni(istemci: ServisIstemci, baslangic_olcek: f64) -> Self {
        Self {
            istemci,
            ic: Arc::new(Mutex::new(DurumIc {
                olcek_faktoru: baslangic_olcek.clamp(1.0, 4.0),
                ..DurumIc::default()
            })),
            arayuz_gorunur: Arc::new(watch::channel(0).0),
            temizlik_uyar: Arc::new(Notify::new()),
        }
    }

    /// Görünürlük maskesini günceller; değer değiştiyse `true` döner (alıcı yokken de yazılır).
    pub fn gorunurluk_ayarla(&self, maske: u8) -> bool {
        self.arayuz_gorunur.send_if_modified(|eski| {
            let degisti = *eski != maske;
            *eski = maske;
            degisti
        })
    }
}

/// Ayarlardaki dil koduna ve değer yönüne göre tepsiyi günceller: dil değiştiyse menü metinlerini,
/// dil veya değer yönü değiştiyse ikonu ve ipucunu yeniden yazar.
pub fn tepsi_tercihlerini_uygula(
    app: &AppHandle,
    durum: &MasaustuDurum,
    dil_kodu: &str,
    deger_yonu_kodu: &str,
) {
    let dil = TepsiDili::koddan(dil_kodu);
    let yon = DegerYonu::koddan(deger_yonu_kodu);
    // `set_text` ana iş parçacığına gönderip bekler; kilit tutulurken çağrılmaz
    // (bkz. `komutlar::otomatik_baslat_uygula`).
    let (dil_degisti, yon_degisti, menu) = {
        let mut g = durum.ic.lock().unwrap_or_else(|e| e.into_inner());
        let dil_degisti = g.tepsi_dili != dil;
        let yon_degisti = g.deger_yonu != yon;
        g.tepsi_dili = dil;
        g.deger_yonu = yon;
        (dil_degisti, yon_degisti, g.tepsi_menu.clone())
    };
    if dil_degisti && let Some(menu) = menu {
        menu.metinleri_uygula(dil);
    }
    if dil_degisti || yon_degisti {
        tepsi_gorunum_guncelle(app, durum);
    }
}

/// Önbellekteki son `AnlikV2` ve servis durumuna göre tepsi ikonunu (DPI ölçekli), ipucunu ve
/// menünün canlı kota satırlarını günceller. Girdi değişmediyse ikon yeniden çizilmez, ipucu ve
/// menü yazılmaz (boşta sıfır iş).
pub fn tepsi_gorunum_guncelle(app: &AppHandle, durum: &MasaustuDurum) {
    let tema = ikon::gorev_cubugu_temasi();
    let (ikon_yaz, ipucu_yaz, satirlar) = {
        let mut g = durum.ic.lock().unwrap_or_else(|e| e.into_inner());
        let anlik_ref = g.son_anlik.as_ref();
        let veri = ikon::tepsi_verisi_cikar(anlik_ref, g.servis_calisiyor, g.deger_yonu);
        let ipucu =
            ikon::ipucu_metni_olustur(anlik_ref, g.servis_calisiyor, g.tepsi_dili, g.deger_yonu);
        let satirlar = ikon::kota_satirlari(
            anlik_ref,
            g.servis_calisiyor,
            g.tepsi_dili,
            g.deger_yonu,
            kadran_model::UtcZaman::simdi(),
        );
        let cizim = (veri, g.olcek_faktoru, tema);
        let ikon_yaz = (g.son_tepsi_cizimi.as_ref() != Some(&cizim)).then(|| {
            g.son_tepsi_cizimi = Some(cizim.clone());
            cizim
        });
        let ipucu_yaz = (g.son_ipucu.as_deref() != Some(ipucu.as_str())).then(|| {
            g.son_ipucu = Some(ipucu.clone());
            ipucu
        });
        (ikon_yaz, ipucu_yaz, satirlar)
    };
    if let Some(tepsi) = app.tray_by_id(TEPSI_KIMLIK) {
        if let Some((veri, olcek, tema)) = ikon_yaz {
            let _ = tepsi.set_icon(Some(ikon::tepsi_ikonu_olustur(&veri, olcek, tema)));
        }
        if let Some(ipucu) = ipucu_yaz {
            let _ = tepsi.set_tooltip(Some(ipucu));
        }
    }
    kota_menusunu_guncelle(app, durum, satirlar);
}

/// Menünün başındaki kota satırlarını ana iş parçacığında (sıralı, bekleme yok) günceller: sayı
/// ve kimlikler aynıysa yalnız metinler yazılır, değilse öğeler yeniden eklenir.
fn kota_menusunu_guncelle(app: &AppHandle, durum: &MasaustuDurum, satirlar: Vec<ikon::KotaSatiri>) {
    let (app_k, durum) = (app.clone(), durum.clone());
    let _ = app.run_on_main_thread(move || {
        let (menu, eski_ogeler, eski_satirlar) = {
            let mut g = durum.ic.lock().unwrap_or_else(|e| e.into_inner());
            if g.son_kota_satirlari == satirlar {
                return;
            }
            let Some(menu) = g.tepsi_menu.as_ref().map(|m| m.menu.clone()) else {
                return;
            };
            (
                menu,
                std::mem::take(&mut g.kota_ogeleri),
                std::mem::replace(&mut g.son_kota_satirlari, satirlar.clone()),
            )
        };
        let ayni_yapi = eski_ogeler.len() == satirlar.len()
            && eski_satirlar
                .iter()
                .zip(&satirlar)
                .all(|(a, b)| a.kimlik == b.kimlik && a.tiklanabilir == b.tiklanabilir);
        let ogeler = if ayni_yapi {
            for (oge, satir) in eski_ogeler.iter().zip(&satirlar) {
                let _ = oge.set_text(&satir.metin);
            }
            eski_ogeler
        } else {
            for oge in &eski_ogeler {
                let _ = menu.remove(oge);
            }
            let mut yeni = Vec::with_capacity(satirlar.len());
            for (sira, satir) in satirlar.iter().enumerate() {
                if let Ok(oge) = MenuItem::with_id(
                    &app_k,
                    satir.kimlik.as_str(),
                    &satir.metin,
                    satir.tiklanabilir,
                    None::<&str>,
                ) {
                    let _ = menu.insert(&oge, sira);
                    yeni.push(oge);
                }
            }
            yeni
        };
        durum
            .ic
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .kota_ogeleri = ogeler;
    });
}
