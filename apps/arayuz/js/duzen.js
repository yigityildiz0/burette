// Kart düzeni (sırala / gizle / sabitle), keşif "görüldü" kaydı ve kart bağlam menüsü.
// Canlıda kalıcı kayıt Rust ayarında (kartSirasi, gizliKartlar, sabitKartlar); localStorage yedek.
import { durum, guncelle, yerelOku, yerelYaz } from "./durum.js";
import { ayarYaz } from "./ayar.js";
import { canli } from "./kopru.js";
import { t } from "./i18n.js";
import { k } from "./bicim.js";
import { platformAdi } from "./veri.js";

const KART_ANAHTAR = "kadran.kartlar.v1";
const GORULEN_ANAHTAR = "kadran.gorulen.v1";
const ADI = /^[a-z0-9_]{1,40}$/;
const temiz = (l) => (Array.isArray(l) ? l.filter((x) => typeof x === "string" && ADI.test(x)).slice(0, 64) : []);

export function kartTercih() {
  const a = durum.rustAyar;
  if (canli && a && Array.isArray(a.kartSirasi)) return { kartSirasi: a.kartSirasi, gizliKartlar: a.gizliKartlar || [], sabitKartlar: a.sabitKartlar || [] };
  const y = yerelOku(KART_ANAHTAR, {}) || {};
  return { kartSirasi: temiz(y.kartSirasi), gizliKartlar: temiz(y.gizliKartlar), sabitKartlar: temiz(y.sabitKartlar) };
}

export function kartTercihKaydet(yeni) {
  const o = { kartSirasi: temiz(yeni.kartSirasi), gizliKartlar: temiz(yeni.gizliKartlar), sabitKartlar: temiz(yeni.sabitKartlar) };
  yerelYaz(KART_ANAHTAR, o);
  if (durum.rustAyar) durum.rustAyar = { ...durum.rustAyar, ...o };
  guncelle({});
  return ayarYaz(o);
}

// Sabitler üstte (kendi sıralarıyla), sonra kullanıcı sırası, sonra varsayılan (en dar önce).
export function duzenliSira(sirali, tc = kartTercih()) {
  const sira = new Map(tc.kartSirasi.map((id, i) => [id, i]));
  const sabit = new Map(tc.sabitKartlar.map((id, i) => [id, i]));
  const varsayilan = new Map(sirali.map((h, i) => [h.id, i]));
  return [...sirali].sort((a, b) => {
    const sa = sabit.has(a.id), sb = sabit.has(b.id);
    if (sa !== sb) return sa ? -1 : 1;
    const ia = sira.has(a.id) ? sira.get(a.id) : 1e6 + varsayilan.get(a.id);
    const ib = sira.has(b.id) ? sira.get(b.id) : 1e6 + varsayilan.get(b.id);
    return ia - ib;
  });
}

export const gizliMi = (id, tc = kartTercih()) => tc.gizliKartlar.includes(id);
export const sabitMi = (id, tc = kartTercih()) => tc.sabitKartlar.includes(id);

export function sabitleDegistir(id) {
  const tc = kartTercih();
  const s = tc.sabitKartlar.includes(id) ? tc.sabitKartlar.filter((x) => x !== id) : [...tc.sabitKartlar, id];
  duyur(t(s.includes(id) ? "kartlar.duyuruSabitlendi" : "kartlar.duyuruSabitKaldirildi", { ad: adBul(id) }));
  return kartTercihKaydet({ ...tc, sabitKartlar: s });
}

export function gizleDegistir(id) {
  const tc = kartTercih();
  const g = tc.gizliKartlar.includes(id) ? tc.gizliKartlar.filter((x) => x !== id) : [...tc.gizliKartlar, id];
  duyur(t(g.includes(id) ? "kartlar.duyuruGizlendi" : "kartlar.duyuruGosterildi", { ad: adBul(id) }));
  return kartTercihKaydet({ ...tc, gizliKartlar: g });
}

export function duzeniSifirla() {
  duyur(t("kartlar.varsayilanaDondu"));
  return kartTercihKaydet({ kartSirasi: [], gizliKartlar: [], sabitKartlar: [] });
}

