// Giriş: yüzey seçimi, canlı/demo veri, olaylar, çizim döngüsü.
// Tauri yoksa (tarayıcı, GitHub Pages) kendiliğinden demo kipine düşer; ?demo=1 gerekmez.
import { durum, abone, guncelle, tercihAyarla, yayinla, SECENEK } from "./durum.js";
import { canli, cagir, cagirYoksaNull, dinle, surukle, hataMetni } from "./kopru.js";
import { dilYukle, t } from "./i18n.js";
import { saatKaydir, simdi } from "./bicim.js";
import { havuzlariCoz, sirala, platformlar, yeniMi } from "./veri.js";
import { ayar, ayarYaz, ayarlariSifirla, rustAyarUygula, tercihtenGuncelleme, hataBildiriciAyarla, DEMO_AYAR } from "./ayar.js";
import { kartTercih, duzenliSira, sabitleDegistir, gizleDegistir, duzeniSifirla, tasi, onizlemeYaz, adlariKaydet, adBul, duyur,
  gorulenler, gorulduIsaretle, baglamHtml, baglamYerlestir, panoyaYaz, kartTercihKaydet } from "./duzen.js";
import { acilirHtml } from "./yuzeyler/acilir.js";
import { pencereHtml, pencereSekmesiGecerli } from "./yuzeyler/pencere.js";
import { seritHtml } from "./yuzeyler/serit.js";
import { tara, testEt, anahtarKaydet, yerelBagla, statuslineOnizle, statuslineOnayla } from "./yuzeyler/bagla.js";
import { BOLUMLER } from "./yuzeyler/ayarlar.js";
import { kartMetni } from "./bilesenler/kart.js";
import { demoYukle, demoGecmis, SENARYOLAR } from "./demo.js";
import { demoCubukHtml } from "./demoCubuk.js";

const q = new URLSearchParams(location.search);
const YUZEY = ["acilir", "pencere", "serit"].includes(q.get("yuzey")) ? q.get("yuzey") : "acilir";
const kok = document.documentElement;
kok.dataset.yuzey = YUZEY;
if (canli) kok.dataset.masaustu = "1";
if (q.get("sol") === "1") kok.dataset.sol = "1";
const DENETIM = q.has("denetim");
const DEMO_CUBUGU = !canli && (q.get("cubuk") === "1" || (!q.has("sol") && !DENETIM && q.get("cubuk") !== "0"));

// Sorgu parametreleri (demo ve ekran görüntüsü): geçici, kaydedilmez.
for (const a of ["tema", "stil", "dil", "vurgu", "yogunluk", "gosterim"]) {
  const v = q.get(a); if (v && SECENEK[a].includes(v)) durum.tercih = { ...durum.tercih, [a]: v };
}
if (q.get("sekme")) durum.sekme = q.get("sekme");
if (pencereSekmesiGecerli(q.get("psekme"))) durum.pencereSekme = q.get("psekme");
if (q.get("panel") === "ayarlar") durum.panel = "ayarlar";
if (BOLUMLER.includes(q.get("ayarbolum"))) durum.ayarBolum = q.get("ayarbolum");
if (q.get("arama")) durum.ayarArama = q.get("arama");
if (q.get("duzenle") === "1") durum.duzenle = true;

// ---- Görünüm ----
const medyaKoyu = matchMedia("(prefers-color-scheme: dark)");
function temaUygula() {
  const tc = durum.tercih;
  const mod = tc.tema === "sistem" ? (medyaKoyu.matches ? "koyu" : "acik") : tc.tema;
  Object.assign(kok.dataset, { mod, stil: tc.stil, vurgu: tc.vurgu, yogunluk: tc.yogunluk });
}
medyaKoyu.addEventListener("change", () => temaUygula());

// ---- Bölgeler ve anahtarlı yama: değişmeyen bölgeye dokunma, odağı ve imleci koru ----
const bolgeler = {};
function iskelet() {
  const app = document.getElementById("uygulama");
  app.className = "kabuk kabuk-" + YUZEY;
  if (YUZEY === "serit") app.innerHTML = `<div data-bolge="serit"></div>`;
  else {
    app.innerHTML = `<div class="ust-alan" data-bolge="ust"></div><nav class="sekme-alan" data-bolge="sekmeler"></nav>
<main class="govde" id="${YUZEY === "pencere" ? "pgovde" : "govde"}" role="tabpanel" tabindex="-1" data-bolge="govde"></main>
<footer class="alt-alan" data-bolge="alt"></footer><div class="bildirim" role="status" aria-live="polite" data-bolge="bildirim"></div><div data-bolge="katman"></div>`;
    if (YUZEY === "acilir") { app.setAttribute("role", "dialog"); app.setAttribute("aria-label", "Kadran"); }
  }
  if (DEMO_CUBUGU) kok.dataset.demoCubuk = "1";
  const ek = document.createElement("div");
  ek.innerHTML = `<div id="duyuru" class="gizli-etiket" aria-live="polite" aria-atomic="true"></div>${DEMO_CUBUGU ? '<div class="demo-alan" data-bolge="demo"></div>' : ""}`;
  document.body.append(...ek.childNodes);
  document.querySelectorAll("[data-bolge]").forEach((e) => (bolgeler[e.dataset.bolge] = e));
}

