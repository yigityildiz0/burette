// Satır içi SVG simgeler (süs olanlar aria-hidden).
import { kisaAd } from "../veri.js";

const s = (d, ek = "") => `<svg class="sim" viewBox="0 0 16 16" aria-hidden="true" focusable="false" ${ek}>${d}</svg>`;
const cizgi = (d) => `<path d="${d}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`;

export const SIMGE = {
  yenile: s(cizgi("M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3")),
  ayar: s(cizgi("M8 10.2a2.2 2.2 0 1 0 0-4.4 2.2 2.2 0 0 0 0 4.4Z") + cizgi("M8 1.8v1.6M8 12.6v1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M1.8 8h1.6M12.6 8h1.6M3.6 12.4l1.1-1.1M11.3 4.7l1.1-1.1")),
  genislet: s(cizgi("M9.5 2.5h4v4M13.5 2.5 8.5 7.5M6.5 13.5h-4v-4M2.5 13.5l5-5")),
  cik: s(cizgi("M8 2v5.5M4.6 4.2a5 5 0 1 0 6.8 0")),
  geri: s(cizgi("M10 3 5 8l5 5")),
  kapat: s(cizgi("M4 4l8 8M12 4l-8 8")),
  dikkat: s(`<path d="M8 1.8 15 14H1Z" fill="currentColor"/><path d="M8 6v3.6M8 11.6v.1" stroke="var(--zemin)" stroke-width="1.6" stroke-linecap="round"/>`),
  risk: s(`<path d="M5.2 1.5h5.6l3.7 3.7v5.6l-3.7 3.7H5.2l-3.7-3.7V5.2Z" fill="currentColor"/><path d="M8 4.6v4.2M8 11.2v.1" stroke="var(--zemin)" stroke-width="1.6" stroke-linecap="round"/>`),
  bayat: s(cizgi("M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12ZM8 4.8V8l2.2 1.4")),
  hata: s(cizgi("M2 13.5h12L8 2.5Z") + cizgi("M8 6.5v3M8 11.5v.1")),
  yildiz: s(cizgi("M8 1.8l1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6Z")),
  yildizDolu: s(`<path d="M8 1.8l1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6Z" fill="currentColor" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>`),
  tamam: s(cizgi("M3 8.5l3 3 7-7")),
  baglanti: s(cizgi("M6.5 9.5l3-3M5 7.5 3.6 8.9a2.5 2.5 0 0 0 3.5 3.5L8.5 11M11 8.5l1.4-1.4a2.5 2.5 0 0 0-3.5-3.5L7.5 5")),
  ara: s(cizgi("M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10ZM10.6 10.6 14 14")),
  tutamak: s(`<g fill="currentColor"><circle cx="6" cy="4" r="1.1"/><circle cx="10" cy="4" r="1.1"/><circle cx="6" cy="8" r="1.1"/><circle cx="10" cy="8" r="1.1"/><circle cx="6" cy="12" r="1.1"/><circle cx="10" cy="12" r="1.1"/></g>`),
};

export function seviyeSimge(sev) { return sev === "risk" ? SIMGE.risk : sev === "dikkat" ? SIMGE.dikkat : ""; }

// Kadran logosu (grafit yuvarlak kare, 270° yay, mercan→amber, tepe çentiği, ibre). Kimlik çakışmasın diye ön ek.
let logoSay = 0;
export function logo(boyut = 20) {
  const i = "lg" + (logoSay++);
  return `<svg class="logo" width="${boyut}" height="${boyut}" viewBox="0 0 256 256" aria-hidden="true" focusable="false">
<defs><linearGradient id="${i}z" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#23262E"/><stop offset="1" stop-color="#111317"/></linearGradient>
<linearGradient id="${i}v" x1="0" y1="1" x2="1" y2="0"><stop offset="0" stop-color="#FF6B57"/><stop offset="1" stop-color="#FFC46A"/></linearGradient></defs>
<rect x="8" y="8" width="240" height="240" rx="58" fill="url(#${i}z)"/>
<path d="M78.5 187.5A70 70 0 1 1 177.5 187.5" fill="none" stroke="#fff" stroke-opacity=".11" stroke-width="18" stroke-linecap="round"/>
<path d="M78.5 187.5A70 70 0 1 1 188.3 102.4" fill="none" stroke="url(#${i}v)" stroke-width="18" stroke-linecap="round"/>
<line x1="128" y1="53" x2="128" y2="83" stroke="#fff" stroke-opacity=".9" stroke-width="5" stroke-linecap="round"/>
<line x1="128" y1="138" x2="167.6" y2="114.6" stroke="#F3F4F6" stroke-width="9" stroke-linecap="round"/>
<circle cx="128" cy="138" r="13" fill="#F3F4F6"/><circle cx="128" cy="138" r="5" fill="#16181D"/></svg>`;
}

const MONO = { claude: "CL", codex: "CX", agy: "AG", deepseek: "DS", opencode: "OC", dsh: "DH" };
export function monogram(p) {
  const harf = MONO[p] || kisaAd(p).slice(0, 2).toUpperCase();
  return `<span class="mono" data-plt="${p.replace(/[^a-z0-9_-]/gi, "")}" aria-hidden="true">${harf}</span>`;
}
