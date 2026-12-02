// Sayı, süre, para biçimi. Kısa süre birimleri sözlükten (birim.sn/dk/sa/g: "14 sa 19 dk"),
// sözlükte yoksa Intl kısa birim. Demo kipinde saat örnek anlığın zamanına kaydırılır.
let ofset = 0;
export function saatKaydir(hedefMs) { ofset = hedefMs - Date.now(); }
export const simdi = () => Date.now() + ofset;

let dil = "tr", ceviri = null;
const onbellek = new Map();
export function dilAyarla(d, tFn) { dil = d; ceviri = tFn || null; onbellek.clear(); }
function nf(anahtar, se) {
  if (!onbellek.has(anahtar)) {
    try { onbellek.set(anahtar, new Intl.NumberFormat(dil, se)); } catch { onbellek.set(anahtar, new Intl.NumberFormat("en", se)); }
  }
  return onbellek.get(anahtar);
}

export function yuzde(o) {
  if (typeof o !== "number" || !isFinite(o)) return "–";
  return nf("y", { style: "percent", maximumFractionDigits: 0 }).format(Math.max(0, Math.min(1, o)));
}
export const para = (u) => nf("p" + (u < 10 ? 2 : 0), { style: "currency", currency: "USD", maximumFractionDigits: u < 10 ? 2 : 0, minimumFractionDigits: u < 10 ? 2 : 0 }).format(u || 0);
export const kompakt = (n) => nf("k", { notation: "compact", maximumFractionDigits: 1 }).format(n || 0);
export const sayi = (n) => nf("s", {}).format(n || 0);

const INTL_BIRIM = { sn: "second", dk: "minute", sa: "hour", g: "day" };
// Sözlükteki şablon ("{n} sa"); yoksa Intl kısa biçim.
function birim(b, n, onek = "birim.") {
  const yol = onek + b;
  const m = ceviri ? ceviri(yol, { n: sayi(n) }) : yol;
  if (m && m !== yol) return m;
  return nf("u" + b, { style: "unit", unit: INTL_BIRIM[b], unitDisplay: "short", maximumFractionDigits: 0 }).format(n);
}

// Kalan süre: "4 g 11 sa", "14 sa 19 dk", "12 dk", "45 sn"
export function sure(ms) {
  if (!isFinite(ms)) return "–";
  if (ms < 59500) return birim("sn", Math.max(0, Math.round(ms / 1000)));
  const dk = Math.round(ms / 60000);
  const g = Math.floor(dk / 1440), sa = Math.floor((dk % 1440) / 60), d = dk % 60;
  if (g > 0) return sa ? `${birim("g", g)} ${birim("sa", sa)}` : birim("g", g);
  if (sa > 0) return d ? `${birim("sa", sa)} ${birim("dk", d)}` : birim("sa", sa);
  return birim("dk", d);
}

// Bilinmeyen pencere adı uzunluktan: 480 dk → "8 saatlik", 5 → "5 dakikalık", 2880 → "2 günlük".
export function uzunlukAdi(dk) {
  if (!dk) return "";
  if (dk < 60 || dk % 60) return birim("dk", dk, "pencere.uzunluk.");
  if (dk < 1440 || dk % 1440) return birim("sa", dk / 60, "pencere.uzunluk.");
  return birim("g", dk / 1440, "pencere.uzunluk.");
}

export function goreli(isoYaMs) {
  const t = typeof isoYaMs === "number" ? isoYaMs : Date.parse(isoYaMs);
  if (!isFinite(t)) return "";
  const sn = Math.round((t - simdi()) / 1000);
  const rtf = onbellek.get("rtf") || (() => { let r; try { r = new Intl.RelativeTimeFormat(dil, { numeric: "auto", style: "short" }); } catch { r = new Intl.RelativeTimeFormat("en", { style: "short" }); } onbellek.set("rtf", r); return r; })();
  const a = Math.abs(sn);
  if (a < 60) return rtf.format(0, "minute");
  if (a < 3600) return rtf.format(Math.round(sn / 60), "minute");
  if (a < 86400) return rtf.format(Math.round(sn / 3600), "hour");
  return rtf.format(Math.round(sn / 86400), "day");
}

export function tarihKisa(iso) {
  try { return new Intl.DateTimeFormat(dil, { day: "numeric", month: "short" }).format(new Date(iso + "T12:00:00")); } catch { return iso; }
}
export function saatKisa(ms) {
  try { return new Intl.DateTimeFormat(dil, { hour: "2-digit", minute: "2-digit" }).format(new Date(ms)); } catch { return ""; }
}
export function tarihSaat(isoYaMs) {
  const t = typeof isoYaMs === "number" ? isoYaMs : Date.parse(isoYaMs);
  if (!isFinite(t)) return "";
  try { return new Intl.DateTimeFormat(dil, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }).format(new Date(t)); } catch { return ""; }
}
export function saatEtiketi(h) {
  try { return new Intl.DateTimeFormat(dil, { hour: "2-digit", minute: "2-digit" }).format(new Date(2026, 0, 1, h, 0)); } catch { return String(h).padStart(2, "0") + ":00"; }
}

const KACIS = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
export const k = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => KACIS[c]);

// Arama için sadeleştirme: küçük harf (dile göre), aksansız, ı→i.
export function araNormal(s) {
  let x = String(s || "");
  try { x = x.toLocaleLowerCase(dil); } catch { x = x.toLowerCase(); }
  return x.normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ı/g, "i");
}
