"""Pobiera z Wikipedii wstępy artykułów o statkach (PL i EN) oraz z Wikimedia Commons naszywki misji
→ raw/wiki.json, raw/patches.json.

Naszywka pochodzi z Wikidata (P154) albo z plików artykułu w angielskiej Wikipedii, których nazwa na to
wskazuje. Liczą się tylko pliki z Commons ze znaną licencją.
python -I tools/catalog/fetch_wiki.py   (po build_catalog.py)
"""
import json
import os
import re
import sys
import urllib.parse

sys.path.insert(0, os.path.dirname(__file__))
from common import OUT, RAW, fetch  # noqa: E402
from fetch_commons import API as COMMONS, plain  # noqa: E402

PATCH = re.compile(r"patch|insig|emblem|badge|mission[ _-]?logo|[ _-]logo\b", re.I)
# znaki agencji, firm i ogólne symbole – to nie są naszywki misji
NOT_PATCH = re.compile(r"nasa[ _-]logo|nasa insignia|wikidata|commons|wiki|roscosmos|esa[ _-]logo|jaxa|isro|cnsa|csa|spacex[ _-]logo|boeing|lockheed|northrop|"
                       r"united launch|arianespace|air force|space force|army|navy|seal of|flag|national recon|program|noaa|usaf|rkk|energia|usgs|orbital sciences", re.I)
WD = "https://query.wikidata.org/sparql?format=json&query="


def title(url):
    return urllib.parse.unquote(url.rsplit("/wiki/", 1)[-1]).replace("_", " ")


def batches(lang, titles, params, size, key):
    """Zapytania do API Wikipedii partiami; oddaje strony z tytułem, o który pytaliśmy."""
    api = f"https://{lang}.wikipedia.org/w/api.php?action=query&format=json&redirects=1&{params}&titles="
    for i in range(0, len(titles), size):
        part = titles[i:i + size]
        cont = ""
        for n in range(12):
            t = fetch(api + urllib.parse.quote("|".join(part)) + cont, cache_key=f"{key}/{i:05d}-{n}.json", delay=0.3)
            if not t:
                break
            d = json.loads(t)
            q = d.get("query", {})
            back = {}
            for r in q.get("normalized", []) + q.get("redirects", []):
                back.setdefault(r["to"], []).append(r["from"])
            for p in q.get("pages", {}).values():
                names, todo = {p["title"]}, [p["title"]]
                while todo:
                    for b in back.get(todo.pop(), []):
                        if b not in names:
                            names.add(b)
                            todo.append(b)
                for nm in names & set(part):
                    yield nm, p
            if not d.get("continue"):
                break
            cont = "&" + urllib.parse.urlencode(d["continue"])
        print(f"{key}: {min(i + size, len(titles))}/{len(titles)}", flush=True)


def lead(text):
    """Początek wstępu: pełne zdania, do ok. 600 znaków, bez pustych nawiasów po wymowie."""
    text = re.sub(r"\(\s*[;,]?\s*\)", "", text or "").replace("\n", " ")
    text = re.sub(r"\s+", " ", text).replace(" ,", ",").strip()
    if len(text) <= 600:
        return text
    cut = text[:600]
    ends = [m.end() for m in re.finditer(r"[a-zżźćńółęąś0-9)]{3,}[.!?](?= [A-ZŻŹĆŃÓŁ„0-9])", cut)]
    return cut[:ends[-1]].strip() if ends else cut.rsplit(" ", 1)[0] + "…"


def main():
    sc = json.loads((OUT / "spacecraft.json").read_text(encoding="utf-8"))
    out = {}
    for lang in ("pl", "en"):
        ids = {}
        for r in sc:
            if r.get(f"wiki_{lang}"):
                ids.setdefault(title(r[f"wiki_{lang}"]), []).append(r["id"])
        for nm, p in batches(lang, sorted(ids), "prop=extracts&exintro=1&explaintext=1&exlimit=20", 20, f"extract_{lang}"):
            t = lead(p.get("extract"))
            if len(t) > 40:
                for c in ids[nm]:
                    out.setdefault(c, {})[lang] = t
    (RAW / "wiki.json").write_text(json.dumps(out, ensure_ascii=False), encoding="utf-8")
    print("opisy:", len(out))

    cand = {}
    ids = {}
    for r in sc:
        if r.get("wiki_en"):
            ids.setdefault(title(r["wiki_en"]), []).append(r["id"])
    for nm, p in batches("en", sorted(ids), "prop=images&imlimit=500", 50, "images_en"):
        files = [x["title"].split(":", 1)[1] for x in p.get("images", [])]
        for f in files:
            if PATCH.search(f) and not NOT_PATCH.search(f):
                for c in ids[nm]:
                    cand.setdefault(c, []).append(f)
    # Wikidata na końcu – serwer zapytań potrafi kazać czekać kilkanaście minut; naszywka z P154 ma pierwszeństwo
    q = "SELECT ?c ?a WHERE { ?i wdt:P247 ?c; wdt:P154 ?a }"
    t = fetch(WD + urllib.parse.quote(q), cache_key="wikidata/logo.json", accept="application/sparql-results+json")
    for b in json.loads(t or '{"results":{"bindings":[]}}')["results"]["bindings"]:
        cand.setdefault(b["c"]["value"], []).insert(0, urllib.parse.unquote(b["a"]["value"].rsplit("/", 1)[-1]))
    files = sorted({f.replace("_", " ") for v in cand.values() for f in v})
    meta = {}
    for i in range(0, len(files), 50):
        t = fetch(COMMONS + urllib.parse.quote("|".join("File:" + f for f in files[i:i + 50])), cache_key=f"patch_meta/{i:05d}.json", delay=0.5)
        for p in json.loads(t or "{}").get("query", {}).get("pages", {}).values():
            if not p.get("imageinfo"):
                continue  # pliku nie ma na Commons (np. tylko „dozwolony użytek” w Wikipedii)
            m = p["imageinfo"][0].get("extmetadata") or {}
            g = lambda k: plain((m.get(k) or {}).get("value"))  # noqa: E731
            if g("LicenseShortName"):
                meta[p["title"].split(":", 1)[1]] = {"author": g("Artist")[:160], "license": g("LicenseShortName"), "url": g("LicenseUrl")}
    res = {c: [{"file": f, **meta[f]} for f in dict.fromkeys(x.replace("_", " ") for x in v) if f in meta] for c, v in cand.items()}
    res = {c: v for c, v in res.items() if v}
    (RAW / "patches.json").write_text(json.dumps(res, ensure_ascii=False), encoding="utf-8")
    print("naszywki:", len(res))


if __name__ == "__main__":
    sys.exit(main())
