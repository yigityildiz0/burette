// Tarayıcı demo kipi: ornek-anlik.json + ornek-maliyet.json ve senaryolar.
export const SENARYOLAR = ["normal", "sikisik", "bayat", "hata", "ultra", "bos"];

const ekle = (iso, dk) => new Date(Date.parse(iso) + dk * 60000).toISOString();

export async function demoYukle(senaryo) {
  const [a, m] = await Promise.all([
    fetch(new URL("../ornek-anlik.json", import.meta.url)).then((r) => r.json()),
    fetch(new URL("../ornek-maliyet.json", import.meta.url)).then((r) => r.json()).catch(() => null),
  ]);
  const z = a.zaman, H = a.havuzlar;
  const servis = { calisiyor: true, baslatmaOnerisi: true };
  const cl = H.claude_max, cx = H.codex_plus;
  // Ortak: Codex 5s penceresi var ama başlamadı.
  if (cx) cx.pencereler["5s"] = { uzunluk_dk: 300, kullanilan: 0, kalan: 1, aktif: false };
  if (senaryo !== "ultra" && cl) {
    cl.plan = { kod: "claude_max5", gorunen: "Max 5x", kaynak: "profil", guven: "kesin" };
    cl.pencereler["5s"] = { uzunluk_dk: 300, kullanilan: 0.34, kalan: 0.66, sifirlama: ekle(z, 170) };
    cl.pencereler["alt:fable"] = { uzunluk_dk: 10080, kullanilan: 0.12, kalan: 0.88, sifirlama: cl.pencereler.hafta.sifirlama, etiket: "Fable", ebeveyn: "hafta" };
    delete cl.alt_sayaclar.fable;
    cl.tempo = { hafta: { durum: "acikta", fark: 0.09, siddet: "orta", yeter: false, bitis: ekle(z, 60 * 66), risk: 0.5 } };
  }
  if (senaryo === "ultra" && cl) cl.plan = { kod: "claude_ultra", gorunen: "Ultra", kaynak: "get_usage", guven: "tahmini" };
  if (senaryo === "sikisik") {
    if (cl) {
      Object.assign(cl.pencereler["5s"], { kullanilan: 0.96, kalan: 0.04 });
      Object.assign(cl.pencereler.hafta, { kullanilan: 0.91, kalan: 0.09 });
      cl.tempo = { hafta: { durum: "acikta", fark: 0.27, siddet: "guclu", yeter: false, bitis: ekle(z, 300), risk: 0.95 } };
    }
    if (H.agy_gemini) Object.assign(H.agy_gemini.pencereler["5s"], { kullanilan: 0.88, kalan: 0.12 });
  }
  if (senaryo === "bayat") {
    servis.calisiyor = false;
    for (const h of Object.values(H)) if (h.kaynak) { h.kaynak.okuma = ekle(z, -42); h.durum = h.durum === "ok" ? "bayat" : h.durum; }
  }
  if (senaryo === "hata") {
    if (cl) { cl.hata = { tur: "zaman_asimi" }; cl.hata_sayaci = 3; cl.kaynak.okuma = ekle(z, -18); }
    if (H.agy_gemini) { H.agy_gemini.hata = { tur: "ag" }; H.agy_gemini.hata_sayaci = 1; }
  }
  if (senaryo === "bos") { a.havuzlar = {}; return { anlik: a, maliyet: null, servis }; }
  return { anlik: a, maliyet: m, servis };
}

// 24 saatlik yapay geçmiş (yalnız demo).
export function demoGecmis(h, simdiMs) {
  const p = h.enDar; if (!p) return [];
  const o = [];
  for (let i = 96; i >= 0; i--) {
    const z = simdiMs - i * 15 * 60000;
    const kul = Math.max(0, p.kullanilan - (i / 96) * p.kullanilan * 0.6 + Math.sin(i / 7) * 0.01);
    o.push({ zaman: z, kullanilan: Math.min(1, kul), kalan: Math.max(0, 1 - kul) });
  }
  return o;
}
