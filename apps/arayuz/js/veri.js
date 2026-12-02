// AnlikV2 → görünüm modeli. Pencere seçimi veri güdümlü: yalnız yükte olan pencereler.
import { simdi } from "./bicim.js";
import { tempoHesapla, tempoNormalize } from "./tempo.js";

export const SIRA = ["claude", "codex", "agy", "deepseek", "opencode", "dsh"];
export const PLATFORM_AD = { claude: "Claude", codex: "Codex", agy: "Antigravity", deepseek: "DeepSeek", opencode: "OpenCode", dsh: "DeepSeek Harness" };
export const KISA_AD = { claude: "Claude", codex: "Codex", agy: "AGY", deepseek: "DS", opencode: "OC", dsh: "DSH" };

export const platformAdi = (p) => PLATFORM_AD[p] || (p ? p[0].toUpperCase() + p.slice(1) : "?");
export const kisaAd = (p) => KISA_AD[p] || platformAdi(p).slice(0, 4);

const sayiMi = (v) => typeof v === "number" && isFinite(v);
const kis = (v) => Math.max(0, Math.min(1, v));

function havuzAdi(h, platform) {
  const pa = platformAdi(platform);
  let e = String(h.etiket || "").replace(/[\u0000-\u001f\u007f​-‏‪-‮⁦-⁩]/g, "").trim().slice(0, 80);
  if (!e) return pa;
  if (e.toLowerCase().startsWith(pa.toLowerCase() + " ")) e = e.slice(pa.length + 1);
  return e || pa;
}

function pencereYap(anahtar, p, h, simdiMs) {
  let kul = sayiMi(p.kullanilan) ? p.kullanilan : sayiMi(p.kalan) ? 1 - p.kalan : null;
  if (kul == null) return null;
  kul = kis(kul);
  const kalan = sayiMi(p.kalan) ? kis(p.kalan) : 1 - kul;
  const alt = anahtar.startsWith("alt:");
  const o = {
    anahtar, alt, ebeveyn: alt ? (p.ebeveyn || "hafta") : null,
    etiket: p.etiket || "", uzunluk: p.uzunluk_dk || 0,
    kullanilan: kul, kalan, sifirlama: p.sifirlama || null,
    aktif: p.aktif !== false, tasindi: !!p.tasindi,
  };
  if (!o.aktif) { o.kullanilan = 0; o.kalan = 1; o.sifirlama = null; }
  const tah = h.tahmin && h.tahmin[anahtar];
  const r = h.tempo && h.tempo[anahtar];
  o.tempo = r ? tempoNormalize(r, o, simdiMs) : tempoHesapla(o, simdiMs, tah);
  return o;
}

// Eşik (kalan oranı): platform eşiği > Claude 5s/hafta > diğer (Rust BildirimAyari::esik_orani ile aynı kural).
export function esik(platform, anahtar, ayar) {
  const a = ayar || {};
  const pe = a.platformEsikleri && a.platformEsikleri[platform];
  if (sayiMi(pe)) return pe / 100;
  if (platform === "claude" && anahtar === "5s") return (a.claude5sEsik ?? 15) / 100;
  if (platform === "claude" && (anahtar === "hafta" || anahtar.startsWith("alt:"))) return (a.claudeHaftaEsik ?? 30) / 100;
  return (a.digerEsik ?? 20) / 100;
}

export function seviyeBul(p, platform, ayar) {
  if (!p.aktif) return "rahat";
  const e = esik(platform, p.anahtar, ayar);
  if (p.kalan <= e || p.kalan <= 0.001) return "risk";
  if (p.kalan <= Math.min(e * 2, e + 0.25) || (p.tempo.yeter === false && p.tempo.siddet !== "yok")) return "dikkat";
  return "rahat";
}

const AGIRLIK = { rahat: 0, dikkat: 1, risk: 2 };

