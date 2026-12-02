// Taşma denetimi (yalnız ?denetim=1). Sonucu document.title ve #denetim-sonuc'a yazar.
// Ölçütler eski tasma_testi.mjs ile aynı aileden: sayfa yatay taşma, kırpılma, dikey kırpılma, kutudan taşma,
// görünüm dışı, metin binmesi, SVG metin taşması, konsol hatası, dil yüklenmedi.
const hatalar = [];
const eskiHata = console.error;
console.error = (...a) => { hatalar.push("konsol: " + a.join(" ").slice(0, 120)); eskiHata.apply(console, a); };
addEventListener("error", (e) => hatalar.push("js: " + (e.message || "?")));

const KUTU = ".kart,.maliyet,.pn-karo,.cip,.secim,.sekme,.ana-sekme,.uyari,.metin-dugme,.serit,.kabuk,.bagla-kart,.ayar-kart,.ayar-satir,.baglam,.kesif,.duzen-not,.demo-cubuk,.test-sonuc,.durum-rozet,.lisans-kutu,.g-metrik,.kaynak-tablo,.ayar-menu";
const ad = (e) => (e.className && typeof e.className === "string" ? "." + e.className.split(" ")[0] : e.tagName.toLowerCase()) + (e.textContent ? ` "${e.textContent.trim().slice(0, 30)}"` : "");

function yaprakMetinler(kok) {
  const o = [];
  const w = document.createTreeWalker(kok, NodeFilter.SHOW_TEXT);
  while (w.nextNode()) {
    const n = w.currentNode;
    if (!n.textContent.trim() || n.parentElement.closest("svg title,[hidden],.gizli-etiket,option")) continue;
    const r = document.createRange(); r.selectNodeContents(n);
    const kap = n.parentElement.closest(".govde");
    const kr = kap ? kap.getBoundingClientRect() : null;
    for (let b of r.getClientRects()) {
      if (kr) { const l = Math.max(b.left, kr.left), t = Math.max(b.top, kr.top), rr = Math.min(b.right, kr.right), bb = Math.min(b.bottom, kr.bottom); if (rr - l <= 0.5 || bb - t <= 0.5) continue; b = { left: l, top: t, right: rr, bottom: bb }; }
      if (b.right - b.left > 0.5 && b.bottom - b.top > 0.5) o.push({ b, e: n.parentElement });
    }
  }
  return o;
}

import { durum, yayinla } from "./durum.js";
import { dilYukle } from "./i18n.js";

function bitir(sonuc) {
  const pre = document.createElement("pre"); pre.id = "denetim-sonuc"; pre.hidden = true; pre.textContent = JSON.stringify(sonuc);
  document.body.appendChild(pre);
  document.title = sonuc.length ? `DENETIM:HATA:${sonuc.length}` : "DENETIM:TAMAM";
}

export async function denetle() {
  await document.fonts.ready;
  await new Promise((r) => setTimeout(r, 400));
  bitir(olc());
}

// Tek sayfada 11 dil × 4 stil × 2 tema (yeniden yükleme yok).
export async function denetleTum() {
  await document.fonts.ready;
  const o = [];
  for (const dil of ["tr", "en", "de", "fr", "es", "pt-BR", "ru", "ja", "ko", "zh-Hans", "zh-Hant"]) {
    await dilYukle(dil);
    for (const stil of ["kadran", "cubuk", "minimal", "karo"]) for (const tema of ["acik", "koyu"]) {
      durum.tercih = { ...durum.tercih, dil, stil, tema };
      yayinla();
      await new Promise((r) => setTimeout(r, 30));
      for (const h of olc(dil)) o.push(`${dil} ${stil} ${tema}: ${h}`);
    }
  }
  bitir([...new Set(o)]);
}

function olc(isteDil) {
  const s = [];
  const W = document.documentElement.clientWidth, H = innerHeight;
  if (document.documentElement.scrollWidth > W + 1) s.push(`sayfa yatay taşma ${document.documentElement.scrollWidth}>${W}`);
  isteDil = isteDil || new URLSearchParams(location.search).get("dil");
  if (!document.documentElement.dataset.dilYuklendi || (isteDil && document.documentElement.dataset.dilYuklendi !== isteDil)) s.push("dil yüklenmedi");
  for (const e of document.querySelectorAll("#uygulama *")) {
    const cs = getComputedStyle(e);
    if (cs.display === "none" || cs.visibility === "hidden" || e.closest(".gizli-etiket")) continue;
    const scrollKap = /(auto|scroll)/.test(cs.overflowY) || /(auto|scroll)/.test(cs.overflowX);
    if (!scrollKap && e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0 && !(e instanceof SVGElement)) s.push("kırpılma " + ad(e));
    if (!scrollKap && cs.overflowY === "hidden" && e.scrollHeight > e.clientHeight + 1 && e.clientHeight > 0) s.push("dikey kırpılma " + ad(e));
    const r = e.getBoundingClientRect();
    if (r.width && (r.right > W + 1 || r.left < -1)) s.push("görünüm dışı " + ad(e));
  }
  for (const k of document.querySelectorAll(KUTU)) {
    const kr = k.getBoundingClientRect();
    for (const c of k.querySelectorAll("*")) {
      const r = c.getBoundingClientRect();
      if (!r.width || getComputedStyle(c).position === "absolute" && c.classList.contains("centik")) continue;
      if (r.left < kr.left - 1 || r.right > kr.right + 1) { s.push("kutudan taşma " + ad(c) + " in " + ad(k)); break; }
    }
  }
  const m = yaprakMetinler(document.getElementById("uygulama"));
  for (let i = 0; i < m.length; i++) for (let j = i + 1; j < m.length; j++) {
    const a = m[i].b, b = m[j].b;
    if (m[i].e === m[j].e) continue;
    if (m[i].e.contains(m[j].e) || m[j].e.contains(m[i].e)) continue;
    // Üst katman (bağlam menüsü) alttaki metnin üstüne bilerek biner.
    if (!!m[i].e.closest(".baglam") !== !!m[j].e.closest(".baglam")) continue;
    const ox = Math.min(a.right, b.right) - Math.max(a.left, b.left), oy = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
    if (ox > 1 && oy > 2) s.push(`metin binmesi ${ad(m[i].e)} × ${ad(m[j].e)}`);
  }
  for (const tx of document.querySelectorAll("svg text")) {
    const sv = tx.ownerSVGElement.getBoundingClientRect(), r = tx.getBoundingClientRect();
    if (r.left < sv.left - 1 || r.right > sv.right + 1) s.push("svg metin taşma " + tx.textContent);
  }
  return [...new Set([...s, ...hatalar.splice(0)])];
}
