"""Rozszerza bazę misji 3D → data/missions_auto.json (misje i kosmodromy) oraz data/catalog/patches.json.

Źródła: deep.py (loty poza orbitę Ziemi), katalog statków i startów (Wikidata, Launch Library 2),
raw/ll2_flights.json (załogi, dokowania, lądowania), raw/gcat_*.tsv (GCAT: orbity robocze, chwile oddzielenia
od rakiety, wymiary rakiet), raw/satcat.csv (orbity zastępczo), raw/wiki.json (opisy), raw/patches.json
(naszywki z Wikimedia Commons). Misje z data/missions.json mają pierwszeństwo.

python -I tools/missions/build_missions.py
"""
import csv
import json
import re
import sys
import unicodedata
import urllib.parse
from collections import Counter, defaultdict
from datetime import datetime, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from patch_picks import ONLY, REJECT  # noqa: E402
import deep  # noqa: E402

RAW = ROOT / "tools" / "catalog" / "raw"
CAT = ROOT / "data" / "catalog"


def js(p, default=None):
    return json.loads(p.read_text(encoding="utf-8")) if p.exists() else default


def slug(s):
    s = unicodedata.normalize("NFKD", s.replace("ł", "l").replace("Ł", "L")).encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9]+", "-", s).strip("-")


def dt(t):
    t = t.replace("Z", "")
    for f in ("%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d"):
        try:
            return datetime.strptime(t, f)
        except ValueError:
            pass
    raise ValueError(t)


def iso(d):
    return d.strftime("%Y-%m-%dT%H:%M:%SZ")


def polish_name(n):
    for a, b in (("Soyuz", "Sojuz"), ("Venera", "Wenera"), ("Luna ", "Łuna "), ("Vostok", "Wostok"), ("Voskhod", "Woschod"), ("Salyut", "Salut"), ("Cosmos ", "Kosmos ")):
        n = n.replace(a, b)
    return n


# ── GCAT (Jonathan McDowell, planet4589.org, CC BY) ────────────────────────
def tsv(name):
    with open(RAW / name, encoding="utf-8", errors="replace") as f:
        rows = [[x.strip() for x in ln.rstrip("\n").split("\t")] for ln in f]
    head = [h.lstrip("#") for h in rows[0]]
    return [dict(zip(head, r)) for r in rows[1:] if len(r) == len(head)]


def gcat_time(t):
    """„1975 Jul 15 1228:48” → datetime; bez godziny albo ze znakiem zapytania – None."""
    for f in ("%Y %b %d %H%M:%S", "%Y %b %d %H%M"):
        try:
            return datetime.strptime(re.sub(r"\s+", " ", t), f)
        except ValueError:
            pass
    return None


