// Açılır pencere (340×540): başlık, sağlayıcı sekmeleri, kartlar, maliyet, alt menü.
import { t } from "../i18n.js";
import { k, goreli } from "../bicim.js";
import { logo, SIMGE } from "../bilesenler/simge.js";
import { kartHtml, pencereAdi, degerMetni } from "../bilesenler/kart.js";
import { maliyetHtml } from "../bilesenler/maliyet.js";
import { saglayiciSekmeleri, ayarPaneli } from "../bilesenler/sekmeler.js";
import { platformAdi } from "../veri.js";

export function ustBar(d, ekDugme = "") {
  return `<header class="ust">${logo(22)}<span class="marka">Kadran</span>${d.demo ? `<span class="demo-rozet">${k(t("demo"))}</span>` : ""}<span class="bosluk"></span>${ekDugme}
<button type="button" class="ikon-dugme" data-eylem="yenile" aria-label="${k(t("eylem.yenile"))}" title="${k(t("eylem.yenile"))} (R)">${SIMGE.yenile}</button></header>`;
}

export function servisUyari(d) {
  const o = [];
  if (!d.servis.calisiyor) o.push(`<div class="uyari" role="status">${SIMGE.hata}<span>${k(t("servis.kapali"))}</span>${d.servis.baslatmaOnerisi !== false ? `<button type="button" class="metin-dugme" data-eylem="servis-baslat">${k(t("servis.baslat"))}</button>` : ""}</div>`);
  if (d.rustAyar && d.rustAyar.uyari) o.push(`<div class="uyari" role="status">${SIMGE.hata}<span>${k(d.rustAyar.uyari)}</span></div>`);
  return o.join("");
}

export function bosDurum() {
  return `<div class="bos">${logo(48)}<h2>${k(t("bos.baslik"))}</h2><p>${k(t("bos.metin"))}</p></div>`;
}

export function enDarSatiri(liste, g) {
  const aday = liste.filter((h) => h.enDar && !h.gorulmuyor).sort((a, b) => a.enDar.kalan - b.enDar.kalan)[0];
  if (!aday) return "";
  return `<p class="en-dar sev-${aday.enDar.seviye}">${k(t("enDar", { ad: platformAdi(aday.platform), p: pencereAdi(aday.enDar), d: degerMetni(aday.enDar, g) }))}</p>`;
}

function kesifSeridi(yeniler) {
  if (!yeniler.length) return "";
  const m = yeniler.length === 1 ? t("kesif.yeniHavuzSerit", { ad: `${platformAdi(yeniler[0].platform)} · ${yeniler[0].ad}` }) : t("kesif.cokYeniHavuz", { n: yeniler.length });
  return `<div class="kesif" role="status"><span>${k(m)}</span><button type="button" class="metin-dugme" data-eylem="kesif-incele">${k(t("kesif.incele"))}</button>
<button type="button" class="ikon-dugme" data-eylem="kesif-kapat" aria-label="${k(t("kesif.kapat"))}" title="${k(t("kesif.kapat"))}">${SIMGE.kapat}</button></div>`;
}

function tumuUst(d, m) {
  const g = d.tercih.gosterim;
  const dugme = `<button type="button" class="metin-dugme" data-eylem="duzenle" aria-pressed="${d.duzenle}" title="${k(t("kartlar.duzenleIpucu"))}">${k(t(d.duzenle ? "kartlar.bitti" : "kartlar.duzenle"))}</button>`;
  const not = d.duzenle ? `<div class="duzen-not"><span>${k(t("kartlar.duzenleAcikNot"))}</span><button type="button" class="metin-dugme" data-eylem="duzen-sifirla">${k(t("kartlar.varsayilanaDon"))}</button></div>` : "";
  return `<div class="tumu-ust">${enDarSatiri(m.liste, g) || "<span></span>"}${dugme}</div>${not}${d.duzenle ? "" : kesifSeridi(m.yeniler)}`;
}