const ODAK_OZNITELIK = ["data-sekme", "data-psekme", "data-eylem", "data-deger", "data-gecmis", "data-tercih-sec", "data-tutamak-kart", "data-kart-sabit",
  "data-kart-gizle", "data-ayar", "data-ayar-sec", "data-ayar-sayi", "data-ayar-bolum", "data-ayar-eylem", "data-bagla", "data-platform-esik", "data-platform-sessiz", "data-havuz", "data-baglam-eylem"];
function odakAnahtari(el) {
  if (!el || el === document.body) return null;
  if (el.id) return `#${CSS.escape(el.id)}`;
  for (const a of ODAK_OZNITELIK) {
    if (!el.hasAttribute(a)) continue;
    let s = `[${a}="${CSS.escape(el.getAttribute(a))}"]`;
    if (a === "data-deger") s += `[data-tercih="${el.dataset.tercih}"]`;
    if (a === "data-bagla" && el.dataset.platform) s += `[data-platform="${el.dataset.platform}"]`;
    return s;
  }
  return null;
}

let ertelenen = false, surukleniyor = false;
function yama(ad, html) {
  const el = bolgeler[ad];
  if (!el || el._h === html) return false;
  const aktif = document.activeElement, icinde = el.contains(aktif);
  // Kullanıcı bir alana yazıyorsa (değer değişmiş, kaydedilmemiş) bölgeyi yeniden çizme; bulanıkta çizilir.
  if (icinde && aktif.tagName === "INPUT" && aktif.type !== "search" && aktif.value !== aktif.defaultValue) { ertelenen = true; return false; }
  if (ad === "govde" && surukleniyor) return false;
  const sec = icinde ? odakAnahtari(aktif) : null;
  const imlec = icinde && aktif.tagName === "INPUT" && aktif.type === "search" ? [aktif.selectionStart, aktif.selectionEnd] : null;
  const kaydir = ad === "govde" ? el.scrollTop : 0;
  el.innerHTML = html; el._h = html;
  el.hidden = !html;
  if (ad === "govde") el.scrollTop = kaydir;
  if (icinde) {
    const yeni = sec && el.querySelector(sec);
    if (yeni) { yeni.focus({ preventScroll: true }); if (imlec) try { yeni.setSelectionRange(imlec[0], imlec[1]); } catch { /* tür desteklemiyor */ } }
  }
  return true;
}
document.addEventListener("focusout", () => { if (ertelenen) { ertelenen = false; setTimeout(() => guncelle({}), 0); } });

let model = { liste: [], sirali: [], platformlar: [], duzenli: [], tc: kartTercih(), yeniler: [], yeniIdler: new Set(), baglanabilir: 0 };
function modelKur() {
  const liste = havuzlariCoz(durum.anlik, durum.rustAyar, durum.servis.calisiyor);
  const adMap = new Map(liste.map((h) => [h.id, h.ad]));
  for (const h of liste) if (h.ebeveyn) h.ebeveynAd = adMap.get(h.ebeveyn) || h.ebeveyn;
  const pler = platformlar(liste);
  if (durum.sekme !== "tumu" && !pler.some((p) => p.platform === durum.sekme)) durum.sekme = "tumu";
  const sirali = sirala(liste), tc = kartTercih(), gor = gorulenler(), sm = simdi();
  const yeniler = sirali.filter((h) => yeniMi(h, gor, sm));
  adlariKaydet(liste);
  model = {
    liste, sirali, platformlar: pler, tc, duzenli: duzenliSira(sirali, tc), yeniler, yeniIdler: new Set(yeniler.map((h) => h.id)),
    baglanabilir: new Set(liste.filter((h) => h.durum === "baglanmadi").map((h) => h.platform)).size,
  };
}

// Tümü ızgarası: farklı kart yüksekliklerinin bıraktığı boşlukları kapatmak için satır açıklığı (masonry).
const SATIR = 4;
function izgaraDengele() {
  for (const kap of document.querySelectorAll(".kabuk-pencere .kartlar, .kabuk-pencere .bagla-liste")) {
    const sutun = getComputedStyle(kap).gridTemplateColumns.split(" ").filter(Boolean).length;
    const aralik = parseFloat(getComputedStyle(kap).columnGap) || 8;
    for (const kart of kap.children) {
      if (sutun < 2) { kart.style.gridRowEnd = ""; continue; }
      kart.style.gridRowEnd = `span ${Math.max(1, Math.ceil((kart.getBoundingClientRect().height + aralik) / SATIR))}`;
    }
    kap.classList.toggle("dengeli", sutun >= 2);
  }
}
if (YUZEY === "pencere" && "ResizeObserver" in window) {
  let son = 0;
  new ResizeObserver((g) => { const w = Math.round(g[0].contentRect.width); if (w !== son) { son = w; izgaraDengele(); } }).observe(document.documentElement);
}

