// Demo çubuğu (yalnız demo kipinde, sağ üstte): yüzey, dil, stil, tema, senaryo. GitHub Pages canlı demosu için.
import { t, DILLER } from "./i18n.js";
import { k } from "./bicim.js";
import { SECENEK } from "./durum.js";
import { SENARYOLAR } from "./demo.js";

function sec(ad, etiket, deger, secenekler, veri) {
  const id = "dc-" + ad;
  return `<label class="dc-oge" for="${id}"><span>${k(etiket)}</span><select id="${id}" ${veri}>${secenekler.map(([v, m]) => `<option value="${k(v)}"${v === deger ? " selected" : ""}>${k(m)}</option>`).join("")}</select></label>`;
}

export function demoCubukHtml(d, yuzey) {
  const tc = d.tercih;
  return `<div class="demo-cubuk" role="group" aria-label="${k(t("demoCubuk.baslik"))}"><strong class="dc-baslik">${k(t("demoCubuk.baslik"))}</strong>
${sec("yuzey", t("demoCubuk.yuzey"), yuzey, ["acilir", "pencere", "serit"].map((v) => [v, t("demoCubuk.yuzeyler." + v)]), 'data-demo-yuzey')}
${sec("dil", t("ayar.dil"), tc.dil, DILLER, 'data-tercih-sec="dil"')}
${sec("stil", t("ayar.stil"), tc.stil, SECENEK.stil.map((v) => [v, t("stil." + v)]), 'data-tercih-sec="stil"')}
${sec("tema", t("ayar.tema"), tc.tema, SECENEK.tema.map((v) => [v, t("tema." + v)]), 'data-tercih-sec="tema"')}
${sec("senaryo", t("demoCubuk.senaryo"), d.senaryo, SENARYOLAR.map((v) => [v, t("demoCubuk.senaryolar." + v)]), 'data-demo-senaryo')}</div>`;
}
