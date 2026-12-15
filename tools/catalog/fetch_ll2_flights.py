"""Pobiera z Launch Library 2 loty statków (załoga, dokowania, lądowanie) → raw/ll2_flights.json.

Serwer deweloperski lldev.thespacedevs.com, jak w fetch_ll2.py.
python -I tools/catalog/fetch_ll2_flights.py
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from common import RAW, fetch  # noqa: E402

BASE = "https://lldev.thespacedevs.com/2.3.0/spacecraft_flights/?mode=detailed&limit=25&ordering=id&offset="


def main():
    out, off = [], 0
    while True:
        t = fetch(BASE + str(off), cache_key=f"ll2f/{off:05d}.json", delay=0.5)
        if not t:
            break
        d = json.loads(t)
        out += d["results"]
        print(f"{len(out)}/{d['count']}", flush=True)
        if not d.get("next"):
            break
        off += 25
    (RAW / "ll2_flights.json").write_text(json.dumps(out, ensure_ascii=False), encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
