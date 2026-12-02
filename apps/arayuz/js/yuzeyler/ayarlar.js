// Ayarlar sekmesi: Görünüm, Genel, Platformlar, Havuzlar, Bildirimler, Teknik, Hakkında + arama (Ctrl+F).
// Her denetim Rust alan adını (camelCase) taşır; kayıt ana.js'te yalnız değişen anahtarla yapılır.
import { t, DILLER } from "../i18n.js";
import { k, araNormal, saatEtiketi, sayi } from "../bicim.js";
import { SIMGE, monogram } from "../bilesenler/simge.js";
import { SECENEK } from "../durum.js";
import { canli } from "../kopru.js";
import { ayar, genelEsik } from "../ayar.js";
import { platformAdi, SIRA } from "../veri.js";

export const BOLUMLER = ["gorunum", "genel", "platformlar", "havuzlar", "bildirimler", "teknik", "hakkinda"];

// ---- Satır üreticileri: { html, ara } ----
const satir = (ara, html) => ({ ara: araNormal(ara), html });
const not = (m) => (m ? `<p class="as-not">${k(m)}</p>` : "");

function anahtarSatiri(alan, etiket, aciklama, deger, ek = "") {
  const id = "ay-" + alan;
  return satir(etiket + " " + (aciklama || ""), `<div class="ayar-satir"><div class="as-metin"><span class="as-etiket" id="${id}-e">${k(etiket)}</span>${not(aciklama)}</div>
<button type="button" role="switch" class="anahtar" id="${id}" aria-checked="${!!deger}" aria-labelledby="${id}-e" data-ayar="${alan}"${ek}><span class="anahtar-iz" aria-hidden="true"></span></button></div>`);
}

function sayiSatiri(alan, etiket, aciklama, deger, min, max) {
  const id = "ay-" + alan;
  return satir(etiket + " " + (aciklama || ""), `<div class="ayar-satir"><div class="as-metin"><label class="as-etiket" for="${id}">${k(etiket)}</label>${not(aciklama)}</div>
<input type="number" class="sayi-girdi" id="${id}" inputmode="numeric" min="${min}" max="${max}" step="1" value="${k(deger)}" data-ayar-sayi="${alan}"></div>`);
}

function seciciSatiri(alan, etiket, aciklama, deger, secenekler) {
  const id = "ay-" + alan;
  return satir(etiket + " " + (aciklama || "") + " " + secenekler.map((s) => s[1]).join(" "), `<div class="ayar-satir"><div class="as-metin"><label class="as-etiket" for="${id}">${k(etiket)}</label>${not(aciklama)}</div>
<select id="${id}" data-ayar-sec="${alan}">${secenekler.map(([v, m]) => `<option value="${k(v)}"${String(v) === String(deger) ? " selected" : ""}>${k(m)}</option>`).join("")}</select></div>`);
}

function dugmeSatiri(etiket, aciklama, dugmeler) {
  return satir(etiket + " " + (aciklama || ""), `<div class="ayar-satir"><div class="as-metin"><span class="as-etiket">${k(etiket)}</span>${not(aciklama)}</div>
<div class="as-dugmeler">${dugmeler.map(([eylem, m, ek = ""]) => `<button type="button" class="metin-dugme" data-ayar-eylem="${eylem}"${ek}>${k(m)}</button>`).join("")}</div></div>`);
}

function bilgiSatiri(etiket, deger) {
  return satir(etiket + " " + deger, `<div class="ayar-satir"><div class="as-metin"><span class="as-etiket">${k(etiket)}</span></div><span class="as-deger">${k(deger)}</span></div>`);
}

function radyoGrup(ad, deger, etiketFn) {
  const baslik = t("ayar." + ad);
  return satir(baslik + " " + SECENEK[ad].map(etiketFn).join(" "), `<fieldset class="ayar-grup"><legend>${k(baslik)}</legend><div class="secimler" role="radiogroup" aria-label="${k(baslik)}">${SECENEK[ad].map((v) =>
    `<button type="button" role="radio" class="secim${ad === "vurgu" ? " vurgu-sec" : ""}" aria-checked="${v === deger}" tabindex="${v === deger ? 0 : -1}" data-tercih="${ad}" data-deger="${v}">${ad === "vurgu" ? `<i class="renk" data-v="${v}" aria-hidden="true"></i>` : ""}<span>${k(etiketFn(v))}</span></button>`).join("")}</div></fieldset>`);
}