let taramaDenendi = false;
function ciz() {
  temaUygula();
  modelKur();
  if (DEMO_CUBUGU) yama("demo", demoCubukHtml(durum, YUZEY));
  if (YUZEY === "serit") {
    kok.dataset.gecirgen = durum.seritDurum.gecirgen ? "1" : "";
    // Sığdırma: 4 çipten başla, taşarsa azalt (+N çipine düşer).
    for (let n = 4; n >= 1; n--) { yama("serit", seritHtml(durum, model, n)); const c = bolgeler.serit.querySelector(".cipler"); if (!c || c.scrollWidth <= c.clientWidth + 1) break; }
    return;
  }
  const h = YUZEY === "pencere" ? pencereHtml(durum, model) : acilirHtml(durum, model);
  for (const b of ["ust", "sekmeler", "govde", "alt"]) yama(b, h[b]);
  yama("bildirim", durum.bildirim ? `<span>${durum.bildirim.replace(/[<>&]/g, "")}</span>` : "");
  yama("katman", baglamHtml(durum.baglam));
  if (YUZEY === "pencere") izgaraDengele();
  baglamYerlestir();
  zamanlayiciKur();
  if (YUZEY === "pencere" && durum.pencereSekme === "bagla" && !durum.tarama && !durum.taraniyor && !taramaDenendi) { taramaDenendi = true; tara(); }
}
abone(ciz);

// ---- Zamanlayıcı: dakikada bir; sıfırlamaya <1 sa kala 10 sn. Gizliyken yok. ----
let zam = null, zamAralik = 0;
function zamanlayiciKur() {
  if (DENETIM) return;
  if (document.visibilityState === "hidden") { if (zam) clearInterval(zam); zam = null; return; }
  const yakin = model.liste.some((h) => h.pencereler.some((p) => p.sifirlama && Date.parse(p.sifirlama) - simdi() < 3600000 && Date.parse(p.sifirlama) > simdi()));
  const aralik = yakin ? 10000 : 60000;
  if (zam && aralik === zamAralik) return;
  if (zam) clearInterval(zam);
  zamAralik = aralik; zam = setInterval(() => guncelle({}), aralik);
}
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden") { if (zam) clearInterval(zam); zam = null; return; }
  yayinla();
  if (canli) cagir("anlik_al").then(anlikUygula).catch(() => {});
});

// ---- Bildirim (toast) ----
let bildirimZ = null;
function bildir(m) { durum.bildirim = m; guncelle({}); clearTimeout(bildirimZ); bildirimZ = setTimeout(() => guncelle({ bildirim: "" }), 3200); }
hataBildiriciAyarla((m) => bildir(t("hata.kayit", { m })));

// ---- Canlı veri ----
function anlikUygula(y) {
  if (!y) return;
  durum.servis = { calisiyor: y.servisCalisiyor !== false, baslatmaOnerisi: y.baslatmaOnerisi !== false };
  if (y.anlik) guncelle({ anlik: y.anlik, sonGuncelleme: simdi(), ilkOkuma: true });
  else guncelle({});
}

async function rustAyarGeldi(a) {
  if (rustAyarUygula(a)) await dilYukle(durum.tercih.dil);
  guncelle({});
}

async function seritDurumGetir() {
  if (!canli) return;
  const s = await cagirYoksaNull("serit_durumu_al");
  if (s) guncelle({ seritDurum: s });
}

async function canliBaslat() {
  // Sıra önemli: önce dinleyiciler, sonra ayarlar_al (Rust bekleyen sekmeyi yayar), servis_durumu, anlik_al.
  await dinle("anlik_degisti", anlikUygula);
  await dinle("servis_durumu_degisti", (s) => { if (s) guncelle({ servis: { calisiyor: !!s.calisiyor, baslatmaOnerisi: true }, servisBilgi: s }); });
  await dinle("pencere_sekme_sec", pencereSekmesiSec);
  await dinle("serit_durumu_degisti", (s) => { if (s) guncelle({ seritDurum: s }); });
  await dinle("ayarlar_degisti", rustAyarGeldi);
  await dinle("maliyet_degisti", (m) => { if (m) guncelle({ maliyet: m }); });
  try { await rustAyarGeldi(await cagir("ayarlar_al")); } catch (e) { bildir(hataMetni(e)); }
  try { const s = await cagir("servis_durumu"); durum.servis.calisiyor = !!s.calisiyor; durum.servisBilgi = s; } catch { /* anlik_al söyler */ }
  try { anlikUygula(await cagir("anlik_al")); } catch (e) { bildir(hataMetni(e)); }
  if (YUZEY !== "acilir") await seritDurumGetir();
  const mal = await cagirYoksaNull("maliyet_oku"); // Rust'ta yoksa → bölüm gizli
  if (mal) guncelle({ maliyet: mal });
}

function pencereSekmesiSec(s) {
  if (YUZEY !== "pencere") return;
  if (s === "hakkinda") guncelle({ pencereSekme: "ayarlar", ayarBolum: "hakkinda", ayarArama: "" });
  else guncelle({ pencereSekme: pencereSekmesiGecerli(s) ? s : "simdi" });
}

