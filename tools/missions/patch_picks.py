"""Naszywki wybrane ręcznie (pliki z Wikimedia Commons) i pliki, które nimi nie są."""

# misja → plik; licencję sprawdza tools/catalog/fetch_patch_picks.py
PICKED = {
    "apollo-7": "Apollo7.png", "apollo-8": "Apollo-8-patch.png", "apollo-9": "Apollo 9 mission patch.svg", "apollo-10": "Apollo-10-LOGO.png",
    "apollo-11": "Apollo 11 insignia.png", "apollo-12": "Apollo 12 insignia.png", "apollo-13": "Apollo 13-insignia.svg",
    "apollo-14": "Apollo 14-insignia.png", "apollo-15": "Apollo 15-insignia.png", "apollo-16": "Apollo-16-LOGO.png", "apollo-17": "Apollo 17-insignia.png",
    "gemini-3": "Gemini3 Patch.svg", "gemini-4": "Gemini-4-logo.png", "gemini-5": "Gemini5insignia.png", "gemini-6a": "Gemini 6A patch.png",
    "gemini-7": "Gemini VII patch.png", "gemini-8": "Gemini 8 patch.png", "gemini-9a": "Ge09Patch orig.png", "gemini-10": "Gemini 10 Insignia.svg",
    "gemini-11": "Gemini 11 patch.png", "gemini-12": "Gemini 12 insignia.svg",
    "dart": "DART Mission Patch.png", "soho": "SOHO Logo.png",
    "mercury-atlas-8": "Mercury-8-patch.png",
    "skylab-2": "Skylab1-Patch.png", "skylab-3": "Skylab2-Patch.png", "skylab-4": "Skylab3-Patch.png", "skylab": "Skylab Program Patch.png",
    "apollo-soyuz": "ASTP patch.png", "soyuz-19": "ASTP patch.png",
    "soyuz-3": "Soyuz 3 patch.png", "soyuz-28": "Soyuz 28 mission patch.svg", "soyuz-30": "Soyuz 30 mission patch.svg", "soyuz-31": "Soyuz 31 mission patch.svg",
    "soyuz-33": "Soyuz 33 logo.png", "soyuz-36": "Soyuz-36-patch.gif", "soyuz-37": "Soyuz 37 logo.png", "soyuz-38": "Soyuz 38 logo.png",
    "soyuz-39": "Soyuz 39 logo.png", "soyuz-40": "Soyuz 40 logo.png", "soyuz-t-6": "Premier vol habité mission patch.png",
    "soyuz-t-11": "Rakesh Sharma Chest Patch.svg", "soyuz-t-15": "Soyuz T-15 mission patch.jpg",
    "xmm-newton": "ESA XMM-Newton.svg", "bepicolombo": "ESA BepiColombo.svg", "solar-orbiter": "ESA Solar Orbiter.svg", "juice": "ESA Juice.svg",
    "cheops": "ESA CHEOPS.svg", "euclid": "ESA Euclid.svg", "gaia": "ESA Gaia.svg", "solar-wind-magnetosphere-ionosphere-link-explorer": "ESA Smile.svg",
}

# znak agencji, operatora albo innej misji, zdjęcie zamiast naszywki
REJECT = {
    "European Space Agency logo.svg", "Indian Space Research Organisation Logo.svg", "Eutelsat OneWeb logo.svg", "Apollo program.svg", "Türksat logo.svg",
    "Landsat Data Continuity Mission Logo (transparent).png", "Inspiration4 Launch (210915-X-YM354-1013).jpg", "Sentinel-6B Patching Ceremony (9398433).jpg",
    "Jason-3 Partners (24336909845).jpg", "Soviet Mars 3 Commemorative Plaque and USSR Emblem.jpg", "GeminiPatch.png", "Mercury insignia.png", "Explorer 1 logo.svg",
}
# plik pasuje tylko do jednej z misji, które go dostały
ONLY = {"PW-Sat2-logo.png": "PW-Sat2"}