// ---- Bölümler: [{ baslik, satirlar }] ----
function gorunum(d) {
  const tc = d.tercih;
  const dil = satir(t("ayar.dil") + " " + DILLER.map((x) => x[1]).join(" "), `<label class="ayar-grup dil-sec"><span class="lgd">${k(t("ayar.dil"))}</span><select data-tercih-sec="dil">${DILLER.map(([kod, ad]) => `<option value="${kod}"${kod === tc.dil ? " selected" : ""}>${k(ad)}</option>`).join("")}</select></label>`);
  return [{ baslik: "", satirlar: [
    radyoGrup("stil", tc.stil, (v) => t("stil." + v)), radyoGrup("tema", tc.tema, (v) => t("tema." + v)),
    radyoGrup("vurgu", tc.vurgu, (v) => t("vurgu." + v)), radyoGrup("yogunluk", tc.yogunluk, (v) => t("yogunluk." + v)),
    radyoGrup("gosterim", tc.gosterim, (v) => t("gosterim." + v)), dil,
  ] }];
}

function genel(d) {
  const a = ayar(), sd = d.seritDurum || {};
  const sifirla = d.sifirlaOnay
    ? dugmeSatiri(t("ayarlar.grupSifirla"), t("ayarlar.varsayilanaDonNot"), [["sifirla-onay", t("ayarlar.varsayilanaDonOnay"), ' data-tehlike="1"'], ["sifirla-vazgec", t("ayarlar.vazgecBtn")]])
    : dugmeSatiri(t("ayarlar.grupSifirla"), t("ayarlar.varsayilanaDonNot"), [["sifirla", t("ayarlar.varsayilanaDonBtn")]]);
  return [
    { baslik: t("ayarlar.grupDavranis"), satirlar: [
      anahtarSatiri("windowsIleBaslat", t("ayarlar.windowsIleBaslat"), t("ayarlar.windowsIleBaslatNot"), a.windowsIleBaslat),
      anahtarSatiri("tepsiyeKucult", t("ayarlar.tepsiyeKucult"), t("ayarlar.tepsiyeKucultNot"), a.tepsiyeKucult),
      anahtarSatiri("maliyetTarayici", t("ayarlar.maliyetTarayici"), t("ayarlar.maliyetTarayiciNot"), a.maliyetTarayici),
    ] },
    { baslik: t("ayarlar.seritBolum"), satirlar: [
      dugmeSatiri(t("ayarlar.seritBolum"), t("ayarlar.seritAciklama"), [[sd.gorunur ? "serit-gizle" : "serit-goster", t(sd.gorunur ? "ayarlar.seritGizleBtn" : "ayarlar.seritAcBtn")]]),
      anahtarSatiri("seritUstte", t("ayarlar.seritUstte"), "", sd.ustte !== false, ' data-serit="ustte"'),
      anahtarSatiri("seritGecirgen", t("ayarlar.seritGecirgen"), "", !!sd.gecirgen, ' data-serit="gecirgen"'),
    ] },
    { baslik: t("ayarlar.grupSifirla"), satirlar: [sifirla] },
  ];
}

function platformlar() {
  const a = ayar();
  return [{ baslik: t("ayarlar.grupPlatformAnahtarlari"), satirlar: [
    anahtarSatiri("codexEtkin", t("ayarlar.codexEtkin"), t("ayarlar.codexEtkinNot"), a.codexEtkin),
    seciciSatiri("agyOkuma", t("ayarlar.agyOkumaEtiket"), t("ayarlar.agyOkumaNot"), a.agyOkuma, ["kapali", "istek_uzerine", "otomatik"].map((v) => [v, t("bagla.agySecenekler." + v)])),
    anahtarSatiri("deepseekEtkin", t("ayarlar.deepseekEtkin"), t("ayarlar.deepseekEtkinNot"), a.deepseekEtkin),
    anahtarSatiri("opencodeEtkin", t("ayarlar.opencodeEtkin"), t("ayarlar.opencodeEtkinNot"), a.opencodeEtkin),
    anahtarSatiri("dshEtkin", t("ayarlar.dshEtkin"), t("ayarlar.dshEtkinNot"), a.dshEtkin),
    dugmeSatiri(t("ayarlar.baglantilarBaslik"), t("ayarlar.baglantilarAciklama"), [["bagla-git", t("ayarlar.baglaSekmesineGit")]]),
  ] }];
}

