#!/usr/bin/env python3
"""Build WFSim's unified Acquisition & Crafting Graph (web/src/static/warframe-drops.json).

Combines four authoritative automated sources:
  1. DE Official Drop Tables (https://www.warframe.com/droptables) — mission
     rotations, 4-tier relic odds, bounties, dynamic activities, and enemy drops.
  2. Warframe Public Export Plus (https://browse.wf/warframe-public-export-plus/)
     — canonical uniqueName identity, 8-language localization, Foundry crafting
     recipes (ExportRecipes), Clan Dojo research (ExportDojoRecipes), Syndicates
     (ExportSyndicates), NPC Vendors (ExportVendors), and Planet resources
     (ExportSystems).
  3. DE Public Export (vendor/public-export/) — official resource Location text.
  4. Official Warframe Wiki (https://wiki.warframe.com/api.php) — four structured
     categories for Resource Booster and Resource Drop Chance Booster eligibility.

Usage:
  python3 scripts/warframe_drops.py --fetch   # refresh all cached upstream files
  python3 scripts/warframe_drops.py           # rebuild from vendor/ caches
"""

import argparse
import html as html_mod
import json
import re
import subprocess
import urllib.parse
import urllib.request
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DROPS_CACHE = ROOT / "vendor" / "droptables" / "droptables.html"
BOOSTERS_CACHE = ROOT / "vendor" / "droptables" / "wiki_boosters.json"
EXPORT_PLUS = ROOT / "vendor" / "export-plus"
PUBLIC_EXPORT = ROOT / "vendor" / "public-export"
DICT_PATH = ROOT / "web" / "src" / "static" / "warframe-dictionary.json"
OUT = ROOT / "web" / "src" / "static" / "warframe-drops.json"

DROPTABLES_URL = "https://www.warframe.com/droptables"
EXPORT_PLUS_URL = "https://browse.wf/warframe-public-export-plus/"
WIKI_API_URL = "https://wiki.warframe.com/api.php"

LANGS = ("en", "zh", "tc", "ja", "ko", "pt", "es", "ru")

EXPORT_PLUS_FILES = (
    *(f"dict.{lang}.json" for lang in LANGS),
    "ExportRecipes.json",
    "ExportDojoRecipes.json",
    "ExportSyndicates.json",
    "ExportVendors.json",
    "ExportSystems.json",
    "ExportRegions.json",
    "ExportWeapons.json",
    "ExportWarframes.json",
    "ExportSentinels.json",
    "ExportUpgrades.json",
    "ExportArcanes.json",
    "ExportResources.json",
    "ExportRelics.json",
    "ExportGear.json",
    "ExportKeys.json",
    "ExportMissionTypes.json",
)

WIKI_BOOSTER_CATEGORIES = {
    "rb_yes": "Resources affected by Resource Booster",
    "rb_no": "Resources not affected by Resource Booster",
    "rdc_yes": "Resources affected by Resource Drop Chance Booster",
    "rdc_no": "Resources not affected by Resource Drop Chance Booster",
}

# Booster bitmask flags (verified from wiki.warframe.com):
BOOST_RES_AMT = 1 << 0
BOOST_RES_AMT_NO = 1 << 1
BOOST_RES_CHANCE = 1 << 2
BOOST_RES_CHANCE_NO = 1 << 3
BOOST_MOD_CHANCE = 1 << 4
BOOST_LOOT_FRAME = 1 << 5
BOOST_CREDITS = 1 << 6
BOOST_REWARD_ONLY = 1 << 7

# Source type codes:
SRC_MISSION = 0
SRC_BOUNTY = 1
SRC_KEY = 2
SRC_DYNAMIC = 3
SRC_ENEMY_MOD = 4
SRC_ENEMY_BP = 5
SRC_ENEMY_RES = 6
SRC_ENEMY_OTHER = 7
SRC_ENEMY_RELIC = 8

# Shop type codes:
SHOP_DOJO = 0
SHOP_SYNDICATE = 1
SHOP_VENDOR = 2
SHOP_MARKET = 3

# Item kind codes:
KIND_MOD = 0
KIND_RELIC = 1
KIND_RESOURCE = 2
KIND_PRIME_BP = 3
KIND_ARCANE = 4
KIND_WEAPON = 5
KIND_WARFRAME = 6
KIND_COMPANION = 7
KIND_OTHER = 8

RELIC_ERAS = {
    "Lith": ("VoidT1", 0),
    "Meso": ("VoidT2", 1),
    "Neo": ("VoidT3", 2),
    "Axi": ("VoidT4", 3),
    "Requiem": ("VoidT5", 4),
    "Vanguard": ("VoidT6", 5),
}
REFINEMENT_INDEX = {"Intact": 0, "Exceptional": 1, "Flawless": 2, "Radiant": 3}
RARITY_INDEX = {"COMMON": 0, "UNCOMMON": 1, "RARE": 2}

RELIC_HEADER_RE = re.compile(r"^(.+? Relic) \((Intact|Exceptional|Flawless|Radiant)\)$")
RELIC_ERA_RE = re.compile(r"^(Lith|Meso|Neo|Axi|Requiem|Vanguard)\s+\S+\s+Relic$")
RELIC_DROP_REF_RE = re.compile(r"^(.+? Relic)\s+\((Intact|Exceptional|Flawless|Radiant)\)$")
PCT_RE = re.compile(r"\(([0-9]+(?:\.[0-9]+)?)%\)")
PLAIN_PCT_RE = re.compile(r"([0-9]+(?:\.[0-9]+)?)%")
QTY_PREFIX_RE = re.compile(r"^([0-9][0-9,]*)\s*[xX]\s+(.+)$")
CREDITS_RE = re.compile(r"^([0-9][0-9,]*)\s+Credits(?:\s+Cache)?$", re.I)
HOLLARS_RE = re.compile(r"^([0-9][0-9,]*)\s+Höllars(?:\s+Cache)?$", re.I)
BITS_RE = re.compile(r"^([0-9][0-9,]*)\s+Bits(?:\s+Cache)?$", re.I)
ENDO_RE = re.compile(r"^([0-9][0-9,]*)\s+Endo$", re.I)
MISSION_LOC_RE = re.compile(r"^([^/]+)/([^(]+?)\s*\(([^)]+)\)(?:\s*\(([^)]+)\))?$")
ENEMY_CHANCE_RE = re.compile(r"Drop Chance:\s*([0-9]+(?:\.[0-9]+)?)%")
LOCATION_SPLIT_RE = re.compile(
    r"(?:^|\n)\s*(?:Location|获取地点|地點|获取方式|入手場所|획득처|Localização|Ubicación|Местонахождение)\s*[:：]\s*(.+)",
    re.S,
)

BOUNTY_SECTIONS = {
    "cetusRewards": "Cetus",
    "solarisRewards": "Orb Vallis",
    "deimosRewards": "Cambion Drift",
    "zarimanRewards": "Zariman",
    "entratiLabRewards": "Albrecht's Laboratories",
    "hexRewards": "Höllvania (1999)",
    "tauRewards": "Tau Fornax",
}

