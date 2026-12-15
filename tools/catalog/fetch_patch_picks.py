"""Pobiera z Wikimedia Commons autora i licencję naszywek wybranych ręcznie (patch_picks.PICKED)
→ raw/patches_missions.json {misja: [pliki z licencją]}.

python -X utf8 tools/catalog/fetch_patch_picks.py   (po build_catalog.py; potem build_missions.py)
"""
import hashlib
import json
import os
import sys
import urllib.parse

sys.path.insert(0, os.path.dirname(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "missions"))
from common import RAW, fetch  # noqa: E402
from fetch_commons import API as COMMONS, plain  # noqa: E402
from patch_picks import PICKED  # noqa: E402


want = {m: [f] for m, f in PICKED.items()}
names = sorted({f[0].upper() + f[1:] for v in want.values() for f in v if "|" not in f})
print("nazw do sprawdzenia:", len(names), flush=True)
meta = {}
for i in range(0, len(names), 50):
    part = names[i:i + 50]
    key = hashlib.sha1("|".join(part).encode()).hexdigest()[:16]
    t = fetch(COMMONS + urllib.parse.quote("|".join("File:" + f for f in part)), cache_key=f"patch_picks/{key}.json", delay=1.0)
    for p in json.loads(t or "{}").get("query", {}).get("pages", {}).values():
        info = (p.get("imageinfo") or [{}])[0]
        em = info.get("extmetadata") or {}
        lic = plain((em.get("LicenseShortName") or {}).get("value"))
        if lic:
            meta[p["title"][5:]] = {"file": p["title"][5:], "author": plain((em.get("Artist") or {}).get("value")) or "", "license": lic,
                                    "url": (em.get("LicenseUrl") or {}).get("value") or ""}
    if i % 1000 == 0:
        print(i, len(meta), flush=True)
out = {}
for m, fs in want.items():
    ok = [meta[f[0].upper() + f[1:]] for f in fs if f[0].upper() + f[1:] in meta]
    if ok:
        out[m] = ok
json.dump(out, open(RAW / "patches_missions.json", "w", encoding="utf-8"), ensure_ascii=False, indent=0)
print("misje:", len(out), "brak:", [m for m in PICKED if m not in out])