function havuzlar(d, m) {
  const tc = m.tc;
  const gruplar = [];
  for (const p of [...new Set(m.liste.map((h) => h.platform))]) {
    const satirlar = m.liste.filter((h) => h.platform === p).map((h) => {
      const durumM = h.gorulmuyor ? t("kesif.durumGorulmuyor") : m.yeniIdler.has(h.id) ? t("kesif.durumYeni") : h.durum === "baglanmadi" ? t("durum.baglanmadi") : t("kesif.durumAktif");
      const id = "hv-" + h.id;
      return satir(platformAdi(p) + " " + h.ad + " " + t("ayarlar.tumundeGoster") + " " + t("ayarlar.havuzSabitle"), `<div class="ayar-satir havuz-satir"><div class="as-metin"><span class="as-etiket" id="${id}">${monogram(p)}<span>${k(h.ad)}</span></span><p class="as-not">${k(durumM)}</p></div>
<div class="as-anahtarlar"><span class="mini-anahtar"><span id="${id}-g">${k(t("ayarlar.tumundeGoster"))}</span><button type="button" role="switch" class="anahtar" aria-checked="${!tc.gizliKartlar.includes(h.id)}" aria-labelledby="${id} ${id}-g" data-kart-gizle="${k(h.id)}"><span class="anahtar-iz" aria-hidden="true"></span></button></span>
<span class="mini-anahtar"><span id="${id}-s">${k(t("ayarlar.havuzSabitle"))}</span><button type="button" role="switch" class="anahtar" aria-checked="${tc.sabitKartlar.includes(h.id)}" aria-labelledby="${id} ${id}-s" data-kart-sabit="${k(h.id)}"><span class="anahtar-iz" aria-hidden="true"></span></button></span></div></div>`);
    });
    gruplar.push({ baslik: platformAdi(p), satirlar });
  }
  if (!gruplar.length) gruplar.push({ baslik: t("ayarlar.havuzlarBaslik"), satirlar: [satir("", `<p class="bos-not">${k(t("ayarlar.havuzlarBos"))}</p>`)] });
  return gruplar;
}

function bildirimler(d, m) {
  const a = ayar();
  const saatler = Array.from({ length: 24 }, (_, h) => [h, saatEtiketi(h)]);
  const plt = [...new Set(m.liste.map((h) => h.platform).concat(Object.keys(a.platformEsikleri || {})))].sort((x, y) => (SIRA.indexOf(x) + 99) % 99 - (SIRA.indexOf(y) + 99) % 99);
  const pSatir = plt.map((p) => {
    const id = "pe-" + p, sessiz = (a.sessizPlatformlar || []).includes(p);
    const deger = a.platformEsikleri && a.platformEsikleri[p] != null ? a.platformEsikleri[p] : "";
    return satir(platformAdi(p) + " " + t("ayarlar.platformSessizeAl"), `<div class="ayar-satir"><div class="as-metin"><label class="as-etiket" for="${id}">${monogram(p)}<span>${k(platformAdi(p))}</span></label>${not(t("ayarlar.platformEsikNot", { genel: genelEsik(p) }))}</div>
<div class="as-anahtarlar"><input type="number" class="sayi-girdi" id="${id}" min="1" max="99" step="1" value="${k(deger)}" placeholder="${k(genelEsik(p))}" data-platform-esik="${p}">
<span class="mini-anahtar"><span id="${id}-s">${k(t("ayarlar.platformSessizeAl"))}</span><button type="button" role="switch" class="anahtar" aria-checked="${sessiz}" aria-labelledby="${id}-s" data-platform-sessiz="${p}"><span class="anahtar-iz" aria-hidden="true"></span></button></span></div></div>`);
  });
  return [
    { baslik: t("ayarlar.grupBildirimGenel"), satirlar: [
      anahtarSatiri("bildirimEtkin", t("ayarlar.bildirimEtkin"), "", a.bildirimEtkin),
      anahtarSatiri("sessizSaatler", t("ayarlar.sessizSaatler"), t("ayarlar.sessizSaatNot"), a.sessizSaatler),
      ...(a.sessizSaatler ? [seciciSatiri("sessizBaslangic", t("ayarlar.sessizBaslangic"), t("ayarlar.ozelSessizSaatIpucu"), a.sessizBaslangic, saatler), seciciSatiri("sessizBitis", t("ayarlar.sessizBitis"), "", a.sessizBitis, saatler)] : []),
    ] },
    { baslik: t("ayarlar.grupBildirimEsikleri"), satirlar: [
      sayiSatiri("claude5sEsik", t("ayarlar.claude5sEsik"), "", a.claude5sEsik, 1, 99),
      sayiSatiri("claudeHaftaEsik", t("ayarlar.claudeHaftaEsik"), "", a.claudeHaftaEsik, 1, 99),
      sayiSatiri("digerEsik", t("ayarlar.digerEsik"), "", a.digerEsik, 1, 99),
    ] },
    { baslik: t("ayarlar.grupBildirimTurleri"), satirlar: [
      anahtarSatiri("esikBildirimi", t("ayarlar.esikBildirimi"), "", a.esikBildirimi),
      anahtarSatiri("tahminBildirimi", t("ayarlar.tahminBildirimi"), t("ayarlar.tahminBildirimiNot"), a.tahminBildirimi),
      anahtarSatiri("kayipKotaBildirimi", t("ayarlar.kayipKotaBildirimi"), t("ayarlar.kayipKotaNot"), a.kayipKotaBildirimi),
      ...(a.kayipKotaBildirimi ? [sayiSatiri("kayipKotaEsikYuzde", t("ayarlar.kayipKotaEsik"), "", a.kayipKotaEsikYuzde, 5, 90)] : []),
      anahtarSatiri("krediBildirimi", t("ayarlar.krediBildirimi"), "", a.krediBildirimi),
      anahtarSatiri("bayatBildirimi", t("ayarlar.bayatBildirimi"), "", a.bayatBildirimi),
      anahtarSatiri("sifirlandiBildirimi", t("ayarlar.sifirlandiBildirimi"), "", a.sifirlandiBildirimi),
    ] },
    { baslik: t("ayarlar.grupPlatformBildirimleri"), satirlar: pSatir },
  ];
}