// Kartı aynı grupta (sabit / sabit olmayan) yeni konuma taşır. kayit=false → yalnız önizleme sırası.
export function tasi(sirali, id, hedefIndeks, kayit = true) {
  const tc = kartTercih();
  const liste = duzenliSira(sirali, tc).map((h) => h.id);
  const i = liste.indexOf(id);
  if (i < 0) return null;
  const sabitSay = liste.filter((x) => tc.sabitKartlar.includes(x)).length;
  const sabit = tc.sabitKartlar.includes(id);
  const alt = sabit ? 0 : sabitSay, ust = sabit ? sabitSay - 1 : liste.length - 1;
  let j = Math.max(0, Math.min(liste.length - 1, hedefIndeks));
  const sinirda = j < alt || j > ust;
  j = Math.max(alt, Math.min(ust, j));
  liste.splice(i, 1); liste.splice(j, 0, id);
  const yeni = { ...tc, kartSirasi: liste, sabitKartlar: liste.filter((x) => tc.sabitKartlar.includes(x)) };
  if (kayit) kartTercihKaydet(yeni); else onizlemeYaz(yeni);
  return { sira: j + 1, sinirda };
}

// Klavye taşıması sürerken yalnız yerel önizleme (Rust'a bırakınca yazılır); iptalde eskisi geri konur.
export function onizlemeYaz(tc) {
  if (durum.rustAyar) durum.rustAyar = { ...durum.rustAyar, ...tc };
  yerelYaz(KART_ANAHTAR, tc);
  guncelle({});
}

let adlar = new Map();
export function adlariKaydet(liste) { adlar = new Map(liste.map((h) => [h.id, h.platform && h.ad !== platformAdi(h.platform) ? `${platformAdi(h.platform)} · ${h.ad}` : h.ad])); }
export const adBul = (id) => adlar.get(id) || id;

// Ekran okuyucu duyurusu (#duyuru, aria-live=polite).
export function duyur(m) {
  const el = document.getElementById("duyuru");
  if (!el) return;
  el.textContent = "";
  setTimeout(() => { el.textContent = m; }, 20);
}

// ---- Keşif ----
export function gorulenler() {
  const y = yerelOku(GORULEN_ANAHTAR, null) || yerelOku("cetvel.ui.gorulenHavuzlar.v1", {}) || {};
  return typeof y === "object" ? y : {};
}
export function gorulduIsaretle(idler) {
  const g = { ...gorulenler() };
  const z = new Date().toISOString();
  for (const id of idler) g[id] = z;
  const son = Object.entries(g).sort((a, b) => String(b[1]).localeCompare(String(a[1]))).slice(0, 200);
  yerelYaz(GORULEN_ANAHTAR, Object.fromEntries(son));
  guncelle({});
}

// ---- Bağlam menüsü ----
export function baglamHtml(b) {
  if (!b) return "";
  const sabit = sabitMi(b.havuz), gizli = gizliMi(b.havuz);
  const ogeler = [
    ["sabit", t(sabit ? "kartlar.sabitiKaldir" : "kartlar.sabitle")],
    ["gizle", t(gizli ? "kartlar.goster" : "kartlar.gizle")],
    ["ayrinti", t("baglamMenu.ayrintiyiAc")],
    ["yenile", t("baglamMenu.yenile")],
    ["kopyala", t("baglamMenu.degerleriKopyala")],
  ];
  return `<div class="baglam" id="baglam-menu" role="menu" aria-label="${k(t("baglamMenu.aria") + ": " + adBul(b.havuz))}" style="left:${Math.round(b.x)}px;top:${Math.round(b.y)}px">${ogeler.map(([e, m]) =>
    `<button type="button" role="menuitem" tabindex="-1" class="baglam-oge" data-baglam-eylem="${e}">${k(m)}</button>`).join("")}</div>`;
}

// Menü çizildikten sonra görünür alana kıstırır ve ilk öğeye odaklanır.
export function baglamYerlestir() {
  const m = document.getElementById("baglam-menu");
  if (!m) return;
  const r = m.getBoundingClientRect(), W = document.documentElement.clientWidth, H = innerHeight;
  if (r.right > W - 4) m.style.left = Math.max(4, W - r.width - 4) + "px";
  if (r.bottom > H - 4) m.style.top = Math.max(4, H - r.height - 4) + "px";
  if (!m.contains(document.activeElement)) { const ilk = m.querySelector("[role=menuitem]"); if (ilk) ilk.focus(); }
}

export function panoyaYaz(metin) {
  if (navigator.clipboard && navigator.clipboard.writeText) return navigator.clipboard.writeText(metin).catch(() => eskiYol(metin));
  return Promise.resolve(eskiYol(metin));
}
function eskiYol(metin) {
  const ta = document.createElement("textarea");
  ta.value = metin; ta.setAttribute("readonly", ""); ta.style.position = "fixed"; ta.style.opacity = "0";
  document.body.appendChild(ta); ta.select();
  try { document.execCommand("copy"); } catch { /* yok */ }
  ta.remove();
}

