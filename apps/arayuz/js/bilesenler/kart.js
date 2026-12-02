// Havuz kartı ve pencere göstergeleri (4 stil: kadran, cubuk, minimal, karo).
import { t } from "../i18n.js";
import { k, yuzde, sure, simdi, goreli, uzunlukAdi, kompakt } from "../bicim.js";
import { monogram, seviyeSimge, SIMGE } from "./simge.js";
import { platformAdi } from "../veri.js";

const PENCERE_ANAHTAR = { "5s": "oturum", hafta: "hafta", gun: "gun", ay: "ay" };

export function pencereAdi(p) {
  if (p.alt) {
    const ana = t("pencere." + (PENCERE_ANAHTAR[p.ebeveyn] || "hafta"));
    const ad = (p.etiket.split("·").pop() || p.anahtar.slice(4)).trim() || p.anahtar.slice(4);
    return `${ana} · ${ad}`;
  }
  if (PENCERE_ANAHTAR[p.anahtar]) return t("pencere." + PENCERE_ANAHTAR[p.anahtar]);
  // Bilinmeyen anahtar ("480dk", "5dk"): servisin görünen adı öncelikli; etiket yalnız süre kısaltmasıysa
  // ("8h", "5dk", "480m") uzunluktan yerel ad üretilir ("8 saatlik").
  const e = (p.etiket || "").trim();
  if (e && !/^\d+\s*(s|sn|sec|m|min|dk|h|hr|sa|saat|d|g|gün|day|w|hafta)s?$/i.test(e)) return e;
  return uzunlukAdi(p.uzunluk) || e || p.anahtar;
}

function degerOrani(p, g) { if (!p.aktif) return 0; return g === "kalan" ? p.kalan : p.kullanilan; }
export function degerMetni(p, g) {
  if (!p.aktif) return t("durum.baslamadi");
  return t(g === "kalan" ? "deger.kalan" : "deger.kullanilan", { y: yuzde(degerOrani(p, g)) });
}
function sayiMetni(p, g) { return p.aktif ? yuzde(degerOrani(p, g)) : "–"; }
function centikOrani(p, g) {
  const b = p.tempo && p.tempo.beklenen;
  if (b == null || !p.aktif) return null;
  return g === "kalan" ? 1 - b : b;
}

export function sifirlamaMetni(p) {
  if (!p.aktif || !p.sifirlama) return "";
  return t("sifirlama", { s: sure(Date.parse(p.sifirlama) - simdi()) });
}

export function tempoParcalari(p) {
  const tp = p.tempo;
  if (!p.aktif || !tp || tp.durum === "bilinmiyor") return null;
  const y = yuzde(Math.abs(tp.fark));
  const sol = tp.durum === "planinda" ? t("tempo.planinda") : t(tp.durum === "yedekte" ? "tempo.yedekte" : "tempo.acikta", { y });
  let sag = "";
  if (tp.yeter === true) sag = t("tempo.yeter");
  else if (tp.yeter === false) {
    sag = p.kalan <= 0 ? t("tempo.bitti") : t("tempo.biter", { s: sure(Math.max(60000, (tp.bitis || simdi()) - simdi())) });
    if (tp.risk != null) sag += " · " + t("tempo.risk", { y: yuzde(tp.risk) });
  }
  const solSinif = tp.durum === "acikta" ? (tp.siddet === "guclu" ? "risk" : tp.siddet === "orta" ? "dikkat" : "") : tp.durum === "yedekte" ? "rahat" : "";
  return { sol, sag, solSinif, sagSinif: tp.yeter === false ? "risk" : "" };
}

function tempoHtml(p) {
  const tp = tempoParcalari(p);
  if (!tp) return "";
  return `<div class="tempo"><span class="t-sol ${tp.solSinif}">${k(tp.sol)}</span>${tp.sag ? `<span class="t-sag ${tp.sagSinif}">${k(tp.sag)}</span>` : ""}</div>`;
}

export function ariaCumle(p, g) {
  const tp = tempoParcalari(p);
  const sev = p.seviye !== "rahat" ? t("durum." + p.seviye) : "";
  return [pencereAdi(p), degerMetni(p, g), sev, sifirlamaMetni(p), tp && tp.sol, tp && tp.sag].filter(Boolean).join(". ");
}

function meterAttr(p, g, ad) {
  return `role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(degerOrani(p, g) * 100)}" aria-valuetext="${k(degerMetni(p, g))}" aria-label="${k(ad)}"`;
}

function cubuk(p, g, ince) {
  const o = degerOrani(p, g), c = centikOrani(p, g);
  return `<div class="cubuk${ince ? " ince" : ""}" ${meterAttr(p, g, pencereAdi(p))}><span class="dolgu" style="width:${(o * 100).toFixed(1)}%"></span>${c != null && !ince ? `<i class="centik" style="left:${(c * 100).toFixed(1)}%"></i>` : ""}</div>`;
}

function deger(p, g) {
  return `<span class="pn-deger">${seviyeSimge(p.seviye)}<span>${k(degerMetni(p, g))}</span></span>`;
}

