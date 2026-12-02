// Tauri köprüsü. Tauri yoksa (tarayıcı) canli=false; çağıranlar demo veriye düşer.
const T = typeof window !== "undefined" ? window.__TAURI__ : null;
export const canli = !!(T && T.core && T.core.invoke);

export async function cagir(komut, args = {}) {
  if (!canli) throw new Error("canli-degil");
  return T.core.invoke(komut, args);
}

// Komut Rust'ta yoksa (ör. maliyet_oku) null döner; arayüz zarifçe düşer.
export async function cagirYoksaNull(komut, args = {}) {
  try { return await cagir(komut, args); } catch { return null; }
}

export async function dinle(olay, fn) {
  if (!canli || !T.event) return () => {};
  return T.event.listen(olay, (e) => fn(e.payload));
}

export function surukle() {
  try { T.window.getCurrentWindow().startDragging(); } catch { /* yok */ }
}

export function hataMetni(e) {
  if (!e) return "";
  if (typeof e === "string") return e;
  return e.message || String(e);
}