function teknik(d) {
  const a = ayar(), sb = d.servisBilgi;
  const servis = !canli ? t("ayarlar.servisDemoEtiket") : (sb ? sb.calisiyor : d.servis.calisiyor) ? t("ayarlar.servisCalisiyor") : t("ayarlar.servisKapaliEtiket");
  return [
    { baslik: t("ayarlar.grupTeknikServis"), satirlar: [
      dugmeSatiri(t("ayarlar.servisDurumEtiket") + ": " + servis, "", [["servis-kontrol", t("ayarlar.servisYenidenKontrol")]]),
      sayiSatiri("servisPort", t("ayarlar.servisPort"), t("ayarlar.portNot"), a.servisPort, 0, 65535),
      anahtarSatiri("otomatikPort", t("ayarlar.otomatikPort"), "", a.otomatikPort),
      bilgiSatiri(t("ayarlar.pipeEtiket"), (sb && sb.pipe) || "–"),
      bilgiSatiri(t("ayarlar.sonSiraEtiket"), sb && sb.sonSira != null ? sayi(sb.sonSira) : (d.anlik && d.anlik.sira != null ? sayi(d.anlik.sira) : "–")),
    ] },
    { baslik: t("ayarlar.grupTeknikAralik"), satirlar: [
      sayiSatiri("codexEtkinDk", t("ayarlar.codexEtkinDk"), t("ayarlar.codexEtkinDkNot"), a.codexEtkinDk, 1, 2),
      sayiSatiri("codexBostaDk", t("ayarlar.codexBostaDk"), t("ayarlar.codexBostaDkNot"), a.codexBostaDk, 10, 15),
      dugmeSatiri(t("ayarlar.gunlukKlasoruBtn"), t("ayarlar.gunlukKlasoruIpucu"), [["gunluk-ac", t("ayarlar.gunlukKlasoruBtn")]]),
      dugmeSatiri(t("ayarlar.tarihVeriDisaAktar"), t("ayarlar.tarihVeriIpucu"), [["csv", t("ayarlar.tarihVeriDisaAktar")]]),
    ] },
  ];
}

