#!/usr/bin/env python3
"""Scoop manifestini (bucket/kadran.json) ve isteğe bağlı winget taslağını bir sürümün
SHA256SUMS.txt dosyasına göre günceller.

Kaynak, yayımlanmış sürümün SHA256SUMS.txt'sidir (CI'da derlenen varlıklar; yerel derlemenin
özetleri farklıdır, kullanılmaz). Dosya yerelde verilebilir ya da sürümden indirilir.

    python paketleme/scoop_guncelle.py 0.3.0                      # sürümden indirir
    python paketleme/scoop_guncelle.py 0.3.0 --ozetler dist/SHA256SUMS.txt
    python paketleme/scoop_guncelle.py 0.3.0 --winget            # winget taslağını da doldurur

Yalnız standart kitaplık kullanır; çıkış 0 = yazıldı (ya da zaten günceldi).
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.request
from pathlib import Path

DEPO = Path(__file__).resolve().parent.parent
BUCKET = DEPO / "bucket" / "kadran.json"
WINGET = DEPO / "paketleme" / "winget"
DEPO_ADRESI = "https://github.com/yigityildiz0/kadran"
SCOOP_MIMARI = {"64bit": "x64", "arm64": "arm64", "32bit": "x86"}
SURUM_KALIBI = re.compile(r"^\d+\.\d+\.\d+([-.][0-9A-Za-z.]+)?$")


def ozetleri_oku(metin: str) -> dict[str, str]:
    ozetler = {}
    for satir in metin.splitlines():
        parca = satir.strip().split()
        if len(parca) == 2 and re.fullmatch(r"[0-9a-fA-F]{64}", parca[0]):
            ozetler[parca[1].lstrip("*")] = parca[0].lower()
    return ozetler


def indir(surum: str) -> str:
    adres = f"{DEPO_ADRESI}/releases/download/v{surum}/SHA256SUMS.txt"
    with urllib.request.urlopen(adres, timeout=60) as yanit:  # noqa: S310 (sabit https adresi)
        return yanit.read().decode("utf-8")


def varlik_adresi(surum: str, dosya: str) -> str:
    return f"{DEPO_ADRESI}/releases/download/v{surum}/{dosya}"


def scoop_guncelle(surum: str, ozetler: dict[str, str]) -> bool:
    manifest = json.loads(BUCKET.read_text(encoding="utf-8"))
    manifest["version"] = surum
    for scoop_adi, mimari in SCOOP_MIMARI.items():
        dosya = f"Kadran-{mimari}-portable.zip"
        if dosya not in ozetler:
            raise SystemExit(f"SHA256SUMS.txt içinde {dosya} yok.")
        manifest["architecture"][scoop_adi] = {
            "url": varlik_adresi(surum, dosya),
            "hash": ozetler[dosya],
        }
    yeni = json.dumps(manifest, ensure_ascii=False, indent=4) + "\n"
    eski = BUCKET.read_text(encoding="utf-8")
    if yeni == eski:
        print("bucket/kadran.json zaten güncel.")
        return False
    BUCKET.write_text(yeni, encoding="utf-8", newline="\n")
    print(f"bucket/kadran.json → {surum}")
    return True


def winget_guncelle(surum: str, ozetler: dict[str, str]) -> None:
    for sablon in sorted(WINGET.glob("sablon/*.yaml")):
        metin = sablon.read_text(encoding="utf-8").replace("{{SURUM}}", surum)
        for mimari in SCOOP_MIMARI.values():
            dosya = f"Kadran-{mimari}-setup.exe"
            if dosya not in ozetler:
                raise SystemExit(f"SHA256SUMS.txt içinde {dosya} yok.")
            metin = metin.replace(f"{{{{URL_{mimari.upper()}}}}}", varlik_adresi(surum, dosya))
            metin = metin.replace(f"{{{{SHA256_{mimari.upper()}}}}}", ozetler[dosya].upper())
        hedef = WINGET / "manifests" / "y" / "yigityildiz0" / "Kadran" / surum / sablon.name
        hedef.parent.mkdir(parents=True, exist_ok=True)
        hedef.write_text(metin, encoding="utf-8", newline="\n")
        print(f"winget → {hedef.relative_to(DEPO).as_posix()}")


def main() -> int:
    ayr = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ayr.add_argument("surum", help="ör. 0.3.0 (baştaki v kabul edilir)")
    ayr.add_argument("--ozetler", type=Path, help="yerel SHA256SUMS.txt (yoksa sürümden indirilir)")
    ayr.add_argument("--winget", action="store_true", help="winget taslağını da üret")
    a = ayr.parse_args()
    surum = a.surum.removeprefix("v")
    if not SURUM_KALIBI.match(surum):
        raise SystemExit(f"Geçersiz sürüm: {a.surum}")
    metin = a.ozetler.read_text(encoding="utf-8") if a.ozetler else indir(surum)
    ozetler = ozetleri_oku(metin)
    scoop_guncelle(surum, ozetler)
    if a.winget:
        winget_guncelle(surum, ozetler)
    return 0


if __name__ == "__main__":
    sys.exit(main())