// 270° kadran yayı (logoyla aynı geometri), tempo çentiği beklenen konumda.
function halka(p, g) {
  const o = p.aktif ? degerOrani(p, g) : 0, c = centikOrani(p, g);
  const r = 24, cx = 32, cy = 32, U = 2 * Math.PI * r * 0.75;
  const yay = `M ${cx - r * Math.SQRT1_2} ${cy + r * Math.SQRT1_2} A ${r} ${r} 0 1 1 ${cx + r * Math.SQRT1_2} ${cy + r * Math.SQRT1_2}`;
  let centik = "";
  if (c != null) {
    const a = (225 - 270 * c) * Math.PI / 180;
    const x1 = cx + (r - 6) * Math.cos(a), y1 = cy - (r - 6) * Math.sin(a), x2 = cx + (r + 6) * Math.cos(a), y2 = cy - (r + 6) * Math.sin(a);
    centik = `<line class="h-centik" x1="${x1.toFixed(2)}" y1="${y1.toFixed(2)}" x2="${x2.toFixed(2)}" y2="${y2.toFixed(2)}"/>`;
  }
  return `<div class="halka" ${meterAttr(p, g, pencereAdi(p))}>
<svg viewBox="0 0 64 64" aria-hidden="true" focusable="false"><path class="h-iz" d="${yay}"/>${o > 0.001 ? `<path class="h-dolgu" d="${yay}" stroke-dasharray="${(U * o).toFixed(2)} ${U.toFixed(2)}"/>` : ""}${centik}</svg>
<span class="h-sayi">${k(sayiMetni(p, g))}</span></div>`;
}

function altSatir(p, g) {
  return `<div class="alt-pn sev-${p.seviye}${p.aktif ? "" : " baslamadi"}" aria-label="${k(ariaCumle(p, g))}">
<div class="pn-ust"><span class="pn-ad">${k(pencereAdi(p))}</span>${deger(p, g)}</div>${cubuk(p, g, true)}</div>`;
}

function pencereHtml(p, g, stil, ayrinti) {
  const ad = k(pencereAdi(p)), sif = sifirlamaMetni(p);
  const cls = `pn sev-${p.seviye}${p.aktif ? "" : " baslamadi"}`;
  const tempo = ayrinti ? tempoHtml(p) : "";
  if (stil === "kadran") {
    return `<div class="${cls} pn-kadran">${halka(p, g)}<div class="pn-bilgi"><span class="pn-ad">${ad}</span>${deger(p, g)}${sif ? `<span class="pn-sif">${k(sif)}</span>` : ""}${tempo}</div></div>`;
  }
  if (stil === "minimal") {
    return `<div class="${cls} pn-minimal"><div class="pn-ust"><span class="pn-ad">${ad}</span><span class="pn-buyuk">${seviyeSimge(p.seviye)}${k(p.aktif ? sayiMetni(p, g) : t("durum.baslamadi"))}</span></div>${cubuk(p, g, true)}${sif ? `<span class="pn-sif">${k(sif)}</span>` : ""}${tempo}</div>`;
  }
  if (stil === "karo") {
    return `<div class="${cls} pn-karo"><span class="pn-ad">${ad}</span><span class="pn-buyuk">${seviyeSimge(p.seviye)}${k(p.aktif ? sayiMetni(p, g) : t("durum.baslamadi"))}</span>${cubuk(p, g)}${sif ? `<span class="pn-sif">${k(sif)}</span>` : ""}${tempo}</div>`;
  }
  return `<div class="${cls} pn-cubuk"><div class="pn-ust"><span class="pn-ad">${ad}</span>${deger(p, g)}</div>${cubuk(p, g)}${sif ? `<span class="pn-sif">${k(sif)}</span>` : ""}${tempo}</div>`;
}

function durumSatiri(h) {
  if (h.durum === "baglanmadi") return `<p class="kart-not">${k(t("durum.baglanmadi"))}</p>`;
  if (h.durum === "hata") return `<p class="kart-not risk">${SIMGE.hata}<span>${k(t("durum.hata"))}</span></p>`;
  if (h.durum === "bos") return `<p class="kart-not">${k(t("durum.veriYok"))}</p>`;
  if (h.durum === "kotasiz") {
    const u = h.kullanim || {};
    return `<p class="kart-not">${k(t("durum.kotasiz", { n: kompakt(u.belirtec_24s || 0), o: u.oturum_24s ?? 0 }))}</p>`;
  }
  return "";
}

