// Maliyet bölümü (API eşdeğeri). Veri yoksa boş döner → bölüm gizli.
import { t } from "../i18n.js";
import { k, para, kompakt, yuzde, tarihKisa } from "../bicim.js";
import { platformAdi } from "../veri.js";

function grafik(gunluk) {
  const g = gunluk.slice(-31);
  if (!g.length) return "";
  const max = Math.max(...g.map((x) => x.usd), 0.01);
  const W = 310, H = 56, w = W / 31;
  const tepe = g.reduce((a, b) => (b.usd > a.usd ? b : a));
  const cubuklar = g.map((x, i) => {
    const h = Math.max(1, (x.usd / max) * (H - 4));
    return `<rect class="${i === g.length - 1 ? "bugun" : ""}" x="${(i * w + 1).toFixed(1)}" y="${(H - h).toFixed(1)}" width="${(w - 2).toFixed(1)}" height="${h.toFixed(1)}" rx="1.5"><title>${k(tarihKisa(x.tarih) + " · " + para(x.usd))}</title></rect>`;
  }).join("");
  const ozet = t("maliyet.grafikAria", { g: tarihKisa(tepe.tarih), u: para(tepe.usd) });
  return `<figure class="m-grafik"><figcaption>${k(t("maliyet.grafik"))}</figcaption><svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="${k(ozet)}">${cubuklar}</svg></figure>`;
}

export function maliyetHtml(ozet, platform, kompaktMi = false) {
  const p = ozet && ozet.platformlar && ozet.platformlar[platform];
  if (!p || !p.kaynak_bulundu) return "";
  const baslik = `${t("maliyet.baslik")} · ${platformAdi(platform)}`;
  const ust = `<div class="m-ozet"><div class="m-kutu"><span class="m-etiket">${k(t("maliyet.bugun"))}</span><b>${k(para(p.bugun_usd))}</b><small>${k(t("maliyet.token", { n: kompakt(p.token_bugun) }))}</small></div>
<div class="m-kutu"><span class="m-etiket">${k(t("maliyet.gun30"))}</span><b>${k(para(p.gun30_usd))}</b><small>${k(t("maliyet.token", { n: kompakt(p.token_30) }))}</small></div></div>`;
  if (kompaktMi) return `<section class="maliyet kompakt" aria-label="${k(baslik)}"><h3 class="bolum-bas">${k(baslik)}</h3>${ust}</section>`;
  const paylar = (p.model_paylari || []).slice(0, 4).map((m) => `<li><span class="mp-ad">${k(m.gorunen || m.model)}</span><span class="cubuk ince" aria-hidden="true"><span class="dolgu" style="width:${(m.pay * 100).toFixed(1)}%"></span></span><span class="mp-pay">${k(yuzde(m.pay))}</span></li>`).join("");
  return `<section class="maliyet" aria-label="${k(baslik)}"><h3 class="bolum-bas">${k(baslik)}</h3>${ust}${grafik(p.gunluk || [])}
${p.en_cok_model ? `<p class="m-satir"><span>${k(t("maliyet.enCok"))}</span><b>${k(p.en_cok_model)}</b></p>` : ""}
${paylar ? `<ul class="m-paylar" aria-label="${k(t("maliyet.paylar"))}">${paylar}</ul>` : ""}
<p class="m-not">${k(t("maliyet.not"))}</p>${p.ilk_dizinleme_tamam === false ? `<p class="m-not">${k(t("maliyet.dizinleniyor"))}</p>` : ""}</section>`;
}
