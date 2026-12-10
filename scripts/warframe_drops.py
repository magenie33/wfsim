#!/usr/bin/env python3
"""Build the site's official drop-source index from DE's drop tables and exports.

Reads DE's official published drop tables (https://www.warframe.com/droptables),
DE's Public Export resource locations (vendor/public-export/), and the checked-in
multilingual dictionary (web/src/static/warframe-dictionary.json) to build a
compact, content-addressed drop lookup index at web/src/static/warframe-drops.json.

Usage:
  python3 scripts/warframe_drops.py --fetch   # refresh droptables HTML then build
  python3 scripts/warframe_drops.py           # rebuild from vendor/droptables/
"""

import argparse
import html as html_mod
import json
import re
import subprocess
from collections import defaultdict
from hashlib import sha256
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DROPS_CACHE = ROOT / "vendor" / "droptables" / "droptables.html"
BOOSTERS_CACHE = ROOT / "vendor" / "droptables" / "wiki_boosters.json"
PUBLIC_EXPORT = ROOT / "vendor" / "public-export"
DICT_PATH = ROOT / "web" / "src" / "static" / "warframe-dictionary.json"
OUT = ROOT / "web" / "src" / "static" / "warframe-drops.json"
DROPTABLES_URL = "https://www.warframe.com/droptables"
WIKI_API_URL = "https://wiki.warframe.com/api.php"

WIKI_BOOSTER_CATEGORIES = {
    "rb_yes": "Resources affected by Resource Booster",
    "rb_no": "Resources not affected by Resource Booster",
    "rdc_yes": "Resources affected by Resource Drop Chance Booster",
    "rdc_no": "Resources not affected by Resource Drop Chance Booster",
}

# Booster bitmask flags (verified from wiki.warframe.com):
BOOST_RES_AMT = 1 << 0        # Resource Booster (x2 pickup quantity)
BOOST_RES_AMT_NO = 1 << 1     # Explicitly unaffected by Resource Booster
BOOST_RES_CHANCE = 1 << 2     # Resource Drop Chance Booster + Steel Path (+100%, up to x4)
BOOST_RES_CHANCE_NO = 1 << 3  # Explicitly unaffected by Resource Drop Chance Booster
BOOST_MOD_CHANCE = 1 << 4     # Mod Drop Chance Booster + Steel Path (+100%, up to x4)
BOOST_LOOT_FRAME = 1 << 5     # Loot abilities (Nekros/Khora/Hydroid/Atlas/Ivara) on regular enemies
BOOST_CREDITS = 1 << 6        # Credit Booster (x2)
BOOST_REWARD_ONLY = 1 << 7    # Mission/bounty/relic reward table only (no drop boosters apply)

LANGS = ("en", "zh", "tc", "ja", "ko", "pt", "es", "ru")

# Source type codes stored in the compact index.
SRC_MISSION = 0
SRC_BOUNTY = 1
SRC_KEY = 2
SRC_DYNAMIC = 3
SRC_ENEMY_MOD = 4
SRC_ENEMY_BP = 5
SRC_ENEMY_RES = 6
SRC_ENEMY_OTHER = 7
SRC_ENEMY_RELIC = 8

# Item kind codes stored in the compact index.
KIND_MOD = 0
KIND_RELIC = 1
KIND_RESOURCE = 2
KIND_PRIME_BP = 3
KIND_ARCANE = 4
KIND_OTHER = 5

RELIC_ERAS = {
    "Lith": ("VoidT1", 0),
    "Meso": ("VoidT2", 1),
    "Neo": ("VoidT3", 2),
    "Axi": ("VoidT4", 3),
    "Requiem": ("VoidT5", 4),
    "Vanguard": ("VoidT6", 5),
}
REFINEMENT_INDEX = {"Intact": 0, "Exceptional": 1, "Flawless": 2, "Radiant": 3}

