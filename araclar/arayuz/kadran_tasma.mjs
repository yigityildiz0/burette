// Kadran taşma testi: 11 dil × 4 stil × (açık, koyu) × (acilir 340, pencere 1280, serit 520) × senaryolar.
// Sayfa içi denetim (kadran/js/denetim.js) ölçer; bu betik Edge/Chrome headless ile --dump-dom alır.
// Kullanım: node araclar/arayuz/kadran_tasma.mjs [--hizli]   (--hizli: kısa senaryolar)   (KADRAN_TARAYICI ile tarayıcı yolu verilebilir)
import { createServer } from "node:http";
import { readFile, mkdtemp } from "node:fs/promises";
import { existsSync } from "node:fs";
import { join, extname, dirname } from "node:path";
import { tmpdir } from "node:os";
import { execFile } from "node:child_process";
import { fileURLToPath } from "node:url";

const KOK = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "apps", "arayuz");
const TUR = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".png": "image/png" };
const sunucu = createServer(async (iq, ya) => {
  try { const yol = join(KOK, decodeURIComponent(new URL(iq.url, "http://x").pathname)); ya.writeHead(200, { "content-type": TUR[extname(yol)] || "application/octet-stream" }); ya.end(await readFile(yol)); }
  catch { ya.writeHead(404); ya.end(); }
}).listen(0, "127.0.0.1");
await new Promise((r) => sunucu.once("listening", r));
const PORT = sunucu.address().port;

const tarayici = [process.env.KADRAN_TARAYICI || process.env.CETVEL_TARAYICI, "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"].find((y) => y && existsSync(y));
if (!tarayici) { console.error("Tarayıcı bulunamadı"); process.exit(2); }
const profil = await mkdtemp(join(tmpdir(), "kadran-tasma-"));

const DILLER = ["tr", "en", "de", "fr", "es", "pt-BR", "ru", "ja", "ko", "zh-Hans", "zh-Hant"];
const STILLER = ["kadran", "cubuk", "minimal", "karo"];
const TEMALAR = ["acik", "koyu"];
const AYAR = ["genel", "platformlar", "havuzlar", "bildirimler", "teknik", "hakkinda&lisans=mit"].map((b) => `&psekme=ayarlar&ayarbolum=${b}`);
const YUZEYLER = [
  ["acilir", "340,540", ["", "&sekme=claude", "&sekme=codex", "&sekme=agy", "&panel=ayarlar", "&senaryo=sikisik", "&senaryo=hata&sekme=claude",
    "&senaryo=ultra&sekme=claude", "&senaryo=bayat", "&senaryo=bos", "&duzenle=1", "&baglam=claude_max"]],
  ["acilir", "375,760", ["&cubuk=1"]],
  ["pencere", "1280,800", ["", "&duzenle=1", "&sekme=agy", "&psekme=gecmis", "&psekme=bagla&btest=1", "&psekme=ayarlar", ...AYAR, "&psekme=ayarlar&arama=a", "&cubuk=1"]],
  ["pencere", "720,540", ["", "&psekme=bagla&btest=1", "&psekme=ayarlar&ayarbolum=bildirimler", "&psekme=ayarlar&ayarbolum=havuzlar", "&psekme=gecmis"]],
  ["serit", "560,200", ["", "&senaryo=sikisik"]],
];
const hizli = process.argv.includes("--hizli");

function calistir(url, boyut) {
  return new Promise((coz) => {
    execFile(tarayici, ["--headless", "--disable-gpu", "--hide-scrollbars", "--no-first-run", `--user-data-dir=${profil}`, `--window-size=${boyut}`, "--virtual-time-budget=60000", "--dump-dom", url],
      { timeout: 120000, maxBuffer: 8 << 20 }, (h, cikti) => {
        const m = /<pre id="denetim-sonuc"[^>]*>([^<]*)<\/pre>/.exec(cikti || "");
        coz(m ? JSON.parse(m[1].replace(/&quot;/g, '"').replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">")) : [h ? "çalıştırılamadı: " + h.message.slice(0, 80) : "denetim sonucu yok"]);
      });
  });
}

let toplam = 0, hatali = 0;
const ozet = [];
// Her yüzey×senaryo için tek açılış; sayfa 11 dil × 4 stil × 2 tema = 88 birleşimi kendi içinde döner.
for (const [yuzey, boyut, senaryolar] of YUZEYLER) for (const sen of senaryolar) {
  if (hizli && sen.length > 18) continue;
  const url = `http://127.0.0.1:${PORT}/index.html?sol=1&denetim=tum&yuzey=${yuzey}${sen}`;
  const s = await calistir(url, boyut);
  toplam += DILLER.length * STILLER.length * TEMALAR.length;
  const kotu = new Set(s.map((x) => x.split(":")[0]));
  hatali += kotu.size;
  if (s.length) {
    // Aynı sorunu dil/stil/tema başına tekrar yazma: benzersiz iletiler + hangi birleşimlerde.
    const grup = new Map();
    for (const x of s) { const i = x.indexOf(": "); const ileti = i > 0 ? x.slice(i + 2) : x; const yer = i > 0 ? x.slice(0, i) : "?"; if (!grup.has(ileti)) grup.set(ileti, []); grup.get(ileti).push(yer); }
    console.log(`${yuzey} ${boyut}${sen || ""}: ${kotu.size} hatalı birleşim`);
    for (const [ileti, yerler] of [...grup].slice(0, 10)) console.log(`   ${ileti}  [${yerler.length}: ${yerler.slice(0, 3).join(", ")}${yerler.length > 3 ? ", …" : ""}]`);
  }
}
sunucu.close();
console.log(ozet.join("\n"));
console.log(`\nKadran taşma testi: ${toplam} kombinasyon, ${hatali} hatalı.`);
process.exit(hatali ? 1 : 0);