# Human-readable labels for recurring gameplay NPC vendor manifests in ExportVendors.
VENDOR_LABELS = {
    "EliteAlertVendorManifest": "Arbitration Honors (Relay)",
    "TeshinHardModeVendorManifest": "Teshin (Steel Path Honors)",
    "PerrinSequenceWeaponVendorManifest": "Ergo Glast (Tenet Melee)",
    "ChipperVendorManifest": "Chipper (Kahl's Garrison)",
    "AscensionVendorManifest": "Ordis (Ascension · Jade)",
    "FiveFatesVendorManifest": "Saya's Visions (Cetus · Koumei)",
    "IronwakeDondaVendorManifest": "Palladino (Iron Wake)",
    "RadioLegionIntermission16VendorManifest": "Nightwave Cred Offerings",
    "OtakLastWishManifest": "Otak (Deimos · Mirror Defense)",
    "EntratiFragmentVendorProductsManifest": "Father / Entrati (Deimos)",
    "AcrithisKullervoShopManifest": "Acrithis (Duviri · Kullervo)",
    "AcrithisEnigmaGyrumShopManifest": "Acrithis (Duviri · Enigma)",
    "AcrithisVendorManifest": "Acrithis (Duviri)",
    "DrifterWeaponsVendorManifest": "Teshin's Cave (Duviri)",
    "EntratiLabVendorManifest": "Bird 3 (Albrecht's Lab)",
    "EntratiLabsArcaneShopManifest": "Loid / Bird 3 (Albrecht's Lab)",
    "EntratiLabsDisruptionVendorManifest": "Loid (Albrecht's Lab · Disruption)",
    "ZarimanWeaponsmithIncarnonShopManifest": "Cavalero (Zariman)",
    "ArchimedeanVendorManifest": "Archimedean Yonta (Zariman)",
    "ArchimedeanVoidEclipseManifest": "Archimedean Yonta (Zariman · Voruna)",
    "HexScaldranWeaponsVendorManifest": "Eleanor / Hex (1999)",
    "InfestedLichWeaponVendorManifest": "Eleanor (1999 · Technocyte Coda)",
    "Nova1999ConquestShopManifest": "Kaya (1999 · Temporal Archimedea)",
    "Temple1999VendorManifest": "Flare / Temple (1999)",
    "AmirNightwaveVendorManifest": "Amir (1999)",
    "NightcapVendorManifest": "Nightcap (Fortuna)",
    "TriadExchangeVendorManifest": "Triad Exchange (Tau)",
    "TriadPityVendorManifest": "Triad Pity Shop (Tau)",
    "RoatheHonoriaVendorManifest": "Roathe Honoria (Tau)",
}

# Retired rare-resource transmutation blueprints (50k Alloy Plate -> 1 Orokin Cell)
# should not turn basic planet resources into recursive craftable nodes.
SKIP_RECIPE_RESULTS = {
    "/Lotus/Types/Items/MiscItems/OrokinCell",
    "/Lotus/Types/Items/MiscItems/NeuralSensor",
    "/Lotus/Types/Items/MiscItems/Neurode",
    "/Lotus/Types/Items/MiscItems/Morphic",
    "/Lotus/Types/Items/MiscItems/Gallium",
}

DOJO_LAB_HINTS = (
    ("/Bio/", "Bio Lab"),
    ("/Chem/", "Chem Lab"),
    ("/Energy/", "Energy Lab"),
    ("/Tenno/", "Tenno Lab"),
    ("/Orokin/", "Orokin Lab"),
    ("/VentKid", "Ventkids' Bash Lab"),
    ("/Hoverboard", "Ventkids' Bash Lab"),
    ("/Dagath", "Dagath's Hollow"),
)