export function havuzlariCoz(anlik, ayar, servisCalisiyor = true) {
  const simdiMs = simdi();
  const liste = [];
  for (const [id, h] of Object.entries((anlik && anlik.havuzlar) || {})) {
    if (!h || typeof h !== "object") continue;
    const platform = h.platform || id.split("_")[0];
    const pp = [];
    for (const [a, p] of Object.entries(h.pencereler || {})) if (p && typeof p === "object") { const o = pencereYap(a, p, h, simdiMs); if (o) pp.push(o); }
    for (const [a, p] of Object.entries(h.alt_sayaclar || {})) {
      if (!p || (h.pencereler && h.pencereler["alt:" + a])) continue;
      const o = pencereYap("alt:" + a, p, h, simdiMs); if (o) pp.push(o);
    }
    pp.sort((x, y) => (x.alt - y.alt) || (x.uzunluk - y.uzunluk));
    for (const p of pp) p.seviye = seviyeBul(p, platform, ayar);

    const hataSay = sayiMi(h.hata_sayaci) ? h.hata_sayaci : (h.hata ? 2 : 0);
    const hataGoster = !!h.hata && (hataSay > 1 || !pp.length);
    let durum = "ok";
    if (h.durum === "baglanmadi") durum = "baglanmadi";
    else if (!pp.length && h.ek && h.ek.kullanim) durum = "kotasiz";
    else if (!pp.length && hataGoster) durum = "hata";
    else if (!pp.length) durum = "bos";
    const okuma = h.kaynak && h.kaynak.okuma ? Date.parse(h.kaynak.okuma) : null;
    const bayat = pp.length > 0 && (h.durum === "bayat" || (h.kaynak && h.kaynak.guven === "bayat") || hataGoster || !servisCalisiyor);
    const plan = h.plan || (h.ek && h.ek.plan_turu ? { gorunen: h.ek.plan_turu, guven: "tahmini" } : null);
    const aktifler = pp.filter((p) => p.aktif && !p.alt);
    const enDar = aktifler.length ? aktifler.reduce((a, b) => (b.kalan < a.kalan ? b : a)) : null;
    liste.push({
      id, platform, ad: havuzAdi(h, platform), pencereler: pp, durum, bayat, hataGoster,
      hataTur: h.hata && h.hata.tur, okuma, gorulmuyor: h.kesif && h.kesif.yasam === "gorulmuyor",
      plan: plan && (plan.gorunen || plan.kod) ? {
        ad: plan.gorunen || plan.kod,
        tahmini: plan.guven === "tahmini" || (sayiMi(plan.guven) && plan.guven < 0.9) || plan.kaynak === "tahmin",
      } : null,
      enDar, seviye: pp.reduce((s, p) => (AGIRLIK[p.seviye] > AGIRLIK[s] ? p.seviye : s), "rahat"),
      kullanim: h.ek && h.ek.kullanim,
      durumSayfasi: h.durum_sayfasi && h.durum_sayfasi.seviye && h.durum_sayfasi.seviye !== "yok" ? h.durum_sayfasi : null,
      kesif: h.kesif || null, kaynak: h.kaynak || null, hata: h.hata || null, durumHam: h.durum || "",
      ebeveyn: h.kesif && h.kesif.ebeveyn_havuz ? h.kesif.ebeveyn_havuz : null,
    });
  }
  return liste;
}

// En dar limit öne: kalan oranı artan; kotasız/bağlı olmayanlar sona.
export function sirala(liste) {
  const puan = (h) => (h.durum === "baglanmadi" ? 3 : h.gorulmuyor ? 2.5 : !h.enDar ? 2 : h.enDar.kalan);
  return [...liste].sort((a, b) => puan(a) - puan(b) || SIRA.indexOf(a.platform) - SIRA.indexOf(b.platform));
}

export function platformlar(liste) {
  const m = new Map();
  for (const h of liste) {
    if (h.durum === "baglanmadi") continue;
    const p = m.get(h.platform) || { platform: h.platform, havuzlar: [], enDar: null, seviye: "rahat", bayat: true };
    p.havuzlar.push(h);
    if (h.enDar && !h.gorulmuyor && (!p.enDar || h.enDar.kalan < p.enDar.kalan)) { p.enDar = h.enDar; p.seviye = h.enDar.seviye; }
    if (!h.bayat) p.bayat = false;
    m.set(h.platform, p);
  }
  return [...m.values()].sort((a, b) => {
    const ia = SIRA.indexOf(a.platform), ib = SIRA.indexOf(b.platform);
    return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
  });
}

// Keşif: son 48 saatte ilk kez görülen dinamik havuz, henüz "görüldü" denmemişse yenidir.
export function yeniMi(h, gorulen, simdiMs) {
  const kf = h.kesif;
  if (!kf || !kf.dinamik || !kf.ilk_gorulme || h.gorulmuyor) return false;
  const ilk = Date.parse(kf.ilk_gorulme);
  return isFinite(ilk) && simdiMs - ilk < 48 * 3600000 && !(gorulen && gorulen[h.id]);
}