async function demoKur(sen) {
  const v = await demoYukle(sen);
  saatKaydir(Date.parse(v.anlik.zaman));
  guncelle({ senaryo: sen, anlik: v.anlik, maliyet: v.maliyet, servis: v.servis, sonGuncelleme: simdi() - 41000, ilkOkuma: true });
}

async function demoBaslat() {
  durum.demo = true;
  durum.rustAyar = { ...DEMO_AYAR };
  durum.seritDurum = { gorunur: YUZEY === "serit", ustte: true, gecirgen: false };
  await demoKur(SENARYOLAR.includes(q.get("senaryo")) ? q.get("senaryo") : "normal");
}

// ---- Eylemler ----
let sonDemoYenile = 0;
function pencereAc(sekme) {
  if (YUZEY === "pencere") { guncelle({ pencereSekme: sekme }); return; }
  if (canli) cagir("pencere_ac", { yuzey: "pencere", sekme }).catch(() => {});
  else location.search = `?yuzey=pencere&psekme=${sekme}`;
}

async function eylem(ad, el) {
  if (ad === "yenile") {
    if (!canli) { if (simdi() - sonDemoYenile > 4000) { sonDemoYenile = simdi(); guncelle({ sonGuncelleme: simdi() }); } bildir(t("bildirim.yenilendi")); return; }
    try { const y = await cagir("yenile_iste", { havuz: null }); bildir(y.bekleSn ? t("bildirim.bekle", { s: y.bekleSn }) : t("bildirim.istendi")); }
    catch (e) { bildir(hataMetni(e)); }
  } else if (ad === "ayar") guncelle({ panel: durum.panel === "ayarlar" ? null : "ayarlar" });
  else if (ad === "tum-ayarlar") pencereAc("ayarlar");
  else if (ad === "bagla") pencereAc("bagla");
  else if (ad === "genislet") { if (canli) cagir("pencere_ac", { yuzey: "pencere", sekme: durum.panel ? "ayarlar" : "simdi" }).catch(() => {}); else location.search = "?yuzey=pencere"; }
  else if (ad === "acilir") { if (canli) cagir("pencere_ac", { yuzey: "acilir" }).catch(() => {}); else location.search = "?yuzey=acilir"; }
  else if (ad === "cik") { if (canli) cagir("uygulamadan_cik").catch(() => {}); }
  else if (ad === "servis-baslat") { if (canli) { try { anlikUygula(await cagir("servis_baslat")); } catch (e) { bildir(hataMetni(e)); } } }
  else if (ad === "duzenle") { tasimaIptal(); guncelle({ duzenle: !durum.duzenle, baglam: null }); }
  else if (ad === "duzen-sifirla") duzeniSifirla();
  else if (ad === "kesif-incele") { const ilk = model.yeniler[0]; gorulduIsaretle(model.yeniler.map((h) => h.id)); if (ilk) guncelle({ sekme: ilk.platform }); }
  else if (ad === "kesif-kapat") gorulduIsaretle(model.yeniler.map((h) => h.id));
  void el;
}

async function gecmisYukle(id) {
  guncelle({ gecmisHavuz: id });
  const h = model.liste.find((x) => x.id === id && x.enDar) || model.sirali.find((x) => x.enDar);
  if (!h) return;
  let ornekler = [];
  if (canli) {
    try {
      const y = await cagir("gecmis_al", { havuz: h.id, pencere: h.enDar.anahtar, gun: 1 });
      ornekler = ((y && y.ornekler) || []).map((o) => ({ zaman: Date.parse(o.zaman), kullanilan: o.kullanilan, kalan: o.kalan })).filter((o) => isFinite(o.zaman));
    } catch { ornekler = []; }
  } else ornekler = demoGecmis(h, simdi());
  guncelle({ gecmis: { havuz: h.id, ornekler } });
}

async function tercihSec(ad, v) {
  if (!tercihAyarla(ad, v)) return;
  if (ad === "dil") { await dilYukle(v); guncelle({}); }
  if (canli) ayarYaz(tercihtenGuncelleme(ad, v));
}

// ---- Bağlam menüsü ----
let baglamOnceki = null;
function baglamAc(id, x, y) {
  baglamOnceki = id;
  guncelle({ baglam: { havuz: id, x, y } });
}
function baglamKapat(odakGeri = true) {
  if (!durum.baglam) return;
  const id = durum.baglam.havuz;
  durum.baglam = null; yama("katman", "");
  if (odakGeri) { const kart = document.querySelector(`.kart[data-havuz="${CSS.escape(id)}"]`); if (kart) kart.focus({ preventScroll: true }); }
}
async function baglamEylem(e) {
  const id = durum.baglam && durum.baglam.havuz;
  const h = model.liste.find((x) => x.id === id);
  baglamKapat(e !== "ayrinti");
  if (!h) return;
  if (e === "sabit") sabitleDegistir(id);
  else if (e === "gizle") { gizleDegistir(id); setTimeout(() => { if (document.activeElement === document.body) { const g = document.querySelector(".govde"); if (g) g.focus(); } }, 60); }
  else if (e === "ayrinti") { guncelle({ sekme: h.platform, pencereSekme: "simdi", duzenle: false }); requestAnimationFrame(() => document.querySelector(".govde") && document.querySelector(".govde").focus()); }
  else if (e === "yenile") {
    if (!canli) { bildir(t("bildirim.yenilendi")); return; }
    try { const y = await cagir("yenile_iste", { havuz: id }); bildir(y.bekleSn ? t("bildirim.bekle", { s: y.bekleSn }) : t("bildirim.istendi")); } catch (er) { bildir(hataMetni(er)); }
  } else if (e === "kopyala") { await panoyaYaz(kartMetni(h, durum.tercih.gosterim)); bildir(t("baglamMenu.kopyalandi")); }
}