function hakkinda(d) {
  const surum = (d.anlik && d.anlik.surum) || "–";
  const lis = d.lisans;
  const belge = lis ? satir("", `<section class="lisans-kutu" aria-label="${k(t("ayarlar.lisansBaslik"))}"><div class="lk-ust"><span class="as-etiket">${k(t(lis.tur === "mit" ? "ayarlar.lisansMitBtn" : lis.tur === "apache" ? "ayarlar.lisansApacheBtn" : "ayarlar.ucuncuTarafBaslik"))}</span><button type="button" class="metin-dugme" data-ayar-eylem="lisans-kapat">${k(t("ayarlar.belgeKapat"))}</button></div>
<pre class="lisans-metin" tabindex="0">${k(lis.metin == null ? t("ayarlar.belgeYukleniyor") : lis.metin)}</pre></section>`) : null;
  return [
    { baslik: t("ayarlar.grupHakkindaBilgi"), satirlar: [
      bilgiSatiri(t("ayarlar.surumEtiket"), surum),
      satir(t("ayarlar.mimariNot"), `<p class="as-not">${k(t("ayarlar.mimariNot"))}</p>`),
      satir(t("ayarlar.gizlilikBaslik") + " " + t("ayarlar.gizlilikNot"), `<div class="ayar-metin"><span class="as-etiket">${k(t("ayarlar.gizlilikBaslik"))}</span><p class="as-not">${k(t("ayarlar.gizlilikNot"))}</p></div>`),
    ] },
    { baslik: t("ayarlar.grupHakkindaLisans"), satirlar: [
      dugmeSatiri(t("ayarlar.lisansBaslik"), t("ayarlar.lisansOzeti"), [["lisans-mit", t("ayarlar.lisansMitBtn")], ["lisans-apache", t("ayarlar.lisansApacheBtn")]]),
      dugmeSatiri(t("ayarlar.ucuncuTarafBaslik"), t("ayarlar.ucuncuTarafListe"), [["lisans-ucuncu", t("ayarlar.ucuncuTarafBtn")]]),
      ...(belge ? [belge] : []),
      satir(t("ayarlar.markaBaslik") + " " + t("ayarlar.markaUyarisi"), `<div class="ayar-metin"><span class="as-etiket">${k(t("ayarlar.markaBaslik"))}</span><p class="as-not">${k(t("ayarlar.markaUyarisi"))}</p></div>`),
    ] },
  ];
}

const URET = { gorunum, genel, platformlar, havuzlar, bildirimler, teknik, hakkinda };

function grupHtml(g) {
  if (!g.satirlar.length) return "";
  return `<section class="ayar-kart">${g.baslik ? `<h3 class="bolum-bas">${k(g.baslik)}</h3>` : ""}${g.satirlar.map((s) => s.html).join("")}</section>`;
}

export function ayarlarHtml(d, m) {
  const bolum = BOLUMLER.includes(d.ayarBolum) ? d.ayarBolum : "gorunum";
  const sorgu = araNormal(d.ayarArama.trim());
  // Türkçe ünsüz yumuşaması ("eşik" → "eşiği") için son harfsiz kök de denenir.
  const kok2 = sorgu.length >= 4 ? sorgu.slice(0, -1) : "";
  const menu = `<nav class="ayar-menu" aria-label="${k(t("sekme.ayarlar"))}">
<div class="ayar-ara">${SIMGE.ara}<label class="gizli-etiket" for="ayar-arama">${k(t("ayarlar.aramaYerTutucu"))}</label><input id="ayar-arama" type="search" autocomplete="off" spellcheck="false" placeholder="${k(t("ayarlar.aramaYerTutucu"))}" value="${k(d.ayarArama)}" data-ayar-arama>
${d.ayarArama ? `<button type="button" class="ikon-dugme" data-ayar-eylem="arama-temizle" aria-label="${k(t("ayarlar.aramaTemizle"))}" title="${k(t("ayarlar.aramaTemizle"))}">${SIMGE.kapat}</button>` : ""}</div>
<ul class="ayar-bolumler">${BOLUMLER.map((b) => `<li><button type="button" class="ayar-bolum-dugme" data-ayar-bolum="${b}"${!sorgu && b === bolum ? ' aria-current="page"' : ""}>${k(t("ayarlar.bolumler." + b))}</button></li>`).join("")}</ul></nav>`;
  let icerik;
  if (sorgu) {
    const parcalar = [];
    for (const b of BOLUMLER) {
      const gruplar = URET[b](d, m).map((g) => ({ ...g, satirlar: g.satirlar.filter((s) => s.ara.includes(sorgu) || (kok2.length >= 3 && s.ara.includes(kok2))) })).filter((g) => g.satirlar.length);
      if (gruplar.length) parcalar.push(`<h2 class="ayar-baslik">${k(t("ayarlar.bolumler." + b))}</h2>${gruplar.map(grupHtml).join("")}`);
    }
    icerik = parcalar.length ? parcalar.join("") : `<p class="bos-not" role="status">${k(t("ayarlar.aramaSonucYok", { sorgu: d.ayarArama.trim() }))}</p>`;
  } else {
    icerik = `<h2 class="ayar-baslik">${k(t("ayarlar.bolumler." + bolum))}</h2>${!canli ? `<p class="as-not demo-not">${k(t("ayarlar.demoNot"))}</p>` : ""}${URET[bolum](d, m).map(grupHtml).join("")}`;
  }
  return `<div class="ayar-duzen">${menu}<div class="ayar-icerik">${icerik}</div></div>`;
}