function notlar(h, ayrinti) {
  const o = [];
  if (h.bayat && h.okuma) o.push(`<span class="kart-durum">${SIMGE.bayat}<span>${k(t("sonOkuma", { z: goreli(h.okuma) }))}</span></span>`);
  else if (h.gorulmuyor) o.push(`<span class="kart-durum">${k(t("durum.gorulmuyor"))}</span>`);
  if (h.durumSayfasi) {
    const ds = h.durumSayfasi;
    o.push(`<span class="kart-durum ${ds.seviye === "buyuk" ? "risk" : "dikkat"}" title="${k(ds.baglanti || "")}">${SIMGE.hata}<span>${k(t("durumSayfasi", { b: ds.baslik || "" }))}</span></span>`);
  }
  if (ayrinti && h.ebeveyn) o.push(`<span class="kart-durum">${k(t("kesif.ebeveynIpucuGuvensiz", { ebeveyn: h.ebeveynAd || h.ebeveyn }))}</span>`);
  return o.length ? `<div class="kart-ek">${o.join("")}</div>` : "";
}

function duzenCubugu(h, ad, o) {
  const sabitEt = t(o.sabit ? "kartlar.sabitiKaldir" : "kartlar.sabitle");
  return `<div class="duzen-cubuk">
<button type="button" class="ikon-dugme tutamak-dugme" data-tutamak-kart="${k(h.id)}" aria-pressed="${o.tasiniyor}" aria-label="${k(t("kartlar.tutamakAria", { ad }))}" title="${k(t("kartlar.tutamakIpucu"))}">${SIMGE.tutamak}</button>
${o.sabit ? `<span class="rozet">${k(t("kartlar.sabitRozet"))}</span>` : ""}${o.gizli ? `<span class="rozet tahmini">${k(t("kartlar.gizliRozet"))}</span>` : ""}<span class="bosluk"></span>
<button type="button" class="ikon-dugme" data-kart-sabit="${k(h.id)}" aria-pressed="${o.sabit}" aria-label="${k(sabitEt + ": " + ad)}" title="${k(sabitEt)}">${o.sabit ? SIMGE.yildizDolu : SIMGE.yildiz}</button>
<button type="button" role="switch" class="anahtar" data-kart-gizle="${k(h.id)}" aria-checked="${!o.gizli}" aria-label="${k(t("kartlar.gosterGizleAria", { ad }))}" title="${k(t(o.gizli ? "kartlar.goster" : "kartlar.gizle"))}"><span class="anahtar-iz" aria-hidden="true"></span></button></div>`;
}

// o: { gosterim, stil, ayrinti, platformGoster, duzenle, sabit, gizli, tasiniyor, yeni, acilabilir }
export function kartHtml(h, o) {
  const g = o.gosterim, stil = o.stil;
  const pp = o.ayrinti ? h.pencereler : h.pencereler.filter((p) => !p.alt);
  const ana = pp.filter((p) => !p.alt), alt = pp.filter((p) => p.alt);
  const plan = h.plan ? `<span class="rozet${h.plan.tahmini ? " tahmini" : ""}"${h.plan.tahmini ? ` title="${k(t("plan.tahmini"))}" aria-label="${k(h.plan.ad + " · " + t("plan.tahmini"))}"` : ""}>${k(h.plan.ad)}</span>` : "";
  const baslik = o.platformGoster && h.ad !== platformAdi(h.platform) ? `${platformAdi(h.platform)} · ${h.ad}` : h.ad;
  const yeni = o.yeni ? `<span class="rozet yeni">${k(t("kesif.durumYeni"))}</span>` : "";
  const sinif = `kart kart-${h.seviye}${h.bayat ? " bayat" : ""}${o.gizli ? " gizli" : ""}${o.tasiniyor ? " tasiniyor" : ""}`;
  const ac = o.acilabilir ? ` data-ayrinti="${k(h.platform)}"` : "";
  return `<article class="${sinif}" data-havuz="${k(h.id)}"${ac} tabindex="0" aria-label="${k(baslik)}">
${o.duzenle ? duzenCubugu(h, baslik, o) : ""}<header class="kart-bas">${monogram(h.platform)}<h3 class="kart-ad">${k(baslik)}</h3>${yeni}${plan}</header>${notlar(h, o.ayrinti)}
${ana.length ? `<div class="pencereler">${ana.map((p) => pencereHtml(p, g, stil, o.ayrinti)).join("")}</div>` : durumSatiri(h)}
${alt.length ? `<div class="alt-liste">${alt.map((p) => altSatir(p, g)).join("")}</div>` : ""}</article>`;
}

// Panoya kopyalanacak düz metin özet.
export function kartMetni(h, g) {
  const satir = h.pencereler.map((p) => [pencereAdi(p), degerMetni(p, g), sifirlamaMetni(p)].filter(Boolean).join(", "));
  const bas = `${platformAdi(h.platform)} · ${h.ad}${h.plan ? " (" + h.plan.ad + ")" : ""}`;
  return [bas, ...(satir.length ? satir : [durumMetni(h)])].join("\n");
}
function durumMetni(h) {
  if (h.durum === "baglanmadi") return t("durum.baglanmadi");
  if (h.durum === "hata") return t("durum.hata");
  if (h.durum === "kotasiz") { const u = h.kullanim || {}; return t("durum.kotasiz", { n: kompakt(u.belirtec_24s || 0), o: u.oturum_24s ?? 0 }); }
  return t("durum.veriYok");
}