// ---- Kart taşıma (klavye: Space al/bırak, oklar taşı, Esc iptal; fare: tutamaktan sürükle) ----
let tasimaOnce = null;
const guncelSira = () => duzenliSira(model.sirali, kartTercih()); // çizim beklenmeden güncel sıra
function tasimaBasla(id) {
  tasimaOnce = kartTercih();
  const i = guncelSira().findIndex((h) => h.id === id);
  guncelle({ tasinan: id });
  duyur(t("kartlar.duyuruAlindi", { ad: adBul(id), sira: i + 1 }));
}
function tasimaBirak() {
  const id = durum.tasinan; if (!id) return;
  const i = guncelSira().findIndex((h) => h.id === id);
  tasimaOnce = null; guncelle({ tasinan: null });
  kartTercihKaydet(kartTercih());
  duyur(t("kartlar.duyuruBirakildi", { ad: adBul(id), sira: i + 1 }));
}
function tasimaIptal() {
  const id = durum.tasinan; if (!id) return;
  if (tasimaOnce) onizlemeYaz(tasimaOnce);
  tasimaOnce = null; guncelle({ tasinan: null });
  duyur(t("kartlar.duyuruIptal", { ad: adBul(id) }));
}
function tasimaAdim(yon) {
  const id = durum.tasinan;
  const i = guncelSira().findIndex((h) => h.id === id);
  const r = tasi(model.sirali, id, i + yon, false);
  if (!r) return;
  duyur(r.sinirda ? t("kartlar.duyuruSinir") : t("kartlar.duyuruTasindi", { ad: adBul(id), sira: r.sira }));
}

let surukle0 = null, tikBastir = false;
document.addEventListener("pointerdown", (e) => {
  const tut = e.target.closest("[data-tutamak-kart]");
  if (tut && e.button === 0) { surukle0 = { id: tut.dataset.tutamakKart, x: e.clientX, y: e.clientY, el: tut, hedef: null }; return; }
  if (e.button === 0 && e.target.closest("[data-tutamak]")) {
    if (canli) { if (!durum.seritDurum.gecirgen) surukle(); }
    else seritElleSurukle(e);
  }
});
document.addEventListener("pointermove", (e) => {
  if (!surukle0) return;
  if (!surukleniyor) {
    if (Math.hypot(e.clientX - surukle0.x, e.clientY - surukle0.y) < 6) return;
    surukleniyor = true;
    try { surukle0.el.setPointerCapture(e.pointerId); } catch { /* yok */ }
    const kart = surukle0.el.closest(".kart"); if (kart) kart.classList.add("suruklenen");
  }
  for (const x of document.querySelectorAll(".kart.hedef-once,.kart.hedef-sonra")) x.classList.remove("hedef-once", "hedef-sonra");
  const alt = document.elementFromPoint(e.clientX, e.clientY);
  const kart = alt && alt.closest('[data-kartlar="tumu"] > .kart');
  if (kart && kart.dataset.havuz !== surukle0.id) {
    const r = kart.getBoundingClientRect();
    const once = e.clientY < r.top + r.height / 2;
    kart.classList.add(once ? "hedef-once" : "hedef-sonra");
    surukle0.hedef = { id: kart.dataset.havuz, once };
  } else surukle0.hedef = null;
  const g = document.querySelector(".govde");
  if (g) { const r = g.getBoundingClientRect(); if (e.clientY < r.top + 40) g.scrollTop -= 10; else if (e.clientY > r.bottom - 40) g.scrollTop += 10; }
});
function surukleBitir(iptal) {
  if (!surukle0) return;
  const s = surukle0; surukle0 = null;
  if (!surukleniyor) return;
  surukleniyor = false; tikBastir = true; setTimeout(() => (tikBastir = false), 0);
  for (const x of document.querySelectorAll(".suruklenen,.hedef-once,.hedef-sonra")) x.classList.remove("suruklenen", "hedef-once", "hedef-sonra");
  if (!iptal && s.hedef) {
    const ids = model.duzenli.map((h) => h.id);
    const from = ids.indexOf(s.id); let to = ids.indexOf(s.hedef.id) + (s.hedef.once ? 0 : 1);
    if (from < to) to--;
    const r = tasi(model.sirali, s.id, to, true);
    if (r) duyur(t("kartlar.duyuruBirakildi", { ad: adBul(s.id), sira: r.sira }));
  }
  guncelle({});
}
document.addEventListener("pointerup", () => surukleBitir(false));
document.addEventListener("pointercancel", () => surukleBitir(true));

