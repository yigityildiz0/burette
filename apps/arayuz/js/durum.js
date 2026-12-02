// Tek durum deposu + abonelik. Canlıda görsel tercihlerin doğruluk kaynağı Rust ayarıdır
// (ayar.js eşler); localStorage yalnız demo kipi ve açılıştaki ilk çizim için yedektir.
const ANAHTAR = "kadran.tercihler.v1";
export const VARSAYILAN = { stil: "kadran", tema: "sistem", vurgu: "mercan", yogunluk: "rahat", gosterim: "kalan", dil: "tr" };
export const SECENEK = {
  stil: ["kadran", "cubuk", "minimal", "karo"],
  tema: ["sistem", "acik", "koyu", "kontrast"],
  vurgu: ["mercan", "okyanus", "nane", "lavanta", "amber", "grafit"],
  yogunluk: ["rahat", "siki"],
  gosterim: ["kalan", "kullanilan"],
  dil: ["tr", "en", "de", "fr", "es", "pt-BR", "ru", "ja", "ko", "zh-Hans", "zh-Hant"],
};

function gecerli(t) {
  const o = { ...VARSAYILAN };
  for (const k of Object.keys(VARSAYILAN)) if (t && SECENEK[k].includes(t[k])) o[k] = t[k];
  return o;
}

export function yerelOku(anahtar, yedek) {
  try { const v = localStorage.getItem(anahtar); return v ? JSON.parse(v) : yedek; } catch { return yedek; }
}
export function yerelYaz(anahtar, deger) {
  try { localStorage.setItem(anahtar, JSON.stringify(deger)); } catch { /* özel kip ya da engelli depolama */ }
}

export const durum = {
  tercih: gecerli(yerelOku(ANAHTAR, {})),
  anlik: null,          // AnlikV2
  maliyet: null,        // MaliyetOzeti (yoksa null → bölüm gizli)
  rustAyar: null,       // ArayuzAyarlari (canlı) ya da demo kopyası
  servis: { calisiyor: true, baslatmaOnerisi: false },
  servisBilgi: null,    // ServisDurumuBilgisi (Teknik)
  seritDurum: { gorunur: false, ustte: true, gecirgen: false },
  sekme: "tumu",        // sağlayıcı sekmesi
  pencereSekme: "simdi",
  panel: null,          // açılırda "ayarlar" (hızlı görünüm paneli)
  ayarBolum: "gorunum",
  ayarArama: "",
  sifirlaOnay: false,
  lisans: null,         // { tur, metin|null }
  gecmisHavuz: null,
  gecmis: null,
  tarama: null, taraniyor: false, testler: {}, statusline: null, anahtarMesaj: {},
  duzenle: false, tasinan: null, baglam: null,
  demo: false, senaryo: "normal",
  ilkOkuma: false,
  bildirim: "", duyuru: "",
};

const aboneler = new Set();
let bekliyor = false;
export function abone(f) { aboneler.add(f); return () => aboneler.delete(f); }
export function yayinla() { aboneler.forEach((f) => f(durum)); }
export function guncelle(p) {
  Object.assign(durum, p);
  if (bekliyor) return;
  bekliyor = true;
  const calis = () => { bekliyor = false; yayinla(); };
  // Gizli pencerede rAF durur; o zaman görünür olunca çizilir (ana.js).
  if (document.visibilityState === "hidden") { bekliyor = false; return; }
  requestAnimationFrame(calis);
}

export function tercihAyarla(k, v) {
  if (!SECENEK[k] || !SECENEK[k].includes(v)) return false;
  durum.tercih = { ...durum.tercih, [k]: v };
  yerelYaz(ANAHTAR, durum.tercih);
  guncelle({});
  return true;
}

// Dışarıdan (Rust ayarı) gelen tercihler; yedek olarak yerelde de saklanır.
export function tercihDisaridan(t, kalici = true) {
  durum.tercih = gecerli({ ...durum.tercih, ...t });
  if (kalici) yerelYaz(ANAHTAR, durum.tercih);
  guncelle({});
}

// Diğer WebView'lerden gelen değişiklik (aynı origin).
window.addEventListener("storage", (e) => { if (e.key === ANAHTAR) { durum.tercih = gecerli(yerelOku(ANAHTAR, {})); guncelle({}); } });
