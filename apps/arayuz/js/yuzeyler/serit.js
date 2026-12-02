// Şerit (520×44): en dar ≤4 havuz çipi, +N, açılıra dön.
import { t } from "../i18n.js";
import { k, yuzde } from "../bicim.js";
import { logo, monogram, seviyeSimge, SIMGE } from "../bilesenler/simge.js";
import { kisaAd } from "../veri.js";
import { degerMetni, pencereAdi } from "../bilesenler/kart.js";

export function seritHtml(d, m, adet) {
  const g = d.tercih.gosterim;
  const hs = m.duzenli.filter((h) => h.enDar && !h.gorulmuyor && !m.tc.gizliKartlar.includes(h.id));
  const sigar = Math.max(1, Math.min(4, adet));
  const gor = hs.slice(0, sigar), fazla = hs.length - gor.length;
  const cipler = gor.map((h) => {
    const p = h.enDar, o = g === "kalan" ? p.kalan : p.kullanilan;
    const aria = `${h.ad}, ${pencereAdi(p)}: ${degerMetni(p, g)}`;
    return `<span class="cip sev-${p.seviye}${h.bayat ? " bayat" : ""}" role="img" aria-label="${k(aria)}" title="${k(aria)}">${monogram(h.platform)}<span class="cip-ad">${k(kisaAd(h.platform))}</span>${seviyeSimge(p.seviye)}<b>${k(yuzde(o))}</b><span class="cip-cubuk" aria-hidden="true"><span style="width:${(o * 100).toFixed(1)}%"></span></span></span>`;
  }).join("");
  return `<div class="serit" role="region" aria-label="Kadran">${d.seritDurum && d.seritDurum.gecirgen ? "" : `<span class="tutamak" data-tutamak aria-hidden="true">${SIMGE.tutamak}</span>`}${logo(18)}
<div class="cipler">${cipler || `<span class="cip-bos">${k(t("bos.baslik"))}</span>`}${fazla > 0 ? `<span class="cip arti" title="${k(t("serit.fazla", { n: fazla }))}">+${fazla}</span>` : ""}</div>
<button type="button" class="ikon-dugme" data-eylem="acilir" aria-label="${k(t("eylem.ac"))}" title="${k(t("eylem.ac"))}">${SIMGE.genislet}</button></div>`;
}