// Demo kipinde şerit elle sürüklenir (canlıda Tauri startDragging).
function seritElleSurukle(e) {
  const kab = document.getElementById("uygulama");
  const bas = { x: e.clientX, y: e.clientY, ox: parseFloat(kab.dataset.ox || 0), oy: parseFloat(kab.dataset.oy || 0) };
  const tasi2 = (m) => { const x = bas.ox + m.clientX - bas.x, y = bas.oy + m.clientY - bas.y; kab.style.transform = `translate(${x}px,${y}px)`; kab.dataset.ox = x; kab.dataset.oy = y; };
  const bit = () => { removeEventListener("pointermove", tasi2); removeEventListener("pointerup", bit); };
  addEventListener("pointermove", tasi2); addEventListener("pointerup", bit);
}

// ---- Ayar eylemleri ----
async function seritKomut(komut, args, yerel) {
  if (!canli) { guncelle({ seritDurum: { ...durum.seritDurum, ...yerel } }); return; }
  try { const s = await cagir(komut, args); if (s && typeof s === "object") guncelle({ seritDurum: s }); else await seritDurumGetir(); }
  catch (e) { bildir(hataMetni(e)); }
}

async function ayarEylem(ad) {
  const masaustu = () => bildir(t("ayarlar.yalnizMasaustu"));
  if (ad === "serit-goster") { if (canli) { await cagir("pencere_ac", { yuzey: "serit" }).catch((e) => bildir(hataMetni(e))); await seritDurumGetir(); } else guncelle({ seritDurum: { ...durum.seritDurum, gorunur: true } }); }
  else if (ad === "serit-gizle") { if (canli) { await cagir("serit_gizle").catch(() => {}); await seritDurumGetir(); } else guncelle({ seritDurum: { ...durum.seritDurum, gorunur: false } }); }
  else if (ad === "sifirla") guncelle({ sifirlaOnay: true });
  else if (ad === "sifirla-vazgec") guncelle({ sifirlaOnay: false });
  else if (ad === "sifirla-onay") { const a = await ayarlariSifirla(); guncelle({ sifirlaOnay: false }); if (a) { if (!canli) kartTercihKaydet({ kartSirasi: [], gizliKartlar: [], sabitKartlar: [] }); bildir(t("ayarlar.varsayilanaDonduBildirim")); } }
  else if (ad === "servis-kontrol") { if (!canli) return masaustu(); try { const s = await cagir("servis_durumu"); guncelle({ servisBilgi: s, servis: { ...durum.servis, calisiyor: !!s.calisiyor } }); } catch (e) { bildir(hataMetni(e)); } }
  else if (ad === "gunluk-ac") { if (!canli) return masaustu(); try { await cagir("gunluk_klasorunu_ac"); bildir(t("ayarlar.klasorAcildi")); } catch (e) { bildir(hataMetni(e)); } }
  else if (ad === "csv") { if (!canli) return masaustu(); try { const a = await cagir("gecmis_disa_aktar"); bildir(t("ayarlar.disaAktarildi", { ad: a })); } catch (e) { bildir(hataMetni(e)); } }
  else if (ad.startsWith("lisans-")) {
    const tur = { "lisans-mit": "mit", "lisans-apache": "apache", "lisans-ucuncu": "ucuncu_taraf" }[ad];
    if (ad === "lisans-kapat" || !tur) { guncelle({ lisans: null }); return; }
    guncelle({ lisans: { tur, metin: null } });
    let metin;
    if (canli) { try { metin = await cagir("lisans_metni_al", { tur }); } catch (e) { metin = hataMetni(e); } } else metin = t("ayarlar.yalnizMasaustu");
    if (durum.lisans && durum.lisans.tur === tur) guncelle({ lisans: { tur, metin } });
  } else if (ad === "arama-temizle") { guncelle({ ayarArama: "" }); requestAnimationFrame(() => { const g = document.getElementById("ayar-arama"); if (g) g.focus(); }); }
  else if (ad === "bagla-git") guncelle({ pencereSekme: "bagla" });
}

function platformListeDegistir(alan, p) {
  const l = ayar()[alan] || [];
  return ayarYaz({ [alan]: l.includes(p) ? l.filter((x) => x !== p) : [...l, p] });
}

