// YEDEK: Rust `tempo` alanı yoksa aynı formülle hesaplar. Rust her pencere için tempo yazınca bu modül silinebilir.
// beklenen = geçen/uzunluk; fark = kullanılan − beklenen; |fark| ≤ %2 planında, ≤6 hafif, ≤12 orta, üstü güçlü;
// pencerenin ilk %3'ünde bilinmiyor; yeter = kalan/hız ≥ kalan süre.

const ESKI = { onde: "acikta", geride: "yedekte" };

export function siddetBul(fark) {
  const a = Math.abs(fark);
  return a <= 0.02 ? "yok" : a <= 0.06 ? "hafif" : a <= 0.12 ? "orta" : "guclu";
}

// Rust'tan geleni ortak biçime getirir.
export function tempoNormalize(r, p, simdiMs) {
  const durum = ESKI[r.durum] || r.durum || "bilinmiyor";
  const beklenen = beklenenOran(p, simdiMs);
  return {
    durum, fark: typeof r.fark === "number" ? r.fark : 0,
    siddet: r.siddet || siddetBul(r.fark || 0),
    yeter: r.yeter ?? null, bitis: r.bitis ? Date.parse(r.bitis) : null,
    risk: typeof r.risk === "number" ? r.risk : null, beklenen, kaynak: "rust",
  };
}

export function beklenenOran(p, simdiMs) {
  if (!p.sifirlama || !p.uzunluk) return null;
  const D = p.uzunluk * 60000, son = Date.parse(p.sifirlama);
  if (!isFinite(son)) return null;
  const g = (simdiMs - (son - D)) / D;
  return g < 0 || g > 1 ? null : g;
}

// tahmin v2 sifirlamada_kullanim p10/p50/p90 → "sıfırlamadan biter" olasılığı (%5 adım).
export function riskTahmin(tahmin) {
  const s = tahmin && tahmin.sifirlamada_kullanim;
  if (!s || typeof s.p50 !== "number") return null;
  const { p10 = s.p50, p50, p90 = s.p50 } = s;
  let F;
  if (p10 >= 1) F = 0.05;
  else if (p50 >= 1) F = 0.1 + 0.4 * (1 - p10) / Math.max(1e-6, p50 - p10);
  else if (p90 >= 1) F = 0.5 + 0.4 * (1 - p50) / Math.max(1e-6, p90 - p50);
  else F = 0.95;
  return Math.round(Math.min(0.95, Math.max(0.05, 1 - F)) * 20) / 20;
}

export function tempoHesapla(p, simdiMs, tahmin) {
  const beklenen = beklenenOran(p, simdiMs);
  const bos = { durum: "bilinmiyor", fark: 0, siddet: "yok", yeter: null, bitis: null, risk: null, beklenen, kaynak: "yedek" };
  if (beklenen == null || !p.aktif) return bos;
  if (beklenen < 0.03) return bos;
  const fark = p.kullanilan - beklenen;
  const durum = Math.abs(fark) <= 0.02 ? "planinda" : fark < 0 ? "yedekte" : "acikta";
  const D = p.uzunluk * 60000, son = Date.parse(p.sifirlama);
  const hiz = p.kullanilan / (beklenen * D); // oran/ms
  const kalanSure = son - simdiMs;
  let yeter = true, bitis = null;
  if (p.kalan <= 0) { yeter = false; bitis = simdiMs; }
  else if (hiz > 0) { const ms = p.kalan / hiz; yeter = ms >= kalanSure; if (!yeter) bitis = simdiMs + ms; }
  return { durum, fark, siddet: siddetBul(fark), yeter, bitis, risk: yeter ? null : riskTahmin(tahmin), beklenen, kaynak: "yedek" };
}