class TableParser(HTMLParser):
    """Parse DE's official droptables HTML into {section_id: [rows]}."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.sections = {}
        self._cur_section = None
        self._in_tr = False
        self._tr_blank = False
        self._cell_tag = None
        self._cell_buf = []
        self._cur_row = []

    def handle_starttag(self, tag, attrs):
        ad = dict(attrs)
        if tag == "h3":
            self._cur_section = ad.get("id") or None
            if self._cur_section and self._cur_section not in self.sections:
                self.sections[self._cur_section] = []
        elif tag == "tr" and self._cur_section:
            self._in_tr = True
            self._tr_blank = "blank-row" in (ad.get("class") or "")
            self._cur_row = []
        elif tag in ("th", "td") and self._in_tr:
            self._cell_tag = tag
            self._cell_buf = []

    def handle_data(self, data):
        if self._cell_tag:
            self._cell_buf.append(data)

    def handle_endtag(self, tag):
        if tag in ("th", "td") and self._cell_tag == tag:
            text = " ".join("".join(self._cell_buf).split())
            self._cur_row.append((tag, text))
            self._cell_tag = None
            self._cell_buf = []
        elif tag == "tr" and self._in_tr:
            if self._cur_section:
                if self._tr_blank or not any(t for _, t in self._cur_row):
                    self.sections[self._cur_section].append(None)
                else:
                    self.sections[self._cur_section].append(self._cur_row)
            self._in_tr = False
            self._cur_row = []


def norm_key(text: str) -> str:
    return " ".join(text.strip().lower().split())


def clean_text(val: str) -> str:
    if not isinstance(val, str) or val.startswith("/") or "|" in val:
        return ""
    return " ".join(re.sub(r"<[^<>]+>", "", val).split())


def strip_store(uid: str) -> str:
    if not isinstance(uid, str):
        return ""
    if uid.startswith("/Lotus/StoreItems/"):
        return "/Lotus/" + uid[len("/Lotus/StoreItems/"):]
    return uid


def trim_names(names: list) -> list:
    out = list(names)
    while len(out) > 1 and not out[-1]:
        out.pop()
    return out


def parse_pct(text: str) -> float:
    m = PCT_RE.search(text) or PLAIN_PCT_RE.search(text)
    return round(float(m.group(1)), 2) if m else 0.0


def normalize_item(raw: str):
    """Split quantity or refinement suffixes -> (base_name, qty_or_tag)."""
    s = " ".join(html_mod.unescape(raw).replace("\xa0", " ").split())
    m = RELIC_DROP_REF_RE.match(s)
    if m:
        return m.group(1).strip(), m.group(2)
    m = QTY_PREFIX_RE.match(s)
    if m:
        return m.group(2).strip(), m.group(1)
    m = CREDITS_RE.match(s)
    if m:
        return "Credits", m.group(1)
    m = HOLLARS_RE.match(s)
    if m:
        return "Höllars", m.group(1)
    m = BITS_RE.match(s)
    if m:
        return "Bits", m.group(1)
    m = ENDO_RE.match(s)
    if m:
        return "Endo", m.group(1)
    return s, ""


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"), strict=False)


def fetch_wiki_boosters():
    result = {}
    for key, cat in WIKI_BOOSTER_CATEGORIES.items():
        members = []
        cmcontinue = ""
        while True:
            params = {
                "action": "query", "list": "categorymembers",
                "cmtitle": f"Category:{cat}", "cmlimit": "500", "format": "json",
            }
            if cmcontinue:
                params["cmcontinue"] = cmcontinue
            url = f"{WIKI_API_URL}?{urllib.parse.urlencode(params)}"
            req = urllib.request.Request(url, headers={"User-Agent": "wfsim-data/1.0"})
            with urllib.request.urlopen(req, timeout=20) as r:
                data = json.loads(r.read().decode("utf-8", errors="replace"))
            for m in data.get("query", {}).get("categorymembers", []):
                if m.get("ns") == 0:
                    members.append(m["title"])
            cmcontinue = data.get("continue", {}).get("cmcontinue", "")
            if not cmcontinue:
                break
        result[key] = sorted(set(members))
    BOOSTERS_CACHE.parent.mkdir(parents=True, exist_ok=True)
    BOOSTERS_CACHE.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"fetched wiki booster categories ({', '.join(f'{k}={len(v)}' for k, v in result.items())})")


def fetch_export_plus():
    EXPORT_PLUS.mkdir(parents=True, exist_ok=True)

    def dl(fname):
        raw = subprocess.check_output(["curl", "-LfsS", "--retry", "2", "--max-time", "60", EXPORT_PLUS_URL + fname])
        (EXPORT_PLUS / fname).write_bytes(raw)
        return fname

    with ThreadPoolExecutor(max_workers=6) as pool:
        list(pool.map(dl, EXPORT_PLUS_FILES))
    print(f"fetched {len(EXPORT_PLUS_FILES)} Export Plus files")


def fetch():
    DROPS_CACHE.parent.mkdir(parents=True, exist_ok=True)
    raw = subprocess.check_output(["curl", "-LfsS", "--retry", "2", "--max-time", "60", DROPTABLES_URL])
    DROPS_CACHE.write_bytes(raw)
    print(f"fetched {DROPTABLES_URL} ({len(raw):,} bytes)")
    fetch_export_plus()
    fetch_wiki_boosters()


def load_wiki_boosters():
    if not BOOSTERS_CACHE.exists():
        return {k: set() for k in WIKI_BOOSTER_CATEGORIES}
    raw = load_json(BOOSTERS_CACHE)
    out = {}
    for k in WIKI_BOOSTER_CATEGORIES:
        s = set()
        for title in raw.get(k, []):
            clean = re.sub(r"\s*\(Resource\)$", "", title).strip()
            s.add(norm_key(clean))
            s.add(norm_key(title))
        out[k] = s
    return out


def build_export_plus_catalog():
    """Load Export Plus items, recipes, dojo research, syndicates, vendors, and planets."""
    if not (EXPORT_PLUS / "dict.en.json").exists():
        return None
    dicts = [load_json(EXPORT_PLUS / f"dict.{lang}.json") for lang in LANGS]

    def tr_key(lang_key: str) -> list:
        if not isinstance(lang_key, str) or not lang_key:
            return [""] * len(LANGS)
        return [clean_text(d.get(lang_key, "")) for d in dicts]

    bp_templates = tr_key("/Lotus/Language/Items/BlueprintAndItem")

    def format_bp_names(result_names: list) -> list:
        out = []
        for i in range(len(LANGS)):
            rn = result_names[i]
            tpl = bp_templates[i]
            if rn and tpl and "|ITEM|" in tpl:
                out.append(clean_text(tpl.replace("|ITEM|", rn)))
            elif rn and i == 0:
                out.append(f"{rn} Blueprint")
            else:
                out.append("")
        return out

    # uid -> (kind_code, names_list)
    uid_catalog = {}
    # en_lower -> canonical uid (preferring non-beginner gameplay items)
    en_to_uid = {}
    kind_priority = {
        KIND_WARFRAME: 1, KIND_WEAPON: 2, KIND_COMPANION: 3, KIND_MOD: 4,
        KIND_ARCANE: 5, KIND_RELIC: 6, KIND_RESOURCE: 7, KIND_PRIME_BP: 8, KIND_OTHER: 9,
    }

    def register_uid(uid: str, kind_code: int, names: list):
        uid = strip_store(uid)
        if not uid or not names[0]:
            return
        if "/Beginner/" in uid or "/Intermediate/" in uid:
            return
        prev = uid_catalog.get(uid)
        if prev is None or kind_priority.get(kind_code, 99) < kind_priority.get(prev[0], 99):
            uid_catalog[uid] = (kind_code, names)
        ek = norm_key(names[0])
        prev_u = en_to_uid.get(ek)
        if prev_u is None:
            en_to_uid[ek] = uid
        else:
            prev_k = uid_catalog[prev_u][0]
            if kind_priority.get(kind_code, 99) < kind_priority.get(prev_k, 99):
                en_to_uid[ek] = uid

    for fname, kcode in (
        ("ExportWarframes.json", KIND_WARFRAME),
        ("ExportWeapons.json", KIND_WEAPON),
        ("ExportSentinels.json", KIND_COMPANION),
        ("ExportUpgrades.json", KIND_MOD),
        ("ExportArcanes.json", KIND_ARCANE),
        ("ExportResources.json", KIND_RESOURCE),
        ("ExportGear.json", KIND_OTHER),
        ("ExportKeys.json", KIND_OTHER),
    ):
        p = EXPORT_PLUS / fname
        if not p.exists():
            continue
        src = load_json(p)
        for uid, rec in src.items():
            if not isinstance(rec, dict):
                continue
            names = tr_key(rec.get("name", ""))
            if names[0]:
                register_uid(uid, kcode, names)

    # Relics from ExportRelics.json (or Public Export)
    if (EXPORT_PLUS / "ExportRelics.json").exists():
        relics_ep = load_json(EXPORT_PLUS / "ExportRelics.json")
        era_tr = {
            "Lith": tr_key("/Lotus/Language/Relics/Era_LITH"),
            "Meso": tr_key("/Lotus/Language/Relics/Era_MESO"),
            "Neo": tr_key("/Lotus/Language/Relics/Era_NEO"),
            "Axi": tr_key("/Lotus/Language/Relics/Era_AXI"),
            "Requiem": tr_key("/Lotus/Language/Relics/Era_REQUIEM"),
            "Vanguard": tr_key("/Lotus/Language/Relics/Era_VANGUARD"),
        }
        for uid, rec in relics_ep.items():
            era = rec.get("era", "")
            cat = rec.get("category", "")
            if era and cat:
                en_r = f"{era} {cat} Relic"
                names = [en_r] + [""] * (len(LANGS) - 1)
                register_uid(uid, KIND_RELIC, names)

    # Recipes from ExportRecipes.json
    recipes_raw = load_json(EXPORT_PLUS / "ExportRecipes.json")
    # Also register every blueprint uid using its resultType name + blueprint template
    for bp_uid, rec in recipes_raw.items():
        res_uid = strip_store(rec.get("resultType", ""))
        res_entry = uid_catalog.get(res_uid)
        if res_entry:
            bp_names = format_bp_names(res_entry[1])
            if bp_names[0]:
                register_uid(bp_uid, KIND_PRIME_BP, bp_names)

    # Dojo research (ExportDojoRecipes.json)
    dojo_raw = load_json(EXPORT_PLUS / "ExportDojoRecipes.json")
    dojo_research = dojo_raw.get("research", {})

    # Syndicates (ExportSyndicates.json) — active gameplay syndicates only (skip old Nightwave intermissions)
    syns_raw = load_json(EXPORT_PLUS / "ExportSyndicates.json")
    shops_by_uid = defaultdict(list)  # target_uid -> [(shop_type, shop_names, cost_str)]

    for bp_uid, drec in dojo_research.items():
        bp_clean = strip_store(bp_uid)
        if bp_clean not in recipes_raw and bp_clean not in uid_catalog:
            continue
        lab = "Clan Dojo"
        for marker, label in DOJO_LAB_HINTS:
            if marker in bp_clean:
                lab = label
                break
        rep_price = drec.get("replicatePrice") or 0
        cost = f"{rep_price:,} Credits" if rep_price else ""
        shops_by_uid[bp_clean].append((SHOP_DOJO, [lab], cost))
        res_u = strip_store(recipes_raw.get(bp_clean, {}).get("resultType", ""))
        if res_u:
            shops_by_uid[res_u].append((SHOP_DOJO, [lab], cost))

    # Market blueprints (ExportRecipes with creditsCost > 0 and not excludeFromMarket and not in Dojo)
    for bp_uid, rec in recipes_raw.items():
        bp_clean = strip_store(bp_uid)
        if bp_clean in dojo_research:
            continue
        ccost = rec.get("creditsCost") or 0
        if ccost > 0 and not rec.get("excludeFromMarket"):
            cost = f"{ccost:,} Credits"
            shops_by_uid[bp_clean].append((SHOP_MARKET, ["Market"], cost))

    # Syndicate favours
    for sk, sv in syns_raw.items():
        if sk.startswith("RadioLegion") or sk == "ConclaveSyndicate" or sk == "EventSyndicate":
            continue
        syn_names = trim_names(tr_key(sv.get("name", "")))
        if not syn_names[0]:
            continue
        for fav in sv.get("favours", []):
            target = strip_store(fav.get("storeItem", ""))
            if not target:
                continue
            parts = []
            req_lvl = fav.get("requiredLevel") or 0
            if req_lvl > 0:
                parts.append(f"R{req_lvl}")
            sc = fav.get("standingCost") or 0
            if sc > 0:
                parts.append(f"{sc:,} Standing")
            cc = fav.get("creditsCost") or 0
            if cc > 0:
                parts.append(f"{cc:,} Credits")
            shops_by_uid[target].append((SHOP_SYNDICATE, syn_names, " · ".join(parts)))

    # NPC Vendors (ExportVendors.json — permanent gameplay vendors)
    vendors_raw = load_json(EXPORT_PLUS / "ExportVendors.json")
    for vpath, vdata in vendors_raw.items():
        vtail = vpath.rsplit("/", 1)[-1]
        vlabel = VENDOR_LABELS.get(vtail)
        if not vlabel:
            continue
        for vitem in vdata.get("items", []):
            target = strip_store(vitem.get("storeItem", ""))
            if not target:
                continue
            costs = []
            for ip in vitem.get("itemPrices", []) or []:
                itype = strip_store(ip.get("ItemType", ""))
                cnt = ip.get("ItemCount") or 0
                iname = uid_catalog.get(itype, (None, [itype.rsplit("/", 1)[-1]]))[1][0]
                if cnt > 0:
                    costs.append(f"{cnt:,}× {iname}")
            if vitem.get("standing"):
                costs.append(f"{vitem['standing']:,} Standing")
            if vitem.get("credits"):
                costs.append(f"{vitem['credits']:,} Credits")
            shops_by_uid[target].append((SHOP_VENDOR, [vlabel], " + ".join(costs)))

    # Planet resources (ExportSystems.json)
    planets_by_uid = defaultdict(list)  # res_uid -> [(planet_names, rarity_code)]
    systems_raw = load_json(EXPORT_PLUS / "ExportSystems.json")
    for sys_rec in systems_raw:
        pnames = trim_names(tr_key(sys_rec.get("name", "")))
        if not pnames[0]:
            continue
        for res in sys_rec.get("resources", []) or []:
            ruid = strip_store(res.get("StoreItem", ""))
            rc = RARITY_INDEX.get((res.get("Rarity") or "").upper(), 0)
            if ruid:
                planets_by_uid[ruid].append((pnames, rc))

    return {
        "uid_catalog": uid_catalog,
        "en_to_uid": en_to_uid,
        "recipes": recipes_raw,
        "shops_by_uid": shops_by_uid,
        "planets_by_uid": planets_by_uid,
    }


def build_localization_tables():
    """Load multilingual names from warframe-dictionary.json + Public Export resource Locations."""
    name_map = {}
    kind_rank = {
        "Warframe": 1, "Weapon": 2, "Companion": 3, "Mod": 4, "Relic": 5,
        "Arcane": 6, "Resource": 7, "Item": 8, "Enemy": 9, "Location": 10,
        "Mission": 11, "Cosmetic": 12,
    }

    if DICT_PATH.exists():
        d = load_json(DICT_PATH)
        d_langs = [code for code, _ in d["languages"]]
        col_idx = [d_langs.index(code) + 2 if code in d_langs else -1 for code in LANGS]
        for row in d["rows"]:
            kind = row[1]
            en = row[col_idx[0]] if col_idx[0] >= 0 else ""
            if not en:
                continue
            names = [row[i] if i >= 0 else "" for i in col_idx]
            k = norm_key(en)
            prev = name_map.get(k)
            if prev is None or kind_rank.get(kind, 99) < kind_rank.get(prev[0], 99):
                name_map[k] = (kind, names)

    resource_locs = {}
    region_nodes = {}

    if (PUBLIC_EXPORT / "en").exists():
        def load_pe(lang, stem):
            p = PUBLIC_EXPORT / lang / f"{stem}_{lang}.json"
            if not p.exists():
                return []
            raw = load_json(p)
            return next(iter(raw.values())) if isinstance(raw, dict) and raw else []

        res_by_lang = [{r["uniqueName"]: r for r in load_pe(lang, "ExportResources") if "uniqueName" in r} for lang in LANGS]
        for uid, rec_en in res_by_lang[0].items():
            en_name = clean_text(rec_en.get("name", ""))
            if not en_name:
                continue
            k = norm_key(en_name)
            names = [clean_text(m.get(uid, {}).get("name", "")) for m in res_by_lang]
            if k not in name_map:
                name_map[k] = ("Resource", names)
            desc_en = (rec_en.get("description") or "").replace("\r\n", "\n").replace("\r", "\n")
            if LOCATION_SPLIT_RE.search(desc_en):
                locs = []
                for m in res_by_lang:
                    desc = (m.get(uid, {}).get("description") or "").replace("\r\n", "\n").replace("\r", "\n")
                    lm = LOCATION_SPLIT_RE.search(desc)
                    locs.append(clean_text(lm.group(1)) if lm else "")
                if locs[0]:
                    resource_locs[k] = locs

        reg_by_lang = [{r["uniqueName"]: r for r in load_pe(lang, "ExportRegions") if "uniqueName" in r} for lang in LANGS]
        for uid, rec_en in reg_by_lang[0].items():
            sys_en = clean_text(rec_en.get("systemName", ""))
            node_en = clean_text(rec_en.get("name", ""))
            if sys_en and node_en:
                sys_names = [clean_text(m.get(uid, {}).get("systemName", "")) for m in reg_by_lang]
                node_names = [clean_text(m.get(uid, {}).get("name", "")) for m in reg_by_lang]
                region_nodes[(norm_key(sys_en), norm_key(node_en))] = (sys_names, node_names)

        for stem, kind in (
            ("ExportUpgrades", "Mod"),
            ("ExportRelicArcane", "Relic"),
            ("ExportWeapons", "Weapon"),
            ("ExportWarframes", "Warframe"),
            ("ExportSentinels", "Companion"),
        ):
            pe_langs = [{r["uniqueName"]: r for r in load_pe(lang, stem) if "uniqueName" in r} for lang in LANGS]
            for uid, rec_en in pe_langs[0].items():
                en_name = clean_text(rec_en.get("name", ""))
                if not en_name:
                    continue
                k = norm_key(en_name)
                if k not in name_map:
                    names = [clean_text(m.get(uid, {}).get("name", "")) for m in pe_langs]
                    if any(names[1:]):
                        actual_kind = "Arcane" if (stem == "ExportRelicArcane" and not RELIC_ERA_RE.match(en_name)) else kind
                        name_map[k] = (actual_kind, names)

    return name_map, resource_locs, region_nodes


def load_public_export_uids():
    """Fallback English-name -> canonical DE uniqueName map from fresher DE Public Export."""
    out = {}
    if not (PUBLIC_EXPORT / "en").exists():
        return out
    for stem in ("ExportWarframes", "ExportWeapons", "ExportSentinels", "ExportUpgrades", "ExportRelicArcane", "ExportResources"):
        p = PUBLIC_EXPORT / "en" / f"{stem}_en.json"
        if not p.exists():
            continue
        raw = load_json(p)
        rows = next(iter(raw.values())) if isinstance(raw, dict) and raw else []
        for rec in rows:
            uid = strip_store(rec.get("uniqueName", ""))
            name = clean_text(rec.get("name", ""))
            if uid and name and "/Beginner/" not in uid and "/Intermediate/" not in uid:
                out.setdefault(norm_key(name), uid)
    return out


def classify_item(en_name: str, dict_kind: str, ep_kind, is_mod_drop: bool, is_res_drop: bool, is_relic_reward: bool) -> int:
    if RELIC_ERA_RE.match(en_name):
        return KIND_RELIC
    if ep_kind in (KIND_WARFRAME, KIND_WEAPON, KIND_COMPANION, KIND_ARCANE):
        return ep_kind
    if dict_kind == "Arcane":
        return KIND_ARCANE
    if dict_kind == "Warframe":
        return KIND_WARFRAME
    if dict_kind == "Weapon":
        return KIND_WEAPON
    if dict_kind == "Companion":
        return KIND_COMPANION
    if dict_kind == "Mod" or ep_kind == KIND_MOD or is_mod_drop:
        return KIND_MOD
    if dict_kind == "Resource" or ep_kind == KIND_RESOURCE or is_res_drop or en_name in ("Endo", "Credits", "Kuva", "Vitus Essence", "Aya"):
        return KIND_RESOURCE
    if is_relic_reward or ep_kind == KIND_PRIME_BP or " Prime " in en_name or en_name.endswith((
        " Blueprint", " Chassis", " Neuroptics", " Systems", " Barrel", " Receiver",
        " Stock", " Blade", " Handle", " Guard", " Grip", " String", " Upper Limb",
        " Lower Limb", " Link", " Gauntlet", " Stars", " Pouch", " Head", " Ornament",
        " Harness", " Wings", " Carapace", " Cerebrum",
    )):
        return KIND_PRIME_BP
    return KIND_OTHER


def localize_names(en_name: str, name_map: dict, ep_names=None) -> list:
    k = norm_key(en_name)
    entry = name_map.get(k)
    base = list(entry[1]) if entry else [en_name] + [""] * (len(LANGS) - 1)
    base[0] = en_name
    if ep_names:
        for i in range(1, len(LANGS)):
            if not base[i] and i < len(ep_names) and ep_names[i]:
                base[i] = ep_names[i]
    if not any(base[1:]) and en_name.endswith(" Blueprint"):
        stem = en_name[:-10]
        stem_entry = name_map.get(norm_key(stem))
        bp_entry = name_map.get("blueprint")
        if stem_entry:
            for i in range(1, len(LANGS)):
                bn = stem_entry[1][i]
                suffix = bp_entry[1][i] if bp_entry and bp_entry[1][i] else ""
                if bn and suffix:
                    base[i] = f"{bn} {suffix}" if LANGS[i] not in ("zh", "tc", "ja") else f"{bn}{suffix}"
    return base


def localize_source(src_type: int, raw_label: str, name_map: dict, region_nodes: dict) -> list:
    if src_type == SRC_MISSION:
        m = MISSION_LOC_RE.match(raw_label)
        if m:
            sys_en, node_en, mode_en, extra = m.group(1).strip(), m.group(2).strip(), m.group(3).strip(), m.group(4)
            rn = region_nodes.get((norm_key(sys_en), norm_key(node_en)))
            mode_loc = name_map.get(norm_key(mode_en))
            out = [raw_label]
            for i in range(1, len(LANGS)):
                s = (rn[0][i] if rn else "") or (name_map.get(norm_key(sys_en), ("", [""] * len(LANGS)))[1][i]) or sys_en
                n = (rn[1][i] if rn else "") or (name_map.get(norm_key(node_en), ("", [""] * len(LANGS)))[1][i]) or node_en
                md = (mode_loc[1][i] if mode_loc else "") or mode_en
                ext = f" ({extra})" if extra else ""
                out.append("" if (s == sys_en and n == node_en and md == mode_en) else f"{s}/{n} ({md}){ext}")
            return out
    k = norm_key(raw_label)
    if k in name_map:
        names = list(name_map[k][1])
        names[0] = raw_label
        return names
    lm = re.match(r"^(.+?)\s*(\(Level [^)]+\))$", raw_label)
    if lm:
        base_k = norm_key(lm.group(1))
        if base_k in name_map:
            return [raw_label] + [f"{name_map[base_k][1][i]} {lm.group(2)}" if name_map[base_k][1][i] else "" for i in range(1, len(LANGS))]
    return [raw_label] + [""] * (len(LANGS) - 1)


def compute_booster_mask(en_name: str, kind_code: int, drops: list, rrefs: list, sources: list, wb: dict, has_planets: bool) -> int:
    k = norm_key(en_name)
    mask = 0
    if k in wb["rb_yes"]:
        mask |= BOOST_RES_AMT
    elif k in wb["rb_no"] or k == "endo":
        mask |= BOOST_RES_AMT_NO

    if k in wb["rdc_yes"]:
        mask |= BOOST_RES_CHANCE
    elif k in wb["rdc_no"]:
        mask |= BOOST_RES_CHANCE_NO

    if k == "credits":
        mask |= BOOST_CREDITS

    src_types = {sources[dr[0]][0] for dr in drops}
    has_enemy_drop = bool(src_types & {SRC_ENEMY_MOD, SRC_ENEMY_BP, SRC_ENEMY_RES, SRC_ENEMY_OTHER, SRC_ENEMY_RELIC})
    if has_enemy_drop:
        mask |= BOOST_LOOT_FRAME
    if SRC_ENEMY_MOD in src_types or (has_enemy_drop and (k == "endo" or kind_code == KIND_ARCANE)):
        mask |= BOOST_MOD_CHANCE

    if not has_enemy_drop and not has_planets and not (mask & (BOOST_RES_AMT | BOOST_RES_CHANCE | BOOST_MOD_CHANCE | BOOST_CREDITS)):
        if drops or rrefs:
            mask |= BOOST_REWARD_ONLY
    return mask


def build():
    if not DROPS_CACHE.exists():
        raise SystemExit(f"missing {DROPS_CACHE} — run: python3 scripts/warframe_drops.py --fetch")

    html = DROPS_CACHE.read_text(encoding="utf-8", errors="replace")
    parser = TableParser()
    parser.feed(html)
    sec = parser.sections

    name_map, resource_locs, region_nodes = build_localization_tables()
    ep = build_export_plus_catalog()
    wb = load_wiki_boosters()

    src_index = {}
    sources = []

    def get_source(src_type: int, label_en: str) -> int:
        key = (src_type, label_en)
        idx = src_index.get(key)
        if idx is None:
            idx = len(sources)
            src_index[key] = idx
            sources.append([src_type, trim_names(localize_source(src_type, label_en, name_map, region_nodes))])
        return idx

    canonical_en = {}
    item_drops = defaultdict(list)
    item_flags = defaultdict(lambda: {"mod": False, "res": False, "relic_reward": False})

    def record_drop(raw_item: str, src_type: int, src_label: str, stage: str, eff_pct: float, base_pct: float = 0.0):
        base_name, qty = normalize_item(raw_item)
        if not base_name or eff_pct <= 0:
            return
        k = norm_key(base_name)
        canonical_en.setdefault(k, base_name)
        sidx = get_source(src_type, src_label)
        item_drops[k].append((sidx, stage, round(eff_pct, 2), round(base_pct, 2), qty))

    def parse_two_col_section(section_id: str, src_type: int):
        cur_loc, cur_rot = None, ""
        for row in sec.get(section_id, []):
            if row is None:
                cur_loc, cur_rot = None, ""
                continue
            if len(row) == 1 and row[0][0] == "th":
                txt = row[0][1]
                if txt.startswith("Rotation "):
                    cur_rot = txt[9:].strip()
                else:
                    cur_loc, cur_rot = txt, ""
            elif len(row) == 2 and row[0][0] == "th" and row[1][0] == "td" and not row[1][1]:
                txt = row[0][1]
                if txt.startswith("Rotation "):
                    cur_rot = txt[9:].strip()
                else:
                    cur_loc, cur_rot = txt, ""
            elif len(row) >= 2 and row[0][0] == "td" and cur_loc:
                pct = parse_pct(row[1][1])
                if pct > 0:
                    record_drop(row[0][1], src_type, cur_loc, cur_rot, pct)

    parse_two_col_section("missionRewards", SRC_MISSION)
    parse_two_col_section("keyRewards", SRC_KEY)
    parse_two_col_section("transientRewards", SRC_DYNAMIC)
    parse_two_col_section("sortieRewards", SRC_DYNAMIC)

    for sec_id, hub_name in BOUNTY_SECTIONS.items():
        cur_bounty, cur_rot, cur_stage = None, "", ""
        for row in sec.get(sec_id, []):
            if row is None:
                cur_bounty, cur_rot, cur_stage = None, "", ""
                continue
            if len(row) == 1 and row[0][0] == "th":
                txt = row[0][1]
                if txt.startswith("Rotation "):
                    cur_rot, cur_stage = txt[9:].strip(), ""
                else:
                    cur_bounty = txt if hub_name.lower() in txt.lower() else f"{hub_name} · {txt}"
                    cur_rot, cur_stage = "", ""
            elif len(row) == 2 and row[1][0] == "th":
                cur_stage = row[1][1]
            elif len(row) == 3 and row[1][0] == "td" and cur_bounty:
                pct = parse_pct(row[2][1])
                if pct > 0:
                    record_drop(row[1][1], SRC_BOUNTY, cur_bounty, f"{cur_rot} · {cur_stage}".strip(" ·"), pct)

    def parse_by_drop_section(section_id: str, src_type: int, flag_key: str):
        cur_item = None
        for row in sec.get(section_id, []):
            if row is None:
                cur_item = None
                continue
            if len(row) == 1 and row[0][0] == "th":
                cur_item = row[0][1]
            elif len(row) == 3 and row[0][0] == "th":
                continue
            elif len(row) == 3 and row[0][0] == "td" and cur_item:
                base_pct = parse_pct(row[1][1])
                cond_pct = parse_pct(row[2][1])
                eff_pct = round(base_pct * cond_pct / 100.0, 4)
                if eff_pct > 0:
                    base_item, _ = normalize_item(cur_item)
                    item_flags[norm_key(base_item)][flag_key] = True
                    record_drop(cur_item, src_type, row[0][1], "", round(eff_pct, 3), base_pct)

    parse_by_drop_section("modByDrop", SRC_ENEMY_MOD, "mod")
    parse_by_drop_section("blueprintByDrop", SRC_ENEMY_BP, "relic_reward")
    parse_by_drop_section("resourceByDrop", SRC_ENEMY_RES, "res")

    def parse_by_avatar_section(section_id: str, src_type: int):
        cur_enemy, cur_base = None, 0.0
        for row in sec.get(section_id, []):
            if row is None:
                cur_enemy, cur_base = None, 0.0
                continue
            if len(row) == 2 and row[0][0] == "th":
                cur_enemy = row[0][1]
                m = ENEMY_CHANCE_RE.search(row[1][1])
                cur_base = float(m.group(1)) if m else 100.0
            elif len(row) == 3 and row[1][0] == "td" and cur_enemy:
                cond_pct = parse_pct(row[2][1])
                eff_pct = round(cur_base * cond_pct / 100.0, 4)
                if eff_pct > 0:
                    record_drop(row[1][1], src_type, cur_enemy, "", round(eff_pct, 3), cur_base)

    parse_by_avatar_section("sigilByAvatar", SRC_ENEMY_OTHER)
    parse_by_avatar_section("additionalItemByAvatar", SRC_ENEMY_OTHER)
    parse_by_avatar_section("relicByAvatar", SRC_ENEMY_RELIC)

    relic_tables = defaultdict(lambda: defaultdict(lambda: [0.0, 0.0, 0.0, 0.0]))
    cur_relic, cur_ref = None, None
    for row in sec.get("relicRewards", []):
        if row is None:
            cur_relic, cur_ref = None, None
            continue
        if len(row) == 1 and row[0][0] == "th":
            m = RELIC_HEADER_RE.match(row[0][1])
            cur_relic, cur_ref = (m.group(1), REFINEMENT_INDEX[m.group(2)]) if m else (None, None)
        elif len(row) >= 2 and row[0][0] == "td" and cur_relic is not None and cur_ref is not None:
            pct = parse_pct(row[1][1])
            base_name, _ = normalize_item(row[0][1])
            rk = norm_key(base_name)
            canonical_en.setdefault(rk, base_name)
            item_flags[rk]["relic_reward"] = True
            relic_tables[cur_relic][rk][cur_ref] = pct

    for rk in resource_locs:
        if rk not in canonical_en and rk in name_map and name_map[rk][1][0]:
            canonical_en[rk] = name_map[rk][1][0]
            item_flags[rk]["res"] = True

    for relic_en in relic_tables:
        canonical_en.setdefault(norm_key(relic_en), relic_en)

    # Pull craftable products, recipe ingredients, and shop/syndicate gameplay items from Export Plus!
    # Keep focused on gameplay items (skip pure ship decos / cosmetics unless part of a recipe).
    if ep:
        uid_cat = ep["uid_catalog"]
        ep_recipes = ep["recipes"]
        valid_recipe_products = set()
        for bp_uid, rec in ep_recipes.items():
            res_u = strip_store(rec.get("resultType", ""))
            if res_u not in uid_cat:
                continue
            rk, rnames = uid_cat[res_u]
            if rk not in (KIND_WARFRAME, KIND_WEAPON, KIND_COMPANION, KIND_RESOURCE, KIND_PRIME_BP, KIND_MOD, KIND_ARCANE, KIND_OTHER):
                continue
            # Skip non-gameplay cosmetics/decos
            if "/ShipDecos/" in res_u or "/Skins/" in res_u or "/Flavour/" in res_u or "/ClanDojo/" in bp_uid:
                continue
            valid_recipe_products.add(bp_uid)
            canonical_en.setdefault(norm_key(rnames[0]), rnames[0])
            # Also include blueprint & all its ingredients
            bp_clean = strip_store(bp_uid)
            if bp_clean in uid_cat:
                bnames = uid_cat[bp_clean][1]
                canonical_en.setdefault(norm_key(bnames[0]), bnames[0])
            for ing in rec.get("ingredients", []) or []:
                iu = strip_store(ing.get("ItemType", ""))
                if iu in uid_cat:
                    inames = uid_cat[iu][1]
                    canonical_en.setdefault(norm_key(inames[0]), inames[0])

        # Also include gameplay items sold in Syndicates / NPC Vendors (Mods, Weapons, Warframes, Arcanes, Resources, Blueprints)
        for uid, slist in ep["shops_by_uid"].items():
            if uid not in uid_cat:
                continue
            if "/ShipDecos/" in uid or "/Skins/" in uid or "/Sigils/" in uid or "/Titles/" in uid or "/Glyphs/" in uid or "/Captura/" in uid:
                continue
            kc, names = uid_cat[uid]
            if kc in (KIND_WARFRAME, KIND_WEAPON, KIND_COMPANION, KIND_MOD, KIND_ARCANE, KIND_RESOURCE, KIND_PRIME_BP):
                canonical_en.setdefault(norm_key(names[0]), names[0])

        # Include planet resources from ExportSystems
        for ruid in ep["planets_by_uid"]:
            if ruid in uid_cat:
                canonical_en.setdefault(norm_key(uid_cat[ruid][1][0]), uid_cat[ruid][1][0])

    def dedupe_drops(drop_list):
        seen = {}
        for sidx, stage, eff, base, qty in drop_list:
            dk = (sidx, stage, qty)
            if dk not in seen or eff > seen[dk][0]:
                seen[dk] = (eff, base)
        out = []
        for (sidx, stage, qty), (eff, base) in seen.items():
            rec = [sidx, stage, eff]
            if base and base != eff:
                rec.append(base)
            elif qty:
                rec.append(0)
            if qty:
                rec.append(qty)
            out.append(rec)
        out.sort(key=lambda r: (-r[2], r[0], r[1]))
        return out

    all_keys = sorted(canonical_en.keys())
    item_idx_map = {k: i for i, k in enumerate(all_keys)}

    # Build relics table and reward -> relic links
    relics_out = []
    item_relic_refs = defaultdict(list)
    relic_item_to_relic_idx = {}

    for relic_en in sorted(relic_tables.keys()):
        rk = norm_key(relic_en)
        era_word = relic_en.split()[0]
        _, era_code = RELIC_ERAS.get(era_word, ("", -1))
        drops_of_relic = dedupe_drops(item_drops.get(rk, []))
        active = 1 if len(drops_of_relic) > 0 else 0
        rewards_rows = []
        for rew_k, probs in relic_tables[relic_en].items():
            rewards_rows.append([item_idx_map[rew_k], probs[0], probs[1], probs[2], probs[3]])
        rewards_rows.sort(key=lambda r: (-r[1], r[0]))
        ridx = len(relics_out)
        r_names = trim_names(localize_names(relic_en, name_map))
        relics_out.append([r_names, era_code, active, rewards_rows])
        relic_item_to_relic_idx[item_idx_map[rk]] = ridx
        for rew_idx, p0, p1, p2, p3 in rewards_rows:
            item_relic_refs[rew_idx].append([ridx, p0, p1, p2, p3])

    for rew_idx, refs in item_relic_refs.items():
        refs.sort(key=lambda r: (-relics_out[r[0]][2], -r[4], -r[1], r[0]))

    # Resolve canonical uniqueName per item_idx, then map recipes, shops, planets, and reverse usedIn
    pe_uids = load_public_export_uids()
    idx_to_uid = {}
    uid_to_idx = {}
    for i, k in enumerate(all_keys):
        uid = (ep["en_to_uid"].get(k, "") if ep else "") or pe_uids.get(k, "")
        if uid and uid not in uid_to_idx:
            idx_to_uid[i] = uid
            uid_to_idx[uid] = i
        else:
            idx_to_uid[i] = ""

    # Recipes & reverse usedIn edges
    item_recipe = {}  # prod_idx -> [bp_idx_or_-1, buildPrice, buildTime, [[ing_idx, qty]], ducats]
    item_used_in = defaultdict(list)  # ing_idx -> [[prod_idx, qty]]
    item_shops = defaultdict(list)  # item_idx -> [[shopType, shopNames, costStr]]
    item_planets = defaultdict(list)  # item_idx -> [[planetNames, rarityCode]]

    if ep:
        uid_cat = ep["uid_catalog"]
        for bp_uid, rec in ep["recipes"].items():
            bp_clean = strip_store(bp_uid)
            res_u = strip_store(rec.get("resultType", ""))
            if res_u in SKIP_RECIPE_RESULTS:
                continue
            prod_idx = uid_to_idx.get(res_u)
            if prod_idx is None:
                continue
            if prod_idx in item_recipe:
                # Keep standard (non-consumable-override / first) recipe
                continue
            ings = []
            for ing in rec.get("ingredients", []) or []:
                iu = strip_store(ing.get("ItemType", ""))
                cnt = int(ing.get("ItemCount") or 0)
                if cnt <= 0:
                    continue
                ing_idx = uid_to_idx.get(iu)
                if ing_idx is None and iu in uid_cat:
                    ing_idx = item_idx_map.get(norm_key(uid_cat[iu][1][0]))
                if ing_idx is not None:
                    ings.append([ing_idx, cnt])
            if not ings:
                continue
            bp_idx = uid_to_idx.get(bp_clean, -1)
            if bp_idx < 0 and bp_clean in uid_cat:
                bp_idx = item_idx_map.get(norm_key(uid_cat[bp_clean][1][0]), -1)
            if bp_idx == prod_idx:
                bp_idx = -1
            bprice = int(rec.get("buildPrice") or 0)
            btime = int(rec.get("buildTime") or 0)
            ducats = int(rec.get("primeSellingPrice") or 0)
            item_recipe[prod_idx] = [bp_idx, bprice, btime, ings, ducats]
            for ing_idx, cnt in ings:
                item_used_in[ing_idx].append([prod_idx, cnt])

        # Shops (deduplicated)
        for uid, slist in ep["shops_by_uid"].items():
            idx = uid_to_idx.get(uid)
            if idx is None and uid in uid_cat:
                idx = item_idx_map.get(norm_key(uid_cat[uid][1][0]))
            if idx is None:
                continue
            seen_s = set()
            for stype, snames, cost in slist:
                sk = (stype, snames[0], cost)
                if sk in seen_s:
                    continue
                seen_s.add(sk)
                item_shops[idx].append([stype, snames, cost])

        # Planets (deduplicated, sorted by rarity: Common -> Uncommon -> Rare)
        for ruid, plist in ep["planets_by_uid"].items():
            idx = uid_to_idx.get(ruid)
            if idx is None and ruid in uid_cat:
                idx = item_idx_map.get(norm_key(uid_cat[ruid][1][0]))
            if idx is None:
                continue
            seen_p = set()
            for pnames, rc in sorted(plist, key=lambda x: (x[1], x[0][0])):
                if pnames[0] in seen_p:
                    continue
                seen_p.add(pnames[0])
                item_planets[idx].append([pnames, rc])

    # Build final items array
    items_out = []
    for i, k in enumerate(all_keys):
        en_name = canonical_en[k]
        dict_kind = name_map[k][0] if k in name_map else ""
        uid = idx_to_uid[i]
        ep_entry = ep["uid_catalog"].get(uid) if (ep and uid) else None
        ep_kind = ep_entry[0] if ep_entry else None
        ep_names = ep_entry[1] if ep_entry else None
        flags = item_flags[k]
        kind_code = classify_item(en_name, dict_kind, ep_kind, flags["mod"], flags["res"], flags["relic_reward"])
        names = trim_names(localize_names(en_name, name_map, ep_names))
        slug = sha256(k.encode("utf-8")).hexdigest()[:8]
        drops = dedupe_drops(item_drops.get(k, []))
        rrefs = item_relic_refs.get(i, [])
        locs = trim_names(resource_locs[k]) if k in resource_locs else None
        ridx = relic_item_to_relic_idx.get(i, -1)
        planets = item_planets.get(i, [])
        bmask = compute_booster_mask(en_name, kind_code, drops, rrefs, sources, wb, bool(planets))
        canon_uid = uid or f"dt:{slug}"
        recipe = item_recipe.get(i)
        shops = item_shops.get(i, [])
        used_in = sorted(item_used_in.get(i, []), key=lambda x: x[0])

        # Compact item tuple:
        # [0:slug, 1:kind, 2:names, 3:drops, 4:rrefs, 5:locs, 6:selfRelicIdx, 7:bmask, 8:uid, 9:recipe, 10:shops, 11:planets, 12:usedIn]
        row = [slug, kind_code, names, drops, rrefs, locs, ridx, bmask, canon_uid]
        if recipe is not None or shops or planets or used_in:
            row.append(recipe)
        if shops or planets or used_in:
            row.append(shops)
        if planets or used_in:
            row.append(planets)
        if used_in:
            row.append(used_in)
        items_out.append(row)

    payload = {
        "version": 2,
        "langs": list(LANGS),
        "eras": ["VoidT1", "VoidT2", "VoidT3", "VoidT4", "VoidT5", "VoidT6"],
        "sources": sources,
        "relics": relics_out,
        "items": items_out,
    }
    raw_json = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))
    OUT.write_text(raw_json + "\n", encoding="utf-8")

    zh_hit = sum(1 for it in items_out if len(it[2]) > 1 and it[2][1])
    with_uid = sum(1 for it in items_out if not it[8].startswith("dt:"))
    with_recipe = sum(1 for it in items_out if len(it) > 9 and it[9] is not None)
    with_shop = sum(1 for it in items_out if len(it) > 10 and it[10])
    with_planet = sum(1 for it in items_out if len(it) > 11 and it[11])
    with_used = sum(1 for it in items_out if len(it) > 12 and it[12])
    active_relics = sum(1 for r in relics_out if r[2] == 1)
    print(f"wrote {OUT.relative_to(ROOT)} ({len(raw_json.encode('utf-8')):,} bytes)")
    print(f"  items:   {len(items_out):,} (zh: {zh_hit:,} {zh_hit*100/len(items_out):.1f}%, DE uniqueName: {with_uid:,})")
    print(f"  relics:  {len(relics_out):,} (unvaulted: {active_relics}, vaulted: {len(relics_out)-active_relics})")
    print(f"  recipes: {with_recipe:,} · shops: {with_shop:,} · planets: {with_planet:,} · usedIn: {with_used:,}")
    print(f"  sources: {len(sources):,}")


def main():
    ap = argparse.ArgumentParser(description="Build WFSim's unified Acquisition & Crafting Graph.")
    ap.add_argument("--fetch", action="store_true", help="Refresh droptables, Export Plus, and Wiki booster caches.")
    args = ap.parse_args()
    if args.fetch:
        fetch()
    build()


if __name__ == "__main__":
    main()
