// Geniş pencere: Şimdi / Geçmiş / Bağla / Ayarlar.
import { t } from "../i18n.js";
import { k, saatKisa, yuzde } from "../bicim.js";
import { saglayiciSekmeleri } from "../bilesenler/sekmeler.js";
import { ustBar, servisUyari, govdeHtml } from "./acilir.js";
import { baglaHtml } from "./bagla.js";
import { ayarlarHtml } from "./ayarlar.js";
import { platformAdi, esik } from "../veri.js";

const SEKMELER = ["simdi", "gecmis", "bagla", "ayarlar"];
export const pencereSekmesiGecerli = (s) => SEKMELER.includes(s);

function anaSekmeler(secili) {
  return `<div class="ana-sekmeler" role="tablist" aria-label="${k(t("aria.bolumler"))}">${SEKMELER.map((s) =>
    `<button type="button" role="tab" id="ps-${s}" class="ana-sekme" aria-selected="${s === secili}" tabindex="${s === secili ? 0 : -1}" aria-controls="pgovde" data-psekme="${s}">${k(t("sekme." + s))}</button>`).join("")}</div>`;
}

// Geçmiş: ≥30 puanlık ani düşüş = sıfırlama.
function metrikler(o, deg) {
  const v = o.map(deg);
  const tepe = Math.max(...o.map((s) => s.kullanilan));
  const ort = o.reduce((a, s) => a + s.kullanilan, 0) / o.length;
  let sifir = 0;
  for (let i = 1; i < o.length; i++) if (o[i - 1].kullanilan - o[i].kullanilan >= 0.3) sifir++;
  return [["gecmis.tepe", yuzde(tepe)], ["gecmis.ortalama", yuzde(ort)], ["gecmis.sifirlamaSayisi", String(sifir)], ["gecmis.son", yuzde(v[v.length - 1])]];
}

function gecmisGrafik(d, m) {
  const adaylar = m.sirali.filter((h) => h.enDar);
  if (!adaylar.length) return `<p class="bos-not">${k(t("gecmis.yok"))}</p>`;
  const sec = adaylar.find((h) => h.id === d.gecmisHavuz) || adaylar[0];
  const secici = `<div class="gecmis-secici" role="group" aria-label="${k(t("gecmis.havuzSec"))}">${adaylar.map((h) => `<button type="button" class="secim" aria-pressed="${h.id === sec.id}" data-gecmis="${k(h.id)}">${k(platformAdi(h.platform) + " · " + h.ad)}</button>`).join("")}</div>`;
  const o = d.gecmis && d.gecmis.havuz === sec.id ? d.gecmis.ornekler : null;
  if (!o) return secici + `<p class="bos-not" role="status">${k(t("gecmis.yukleniyor"))}</p>`;
  if (o.length < 2) return secici + `<p class="bos-not">${k(t("gecmis.yok"))}</p>`;
  const W = 760, H = 220, P = 36, g = d.tercih.gosterim;
  const t0 = o[0].zaman, t1 = o[o.length - 1].zaman;
  const x = (z) => P + ((z - t0) / Math.max(1, t1 - t0)) * (W - 2 * P);
  const y = (v) => H - P - v * (H - 2 * P);
  const deg = (s) => (g === "kalan" ? s.kalan : s.kullanilan);
  const yol = o.map((s, i) => `${i ? "L" : "M"}${x(s.zaman).toFixed(1)} ${y(deg(s)).toFixed(1)}`).join(" ");
  const izgara = [0, 0.25, 0.5, 0.75, 1].map((v) => `<line class="izgara" x1="${P}" x2="${W - P}" y1="${y(v)}" y2="${y(v)}"/><text class="eksen" x="${P - 6}" y="${y(v) + 4}" text-anchor="end">${k(yuzde(v))}</text>`).join("");
  const saatler = [0, 0.25, 0.5, 0.75, 1].map((f) => { const z = t0 + f * (t1 - t0); return `<text class="eksen" x="${x(z)}" y="${H - 10}" text-anchor="${f === 0 ? "start" : f === 1 ? "end" : "middle"}">${k(saatKisa(z))}</text>`; }).join("");
  const e = esik(sec.platform, sec.enDar.anahtar, d.rustAyar);
  const ey = y(g === "kalan" ? e : 1 - e);
  const esikCizgi = `<line class="g-esik" x1="${P}" x2="${W - P}" y1="${ey.toFixed(1)}" y2="${ey.toFixed(1)}" stroke-dasharray="5 4"/>`;
  const son = o[o.length - 1];
  const aria = t("gecmis.aria", { ad: sec.ad, d: yuzde(deg(son)) });
  const met = metrikler(o, deg).map(([a, v]) => `<div class="g-metrik"><span>${k(t(a))}</span><b>${k(v)}</b></div>`).join("");
  return `${secici}<figure class="gecmis-kutu"><figcaption>${k(t("gecmis.baslik"))} · ${k(t("gosterim." + g))} · <span class="g-esik-ad">${k(t("gecmis.esik", { esik: yuzde(e) }))}</span></figcaption>
<svg class="gecmis-svg" viewBox="0 0 ${W} ${H}" role="img" aria-label="${k(aria)}">${izgara}${saatler}${esikCizgi}<path class="g-cizgi" d="${yol}"/><circle class="g-nokta" cx="${x(son.zaman)}" cy="${y(deg(son))}" r="4"/></svg>
<div class="g-metrikler">${met}</div></figure>`;
}

export function pencereHtml(d, m) {
  let govde;
  if (d.pencereSekme === "gecmis") govde = gecmisGrafik(d, m);
  else if (d.pencereSekme === "bagla") govde = baglaHtml(d, m);
  else if (d.pencereSekme === "ayarlar") govde = ayarlarHtml(d, m);
  else govde = `${m.liste.length ? saglayiciSekmeleri(m.platformlar, d.sekme, d.tercih.gosterim, "pgovde") : ""}<div class="simdi-govde">${govdeHtml(d, m, { ayrintiTumu: true })}</div>`;
  return {
    ust: ustBar(d, `<span class="slogan">${k(t("slogan"))}</span>`) + servisUyari(d),
    sekmeler: anaSekmeler(d.pencereSekme),
    govde,
    alt: `<span class="guncel">${k(t("kisayollar"))}</span>`,
  };
}
