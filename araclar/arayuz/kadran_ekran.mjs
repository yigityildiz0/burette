// Kadran demo ekran görüntüleri (2x). Kullanım: node araclar/arayuz/kadran_ekran.mjs [--cikti=KLASÖR]
// Varsayılan çıktı: depo kökündeki target/ekran (KADRAN_EKRAN ortam değişkeniyle de verilebilir).
import { createServer } from "node:http";
import { readFile, mkdtemp, mkdir } from "node:fs/promises";
import { existsSync } from "node:fs";
import { join, extname, dirname, resolve } from "node:path";
import { tmpdir } from "node:os";
import { execFile } from "node:child_process";
import { fileURLToPath } from "node:url";

const KOK = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "apps", "arayuz");
const arg = process.argv.find((a) => a.startsWith("--cikti="));
const CIKTI = resolve(arg ? arg.slice(8) : process.env.KADRAN_EKRAN || process.env.CETVEL_EKRAN || join(KOK, "..", "..", "target", "ekran"));
const TUR = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const sunucu = createServer(async (iq, ya) => {
  try { const yol = join(KOK, decodeURIComponent(new URL(iq.url, "http://x").pathname)); ya.writeHead(200, { "content-type": TUR[extname(yol)] || "application/octet-stream" }); ya.end(await readFile(yol)); }
  catch { ya.writeHead(404); ya.end(); }
}).listen(0, "127.0.0.1");
await new Promise((r) => sunucu.once("listening", r));
const PORT = sunucu.address().port;
const tarayici = [process.env.KADRAN_TARAYICI || process.env.CETVEL_TARAYICI, "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"].find((y) => y && existsSync(y));
if (!tarayici) { console.error("Tarayıcı bulunamadı"); process.exit(2); }
const profil = await mkdtemp(join(tmpdir(), "kadran-ekran-"));
await mkdir(CIKTI, { recursive: true });

const isler = [];
for (const dil of ["tr", "en"]) for (const stil of ["kadran", "cubuk", "minimal", "karo"]) for (const tema of ["acik", "koyu"])
  isler.push([`acilir-${stil}-${tema}-${dil}`, "340,540", `yuzey=acilir&sekme=claude&dil=${dil}&stil=${stil}&tema=${tema}`]);
for (const dil of ["tr", "en"]) {
  const tema = dil === "tr" ? "koyu" : "acik";
  isler.push([`acilir-ultra-${dil}`, "340,540", `yuzey=acilir&senaryo=ultra&sekme=claude&dil=${dil}&stil=kadran&tema=koyu`]);
  isler.push([`acilir-sikisik-${dil}`, "340,540", `yuzey=acilir&senaryo=sikisik&dil=${dil}&stil=cubuk&tema=koyu`]);
  isler.push([`acilir-tumu-${dil}`, "340,540", `yuzey=acilir&dil=${dil}&stil=minimal&tema=acik`]);
  isler.push([`pencere-simdi-${dil}`, "1280,800", `yuzey=pencere&dil=${dil}&stil=kadran&tema=${tema}`]);
  isler.push([`pencere-gecmis-${dil}`, "1280,800", `yuzey=pencere&psekme=gecmis&dil=${dil}&stil=kadran&tema=${tema}`]);
  isler.push([`pencere-bagla-${dil}`, "1280,800", `yuzey=pencere&psekme=bagla&btest=1&dil=${dil}&stil=kadran&tema=${tema}`]);
  isler.push([`pencere-ayarlar-${dil}`, "1280,800", `yuzey=pencere&psekme=ayarlar&ayarbolum=bildirimler&dil=${dil}&stil=kadran&tema=${tema}`]);
  isler.push([`serit-${dil}`, "560,200", `yuzey=serit&dil=${dil}&tema=koyu`]);
  isler.push([`demo-sayfa-${dil}`, "1280,800", `yuzey=acilir&cubuk=1&dil=${dil}&stil=kadran&tema=${tema}`]);
}
for (const [ad, boyut, sorgu] of isler) {
  const sol = sorgu.includes("cubuk=1") ? "" : "sol=1&";
  await new Promise((coz) => execFile(tarayici, ["--headless", "--disable-gpu", "--hide-scrollbars", "--no-first-run", `--user-data-dir=${profil}`, `--window-size=${boyut}`,
    "--force-device-scale-factor=2", "--virtual-time-budget=4000", `--screenshot=${join(CIKTI, ad + ".png")}`, `http://127.0.0.1:${PORT}/index.html?${sol}${sorgu}`], { timeout: 30000 }, () => coz()));
}
sunucu.close();
console.log(`${isler.length} görüntü → ${CIKTI}`);