RELIC_HEADER_RE = re.compile(r"^(.+? Relic) \((Intact|Exceptional|Flawless|Radiant)\)$")
RELIC_ERA_RE = re.compile(r"^(Lith|Meso|Neo|Axi|Requiem|Vanguard)\s+\S+\s+Relic$")
PCT_RE = re.compile(r"\(([0-9]+(?:\.[0-9]+)?)%\)")
PLAIN_PCT_RE = re.compile(r"([0-9]+(?:\.[0-9]+)?)%")
QTY_PREFIX_RE = re.compile(r"^([0-9][0-9,]*)\s*[xX]\s+(.+)$")
CREDITS_RE = re.compile(r"^([0-9][0-9,]*)\s+Credits(?:\s+Cache)?$", re.I)
HOLLARS_RE = re.compile(r"^([0-9][0-9,]*)\s+Höllars(?:\s+Cache)?$", re.I)
BITS_RE = re.compile(r"^([0-9][0-9,]*)\s+Bits(?:\s+Cache)?$", re.I)
ENDO_RE = re.compile(r"^([0-9][0-9,]*)\s+Endo$", re.I)
RELIC_DROP_REF_RE = re.compile(r"^(.+? Relic)\s+\((Intact|Exceptional|Flawless|Radiant)\)$")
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


