"""Dopisuje do data/small_bodies.json planetoidy i komety będące celami misji.

Elementy oskulacyjne z JPL Horizons na dzień przelotu sondy (orbity komet zmieniają się między powrotami).
python -I tools/missions/fetch_small_bodies.py
"""
import json
import re
import urllib.parse
import urllib.request
from pathlib import Path

FILE = Path(__file__).resolve().parent.parent.parent / "data" / "small_bodies.json"
# id: zapytanie Horizons, nazwa, dzień przelotu, średnica [km]
NEW = {
    "halley": ("DES=1P;CAP", "1P/Halley", "1986-03-10", 11.0),
    "giacobini-zinner": ("DES=21P;CAP", "21P/Giacobini-Zinner", "1985-09-11", 2.0),
    "grigg-skjellerup": ("DES=26P;CAP", "26P/Grigg-Skjellerup", "1992-07-10", 2.6),
    "borrelly": ("DES=19P;CAP", "19P/Borrelly", "2001-09-22", 4.8),
    "hartley2": ("DES=103P;CAP", "103P/Hartley 2", "2010-11-04", 1.6),
    "braille": ("9969;", "9969 Braille", "1999-07-29", 1.6),
    "gaspra": ("951;", "951 Gaspra", "1991-10-29", 12.2),
    "ida": ("243;", "243 Ida", "1993-08-28", 31.4),
    "mathilde": ("253;", "253 Mathilde", "1997-06-27", 52.8),
    "annefrank": ("5535;", "5535 Annefrank", "2002-11-02", 4.8),
    "steins": ("2867;", "2867 Šteins", "2008-09-05", 5.2),
    "lutetia": ("21;", "21 Lutetia", "2010-07-10", 98.0),
    "toutatis": ("4179;", "4179 Toutatis", "2012-12-13", 2.5),
    "dinkinesh": ("152830;", "152830 Dinkinesh", "2023-11-01", 0.79),
    "donaldjohanson": ("52246;", "52246 Donaldjohanson", "2025-04-20", 5.0),
    "apophis": ("99942;", "99942 Apophis", "2026-12-01", 0.34),
}


def main():
    have = json.loads(FILE.read_text(encoding="utf-8"))
    ids = {b["id"] for b in have}
    for bid, (cmd, name, day, km) in NEW.items():
        if bid in ids:
            continue
        q = urllib.parse.urlencode({"format": "text", "COMMAND": f"'{cmd}'", "OBJ_DATA": "'NO'", "EPHEM_TYPE": "'ELEMENTS'", "CENTER": "'500@10'",
                                    "TLIST": f"'{day}'", "TLIST_TYPE": "'CAL'", "REF_PLANE": "'ECLIPTIC'", "OUT_UNITS": "'AU-D'", "CSV_FORMAT": "'YES'"})
        req = urllib.request.Request("https://ssd.jpl.nasa.gov/api/horizons.api?" + q, headers={"User-Agent": "space-catalog-tools/1.0"})
        t = urllib.request.urlopen(req, timeout=90).read().decode()
        if "$$SOE" not in t:
            print("brak:", bid, re.sub(r"\s+", " ", t[-500:]))
            continue
        r = [x.strip() for x in t.split("$$SOE")[1].split("$$EOE")[0].strip().split(",")]
        # JDTDB, data, EC, QR, IN, OM, W, Tp, N, MA, TA, A, AD, PR
        ec, inc, om, w, ma, a = (float(r[i]) for i in (2, 4, 5, 6, 9, 11))
        have.append({"id": bid, "name": name, "epoch_jd": float(r[0]), "a_au": a, "e": ec, "i": inc, "node": om, "peri": w, "m": ma, "diameter_km": km})
        print(bid, round(a, 3), round(ec, 3), round(inc, 2))
    FILE.write_text(json.dumps(have, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