def num(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None


LV_ALIAS = {"Soyuz": "Soyuz 11A511", "Kosmos-3M (11K65M)": "Kosmos 11K65M", "Kosmos 11K63": "Kosmos 11K63", "Dnepr 1": "Dnepr", "H-IIB 304": "H-IIB", "Rokot/Briz-KM": "Rokot", "Thor DM-21 Ablestar": "Thor Ablestar",
            "Kosmos-2I": "Kosmos 11K63", "SM-65E Atlas": "Atlas E", "SM-65F Atlas": "Atlas F", "H3-24": "H3-24L", "H3-22": "H3-22S", "Minotaur C": "Minotaur-C 3210", "Athena I": "Athena-1", "Athena II": "Athena-2", "Juno-I": "Jupiter C", "Thor DM-21 Agena-B": "Thor Agena B", "H-I": "H-1",
            "KSLV Naro-1": "Naro-1", "Vulcan VC2S": "Vulcan Centaur VC2S", "KSLV-2 Nuri": "Nuri", "Launch Vehicle Mark-3 (GSLV Mk III)": "GSLV Mk III", "Minotaur IV HAPS": "Minotaur IV", "Unha": "Unha-3", "Pegasus Hybrid": "Pegasus/HAPS", "Kaituozhe-2": "KT-2",
            "Sputnik 8K74PS": "Sputnik 8K71PS", "Vostok-K": "Vostok 8K72K", "Vostok-2M": "Vostok 8A92M", "Starship V1": None}


def lv_name(rocket):
    if rocket in LV_ALIAS:
        return LV_ALIAS[rocket]
    if rocket.startswith("Long March"):
        return "Chang Zheng " + rocket[11:].split("/")[0]
    for a, b in (("Soyuz 2.1a", "Soyuz-2-1A"), ("Soyuz 2.1b", "Soyuz-2-1B"), ("Soyuz ST", "Soyuz-ST-")):
        if rocket.startswith(a):
            return b + (rocket[8] if a.endswith("ST") else "")
    return rocket


# ── rakiety: początek nazwy w Launch Library 2 → id w data/vehicles.json ──
VEHICLES = [("Space Shuttle", "space-shuttle"), ("Soyuz FG", "soyuz-fg"), ("Soyuz 2.1", "soyuz-2"), ("Soyuz-U", "soyuz-u"), ("Soyuz U", "soyuz-u"), ("Soyuz", "soyuz"),
            ("Long March 2F", "long-march-2f"), ("Long March 7", "long-march-7"), ("Long March 5B", "long-march-5b"), ("Long March 5", "long-march-5"), ("Long March 3B", "long-march-3b"),
            ("Titan II GLV", "titan-ii-glv"), ("Titan IIIE", "titan-iiie"), ("Saturn V", "saturn-v"), ("Saturn IB", "saturn-ib"), ("Atlas LV-3B", "atlas-lv3b"), ("Atlas V", "atlas-v"),
            ("Vostok", "vostok-k"), ("Voskhod", "voskhod"), ("Molniya", "molniya-m"), ("Falcon Heavy", "falcon-heavy"), ("Falcon 9", "falcon-9"), ("H-IIB", "h-iib"), ("H-IIA", "h-iia"),
            ("Antares", "antares"), ("Ariane 5", "ariane-5"), ("Ariane 6", "ariane-6"), ("Delta II ", "delta-ii"), ("Delta IV Heavy", "delta-iv-heavy"), ("Proton", "proton-k"), ("UR-500", "proton-k"),
            ("PSLV", "pslv"), ("LVM", "lvm3"), ("GSLV Mk III", "lvm3"), ("Electron", "electron"), ("New Glenn", "new-glenn")]
CENTAUR = ("Atlas LV-3C Centaur", "Atlas SLV-3C Centaur", "Atlas SLV-3D Centaur")

B = ("boosters", "4 boczne bloki", "4 strap-on boosters", "spadły w Kazachstanie", "fell in Kazakhstan")
T = ("tower", "Wieża ratunkowa", "Escape tower", "odrzucona w czasie wznoszenia", "jettisoned during ascent")
F = ("fairing", "Osłona aerodynamiczna", "Payload fairing", "odrzucona w czasie wznoszenia", "jettisoned during ascent")
BURN = ("na niskiej orbicie, spłonął", "in low orbit, burned up")
# Typowy przebieg wznoszenia danej rakiety: (sekundy od startu, części, PL, EN). Chwile są przybliżone
# (różnią się o kilka–kilkanaście sekund między lotami) i tak są opisane w programie.
SOY = lambda crew: [(118, [B], "Odrzucenie bocznych bloków", "Boosters jettisoned"), (157, [T, F] if crew else [F], "Odrzucenie osłony" + (" i wieży ratunkowej" if crew else ""), "Fairing" + (" and escape tower" if crew else "") + " jettisoned"),  # noqa: E731
                    (287, [("core", "Blok A – człon centralny", "Core stage (Block A)", "spadł w Kazachstanie", "fell in Kazakhstan")], "Rozdzielenie członu centralnego, zapłon 3. stopnia", "Core stage separation, third stage ignition"),
                    (529, [("s3", "Blok I – 3. stopień", "Third stage (Block I)", *BURN)], "Statek oddziela się na orbicie", "Spacecraft separates in orbit")]
ASCENT = {
    "space-shuttle": lambda c: [(125, [("srb", "Dwa boczne silniki SRB", "Two Solid Rocket Boosters", "spadły na spadochronach do Atlantyku", "parachuted into the Atlantic")], "Odrzucenie silników SRB", "SRB separation"),
                                (530, [("et", "Zbiornik zewnętrzny (ET)", "External Tank (ET)", "spłonął nad oceanem", "broke up over the ocean")], "Wyłączenie silników głównych, odrzucenie zbiornika", "Main engine cutoff, External Tank separation")],
    "soyuz": SOY, "soyuz-u": SOY, "soyuz-fg": SOY, "soyuz-2": SOY, "voskhod": SOY,
    "titan-ii-glv": lambda c: [(156, [("s1", "1. stopień Titana II", "Titan II first stage", "spadł do Atlantyku", "fell into the Atlantic")], "Rozdzielenie 1. stopnia", "First stage separation"),
                               (361, [("s2", "2. stopień Titana II", "Titan II second stage", *BURN)], "Gemini oddziela się na orbicie", "Gemini separates in orbit")],
    "saturn-ib": lambda c: [(145, [("s-ib", "S-IB – 1. stopień", "S-IB first stage", "spadł do Atlantyku", "fell into the Atlantic")], "Rozdzielenie 1. stopnia S-IB", "S-IB separation"),
                            (165, [T], "Odrzucenie wieży ratunkowej", "Launch escape tower jettison"),
                            (10800, [("s-ivb", "S-IVB – 2. stopień", "S-IVB second stage", *BURN)], "Apollo oddziela się od S-IVB", "Apollo separates from the S-IVB")],
    "falcon-9": lambda c: [(157, [("s1", "1. stopień Falcon 9", "Falcon 9 first stage", None, None)], "Rozdzielenie 1. stopnia", "First stage separation"),
                           (720 if c else 590, [("s2", "2. stopień", "Second stage", "zdeorbitowany", "de-orbited")], "Statek oddziela się na orbicie", "Spacecraft separates in orbit")],
    "long-march-2f": lambda c: [(155, [B[:3] + ("spadły w Chinach", "fell in China"), T], "Odrzucenie bocznych bloków i wieży ratunkowej", "Boosters and escape tower jettisoned"),
                                (160, [("s1", "1. stopień", "First stage", "spadł w Chinach", "fell in China")], "Rozdzielenie 1. stopnia", "First stage separation"),
                                (580, [("s2", "2. stopień", "Second stage", *BURN)], "Shenzhou oddziela się na orbicie", "Shenzhou separates in orbit")],
    "long-march-7": lambda c: [(175, [B[:3] + ("spadły do morza", "fell into the sea")], "Odrzucenie bocznych bloków", "Boosters jettisoned"), (190, [("s1", "1. stopień", "First stage", "spadł do morza", "fell into the sea")], "Rozdzielenie 1. stopnia", "First stage separation"),
                               (600, [("s2", "2. stopień", "Second stage", *BURN)], "Tianzhou oddziela się na orbicie", "Tianzhou separates in orbit")],
    "antares": lambda c: [(220, [("s1", "1. stopień", "First stage", "spadł do Atlantyku", "fell into the Atlantic")], "Rozdzielenie 1. stopnia", "First stage separation"), (230, [F], "Odrzucenie osłony", "Fairing jettison"),
                          (520, [("s2", "2. stopień", "Second stage", *BURN)], "Cygnus oddziela się na orbicie", "Cygnus separates in orbit")],
}
# rakiety, dla których typowy przebieg dotyczy tylko statków do stacji i załogowych
SHIP_ONLY = {"falcon-9", "soyuz-2", "soyuz-u", "soyuz", "soyuz-fg", "antares"}

OWNERS = {"GER": "DE", "SWED": "SE", "CA": "CA", "CHBZ": "BR", "ISRA": "IL", "IT": "IT", "NETH": "NL", "ROC": "TW", "IRAN": "IR", "UKR": "UA", "POL": "PL", "ESRO": "EU", "CZCH": "CZ", "DEN": "DK", "ALG": "DZ", "THAI": "TH",
          "VENZ": "VE", "NKOR": "KP", "EGYP": "EG", "AUS": "AU", "SPN": "ES", "MALA": "MY", "SWTZ": "CH", "ARGN": "AR", "CHLE": "CL", "BELA": "BY", "TURK": "TR", "ECU": "EC", "VTNM": "VN", "AZER": "AZ", "SING": "SG", "NZ": "NZ",
          "PAKI": "PK", "BRAZ": "BR", "VAT": "VA", "SEN": "SN"}
AGENCY = {"National Aeronautics and Space Administration": "NASA", "NASA-Office of Space Science (United States)": "NASA", "NASA-Office of Space Science": "NASA", "European Space Agency": "ESA", "Japan Aerospace Exploration Agency": "JAXA",
          "Russian Federal Space Agency (ROSCOSMOS)": "Roskosmos", "Roscosmos State Corporation": "Roskosmos", "Roscosmos": "Roskosmos", "Indian Space Research Organisation": "ISRO", "China National Space Administration": "CNSA",
          "China Aerospace Science and Technology Corporation": "CASC", "Institute of Space and Astronautical Science": "ISAS", "National Oceanic and Atmospheric Administration": "NOAA", "NOAA Office of Satellite and Product Operations": "NOAA",
          "German Aerospace Center": "DLR", "Soviet Space Program": "Program kosmiczny ZSRR", "Soviet space program": "Program kosmiczny ZSRR", "Environmental Science Services Administration": "ESSA", "Jet Propulsion Laboratory": "NASA / JPL",
          "National Space Development Agency": "NASDA", "National Center of Space Research": "CNES", "National Centre for Space Studies": "CNES", "United States Geological Survey": "USGS", "Italian Space Agency": "ASI",
          "European Space Research Organisation": "ESRO", "Northrop Grumman Space Systems": "Northrop Grumman", "Northrop Grumman Innovation Systems": "Northrop Grumman", "Academy of Sciences of the USSR": "Akademia Nauk ZSRR"}
COUNTRY = {**OWNERS, "US": "US", "CIS": "RU", "PRC": "CN", "ESA": "EU", "JPN": "JP", "IND": "IN", "FR": "FR", "UK": "UK", "SKOR": "KR", "ISS": "INT", "UAE": "AE", "EUME": "EU", "ITSO": "INT"}
STATION_PL = {"International Space Station": "ISS", "Tiangong space station": "stacji Tiangong", "Mir": "stacji Mir", "Tiangong": "stacji Tiangong"}
LANDING_PL = {"Kazakhstan": "w Kazachstanie", "Edwards Air Force Base": "w bazie Edwards", "Atlantic Ocean": "na Atlantyku", "Pacific Ocean": "na Pacyfiku", "Gulf of Mexico": "w Zatoce Meksykańskiej", "Gulf of America": "w Zatoce Meksykańskiej"}

CREW_T = {"human spaceflight", "crewed spacecraft"}
OBS_T = re.compile(r"telescope|observatory|astronomy", re.I)
SOLAR_T = re.compile(r"solar observ|heliophys", re.I)
SCI_LL = {"Astrophysics", "Heliophysics", "Planetary Science", "Biology", "Materials Science", "Resupply", "Tourism", "Human Exploration"}
GOOD_T = re.compile(r"observation satellite|weather satellite|research satellite|geomagnetic|telescope|observatory|astronomy|space station|laborator|geodetic|geodesy|technology demonstration|scientific|human spaceflight|crewed|spaceplane|"
                    r"Progress|Soyuz|Shenzhou|Tianzhou|Cygnus|Transfer Vehicle|Dragon|Bion|Landsat|Explorer|Explorers|oceanograph|navigation satellite|former entity|artificial satellite of the Earth", re.I)
BAD_T = re.compile(r"US-K|DSZ|DS-P1|reconnaissance|Zenit|military|Yantar|Orlets|SIGINT|ELINT|Tselina|GPS Block|GLONASS|amateur|communications|geostationary satellite|rocket|debris|Beidou", re.I)


# loty, w których Wikidata rozdziela statek na części albo nadaje mu inne oznaczenie: (obiekt w katalogu, nazwa en, pl)
FLIGHTS = {
    "1969-018": ("1969-018A", "Apollo 9", "Apollo 9",
                 "Pierwszy lot załogowy modułu księżycowego. Na orbicie Ziemi załoga sprawdziła oddzielenie, samodzielny lot i ponowne dokowanie lądownika Spider.",
                 "First crewed flight of the Lunar Module. In Earth orbit the crew tested separation, free flight and re-docking of the lander Spider."),
    "1973-050": ("1973-050BB", "Skylab 3", "Skylab 3",
                 "Druga załoga stacji Skylab: 59 dni na orbicie, obserwacje Słońca i badania wpływu nieważkości na człowieka.",
                 "The second Skylab crew: 59 days in orbit, observing the Sun and studying the effects of weightlessness on humans."),
    "1975-065": ("1975-065A", "Soyuz 19", "Sojuz 19",
                 "Radziecki statek pierwszego wspólnego lotu ZSRR i USA. 17 lipca 1975 r. połączył się na orbicie ze statkiem Apollo.",
                 "The Soviet craft of the first joint flight of the USSR and the USA. On 17 July 1975 it docked with an Apollo in orbit."),
    "1975-066": ("1975-066A", "Apollo-Soyuz", "Sojuz–Apollo",
                 "Ostatni lot statku Apollo i pierwszy wspólny lot USA i ZSRR. Załogi Apollo i Sojuza 19 spotkały się na orbicie 17 lipca 1975 r.",
                 "The last flight of an Apollo and the first joint flight of the USA and the USSR. The Apollo and Soyuz 19 crews met in orbit on 17 July 1975."),
}

# zniszczone na orbicie – katalogi nie mają daty końca
DESTROYED = {"1993-036": "2009-02-10T16:56Z"}  # Kosmos 2251, zderzenie z Iridium 33


def main():
    crafts, launches = js(CAT / "spacecraft.json"), js(CAT / "launches.json")
    curated = js(ROOT / "data" / "missions.json")
    sites = js(ROOT / "data" / "sites.json")
    wiki, patches = js(RAW / "wiki.json", {}), js(RAW / "patches.json", {})
    launch_by_id = {x["id"]: x for x in launches}
    by_cospar = {}
    for c in crafts:
        if re.fullmatch(r"\d{4}-\d{3}[A-Z]+", c["name"]) and c.get("wiki_en"):  # Wikidata bez nazwy – tytuł artykułu
            c["name"] = re.sub(r"\s*\(.*\)$", "", urllib.parse.unquote(c["wiki_en"].rsplit("/", 1)[-1]).replace("_", " "))
        by_cospar.setdefault(c["id"], c)
    with open(RAW / "satcat.csv", encoding="utf-8") as f:
        satcat = {r["OBJECT_ID"]: r for r in csv.DictReader(f)}
    gcat = {}
    for r in tsv("gcat_satcat.tsv"):
        # do 1962 r. oznaczenia greckie („1958 DEL 2”) – tylko po numerze katalogowym
        gcat.setdefault(r["Piece"] if re.match(r"\d{4}-\d{3}", r["Piece"]) else r["Satcat"].lstrip("0"), r)
    lvs = {}
    for r in tsv("gcat_lv.tsv"):
        for k in (r["LV_Name"], r["LV_Alias"]):
            if k not in ("-", "", "?"):
                lvs.setdefault(re.sub(r"[^a-z0-9+]", "", k.lower()), r)
    vehicles = {v["id"] for v in js(ROOT / "data" / "vehicles.json")}
    by_rocket = defaultdict(list)
    for x in launches:
        by_rocket[x.get("rocket") or ""].append(x)
    new_vehicles = {}
    flights = defaultdict(list)
    for f in js(RAW / "ll2_flights.json", []):
        flights[f["launch"]["id"]].append(f)
    by_desig = defaultdict(list)
    for c in crafts:
        by_desig[c["id"][:8]].append(c)
    known = {m["id"] for m in curated}
    taken = {c["id"][:8] for c in crafts if c.get("m") in known}
    new_sites = []
    no_lv = Counter()

    def site_of(la):
        if la.get("lat") is None:
            return None
        near = [(abs(s["lat"] - la["lat"]) + abs(s["lon"] - la["lon"]), s) for s in sites + new_sites]
        d, s = min(near, key=lambda x: x[0])
        if d < 0.02:
            return s["id"]
        sid = "ll2-" + slug(f"{la['site'].split(',')[0]} {la['pad']}")[:60]
        s = {"id": sid, "name": f"{la['site'].split(',')[0]}, {la['pad']}", "country": la.get("cc") or "", "lat": round(la["lat"], 4), "lon": round(la["lon"], 4)}
        if all(x["id"] != sid for x in new_sites):
            new_sites.append(s)
        return sid

    def vehicle_of(rocket):
        vid = vehicle_known(rocket)
        if vid in vehicles or vid in new_vehicles or not rocket:
            return vid
        g = lvs.get(re.sub(r"[^a-z0-9+]", "", (lv_name(rocket) or "").lower()))
        if not g or not num(g["Length"]) or not num(g["Launch_Mass"]):
            no_lv[rocket] += 1
            return None
        vid = vid or "lv-" + slug(rocket)
        if vid in new_vehicles:
            return vid
        same = [x for k, v in by_rocket.items() for x in v if k == rocket or (not vid.startswith("lv-") and vehicle_known(k) == vid)]
        done = [x for x in same if x.get("status") in ("Success", "Partial Failure", "Failure")]
        ok = [x for x in done if x["status"] == "Success"]
        years = sorted(x["t"][:4] for x in done)
        name = polish_name({"soyuz": "Soyuz (11A511)", "soyuz-u": "Soyuz-U", "soyuz-fg": "Soyuz-FG", "soyuz-2": "Soyuz-2.1", "antares": "Antares", "h-iib": "H-IIB"}.get(vid, rocket))
        stages = int(num(g["LV_Max_Stage"]) or 1)
        cc = (same[0].get("cc") or "") if same else ""
        cc = {"KZ": "RU", "GF": "EU", "MH": "US"}.get(cc, cc)
        if cc == "RU" and years and years[0] < "1992":
            cc = "SU"
        leo = num(g["LEO_Capacity"])
        new_vehicles[vid] = {k: v for k, v in {
            "id": vid, "name": name, "family": g["LV_Family"], "country": cc, "first": years[0] if years else "", "last": years[-1] if years and years[-1] < "2025" else None,
            "height_m": num(g["Length"]), "diameter_m": num(g["Diameter"]), "mass_t": num(g["Launch_Mass"]), "leo_t": leo / 1000 if leo else None, "stages": stages, "launches": len(done), "successes": len(ok),
            "pl": f"Rodzina {g['LV_Family']}, liczba stopni: {stages}. Starty orbitalne w katalogu: {len(done)}, udane: {len(ok)}.",
            "en": f"{g['LV_Family']} family, stages: {stages}. Orbital launches in the catalogue: {len(done)}, successful: {len(ok)}."}.items() if v is not None}
        return vid

    def vehicle_known(rocket):
        if (rocket or "").startswith(CENTAUR):
            return "atlas-centaur"
        if "Agena" in (rocket or "") and (rocket or "").startswith("Atlas"):
            return "atlas-agena"
        if "Delta" in (rocket or "") and rocket.startswith("Thor"):
            return "thor-delta"
        if (rocket or "").startswith("Soyuz-FG") or (rocket or "").startswith("Soyuz FG"):
            return "soyuz-fg-fregat" if "Fregat" in rocket else "soyuz-fg"
        return next((v for p, v in VEHICLES if (rocket or "").startswith(p)), None)

    def fill(m, c, la, text_pl=None, text_en=None):
        """Dane wspólne: start, rakieta, kosmodrom, masa, numer, opis."""
        w = wiki.get(c["id"], {}) if c else {}
        used = {}
        m["pl"], m["en"] = text_pl or w.get("pl"), text_en or w.get("en") or (c or {}).get("short")
        # języki, w których opis pochodzi z Wikipedii (wymaga podania źródła)
        langs = [k for k, own in (("pl", text_pl), ("en", text_en)) if not own and w.get(k)]
        if langs:
            m["wiki"] = langs
        if la:
            m["site"] = site_of(la)
            m["vehicle"] = m.get("vehicle") or vehicle_of(la.get("rocket"))
        if c and c.get("mass") and not m.get("mass_kg"):
            m["mass_kg"] = c["mass"]
        if c:
            m["cospar"] = c["id"]
        used.update({k: v for k, v in m.items() if v is not None})
        return used

    out = []
    # ── loty poza orbitę Ziemi ─────────────────────────────────────────
    for d in deep.M:
        c = by_cospar.get(d["c"])
        la = launch_by_id.get((c or {}).get("launch"))
        t0 = d.get("launch") or (la or {}).get("t")
        if not t0 or not c or d["id"] in known:
            print("pominięta:", d["id"], "(brak startu w katalogu)" if not t0 else "")
            continue
        if not d.get("nm") and c.get("name_pl"):
            nm = c["name_pl"]
        else:
            nm = d.get("nm") or polish_name(c["name"])
        start = dt(t0)
        tr = json.loads(json.dumps(d["tr"])) if isinstance(d["tr"], dict) else special(d["tr"], start)
        tli = iso(start + timedelta(minutes=45))
        if tr["type"] == "lunar" and not tr.get("tli"):
            tr["tli"] = tli
        if tr["type"] == "helio":
            tr["legs"][0]["t"] = tr["legs"][0]["t"] or tli
            for leg in tr["legs"]:
                if "near" in leg:  # punkt obok celu (przelot z daleka): przesunięcie ku Słońcu
                    r, lon, lat = body_at(leg.pop("near"), leg["t"])
                    leg.update(r_au=round(r - leg.pop("off"), 4), ecl_lon=round(lon, 3), ecl_lat=round(lat, 3))
        events = d.get("events") or [{"t": iso(start), "k": "launch", "pl": "Start", "en": "Launch"}] + [{"t": t, "k": k, "pl": a, "en": b} for t, k, a, b in d["ev"]]
        m = {"id": d["id"], "name": nm, "agency": d["ag"], "country": d["cc"], "kind": d["k"], "status": d["st"], "launch": iso(start), "end": d["end"] and (d["end"] if "T" in d["end"] else d["end"] + "T00:00Z"),
             "vehicle": d.get("vehicle"), "mass_kg": d.get("mass"), "crew": d.get("crew"), "horizons": d.get("hz"), "parts": d.get("parts"), "events": events, "traj": tr}
        m = fill(m, c, la, d.get("pl"), d.get("en"))
        if not m.get("pl") or not m.get("en"):
            print("bez opisu:", d["id"], "pl" if not m.get("pl") else "en")
            m["pl"], m["en"] = m.get("pl") or nm, m.get("en") or nm
        out.append(m)
        known.add(d["id"])
        taken.add(d["c"][:8]) if d["c"][:8] not in ("2009-026", "2025-215", "2006-047", "2009-031", "2022-168") else None

    # ── orbita Ziemi: loty załogowe, zaopatrzenie, obserwatoria, satelity badawcze ──
    skipped = Counter()
    for desig, group in sorted(by_desig.items()):
        if desig in taken or desig[:4] < "1957":
            continue
        la = next((launch_by_id[c["launch"]] for c in group if c.get("launch") in launch_by_id), None)
        if not la or la.get("status") not in ("Success", "Partial Failure"):
            skipped["start"] += 1
            continue
        fl = [f for f in flights.get(la["id"], []) if "Lunar Module" not in f["spacecraft"]["spacecraft_config"]["name"]]

        def score(c):
            return (bool(c.get("wiki_pl")) + bool(c.get("wiki_en")) + bool(c.get("img")) + bool(c["id"] in wiki), c["id"].endswith("A"))
        c = max(group, key=score)
        fix = FLIGHTS.get(desig)
        if fix:
            c = dict(next((x for x in group if x["id"] == fix[0]), c), name=fix[1], name_pl=fix[2])
        types = " ; ".join(c.get("type", []))
        crew = []
        for f in fl:
            for a in sorted(f.get("launch_crew") or [], key=lambda a: a["role"]["priority"]):
                if a["astronaut"]["name"] not in crew and a["astronaut"]["name"] != "Laika":
                    crew.append(a["astronaut"]["name"])
        notable = bool(fl) or la.get("type") in SCI_LL or (GOOD_T.search(types) and not BAD_T.search(types))
        if not fix and (not notable or not (c.get("wiki_pl") or c.get("wiki_en"))):
            skipped["mało znane"] += 1
            continue
        piece = desig + "A" if fix else c["id"]
        row, g = satcat.get(piece) or {}, gcat.get(piece) or (gcat.get(str(c.get("norad"))) if desig < "1963" else None) or {}
        peri, apo, inc = num(g.get("Perigee")), num(g.get("Apogee")), num(g.get("Inc"))
        if not peri or not apo or inc is None or peri < 90:  # ostatnia znana orbita
            peri, apo, inc = num(row.get("PERIGEE")), num(row.get("APOGEE")), num(row.get("INCLINATION"))
        si = num(row.get("INCLINATION"))
        if si is not None and inc is not None and apo is not None and apo < 2000 and abs(si - inc) > 8 and num(row.get("APOGEE")) and num(row["APOGEE"]) < 2000:
            peri, apo, inc = num(row["PERIGEE"]), num(row["APOGEE"]), si  # pojedyncze pomyłki w GCAT
        if peri is None or apo is None or inc is None:
            skipped["bez orbity"] += 1
            continue
        if row.get("ORBIT_CENTER", "EA") not in ("EA", "") or apo > 400000 or peri < 90:
            skipped["orbita"] += 1
            continue
        start = dt(la["t"])
        active = row.get("OPS_STATUS_CODE") in ("+", "P", "B", "S", "X")
        mend = max((f["mission_end"] for f in fl if f.get("mission_end")), default=None)
        decay = row.get("DECAY_DATE") and row["DECAY_DATE"] + "T00:00Z"
        t1 = c.get("t1") and (c["t1"] if "T" in c["t1"] else c["t1"] + "T00:00Z")
        end = mend or decay or (None if active else t1)
        if end and dt(end) <= start:
            end = decay if decay and dt(decay) > start else None
        end = DESTROYED.get(desig, end)
        ship = bool(fl)
        if OBS_T.search(types) or la.get("type") == "Astrophysics":
            kind = "solar" if SOLAR_T.search(types) else "observatory"
        elif crew:
            kind = "crewed"
        elif re.search(r"space station", types, re.I) and "module" not in types:
            kind = "station"
        elif la.get("type") == "Resupply" or re.search(r"Progress|Tianzhou|Cygnus|Transfer Vehicle|Dragon", types + " " + c["name"]):
            kind = "cargo"
        elif la.get("type") == "Heliophysics" or SOLAR_T.search(types):
            kind = "solar"
        else:
            kind = "satellite"
        if crew:
            kind = "crewed"
        owner = row.get("OWNER") or c.get("owner") or ""
        cc = "SU" if owner == "CIS" and start.year < 1992 else COUNTRY.get(owner) or (c.get("cc") or [la.get("cc") or ""])[0]
        name = polish_name((c.get("name_pl") if c.get("name_pl") and len(c["name_pl"]) < 60 else None) or c["name"])
        name = re.sub(r"\s*\((statek kosmiczny|satelita|spacecraft|satellite)\)$", "", name)
        mid = slug(c["name"])
        if mid in known:
            mid = f"{mid}-{desig}"
        veh = vehicle_of(la.get("rocket"))
        ev = [{"t": iso(start), "k": "launch", "pl": "Start", "en": "Launch"}]
        parts = []
        # skrócone wznoszenie tylko tam, gdzie przebieg jest powtarzalny
        if veh in ASCENT and (ship or veh not in SHIP_ONLY) and start.year > 1960 and "Vostok" not in la["rocket"]:
            for s, ps, a, b in ASCENT[veh](bool(crew)):
                for p in ps:
                    parts.append({k: v for k, v in zip(("id", "pl", "en", "fate_pl", "fate_en"), p) if v})
                k = "stage" if any(p[0] not in ("tower", "fairing") for p in ps) else "sep"
                ev.append({"t": iso(start + timedelta(seconds=s)), "k": k, "pl": a + " (czas typowy)", "en": b + " (typical time)", "sep": [p[0] for p in ps]})
        # rzeczywista chwila oddzielenia statku od rakiety (GCAT)
        sdt = gcat_time(g.get("SDate", ""))
        if sdt and start + timedelta(seconds=200) < sdt < start + timedelta(hours=14) and (not end or sdt < dt(end)):
            if parts:
                ev[-1].update(t=iso(sdt), pl=ev[-1]["pl"].replace(" (czas typowy)", ""), en=ev[-1]["en"].replace(" (typical time)", ""))
                ev[-1:] = [ev[-1]] if sdt > dt(ev[-2]["t"]) else []
                if ev[-1].get("sep") != [parts[-1]["id"]]:
                    parts.pop()
            else:
                ev.append({"t": iso(sdt), "k": "orbit", "pl": "Oddzielenie od rakiety na orbicie", "en": "Separation from the rocket in orbit"})
        docks = sorted((x for f in fl for x in f.get("docking_events") or [] if x.get("docking")), key=lambda x: x["docking"])
        for x in docks:
            tgt = (x.get("space_station_target") or {}).get("name") or ((x.get("flight_vehicle_target") or {}).get("spacecraft") or {}).get("name")
            if not tgt:
                continue
            a = {"International Space Station": "do ISS", "Mir": "do stacji Mir", "Tiangong space station": "do stacji Tiangong"}.get(tgt, f"z {polish_name(tgt)}")
            b = {"International Space Station": "the ISS"}.get(tgt, tgt)
            if start < dt(x["docking"]) and (not end or dt(x["docking"]) < dt(end)):
                ev.append({"t": x["docking"], "k": "dock", "pl": f"Dokowanie {a}", "en": f"Docking with {b}"})
                if x.get("departure") and (not end or dt(x["departure"]) <= dt(end)):
                    ev.append({"t": x["departure"], "k": "undock", "pl": "Odłączenie", "en": "Undocking"})
        if end:
            land = next((f["landing"] for f in fl if f.get("landing")), None) or {}
            loc = ((land.get("landing_location") or {}).get("name") or "")
            lt = ((land.get("type") or {}).get("name") or "").lower()
            if ship and mend:
                if land.get("success") is False:
                    ev.append({"t": end, "k": "end", "pl": "Koniec lotu – nieudane lądowanie" if crew else "Koniec lotu", "en": "End of flight – landing failed" if crew else "End of flight"})
                elif land.get("success") and land.get("attempt") is not False:
                    sea = "ocean" in loc.lower() or "gulf" in loc.lower() or "splash" in lt or "ocean" in lt
                    where = LANDING_PL.get(loc)
                    ev.append({"t": end, "k": "splash" if sea else "land", "pl": ("Wodowanie" if sea else "Lądowanie") + (f" {where}" if where else f" ({loc})" if loc and len(loc) < 45 else ""),
                               "en": ("Splashdown" if sea else "Landing") + (f" ({loc})" if loc and len(loc) < 45 else "")})
                else:
                    ev.append({"t": end, "k": "entry", "pl": "Wejście w atmosferę", "en": "Re-entry"})
            elif decay and end == decay:
                ev.append({"t": end, "k": "entry", "pl": "Wejście w atmosferę", "en": "Re-entry"})
            else:
                ev.append({"t": end, "k": "end", "pl": "Koniec misji", "en": "Mission ends"})
        ev.sort(key=lambda e: dt(e["t"]))
        ag = (c.get("op") or [la["provider"]])[0]
        ag = AGENCY.get(ag, ag)
        m = {"id": mid, "name": name, "agency": ag if len(ag) < 48 else AGENCY.get(la["provider"], la["provider"]), "country": cc, "kind": kind, "status": "active" if active and not (end and dt(end) < datetime.now()) else "completed",
             "launch": iso(start), "end": end, "vehicle": veh, "crew": crew or None, "norad": int(row["NORAD_CAT_ID"]) if row.get("NORAD_CAT_ID") else c.get("norad"), "parts": parts or None, "events": ev,
             "traj": {"type": "orbit", "body": "earth", "peri_km": peri, "apo_km": apo, "inc": inc}}
        m = fill(m, c, la, *(fix[3:] if fix else ()))
        if not m.get("pl"):
            m["pl"] = facts(m, la, "pl")
        if not m.get("en"):
            m["en"] = facts(m, la, "en")
        out.append(m)
        known.add(mid)

    out.sort(key=lambda m: m["launch"])
    save(ROOT / "data" / "missions_auto.json", {"missions": out, "sites": new_sites, "vehicles": sorted(new_vehicles.values(), key=lambda v: v["id"])})
    print("rakiety z GCAT:", len(new_vehicles), "bez danych:", dict(no_lv))
    print(len(out), "misji,", Counter(m["kind"] for m in out), "kosmodromy:", len(new_sites), "pominięte:", dict(skipped))

    # ── naszywki: najlepszy plik dla każdego statku ────────────────────
    best = {}
    for cid, files in patches.items():
        c = by_cospar.get(cid)
        if c:
            p = choose(c["name"], [f for f in files if f["file"] not in REJECT and ONLY.get(f["file"], c["name"]) == c["name"]])
            if p:
                best[cid] = p
    for mid, files in js(RAW / "patches_missions.json", {}).items():
        # kolejność plików to kolejność wyboru
        files = [f for f in files if f["file"] not in REJECT]
        if files:
            best["m:" + mid] = files[0]
    save(CAT / "patches.json", best)
    print(len(best), "naszywek")


def choose(name, files):
    def rank(f):
        n = f["file"].lower()
        return (not re.search(r"patch|insig|emblem", n), not n.endswith(".svg"), len(n))
    if name:
        nums = re.findall(r"\d+", name)
        words = [w for w in re.findall(r"[a-z]{3,}", name.lower())]
        ok = []
        for k, f in enumerate(files):
            n = f["file"].lower()
            own = re.findall(r"\d+", re.sub(r"\d+px|\(\d+\)", "", n))
            if nums and own and not any(x.lstrip("0") in [y.lstrip("0") for y in own] for x in nums):
                continue  # naszywka innego lotu z tej samej serii
            if k == 0 and f.get("p154") or any(w in n for w in words) or (nums and any(x in own for x in nums)):
                ok.append(f)
        files = ok
    return min(files, key=rank) if files else None


SITE_PL = {"Baikonur Cosmodrome": "Bajkonur", "Plesetsk Cosmodrome": "Plesieck", "Vostochny Cosmodrome": "Wostocznyj", "Kapustin Yar": "Kapustin Jar", "Guiana Space Centre": "Gujana Francuska", "Cape Canaveral SFS": "Cape Canaveral",
           "Kennedy Space Center": "Centrum Kosmiczne Kennedy’ego", "Vandenberg SFB": "Vandenberg", "Taiyuan Satellite Launch Center": "Taiyuan", "Jiuquan Satellite Launch Center": "Jiuquan", "Xichang Satellite Launch Center": "Xichang",
           "Wenchang Space Launch Site": "Wenchang", "Satish Dhawan Space Centre": "Satish Dhawan", "Tanegashima Space Center": "Tanegashima", "Uchinoura Space Center": "Uchinoura", "Wallops Flight Facility": "Wallops",
           "Dombarovskiy": "Jasnyj", "Wallops Island": "Wallops"}


def facts(m, la, lang):
    """Zwięzły opis z samych danych, gdy Wikipedia go nie ma."""
    d = dt(m["launch"])
    pl = lang == "pl"
    mon = "stycznia lutego marca kwietnia maja czerwca lipca sierpnia września października listopada grudnia".split()
    site = la["site"].split(",")[0]
    site = SITE_PL.get(site, site) if pl else site
    day = f"{d.day} {mon[d.month - 1]} {d.year} r." if pl else d.strftime("%d %B %Y").lstrip("0")
    s = [f"Start: {day}, {site}, rakieta {la['rocket']}." if pl else f"Launched {day} from {site} on {la['rocket']}."]
    if m.get("crew"):
        s.append(("Załoga: " if pl else "Crew: ") + ", ".join(m["crew"]) + ".")
    t = m["traj"]
    s.append(f"Orbita {t['peri_km']:.0f} × {t['apo_km']:.0f} km, nachylenie {t['inc']:.1f}°." if pl else f"Orbit {t['peri_km']:.0f} × {t['apo_km']:.0f} km, inclination {t['inc']:.1f}°.")
    if la.get("desc") and not pl:
        s.append(la["desc"])
    return " ".join(s)


def save(p, obj):
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        json.dump(obj, f, ensure_ascii=False, separators=(",", ":"))
        f.write("\n")
    print(f"zapisano {p.relative_to(ROOT)} ({p.stat().st_size // 1024} KiB)")


# ── trasy liczone (kilka okrążeń Słońca) ─────────────────────────────────
def vec(cmd, t):
    """Położenie i prędkość względem Słońca [AU, AU/d], ekliptyka J2000 – JPL Horizons, z pamięcią w raw/."""
    import urllib.parse
    import urllib.request
    key = RAW / "planets" / (re.sub(r"\W", "_", f"{cmd}_{t}") + ".txt")
    if not key.exists():
        key.parent.mkdir(exist_ok=True)
        q = urllib.parse.urlencode({"format": "text", "COMMAND": f"'{cmd}'", "OBJ_DATA": "'NO'", "EPHEM_TYPE": "'VECTORS'", "CENTER": "'500@10'", "TLIST": f"'{t}'", "TLIST_TYPE": "'CAL'",
                                    "REF_PLANE": "'ECLIPTIC'", "VEC_TABLE": "'2'", "OUT_UNITS": "'AU-D'", "CSV_FORMAT": "'YES'"})
        with urllib.request.urlopen(urllib.request.Request("https://ssd.jpl.nasa.gov/api/horizons.api?" + q, headers={"User-Agent": "space-catalog-tools/1.0"}), timeout=90) as r:
            key.write_bytes(r.read())
    row = key.read_text(encoding="utf-8").split("$$SOE")[1].split("$$EOE")[0].strip().split(",")
    v = [float(x) for x in row[2:8]]
    return v[:3], v[3:]


def polar(p):
    from math import atan2, degrees, hypot, sqrt
    r = sqrt(sum(x * x for x in p))
    return r, degrees(atan2(p[1], p[0])) % 360, degrees(atan2(p[2], hypot(p[0], p[1])))


def body_at(name, t):
    cmd = {"halley": "DES=1P;CAP"}[name]
    return polar(vec(cmd, dt(t).strftime("%Y-%m-%d %H:%M"))[0])


def arc(b0, t0, b1, t1, revs, n):
    """Łuk orbity z pełnymi okrążeniami Słońca – wynik zapamiętany w raw/ (liczenie trwa minuty)."""
    key = RAW / "planets" / f"arc_{b0}_{b1}_{t0:%Y%m%d}_{t1:%Y%m%d}_{n}.json"
    if not key.exists():
        key.write_text(json.dumps(arc_compute(b0, t0, b1, t1, revs, n)), encoding="utf-8")
    return json.loads(key.read_text(encoding="utf-8"))


def arc_compute(b0, t0, b1, t1, revs, n):
    """`n` punktów pośrednich orbity między dwoma ciałami (metoda strzałów)."""
    import numpy as np
    from scipy.integrate import solve_ivp
    from scipy.optimize import least_squares
    mu = 2.959122082855911e-04
    p0, v0 = (np.array(x) for x in vec(b0, t0.strftime("%Y-%m-%d %H:%M")))
    p1, _ = (np.array(x) for x in vec(b1, t1.strftime("%Y-%m-%d %H:%M")))
    days = (t1 - t0).total_seconds() / 86400

    def fly(v, ts):
        return solve_ivp(lambda _, y: np.r_[y[3:], -mu * y[:3] / np.linalg.norm(y[:3]) ** 3], (0, days), np.r_[p0, v], t_eval=ts, rtol=1e-9, atol=1e-11).y

    def turns(v):
        y = fly(v, np.linspace(0, days, 200))
        return np.ptp(np.unwrap(np.arctan2(y[1], y[0]))) / (2 * np.pi)
    best = None
    for f in np.linspace(0.80, 1.36, 29):
        s = least_squares(lambda v: fly(v, [days])[:3, -1] - p1, v0 * f, xtol=1e-12)
        if s.cost < 1e-9 and revs < turns(s.x) < revs + 1:
            dv = float(np.linalg.norm(s.x - v0))
            if best is None or dv < best[0]:
                best = (dv, s.x)
    assert best, f"brak orbity {b0}→{b1}"
    print(f"  {b0}→{b1}: odlot {best[0] * 1731.46:.1f} km/s, {turns(best[1]):.2f} okrążenia")
    ts = [days * k / (n + 1) for k in range(1, n + 1)]
    y = fly(best[1], ts)
    out = []
    for k, d in enumerate(ts):
        r, lon, lat = polar(y[:3, k])
        out.append({"t": iso(t0 + timedelta(days=d)), "r_au": round(r, 5), "ecl_lon": round(lon, 3), "ecl_lat": round(lat, 3)})
    return out


def special(name, start):
    t0 = start + timedelta(minutes=45)
    if name == "magellan":
        t1 = dt("1990-08-10T17:00")
        return {"type": "helio", "legs": [{"t": iso(t0), "body": "earth"}, *arc("399", t0, "299", t1, 1, 4), {"t": iso(t1), "body": "venus"}], "final": deep.orb("venus", 295, 8500, 85.5)["orbit"] and deep.orb("venus", 295, 8500, 85.5)}
    # Mariner 10: po przelocie obok Merkurego orbita o okresie dwóch lat merkuriańskich
    ls = [{"t": iso(t0), "body": "earth"}, {"t": "1974-02-05T17:01Z", "body": "venus"}]
    me = [dt("1974-03-29T20:47"), dt("1974-09-21T20:59"), dt("1975-03-16T22:39")]
    ls.append({"t": iso(me[0]), "body": "mercury"})
    for a, b in zip(me, me[1:]):
        ls += arc("199", a, "199", b, 0.5, 3)
        ls.append({"t": iso(b), "body": "mercury"})
    return {"type": "helio", "legs": ls}


if __name__ == "__main__":
    main()