// ---- Tıklama ----
document.addEventListener("click", (e) => {
  if (tikBastir) { e.preventDefault(); return; }
  const be = e.target.closest("[data-baglam-eylem]");
  if (be) { baglamEylem(be.dataset.baglamEylem); return; }
  if (durum.baglam && !e.target.closest("#baglam-menu")) baglamKapat(false);
  const el = e.target.closest("[data-tutamak-kart],[data-kart-sabit],[data-kart-gizle],[data-sekme],[data-psekme],[data-eylem],[data-tercih],[data-gecmis],[data-bagla],[data-ayar],[data-platform-sessiz],[data-ayar-eylem],[data-ayar-bolum],[data-ayrinti]");
  if (!el) return;
  const v = el.dataset;
  if (v.tutamakKart) { durum.tasinan === v.tutamakKart ? tasimaBirak() : (tasimaIptal(), tasimaBasla(v.tutamakKart)); }
  else if (v.kartSabit) sabitleDegistir(v.kartSabit);
  else if (v.kartGizle) gizleDegistir(v.kartGizle);
  else if (v.sekme) guncelle({ sekme: v.sekme });
  else if (v.psekme) { guncelle({ pencereSekme: v.psekme, baglam: null }); if (v.psekme === "gecmis") gecmisYukle(durum.gecmisHavuz); }
  else if (v.eylem) eylem(v.eylem, el);
  else if (v.tercih) tercihSec(v.tercih, v.deger);
  else if (v.gecmis) gecmisYukle(v.gecmis);
  else if (v.bagla) {
    const p = v.platform;
    if (v.bagla === "tara") tara();
    else if (v.bagla === "test") testEt(p);
    else if (v.bagla === "kaydet") anahtarKaydet(p, document.querySelector(`[data-anahtar-girdi="${p}"]`));
    else if (v.bagla === "bagla" || v.bagla === "kes") yerelBagla(p, v.bagla === "bagla");
    else if (v.bagla === "claude-onizle") statuslineOnizle();
    else if (v.bagla === "claude-onayla") statuslineOnayla();
  } else if (v.ayar) {
    if (el.dataset.serit === "ustte") seritKomut("serit_ustte_ayarla", { ustte: !(durum.seritDurum.ustte !== false) }, { ustte: !(durum.seritDurum.ustte !== false) });
    else if (el.dataset.serit === "gecirgen") seritKomut("serit_tiklama_gecirgen_ayarla", { gecirgen: !durum.seritDurum.gecirgen }, { gecirgen: !durum.seritDurum.gecirgen });
    else ayarYaz({ [v.ayar]: !ayar()[v.ayar] });
  } else if (v.platformSessiz) platformListeDegistir("sessizPlatformlar", v.platformSessiz);
  else if (v.ayarEylem) ayarEylem(v.ayarEylem);
  else if (v.ayarBolum) { guncelle({ ayarBolum: v.ayarBolum, ayarArama: "", lisans: null, sifirlaOnay: false }); }
  else if (v.ayrinti && !e.target.closest("button,a,select,input")) guncelle({ sekme: v.ayrinti });
});

// ---- Değişiklik ve girdi ----
const SAYI_ARALIK = { claude5sEsik: [1, 99], claudeHaftaEsik: [1, 99], digerEsik: [1, 99], kayipKotaEsikYuzde: [5, 90], codexEtkinDk: [1, 2], codexBostaDk: [10, 15], servisPort: [0, 65535] };
document.addEventListener("change", (e) => {
  const el = e.target;
  if (el.dataset.tercihSec) tercihSec(el.dataset.tercihSec, el.value);
  else if (el.dataset.ayarSec) ayarYaz({ [el.dataset.ayarSec]: /^sessiz/.test(el.dataset.ayarSec) ? Number(el.value) : el.value });
  else if (el.dataset.ayarSayi) {
    const alan = el.dataset.ayarSayi, [a, b] = SAYI_ARALIK[alan] || [0, 1e9], n = Number(el.value);
    el.defaultValue = el.value;
    if (!Number.isInteger(n) || n < a || n > b) { bildir(t("ayarlar.aralikHatasi", { a, b })); el.value = ayar()[alan]; el.defaultValue = el.value; return; }
    ayarYaz({ [alan]: n });
  } else if (el.dataset.platformEsik) {
    const p = el.dataset.platformEsik, m = { ...(ayar().platformEsikleri || {}) }, n = Number(el.value);
    el.defaultValue = el.value;
    if (el.value === "") delete m[p];
    else if (!Number.isInteger(n) || n < 1 || n > 99) { bildir(t("ayarlar.aralikHatasi", { a: 1, b: 99 })); el.value = m[p] ?? ""; el.defaultValue = el.value; return; }
    else m[p] = n;
    ayarYaz({ platformEsikleri: m });
  } else if (el.hasAttribute("data-demo-yuzey")) { const s = new URLSearchParams(location.search); s.set("yuzey", el.value); s.delete("psekme"); location.search = s.toString(); }
  else if (el.hasAttribute("data-demo-senaryo")) demoKur(el.value);
});
document.addEventListener("input", (e) => {
  if (e.target.hasAttribute("data-ayar-arama")) guncelle({ ayarArama: e.target.value, lisans: null });
});

// ---- Bağlam menüsü açılışı ----
document.addEventListener("contextmenu", (e) => {
  const kart = e.target.closest(".kart[data-havuz]");
  if (!kart || durum.duzenle || YUZEY === "serit") return;
  e.preventDefault();
  baglamAc(kart.dataset.havuz, e.clientX, e.clientY);
});
addEventListener("blur", () => baglamKapat(false));
document.addEventListener("scroll", () => { if (durum.baglam) baglamKapat(false); }, true);