class TableParser(HTMLParser):
    """Parse DE's official droptables HTML into {section_id: [rows]}."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.sections = {}
        self._cur_section = None
        self._in_h3 = False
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
            self._in_h3 = True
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
        if tag == "h3":
            self._in_h3 = False
        elif tag in ("th", "td") and self._cell_tag == tag:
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
    if not isinstance(val, str):
        return ""
    return " ".join(re.sub(r"<[^<>]+>", "", val).split())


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


def build_localization_tables():
    """Load multilingual official names from warframe-dictionary.json + Public Export."""
    # en_lower -> (kind_str, [names_by_LANGS])
    name_map = {}
    # kind preference when same English name appears in multiple categories
    kind_rank = {
        "Mod": 1, "Relic": 2, "Arcane": 3, "Resource": 4,
        "Warframe": 5, "Weapon": 6, "Companion": 7, "Item": 8,
        "Enemy": 9, "Location": 10, "Mission": 11, "Cosmetic": 12,
    }

    if DICT_PATH.exists():
        d = json.loads(DICT_PATH.read_text(encoding="utf-8"))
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

    # Supplement from Public Export (8 languages) for exact resource locations, regions, relics, upgrades.
    resource_locs = {}  # en_lower -> [loc_by_LANGS]
    region_nodes = {}   # (sys_en_lower, node_en_lower) -> ([sys_names], [node_names])

    if (PUBLIC_EXPORT / "en").exists():
        def load_pe(lang, stem):
            p = PUBLIC_EXPORT / lang / f"{stem}_{lang}.json"
            if not p.exists():
                return []
            raw = json.loads(p.read_text(encoding="utf-8"), strict=False)
            return next(iter(raw.values())) if isinstance(raw, dict) and raw else []

        # 1. Resources + official DE 'Location:' lines across all 8 languages
        res_by_lang = []
        for lang in LANGS:
            res_by_lang.append({r["uniqueName"]: r for r in load_pe(lang, "ExportResources") if "uniqueName" in r})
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
                    loc_text = clean_text(lm.group(1)) if lm else ""
                    locs.append(loc_text)
                if locs[0]:
                    resource_locs[k] = locs

        # 2. Regions (planets & nodes) for localizing Mission sources like "Mercury/Apollodorus (Survival)"
        reg_by_lang = []
        for lang in LANGS:
            reg_by_lang.append({r["uniqueName"]: r for r in load_pe(lang, "ExportRegions") if "uniqueName" in r})
        for uid, rec_en in reg_by_lang[0].items():
            sys_en = clean_text(rec_en.get("systemName", ""))
            node_en = clean_text(rec_en.get("name", ""))
            if sys_en and node_en:
                sys_names = [clean_text(m.get(uid, {}).get("systemName", "")) for m in reg_by_lang]
                node_names = [clean_text(m.get(uid, {}).get("name", "")) for m in reg_by_lang]
                region_nodes[(norm_key(sys_en), norm_key(node_en))] = (sys_names, node_names)

        # 3. Upgrades (Mods), RelicArcane, Weapons, Warframes, Sentinels fallback names
        for stem, kind in (
            ("ExportUpgrades", "Mod"),
            ("ExportRelicArcane", "Relic"),
            ("ExportWeapons", "Weapon"),
            ("ExportWarframes", "Warframe"),
            ("ExportSentinels", "Companion"),
        ):
            pe_langs = []
            for lang in LANGS:
                pe_langs.append({r["uniqueName"]: r for r in load_pe(lang, stem) if "uniqueName" in r})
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


def classify_item(en_name: str, dict_kind: str, is_mod_drop: bool, is_res_drop: bool, is_relic_reward: bool) -> int:
    if RELIC_ERA_RE.match(en_name):
        return KIND_RELIC
    if dict_kind == "Arcane" or en_name.startswith(("Arcane ", "Molt ", "Primary ", "Secondary ", "Melee ", "Cascadia ", "Eternal ", "Pax ", "Theorem ", "Residual ", "Virtuos ", "Magus ", "Exodia ", "Emergence ", "Fractalized ", "Conjunction ")):
        if dict_kind == "Arcane":
            return KIND_ARCANE
    if dict_kind == "Mod" or is_mod_drop:
        return KIND_MOD
    if dict_kind == "Resource" or is_res_drop or en_name in ("Endo", "Credits", "Kuva", "Vitus Essence", "Aya"):
        return KIND_RESOURCE
    if is_relic_reward or " Prime " in en_name or en_name.endswith((" Blueprint", " Chassis", " Neuroptics", " Systems", " Barrel", " Receiver", " Stock", " Blade", " Handle", " Guard", " Grip", " String", " Upper Limb", " Lower Limb", " Link", " Gauntlet", " Stars", " Pouch", " Head", " Ornament", " Harness", " Wings", " Carapace", " Cerebrum")):
        return KIND_PRIME_BP
    return KIND_OTHER


def localize_names(en_name: str, name_map: dict) -> list:
    k = norm_key(en_name)
    entry = name_map.get(k)
    if entry:
        names = list(entry[1])
        names[0] = en_name
        return names
    # Handle "Foo Blueprint" when "Foo" is known
    if en_name.endswith(" Blueprint"):
        base = en_name[:-10]
        base_entry = name_map.get(norm_key(base))
        bp_entry = name_map.get("blueprint")
        if base_entry:
            names = [en_name]
            for i in range(1, len(LANGS)):
                bn = base_entry[1][i]
                suffix = bp_entry[1][i] if bp_entry and bp_entry[1][i] else ""
                if bn and suffix:
                    names.append(f"{bn} {suffix}" if LANGS[i] not in ("zh", "tc", "ja") else f"{bn}{suffix}")
                else:
                    names.append("")
            return names
    return [en_name] + [""] * (len(LANGS) - 1)


def localize_source(src_type: int, raw_label: str, name_map: dict, region_nodes: dict) -> list:
    """Return compact localized source names [en, zh, tc, ja, ko, pt, es, ru] (empty strings trimmed later)."""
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
                if s == sys_en and n == node_en and md == mode_en:
                    out.append("")
                else:
                    out.append(f"{s}/{n} ({md}){ext}")
            return out
    # Direct lookup (enemies, hubs, missions)
    k = norm_key(raw_label)
    if k in name_map:
        names = list(name_map[k][1])
        names[0] = raw_label
        return names
    # Enemy with level suffix e.g. "Taro Crewship (Level 51 - 100)"
    lm = re.match(r"^(.+?)\s*(\(Level [^)]+\))$", raw_label)
    if lm:
        base_k = norm_key(lm.group(1))
        if base_k in name_map:
            out = [raw_label]
            for i in range(1, len(LANGS)):
                bn = name_map[base_k][1][i]
                out.append(f"{bn} {lm.group(2)}" if bn else "")
            return out
    return [raw_label] + [""] * (len(LANGS) - 1)


def trim_names(names: list) -> list:
    """Drop trailing empty strings to keep JSON compact."""
    out = list(names)
    while len(out) > 1 and not out[-1]:
        out.pop()
    return out


def fetch_wiki_boosters():
    import urllib.parse
    import urllib.request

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
    print(f"fetched wiki booster categories -> {BOOSTERS_CACHE.relative_to(ROOT)} "
          f"({', '.join(f'{k}={len(v)}' for k, v in result.items())})")


def load_wiki_boosters():
    if not BOOSTERS_CACHE.exists():
        return {k: set() for k in WIKI_BOOSTER_CATEGORIES}
    raw = json.loads(BOOSTERS_CACHE.read_text(encoding="utf-8"))
    out = {}
    for k in WIKI_BOOSTER_CATEGORIES:
        s = set()
        for title in raw.get(k, []):
            # Strip wiki disambiguation suffix like "Big Bytes Pizza (Resource)"
            clean = re.sub(r"\s*\(Resource\)$", "", title).strip()
            s.add(norm_key(clean))
            s.add(norm_key(title))
        out[k] = s
    return out


def compute_booster_mask(en_name: str, kind_code: int, drops: list, rrefs: list, sources: list, wb: dict) -> int:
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
    # Mod Drop Chance Booster affects enemy Mod, Endo, and Arcane drops (wiki.warframe.com/w/Mod_Drop_Chance_Booster).
    if SRC_ENEMY_MOD in src_types or (has_enemy_drop and (k == "endo" or kind_code == KIND_ARCANE)):
        mask |= BOOST_MOD_CHANCE

    # Items obtained only via mission/bounty/key/dynamic/relic tables and not listed as pickup-boosted resources.
    if not has_enemy_drop and not (mask & (BOOST_RES_AMT | BOOST_RES_CHANCE | BOOST_MOD_CHANCE | BOOST_CREDITS)):
        if drops or rrefs:
            mask |= BOOST_REWARD_ONLY
    return mask


def fetch():
    DROPS_CACHE.parent.mkdir(parents=True, exist_ok=True)
    raw = subprocess.check_output(
        ["curl", "-LfsS", "--retry", "2", "--max-time", "60", DROPTABLES_URL]
    )
    DROPS_CACHE.write_bytes(raw)
    print(f"fetched {DROPTABLES_URL} ({len(raw):,} bytes)")
    fetch_wiki_boosters()


def build():
    if not DROPS_CACHE.exists():
        raise SystemExit(f"missing {DROPS_CACHE} — run: python3 scripts/warframe_drops.py --fetch")

    html = DROPS_CACHE.read_text(encoding="utf-8", errors="replace")
    parser = TableParser()
    parser.feed(html)
    sec = parser.sections

    name_map, resource_locs, region_nodes = build_localization_tables()

    # Source deduplication: (src_type, label_en) -> src_idx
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

    # Raw drops collected by normalized item name (en_lower -> canonical en_name & list)
    canonical_en = {}  # en_lower -> preferred en display string
    item_drops = defaultdict(list)  # en_lower -> [(src_idx, stage, eff_pct, base_pct, qty)]
    item_flags = defaultdict(lambda: {"mod": False, "res": False, "relic_reward": False})

    def record_drop(raw_item: str, src_type: int, src_label: str, stage: str, eff_pct: float, base_pct: float = 0.0):
        base_name, qty = normalize_item(raw_item)
        if not base_name or eff_pct <= 0:
            return
        k = norm_key(base_name)
        canonical_en.setdefault(k, base_name)
        sidx = get_source(src_type, src_label)
        item_drops[k].append((sidx, stage, round(eff_pct, 2), round(base_pct, 2), qty))

    # 1. Missions, Keys, Dynamic Locations, Sorties
    def parse_two_col_section(section_id: str, src_type: int):
        cur_loc = None
        cur_rot = ""
        for row in sec.get(section_id, []):
            if row is None:
                cur_loc = None
                cur_rot = ""
                continue
            if len(row) == 1 and row[0][0] == "th":
                txt = row[0][1]
                if txt.startswith("Rotation "):
                    cur_rot = txt[9:].strip()
                else:
                    cur_loc = txt
                    cur_rot = ""
            elif len(row) == 2 and row[0][0] == "th" and row[1][0] == "td" and not row[1][1]:
                txt = row[0][1]
                if txt.startswith("Rotation "):
                    cur_rot = txt[9:].strip()
                else:
                    cur_loc = txt
                    cur_rot = ""
            elif len(row) >= 2 and row[0][0] == "td" and cur_loc:
                item_name, chance_txt = row[0][1], row[1][1]
                pct = parse_pct(chance_txt)
                if pct > 0:
                    record_drop(item_name, src_type, cur_loc, cur_rot, pct)

    parse_two_col_section("missionRewards", SRC_MISSION)
    parse_two_col_section("keyRewards", SRC_KEY)
    parse_two_col_section("transientRewards", SRC_DYNAMIC)
    parse_two_col_section("sortieRewards", SRC_DYNAMIC)

    # 2. All 7 Bounty hubs
    for sec_id, hub_name in BOUNTY_SECTIONS.items():
        cur_bounty = None
        cur_rot = ""
        cur_stage = ""
        for row in sec.get(sec_id, []):
            if row is None:
                cur_bounty = None
                cur_rot = ""
                cur_stage = ""
                continue
            if len(row) == 1 and row[0][0] == "th":
                txt = row[0][1]
                if txt.startswith("Rotation "):
                    cur_rot = txt[9:].strip()
                    cur_stage = ""
                else:
                    cur_bounty = txt if hub_name.lower() in txt.lower() else f"{hub_name} · {txt}"
                    cur_rot = ""
                    cur_stage = ""
            elif len(row) == 2 and row[1][0] == "th":
                cur_stage = row[1][1]
            elif len(row) == 3 and row[1][0] == "td" and cur_bounty:
                item_name, chance_txt = row[1][1], row[2][1]
                pct = parse_pct(chance_txt)
                if pct > 0:
                    stage_str = f"{cur_rot} · {cur_stage}".strip(" ·")
                    record_drop(item_name, SRC_BOUNTY, cur_bounty, stage_str, pct)

    # 3. Enemy drops (*ByDrop sections)
    def parse_by_drop_section(section_id: str, src_type: int, flag_key: str):
        cur_item = None
        for row in sec.get(section_id, []):
            if row is None:
                cur_item = None
                continue
            if len(row) == 1 and row[0][0] == "th":
                cur_item = row[0][1]
            elif len(row) == 3 and row[0][0] == "th":
                continue  # column header: Source | Drop Chance | Chance
            elif len(row) == 3 and row[0][0] == "td" and cur_item:
                enemy_name, base_txt, cond_txt = row[0][1], row[1][1], row[2][1]
                base_pct = parse_pct(base_txt)
                cond_pct = parse_pct(cond_txt)
                eff_pct = round(base_pct * cond_pct / 100.0, 4)
                if eff_pct > 0:
                    base_item, _ = normalize_item(cur_item)
                    item_flags[norm_key(base_item)][flag_key] = True
                    record_drop(cur_item, src_type, enemy_name, "", round(eff_pct, 3), base_pct)

    parse_by_drop_section("modByDrop", SRC_ENEMY_MOD, "mod")
    parse_by_drop_section("blueprintByDrop", SRC_ENEMY_BP, "relic_reward")
    parse_by_drop_section("resourceByDrop", SRC_ENEMY_RES, "res")

    # 4. Avatar-only enemy sections (Sigil, Additional Item, Relic by Avatar)
    def parse_by_avatar_section(section_id: str, src_type: int):
        cur_enemy = None
        cur_base = 0.0
        for row in sec.get(section_id, []):
            if row is None:
                cur_enemy = None
                cur_base = 0.0
                continue
            if len(row) == 2 and row[0][0] == "th":
                cur_enemy = row[0][1]
                m = ENEMY_CHANCE_RE.search(row[1][1])
                cur_base = float(m.group(1)) if m else 100.0
            elif len(row) == 3 and row[1][0] == "td" and cur_enemy:
                item_name, cond_txt = row[1][1], row[2][1]
                cond_pct = parse_pct(cond_txt)
                eff_pct = round(cur_base * cond_pct / 100.0, 4)
                if eff_pct > 0:
                    record_drop(item_name, src_type, cur_enemy, "", round(eff_pct, 3), cur_base)

    parse_by_avatar_section("sigilByAvatar", SRC_ENEMY_OTHER)
    parse_by_avatar_section("additionalItemByAvatar", SRC_ENEMY_OTHER)
    parse_by_avatar_section("relicByAvatar", SRC_ENEMY_RELIC)

    # 5. Relics (#relicRewards): collapse 4 refinement tiers into one record per relic
    # relic_en -> {reward_k: [intact, exc, flaw, rad]}
    relic_tables = defaultdict(lambda: defaultdict(lambda: [0.0, 0.0, 0.0, 0.0]))
    cur_relic = None
    cur_ref = None
    for row in sec.get("relicRewards", []):
        if row is None:
            cur_relic = None
            cur_ref = None
            continue
        if len(row) == 1 and row[0][0] == "th":
            m = RELIC_HEADER_RE.match(row[0][1])
            if m:
                cur_relic = m.group(1)
                cur_ref = REFINEMENT_INDEX[m.group(2)]
            else:
                cur_relic = None
                cur_ref = None
        elif len(row) >= 2 and row[0][0] == "td" and cur_relic is not None and cur_ref is not None:
            reward_name, chance_txt = row[0][1], row[1][1]
            pct = parse_pct(chance_txt)
            base_name, _ = normalize_item(reward_name)
            rk = norm_key(base_name)
            canonical_en.setdefault(rk, base_name)
            item_flags[rk]["relic_reward"] = True
            relic_tables[cur_relic][rk][cur_ref] = pct

    # Ensure every official DE resource with a planet/mission Location is also searchable
    for rk, locs in resource_locs.items():
        if rk not in canonical_en:
            en_entry = name_map.get(rk)
            if en_entry and en_entry[1][0]:
                canonical_en[rk] = en_entry[1][0]
                item_flags[rk]["res"] = True

    # Ensure every relic in relic_tables is also present as an item so users can search relics directly
    for relic_en in relic_tables:
        rk = norm_key(relic_en)
        canonical_en.setdefault(rk, relic_en)

    # Deduplicate and sort each item's drops (highest effective chance first)
    def dedupe_drops(drop_list):
        # Dedupe identical (src_idx, stage, eff_pct, qty)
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

    # Build stable ordered item list
    all_keys = sorted(canonical_en.keys())
    item_idx_map = {k: i for i, k in enumerate(all_keys)}

    # Build relics table (indexed by relic_idx) and link rewards -> relics
    relics_out = []
    item_relic_refs = defaultdict(list)  # item_idx -> [[relic_idx, intact, exc, flaw, rad]]
    relic_item_to_relic_idx = {}

    for relic_en in sorted(relic_tables.keys()):
        rk = norm_key(relic_en)
        era_word = relic_en.split()[0]
        era_tier, era_code = RELIC_ERAS.get(era_word, ("", -1))
        drops_of_relic = dedupe_drops(item_drops.get(rk, []))
        active = 1 if len(drops_of_relic) > 0 else 0
        rewards_rows = []
        for rew_k, probs in relic_tables[relic_en].items():
            rew_idx = item_idx_map[rew_k]
            rewards_rows.append([rew_idx, probs[0], probs[1], probs[2], probs[3]])
        # Order rewards: Rare (2% intact) -> Uncommon (11%) -> Common (25.33%), or Common -> Rare?
        # Common -> Uncommon -> Rare matches in-game Codex relic display!
        rewards_rows.sort(key=lambda r: (-r[1], r[0]))
        ridx = len(relics_out)
        r_names = trim_names(localize_names(relic_en, name_map))
        relics_out.append([
            r_names,
            era_code,
            active,
            rewards_rows,
        ])
        relic_item_to_relic_idx[item_idx_map[rk]] = ridx
        for rew_idx, p0, p1, p2, p3 in rewards_rows:
            item_relic_refs[rew_idx].append([ridx, p0, p1, p2, p3])

    # Sort each item's relic refs: Active (unvaulted) relics first, then highest radiant chance, then intact chance
    for rew_idx, refs in item_relic_refs.items():
        refs.sort(key=lambda r: (-relics_out[r[0]][2], -r[4], -r[1], r[0]))

    # Build final items array
    wb = load_wiki_boosters()
    items_out = []
    for i, k in enumerate(all_keys):
        en_name = canonical_en[k]
        dict_kind = name_map[k][0] if k in name_map else ""
        flags = item_flags[k]
        kind_code = classify_item(en_name, dict_kind, flags["mod"], flags["res"], flags["relic_reward"])
        names = trim_names(localize_names(en_name, name_map))
        slug = sha256(k.encode("utf-8")).hexdigest()[:8]
        drops = dedupe_drops(item_drops.get(k, []))
        rrefs = item_relic_refs.get(i, [])
        locs = trim_names(resource_locs[k]) if k in resource_locs else None
        ridx = relic_item_to_relic_idx.get(i, -1)
        bmask = compute_booster_mask(en_name, kind_code, drops, rrefs, sources, wb)
        # Compact item tuple: [id, kind, names, drops, relic_refs, locs_or_null, self_relic_idx_or_neg1, booster_mask]
        row = [slug, kind_code, names, drops, rrefs]
        if locs is not None or ridx >= 0 or bmask:
            row.append(locs)
        if ridx >= 0 or bmask:
            row.append(ridx)
        if bmask:
            row.append(bmask)
        items_out.append(row)

    payload = {
        "langs": list(LANGS),
        "eras": ["VoidT1", "VoidT2", "VoidT3", "VoidT4", "VoidT5", "VoidT6"],
        "sources": sources,
        "relics": relics_out,
        "items": items_out,
    }
    raw_json = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))
    OUT.write_text(raw_json + "\n", encoding="utf-8")

    # Summary statistics
    zh_hit = sum(1 for it in items_out if len(it[2]) > 1 and it[2][1])
    active_relics = sum(1 for r in relics_out if r[2] == 1)
    vaulted_relics = len(relics_out) - active_relics
    print(f"wrote {OUT.relative_to(ROOT)} ({len(raw_json.encode('utf-8')):,} bytes)")
    print(f"  items:   {len(items_out):,} (zh localized: {zh_hit:,}, {zh_hit*100/len(items_out):.1f}%)")
    print(f"  relics:  {len(relics_out):,} (active: {active_relics}, vaulted: {vaulted_relics})")
    print(f"  sources: {len(sources):,}")
    print(f"  planet/resource locations: {len(resource_locs):,}")


def main():
    ap = argparse.ArgumentParser(description="Build web/src/static/warframe-drops.json from DE drop tables.")
    ap.add_argument("--fetch", action="store_true", help="Fetch fresh DE droptables HTML before building.")
    args = ap.parse_args()
    if args.fetch:
        fetch()
    build()


if __name__ == "__main__":
    main()
