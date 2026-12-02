// Sözlük: diller/<kod>.json. Eksik anahtar → Türkçe → anahtarın kendisi.
import { dilAyarla } from "./bicim.js";

let aktif = {}, tr = {};
export let dilKodu = "tr";
export const DILLER = [
  ["tr", "Türkçe"], ["en", "English"], ["de", "Deutsch"], ["fr", "Français"], ["es", "Español"],
  ["pt-BR", "Português (Brasil)"], ["ru", "Русский"], ["ja", "日本語"], ["ko", "한국어"],
  ["zh-Hans", "简体中文"], ["zh-Hant", "繁體中文"],
];

async function getir(kod) {
  const y = await fetch(new URL(`../diller/${kod}.json`, import.meta.url), { cache: "no-store" });
  if (!y.ok) throw new Error(kod);
  return y.json();
}

export async function dilYukle(kod) {
  if (!Object.keys(tr).length) { try { tr = await getir("tr"); } catch { tr = {}; } }
  try { aktif = kod === "tr" ? tr : await getir(kod); dilKodu = kod; } catch { aktif = tr; dilKodu = "tr"; }
  dilAyarla(dilKodu, t);
  document.documentElement.lang = dilKodu;
  document.documentElement.dataset.dilYuklendi = dilKodu;
}

function bul(s, yol) { return yol.split(".").reduce((o, p) => (o && typeof o === "object" ? o[p] : undefined), s); }

export function t(yol, d) {
  let m = bul(aktif, yol);
  if (typeof m !== "string") m = bul(tr, yol);
  if (typeof m !== "string") m = yol;
  if (d) m = m.replace(/\{(\w+)\}/g, (_, a) => (d[a] ?? ""));
  return m;
}
