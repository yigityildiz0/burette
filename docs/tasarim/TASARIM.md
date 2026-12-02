# Kadran arayüzü: tasarım notu

Bağımlılıksız ES modülleri + CSS; derleme adımı yok. Mantık Rust'ta (tempo, plan, pencere seçimi), arayüz ince çizicidir.

## Yüzeyler (`index.html?yuzey=`)
| Yüzey | Boyut | İçerik |
|---|---|---|
| `acilir` | 340×540 | Sağlayıcı sekmeleri (Tümü + platformlar), kartlar, maliyet, hızlı Görünüm paneli |
| `pencere` | ≥720×540 | Şimdi / Geçmiş / Bağla / Ayarlar |
| `serit` | 520×44 | En dar ≤4 limit çipi, `+N`; geçirgen kipte tutamak yok |

Tauri yoksa (tarayıcı, GitHub Pages) kendiliğinden demo kipi açılır; sağ üstte demo çubuğu (yüzey, dil, stil, tema, senaryo). `sol=1` ya da `cubuk=0` çubuğu gizler.

## Görsel dil
- 4 stil (`kadran` 270° yay + tempo çentiği, `cubuk`, `minimal`, `karo`) × 4 kip (`sistem`, `acik`, `koyu`, `kontrast`) × 6 vurgu (mercan, okyanus, nane, lavanta, amber, grafit) × 2 yoğunluk.
- Renkler `stil/token.css` içinde değişken; `html[data-mod|data-vurgu|data-stil|data-yogunluk]`.
- Durum renk + simgeyle (dikkat üçgen, risk sekizgen); renk tek başına anlam taşımaz.
- Yazı: gömülü Inter, dış CDN yok.

## Veri ve ayar akışı
- Canlıda doğruluk kaynağı Rust: `ayarlar_al` / `ayar_kaydet` (yalnız değişen anahtar, sıralı kuyruk, hata varsa hiçbir alan yazılmaz). Görsel tercih eşlemi: `stil↔gorselStil`, `vurgu↔renkTemasi`, `tema↔kip`, `gosterim↔degerYonu`, `yogunluk`, `dil`.
- localStorage yalnız yedek/demo: `kadran.tercihler.v1`, `kadran.kartlar.v1`, `kadran.gorulen.v1`.
- Açılış sırası: dinleyiciler → `ayarlar_al` → `servis_durumu` → `anlik_al` → `serit_durumu_al` → `maliyet_oku` (yoksa maliyet gizli).
- Tempo `anlik.json`'dan; yoksa `js/tempo.js` aynı formülle yedek hesaplar.

## Etkileşim ve erişilebilirlik
- Sekmeler `role=tablist`, seçimler `role=radiogroup`, anahtarlar `role=switch`; ok/Home/End gezinmesi.
- Kart düzeni: Düzenle → tutamak (Space al/bırak, oklar taşı, Esc iptal; fareyle sürükle), sabitle, gizle. Bağlam menüsü: sağ tık, Shift+F10, Menü tuşu.
- Kısayollar: R yenile, Esc kapat, Enter genişlet, Ctrl+F ayar ara, ↑/↓ kartlar arası.
- `forced-colors` ve `prefers-reduced-motion` desteklenir; duyurular `#duyuru` (aria-live).
- Taşma kuralı: metin kırpılmaz, `min-width:0` + `overflow-wrap:anywhere`; dar kapta düzen değişir (container query).

## Araçlar (paket dışında tutulmalı)
- `node araclar/arayuz/kadran_tasma.mjs [--hizli]`: 11 dil × 4 stil × açık/koyu × tüm yüzey/senaryo; sayfa içi denetim (`?denetim=tum`).
- `node araclar/arayuz/kadran_ekran.mjs [--cikti=KLASÖR]`: 2× ekran görüntüleri.
- `python araclar/arayuz/dil_denetle.py`: 11 sözlük aynı anahtar/yer tutucu; koddaki `t("...")` anahtarları ve Rust hata türleri sözlükte.
