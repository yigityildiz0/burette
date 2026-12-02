// Bağla sekmesi: tarama, test, anahtar kaydı, agy izni, yerel sayaçlar, Claude statusLine, veri kaynağı tablosu.
// Güvenlik: anahtar alanı type=password; değer okunur okunmaz alandan silinir, durumda tutulmaz.
import { t, dilKodu } from "../i18n.js";
import { k, goreli, sayi, simdi } from "../bicim.js";
import { monogram, SIMGE } from "../bilesenler/simge.js";
import { durum, guncelle } from "../durum.js";
import { canli, cagir, hataMetni } from "../kopru.js";
import { ayar, ayarYaz } from "../ayar.js";
import { platformAdi } from "../veri.js";

const PLATFORMLAR = ["claude", "codex", "agy", "deepseek", "opencode", "dsh"];

// ---- Demo verisi ----
const DEMO_TARAMA = (z) => ({
  zaman: z, claude_kurulu: true, claude_statusline_tanimli: true, claude_statusline_kadran: false, claude_kopru_yas_sn: 41,
  codex_ikili_var: true, codex_auth_var: true, codex_durum: "bulundu", agy_ikili_var: true, agy_okuma: "istek_uzerine",
  deepseek_anahtar_var: false,
  opencode_var: true, opencode_etkin: true, dsh_var: false, dsh_etkin: false,
});
const DEMO_FARK = "--- settings.json\n+++ settings.json (önizleme)\n-  \"statusLine\": { \"command\": \"ccstatus\" }\n+  \"statusLine\": { \"command\": \"kadran statusline --zincir ccstatus\" }";

const bekle = (ms) => new Promise((r) => setTimeout(r, ms));

// ---- Eylemler ----
export async function tara() {
  guncelle({ taraniyor: true });
  try {
    const s = canli ? await cagir("tara") : (await bekle(300), DEMO_TARAMA(new Date(simdi()).toISOString()));
    guncelle({ tarama: s, taraniyor: false });
  } catch (e) { guncelle({ taraniyor: false, bildirim: hataMetni(e) }); }
}

export async function testEt(platform) {
  guncelle({ testler: { ...durum.testler, [platform]: { calisiyor: true } } });
  let sonuc = null, hata = null;
  try {
    sonuc = canli ? await cagir("test_et", { platform }) : (await bekle(500), { platform, basarili: platform !== "deepseek", sure_ms: 180 + platform.length * 37, ozet_tr: platform === "deepseek" ? "API anahtarı yok" : "Okuma başarılı (demo)", ozet_en: platform === "deepseek" ? "No API key" : "Read succeeded (demo)", onbellekten: false });
  } catch (e) { hata = hataMetni(e); }
  guncelle({ testler: { ...durum.testler, [platform]: { calisiyor: false, sonuc, hata } } });
}

export async function anahtarKaydet(platform, girdi) {
  let anahtar = girdi ? girdi.value : "";
  if (girdi) { girdi.value = ""; girdi.defaultValue = ""; }
  if (!anahtar.trim()) { anahtar = ""; return; }
  const mesaj = (m, tur) => guncelle({ anahtarMesaj: { ...durum.anahtarMesaj, [platform]: { m, tur } } });
  try {
    if (!canli) { anahtar = ""; mesaj(t("bagla.demoNot"), "dikkat"); return; }
    const y = await cagir("anahtar_kaydet", { platform, anahtar });
    anahtar = "";
    mesaj(t(y.servisBildirildi ? "bagla.anahtarKaydedildi" : "bagla.anahtarServisBekliyor"), "rahat");
    tara();
  } catch (e) { anahtar = ""; mesaj(t("bagla.anahtarHata", { hata: hataMetni(e) }), "risk"); }
}

export async function yerelBagla(platform, ac) {
  const a = await ayarYaz({ [platform + "Etkin"]: ac });
  if (!a) return;
  await tara();
  if (ac && canli) cagir("yenile_iste", { havuz: platform }).catch(() => {});
}