// ---- Klavye ----
document.addEventListener("keydown", (e) => {
  const el = document.activeElement;
  const yazi = el && (el.tagName === "INPUT" || el.tagName === "SELECT" || el.tagName === "TEXTAREA");
  // Bağlam menüsü
  if (durum.baglam) {
    const og = [...document.querySelectorAll("#baglam-menu [role=menuitem]")];
    let i = og.indexOf(el);
    if (e.key === "Escape") { e.preventDefault(); baglamKapat(true); return; }
    if (e.key === "Tab") { baglamKapat(false); return; }
    if (["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key) && og.length) {
      e.preventDefault();
      i = e.key === "Home" ? 0 : e.key === "End" ? og.length - 1 : (i + (e.key === "ArrowDown" ? 1 : -1) + og.length) % og.length;
      og[i].focus(); return;
    }
  }
  if ((e.ctrlKey || e.metaKey) && (e.key === "f" || e.key === "F") && YUZEY === "pencere") {
    e.preventDefault();
    guncelle({ pencereSekme: "ayarlar" });
    requestAnimationFrame(() => requestAnimationFrame(() => { const g = document.getElementById("ayar-arama"); if (g) { g.focus(); g.select(); } }));
    return;
  }
  if (e.key === "Escape" && el && el.id === "ayar-arama" && el.value) { e.preventDefault(); guncelle({ ayarArama: "" }); return; }
  // Klavye taşıma
  if (durum.tasinan) {
    if (["ArrowUp", "ArrowLeft"].includes(e.key)) { e.preventDefault(); tasimaAdim(-1); return; }
    if (["ArrowDown", "ArrowRight"].includes(e.key)) { e.preventDefault(); tasimaAdim(1); return; }
    if (e.key === "Escape") { e.preventDefault(); tasimaIptal(); return; }
  }
  if ((e.key === "F10" && e.shiftKey) || e.key === "ContextMenu") {
    const kart = el && el.closest && el.closest(".kart[data-havuz]");
    if (kart && !durum.duzenle) { e.preventDefault(); const r = kart.getBoundingClientRect(); baglamAc(kart.dataset.havuz, r.left + 16, r.top + 24); return; }
  }
  const grup = el && el.closest && el.closest('[role="tablist"],[role="radiogroup"]');
  if (grup && ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(e.key) && !yazi) {
    const og = [...grup.querySelectorAll('[role="tab"],[role="radio"]')];
    let i = og.indexOf(el); if (i < 0) return;
    i = e.key === "Home" ? 0 : e.key === "End" ? og.length - 1 : (i + (e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1) + og.length) % og.length;
    e.preventDefault(); og[i].focus(); og[i].click(); return;
  }
  if (yazi) return;
  if (e.key === "Enter" && el && el.matches && el.matches(".kart[data-ayrinti]")) { e.preventDefault(); guncelle({ sekme: el.dataset.ayrinti }); return; }
  // Kart odaktayken ↑/↓ önceki/sonraki karta geçer.
  if ((e.key === "ArrowDown" || e.key === "ArrowUp") && el && el.matches && el.matches(".kart[data-havuz]")) {
    const kartlar = [...el.parentElement.querySelectorAll(":scope > .kart[data-havuz]")];
    const s = kartlar[kartlar.indexOf(el) + (e.key === "ArrowDown" ? 1 : -1)];
    if (s) { e.preventDefault(); s.focus(); }
    return;
  }
  if ((e.key === "r" || e.key === "R") && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); eylem("yenile"); }
  else if (e.key === "Escape") {
    if (durum.panel) { guncelle({ panel: null }); return; }
    if (durum.duzenle) { guncelle({ duzenle: false }); return; }
    if (!canli) return;
    if (YUZEY === "acilir") cagir("acilir_gizle").catch(() => {});
    else if (YUZEY === "pencere") cagir("pencere_gizle", { acilirGoster: false }).catch(() => {});
    else cagir("serit_gizle").catch(() => {});
  } else if (e.key === "Enter" && YUZEY === "acilir" && (!el || el === document.body || el.id === "govde")) eylem("genislet");
});

if (YUZEY === "serit") addEventListener("resize", () => guncelle({}));

// ---- Açılış ----
(async () => {
  iskelet();
  temaUygula();
  await dilYukle(durum.tercih.dil);
  if (canli) await canliBaslat(); else await demoBaslat();
  if (YUZEY === "pencere" && durum.pencereSekme === "gecmis") await gecmisYukle(null);
  if (!canli && YUZEY === "pencere" && durum.pencereSekme === "bagla") {
    taramaDenendi = true; await tara();
    if (q.get("btest") === "1") { await Promise.all(["claude", "codex", "agy", "deepseek", "opencode", "dsh"].map(testEt)); await statuslineOnizle(); }
  }
  if (q.get("lisans") && !canli) await ayarEylem("lisans-" + q.get("lisans"));
  yayinla();
  if (YUZEY === "pencere") document.fonts.ready.then(izgaraDengele);
  if (q.get("baglam")) { const h = model.liste.find((x) => x.id === q.get("baglam")) || model.duzenli[0]; if (h) { baglamAc(h.id, 60, 140); yayinla(); } }
  if (q.get("denetim") === "1") (await import("./denetim.js")).denetle();
  if (q.get("denetim") === "tum") (await import("./denetim.js")).denetleTum();
})();