export function kartSecenek(d, m, h, ek) {
  return {
    gosterim: d.tercih.gosterim, stil: d.tercih.stil, duzenle: false,
    sabit: m.tc.sabitKartlar.includes(h.id), gizli: m.tc.gizliKartlar.includes(h.id),
    tasiniyor: d.tasinan === h.id, yeni: m.yeniIdler.has(h.id), ...ek,
  };
}

export function govdeHtml(d, m, { ayrintiTumu = false } = {}) {
  const g = d.tercih.gosterim, stil = d.tercih.stil;
  if (!m.liste.length) return bosDurum();
  if (d.sekme === "tumu") {
    const liste = d.duzenle ? m.duzenli : m.duzenli.filter((h) => !m.tc.gizliKartlar.includes(h.id));
    const kartlar = liste.map((h) => kartHtml(h, kartSecenek(d, m, h, { ayrinti: ayrintiTumu, platformGoster: true, duzenle: d.duzenle, acilabilir: !ayrintiTumu && !d.duzenle }))).join("");
    const mal = d.duzenle ? "" : m.platformlar.map((p) => maliyetHtml(d.maliyet, p.platform, true)).join("");
    const bos = !liste.length ? `<p class="bos-not">${k(t("kartlar.tumuGizli"))}</p>` : "";
    const bag = m.baglanabilir && !d.duzenle ? `<button type="button" class="metin-dugme baglanabilir" data-eylem="bagla">${SIMGE.baglanti}<span>${k(t("baglanabilir", { n: m.baglanabilir }))}</span></button>` : "";
    return `${tumuUst(d, m)}${bos}<div class="kartlar stil-${stil}${d.duzenle ? " duzenleniyor" : ""}" data-kartlar="tumu">${kartlar}</div>${mal}${bag}`;
  }
  const hs = m.duzenli.filter((h) => h.platform === d.sekme);
  return `<div class="kartlar stil-${stil}">${hs.map((h) => kartHtml(h, kartSecenek(d, m, h, { ayrinti: true }))).join("")}</div>${maliyetHtml(d.maliyet, d.sekme)}`;
}

export function acilirHtml(d, m) {
  const panelAcik = d.panel === "ayarlar";
  const ayarDugme = `<button type="button" class="ikon-dugme" data-eylem="ayar" aria-pressed="${panelAcik}" aria-label="${k(t("eylem.gorunum"))}" title="${k(t("eylem.gorunum"))}">${SIMGE.ayar}</button>`;
  const govde = panelAcik
    ? `<div class="panel-bas"><button type="button" class="metin-dugme" data-eylem="ayar">${SIMGE.geri}<span>${k(t("eylem.geri"))}</span></button><h2>${k(t("eylem.gorunum"))}</h2></div>${ayarPaneli(d.tercih)}
<button type="button" class="metin-dugme tum-ayarlar" data-eylem="tum-ayarlar">${SIMGE.ayar}<span>${k(t("eylem.tumAyarlar"))}</span></button>`
    : govdeHtml(d, m);
  const guncel = d.sonGuncelleme ? t("guncellendi", { z: goreli(d.sonGuncelleme) }) : "";
  return {
    ust: ustBar(d, ayarDugme) + servisUyari(d),
    sekmeler: panelAcik || !m.liste.length ? "" : saglayiciSekmeleri(m.platformlar, d.sekme, d.tercih.gosterim, "govde"),
    govde,
    alt: `<span class="guncel">${k(guncel)}</span><span class="bosluk"></span>
<button type="button" class="ikon-dugme" data-eylem="genislet" aria-label="${k(t("eylem.genislet"))}" title="${k(t("eylem.genislet"))} (Enter)">${SIMGE.genislet}</button>
<button type="button" class="ikon-dugme" data-eylem="cik" aria-label="${k(t("eylem.cik"))}" title="${k(t("eylem.cik"))}">${SIMGE.cik}</button>`,
  };
}