export async function statuslineOnizle() {
  guncelle({ statusline: { calisiyor: true } });
  try {
    const o = canli ? await cagir("claude_statusline_onizle") : (await bekle(250), { zatenTanimli: true, zatenKadran: false, oncekiKomutVar: true, uygulanabilir: true, farkMetni: DEMO_FARK, hata: null });
    guncelle({ statusline: { onizleme: o } });
  } catch (e) { guncelle({ statusline: { hata: hataMetni(e) } }); }
}

export async function statuslineOnayla() {
  const o = durum.statusline && durum.statusline.onizleme;
  if (!o) return;
  try {
    const y = canli ? await cagir("claude_statusline_uygula", { onay: true, beklenenFark: o.farkMetni }) : { yazildi: false, yedek: null };
    guncelle({ statusline: { sonuc: y, onizleme: null } });
    if (canli) tara();
  } catch (e) { guncelle({ statusline: { ...durum.statusline, hata: hataMetni(e) } }); }
}

// ---- Çizim ----
function rozet(m, sev) { return `<span class="durum-rozet sev-${sev}">${k(m)}</span>`; }

function platformDurumu(p, s, a) {
  if (!s) return ["", "rahat"];
  const kapali = (b) => (b === false ? t("bagla.devreDisiEtiket") : null);
  switch (p) {
    case "claude":
      if (!s.claude_kurulu) return [t("bagla.claudeYok"), "risk"];
      return s.claude_kopru_yas_sn != null ? [t("bagla.kopruBagli", { yas: yasMetni(s.claude_kopru_yas_sn) }), "rahat"] : [t("bagla.kopruYok"), "dikkat"];
    case "codex":
      if (kapali(a.codexEtkin)) return [kapali(a.codexEtkin), "dikkat"];
      return s.codex_durum === "bulundu" ? [t("bagla.codexBulundu"), "rahat"] : s.codex_durum === "giris_gerek" ? [t("bagla.codexGiris"), "dikkat"] : [t("bagla.codexYok"), "risk"];
    case "agy":
      if (!s.agy_ikili_var) return [t("bagla.agyYok"), "risk"];
      return [t("bagla.agySecenekler." + (a.agyOkuma || s.agy_okuma || "kapali")), a.agyOkuma === "kapali" ? "dikkat" : "rahat"];
    case "deepseek":
      if (s.deepseek_anahtar_var && a.deepseekEtkin === false) return [t("bagla.devreDisiEtiket"), "dikkat"];
      return s.deepseek_anahtar_var ? [t("bagla.anahtarVar"), "rahat"] : [t("bagla.anahtarGerek"), "dikkat"];
    default: {
      const varMi = p === "opencode" ? s.opencode_var : s.dsh_var;
      const etkin = p === "opencode" ? a.opencodeEtkin : a.dshEtkin;
      if (etkin) return [t("bagla.yerelBagli"), "rahat"];
      return varMi ? [t("bagla.yerelVar"), "dikkat"] : [t("bagla.yerelYok"), "risk"];
    }
  }
}

function yasMetni(sn) {
  if (sn < 90) return t("birim.sn", { n: sayi(sn) });
  if (sn < 5400) return t("birim.dk", { n: sayi(Math.round(sn / 60)) });
  return t("birim.sa", { n: sayi(Math.round(sn / 3600)) });
}

function testSatiri(p, d) {
  const ts = d.testler[p];
  if (!ts || ts.calisiyor) return "";
  if (ts.hata) return `<p class="test-sonuc risk" role="status">${SIMGE.hata}<span>${k(ts.hata)}</span></p>`;
  const s = ts.sonuc;
  const ozet = dilKodu === "tr" ? s.ozet_tr : s.ozet_en;
  const ek = [`${sayi(s.sure_ms)} ms`, s.onbellekten ? t("bagla.sonBilinen") + (s.yas_sn != null ? " · " + yasMetni(s.yas_sn) : "") : ""].filter(Boolean).join(" · ");
  return `<p class="test-sonuc ${s.basarili ? "rahat" : "risk"}" role="status">${s.basarili ? SIMGE.tamam : SIMGE.hata}<span>${k(ozet)}</span><small>${k(ek)}</small></p>`;
}

