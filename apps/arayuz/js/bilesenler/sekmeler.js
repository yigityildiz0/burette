// Sağlayıcı sekmeleri (role=tablist, gezinen tabindex, ok tuşları) + görünüm ayar paneli.
import { t, DILLER } from "../i18n.js";
import { k, yuzde } from "../bicim.js";
import { monogram } from "./simge.js";
import { kisaAd, platformAdi } from "../veri.js";
import { SECENEK } from "../durum.js";
import { degerMetni, pencereAdi } from "./kart.js";

export function saglayiciSekmeleri(pler, secili, gosterim, panelId) {
  const ogeler = [{ platform: "tumu", enDar: null, seviye: "rahat" }, ...pler];
  const tumuEnDar = pler.reduce((a, p) => (p.enDar && (!a || p.enDar.kalan < a.enDar.kalan) ? p : a), null);
  return `<div class="saglayicilar" role="tablist" aria-label="${k(t("aria.saglayicilar"))}">${ogeler.map((p) => {
    const tumu = p.platform === "tumu";
    const ref = tumu ? tumuEnDar : p;
    const dar = ref && ref.enDar;
    const oran = dar ? (gosterim === "kalan" ? dar.kalan : dar.kullanilan) : 0;
    const sec = p.platform === secili;
    const ad = tumu ? t("sekme.tumu") : platformAdi(p.platform);
    const aria = dar ? `${ad}: ${pencereAdi(dar)} ${degerMetni(dar, gosterim)}` : ad;
    return `<button type="button" role="tab" id="sk-${p.platform}" class="sekme" aria-selected="${sec}" tabindex="${sec ? 0 : -1}" aria-controls="${panelId}" data-sekme="${k(p.platform)}" aria-label="${k(aria)}" title="${k(aria)}">
${tumu ? `<span class="mono tumu" aria-hidden="true">${k(t("sekme.tumuKisa"))}</span>` : monogram(p.platform)}<span class="sk-ad">${k(tumu ? t("sekme.tumu") : kisaAd(p.platform))}</span>
<span class="sk-cizgi sev-${ref ? ref.seviye : "rahat"}${p.bayat ? " bayat" : ""}" aria-hidden="true"><span style="width:${dar ? (oran * 100).toFixed(1) : 0}%"></span></span></button>`;
  }).join("")}</div>`;
}

function secim(ad, deger, etiketFn, id) {
  return `<fieldset class="ayar-grup"><legend>${k(t("ayar." + ad))}</legend><div class="secimler" role="radiogroup" aria-label="${k(t("ayar." + ad))}">${SECENEK[ad].map((v) =>
    `<button type="button" role="radio" class="secim${ad === "vurgu" ? " vurgu-sec" : ""}" aria-checked="${v === deger}" tabindex="${v === deger ? 0 : -1}" data-tercih="${ad}" data-deger="${v}">${ad === "vurgu" ? `<i class="renk" data-v="${v}" aria-hidden="true"></i>` : ""}<span>${k(etiketFn(v))}</span></button>`).join("")}</div></fieldset>`;
}

export function ayarPaneli(tercih) {
  const dilSec = `<label class="ayar-grup dil-sec"><span class="lgd">${k(t("ayar.dil"))}</span><select data-tercih-sec="dil">${DILLER.map(([kod, ad]) => `<option value="${kod}"${kod === tercih.dil ? " selected" : ""}>${k(ad)}</option>`).join("")}</select></label>`;
  return `<div class="ayar-paneli">
${secim("stil", tercih.stil, (v) => t("stil." + v))}
${secim("tema", tercih.tema, (v) => t("tema." + v))}
${secim("vurgu", tercih.vurgu, (v) => t("vurgu." + v))}
${secim("yogunluk", tercih.yogunluk, (v) => t("yogunluk." + v))}
${secim("gosterim", tercih.gosterim, (v) => t("gosterim." + v))}
${dilSec}</div>`;
}

export const ozetYuzde = (p, g) => yuzde(g === "kalan" ? p.kalan : p.kullanilan);
