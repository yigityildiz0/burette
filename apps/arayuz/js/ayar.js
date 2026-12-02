// Rust ayarları (ArayuzAyarlari, camelCase) ile köprü. Kural: yalnız değişen anahtarlar,
// sıralı kuyruk, Rust yanıtı tek doğruluk kaynağı (hata varsa hiçbir alan yazılmaz).
// Demo kipinde aynı alanlar bellekteki bir kopyada tutulur; ayar ekranları tarayıcıda da çalışır.
import { durum, guncelle, tercihDisaridan } from "./durum.js";
import { canli, cagir, hataMetni } from "./kopru.js";

// Rust varsayılanlarının aynası (kadran-depo ayarlar.rs, komutlar.rs arayuz_ayarlari_uret).
export const DEMO_AYAR = {
  kartSirasi: [], gizliKartlar: [], sabitKartlar: [], pencereBostaSn: 60,
  dil: "tr", renkTemasi: "mercan", kip: "sistem", degerYonu: "kalan", gorselStil: "kadran", yogunluk: "rahat", tema: "kagit",
  windowsIleBaslat: false, tepsiyeKucult: true, agyOkuma: "kapali",
  bildirimEtkin: true, tahminBildirimi: true, esikBildirimi: true, krediBildirimi: true, bayatBildirimi: true, sifirlandiBildirimi: true,
  sessizSaatler: true, sessizBaslangic: 0, sessizBitis: 8,
  claude5sEsik: 15, claudeHaftaEsik: 30, digerEsik: 20,
  servisPort: 43117, otomatikPort: true,
  codexEtkin: true, codexEtkinDk: 2, codexBostaDk: 15, deepseekEtkin: false, opencodeEtkin: true, dshEtkin: false,
  platformEsikleri: {}, sessizPlatformlar: [],
  maliyetTarayici: true, kayipKotaBildirimi: true, kayipKotaEsikYuzde: 25,
  uyari: null,
};

// Tercih (arayüz) ↔ Rust alanı.
const ESLEM = [["stil", "gorselStil"], ["yogunluk", "yogunluk"], ["vurgu", "renkTemasi"], ["tema", "kip"], ["gosterim", "degerYonu"], ["dil", "dil"]];
const ESKI_RENK = { terakota: "mercan", adacayi: "nane", karbon: "grafit" };

export const ayar = () => durum.rustAyar || DEMO_AYAR;

// Rust'tan gelen ayarı uygular; görsel tercihleri Rust'a göre kurar. Dil değiştiyse true döner.
export function rustAyarUygula(a) {
  if (!a) return false;
  durum.rustAyar = a;
  const t = {};
  for (const [tk, rk] of ESLEM) if (a[rk] != null) t[tk] = tk === "vurgu" ? (ESKI_RENK[a[rk]] || a[rk]) : a[rk];
  const dilDegisti = t.dil && t.dil !== durum.tercih.dil;
  tercihDisaridan(t);
  return dilDegisti;
}

export function tercihtenGuncelleme(ad, deger) {
  const e = ESLEM.find(([tk]) => tk === ad);
  return e ? { [e[1]]: deger } : null;
}

let kuyruk = Promise.resolve();
let hataBildir = () => {};
export function hataBildiriciAyarla(f) { hataBildir = f; }

// Demo doğrulaması (Rust guncelleme_uygula'nın özü): geçersizse hiçbir alan yazılmaz.
function demoDogrula(g) {
  const ar = (v, a, b) => v == null || (Number.isInteger(v) && v >= a && v <= b);
  if (!ar(g.kayipKotaEsikYuzde, 5, 90)) return "kayıp kota eşiği %5-90";
  for (const n of ["claude5sEsik", "claudeHaftaEsik", "digerEsik"]) if (!ar(g[n], 1, 99)) return "eşik %1-%99";
  if (!ar(g.codexEtkinDk, 1, 2)) return "1-2 dk";
  if (!ar(g.codexBostaDk, 10, 15)) return "10-15 dk";
  for (const n of ["sessizBaslangic", "sessizBitis"]) if (!ar(g[n], 0, 23)) return "0-23";
  if (g.servisPort != null && g.servisPort !== 0 && !ar(g.servisPort, 1024, 65535)) return "port 0 | 1024-65535";
  if (g.platformEsikleri && Object.values(g.platformEsikleri).some((v) => !ar(v, 1, 99))) return "eşik %1-%99";
  return null;
}

// Güncellemeyi sıraya sokar; dönüş: yeni ayar ya da hata durumunda null.
export function ayarYaz(g) {
  if (!g || !Object.keys(g).length) return Promise.resolve(null);
  const is = kuyruk.then(async () => {
    if (!canli) {
      const h = demoDogrula(g);
      if (h) { hataBildir(h); guncelle({}); return null; }
      const yeni = { ...ayar(), ...g };
      if (g.sessizSaatler != null && g.sessizBaslangic == null) { yeni.sessizBaslangic = 0; yeni.sessizBitis = g.sessizSaatler ? 8 : 0; }
      yeni.sessizSaatler = yeni.sessizBaslangic !== yeni.sessizBitis;
      durum.rustAyar = yeni;
      guncelle({});
      return yeni;
    }
    try {
      const a = await cagir("ayar_kaydet", { guncelleme: g });
      const dil = rustAyarUygula(a);
      guncelle({});
      return dil ? { ...a, _dilDegisti: true } : a;
    } catch (e) { hataBildir(hataMetni(e)); guncelle({}); return null; }
  });
  kuyruk = is.catch(() => null);
  return is;
}

export async function ayarlariSifirla() {
  if (!canli) { durum.rustAyar = { ...DEMO_AYAR }; guncelle({}); return durum.rustAyar; }
  try { const a = await cagir("ayarlari_sifirla"); rustAyarUygula(a); guncelle({}); return a; }
  catch (e) { hataBildir(hataMetni(e)); return null; }
}

// Bildirim eşiği varsayılanı (Rust BildirimAyari::esik_orani ile aynı aile).
export function genelEsik(platform) {
  const a = ayar();
  return platform === "claude" ? a.claudeHaftaEsik : a.digerEsik;
}