function anahtarAlani(p, d) {
  const id = "anahtar-" + p;
  const msg = d.anahtarMesaj[p];
  return `<div class="anahtar-alan"><label class="gizli-etiket" for="${id}">${k(t("bagla.anahtarYerTutucu"))}</label>
<input id="${id}" type="password" maxlength="512" autocomplete="off" spellcheck="false" placeholder="${k(t("bagla.anahtarYerTutucu"))}" data-anahtar-girdi="${p}">
<button type="button" class="metin-dugme" data-bagla="kaydet" data-platform="${p}">${k(t("bagla.kaydet"))}</button></div>
${msg ? `<p class="test-sonuc ${msg.tur}" role="status"><span>${k(msg.m)}</span></p>` : ""}`;
}

function claudeEk(d, s) {
  if (!s || !s.claude_kurulu) return "";
  const sl = d.statusline || {};
  if (s.claude_statusline_kadran || (sl.sonuc && sl.sonuc.yazildi)) {
    const m = sl.sonuc && sl.sonuc.yedek ? t("bagla.statuslineYazildi", { yedek: sl.sonuc.yedek }) : t("bagla.statuslineZaten");
    return `<p class="b-not rahat">${SIMGE.tamam}<span>${k(m)}</span></p>`;
  }
  let o = `<p class="b-not">${k(t("bagla.statuslineNot"))}</p>`;
  if (s.kota_bandi_ipucu) o += `<p class="b-not">${k(s.kota_bandi_ipucu)}</p>`;
  if (sl.hata) o += `<p class="test-sonuc risk" role="status"><span>${k(sl.hata)}</span></p>`;
  const on = sl.onizleme;
  if (on) {
    if (on.hata) o += `<p class="test-sonuc risk"><span>${k(on.hata)}</span></p>`;
    if (on.farkMetni) o += `<pre class="fark" tabindex="0" aria-label="${k(t("bagla.statuslineOnizle"))}">${k(on.farkMetni)}</pre>`;
    if (on.uygulanabilir) o += `<div class="b-eylem"><button type="button" class="metin-dugme vurgulu" data-bagla="claude-onayla">${k(t("bagla.onaylaYaz"))}</button></div>`;
    if (!canli) o += `<p class="b-not">${k(t("bagla.demoNot"))}</p>`;
  } else {
    o += `<div class="b-eylem"><button type="button" class="metin-dugme" data-bagla="claude-onizle"${sl.calisiyor ? " disabled" : ""}>${k(t("bagla.statuslineOnizle"))}</button></div>`;
  }
  return o;
}

function platformKarti(p, d) {
  const s = d.tarama, a = ayar();
  const [durumM, sev] = platformDurumu(p, s, a);
  const ts = d.testler[p];
  let govde = "";
  if (p === "claude") govde = claudeEk(d, s);
  else if (p === "agy") {
    govde = `<label class="satir-sec"><span>${k(t("ayarlar.agyOkumaEtiket"))}</span><select data-ayar-sec="agyOkuma">${["kapali", "istek_uzerine", "otomatik"].map((v) => `<option value="${v}"${v === a.agyOkuma ? " selected" : ""}>${k(t("bagla.agySecenekler." + v))}</option>`).join("")}</select></label>
<p class="b-not dikkat">${k(t("bagla.agyRisk"))}</p>`;
  } else if (p === "deepseek") {
    govde = anahtarAlani(p, d);
  } else if (p === "opencode" || p === "dsh") {
    const etkin = p === "opencode" ? a.opencodeEtkin : a.dshEtkin;
    govde = `<p class="b-not">${k(t("bagla.yerelNot"))}</p><div class="b-eylem"><button type="button" class="metin-dugme${etkin ? "" : " vurgulu"}" data-bagla="${etkin ? "kes" : "bagla"}" data-platform="${p}">${k(t(etkin ? "bagla.yerelKes" : "bagla.yerelBagla"))}</button></div>`;
  }
  const testDugme = `<button type="button" class="metin-dugme" data-bagla="test" data-platform="${p}"${ts && ts.calisiyor ? " disabled" : ""}>${k(t(ts && ts.calisiyor ? "bagla.testCalisiyor" : "bagla.testEt"))}</button>`;
  return `<article class="bagla-kart" aria-labelledby="bk-${p}"><header class="kart-bas">${monogram(p)}<h3 class="kart-ad" id="bk-${p}">${k(t("bagla.platformAdlari." + p))}</h3>${s ? rozet(durumM, sev) : ""}${testDugme}</header>
${govde}${testSatiri(p, d)}</article>`;
}

function sonrakiMetni(h, a) {
  const tur = h.kaynak && h.kaynak.tur;
  if (tur === "mod_koprusu" || tur === "statusline") return t("bagla.olayGudumlu");
  if (h.platform === "codex") return t("bagla.dakikaCift", { etkin: sayi(a.codexEtkinDk), bosta: sayi(a.codexBostaDk) });
  return "–";
}

function kaynakTablosu(d, m) {
  const a = ayar();
  const satirlar = m.liste.filter((h) => h.durum !== "baglanmadi").map((h) => {
    const kaynak = h.kaynak ? t("kaynakTur." + h.kaynak.tur) : "–";
    const guven = h.kaynak ? t("guvenEtiketi." + h.kaynak.guven) : "–";
    const hata = h.hata ? t("hataTurleri." + h.hata.tur) : t("bagla.hataYok");
    const hucre = (s, m2, cls = "") => `<td data-etiket="${k(t("bagla." + s))}"${cls ? ` class="${cls}"` : ""}>${k(m2)}</td>`;
    return `<tr><th scope="row">${k(platformAdi(h.platform) + (h.ad !== platformAdi(h.platform) ? " · " + h.ad : ""))}</th>${hucre("sutunKaynak", kaynak)}${hucre("sutunSonOkuma", h.okuma ? goreli(h.okuma) : "–")}${hucre("sutunSonraki", sonrakiMetni(h, a))}${hucre("sutunSonHata", hata, h.hata ? "risk" : "")}${hucre("sutunGuven", guven)}</tr>`;
  }).join("");
  if (!satirlar) return "";
  const bas = ["sutunPlatform", "sutunKaynak", "sutunSonOkuma", "sutunSonraki", "sutunSonHata", "sutunGuven"].map((s) => `<th scope="col">${k(t("bagla." + s))}</th>`).join("");
  return `<section class="kaynak-bolum" aria-labelledby="kaynak-bas"><h3 class="bolum-bas" id="kaynak-bas">${k(t("bagla.veriKaynagiBaslik"))}</h3>
<table class="kaynak-tablo"><thead><tr>${bas}</tr></thead><tbody>${satirlar}</tbody></table></section>`;
}

export function baglaHtml(d, m) {
  const s = d.tarama;
  const ust = `<div class="bagla-ust"><div class="bu-metin"><h2 class="bolum-bas">${k(t("bagla.baslik"))}</h2><p class="b-not">${k(t("bagla.aciklama"))}</p></div>
<div class="bu-eylem"><button type="button" class="metin-dugme vurgulu" data-bagla="tara"${d.taraniyor ? " disabled" : ""}>${SIMGE.yenile}<span>${k(t(d.taraniyor ? "bagla.taraniyor" : "bagla.tara"))}</span></button>
<span class="b-not">${k(s ? t("bagla.sonTaramaEtiket", { zaman: goreli(s.zaman) }) : t("bagla.taranmadi"))}</span></div></div>`;
  return `${ust}<div class="bagla-liste">${PLATFORMLAR.map((p) => platformKarti(p, d)).join("")}</div>${kaynakTablosu(d, m)}`;
}
