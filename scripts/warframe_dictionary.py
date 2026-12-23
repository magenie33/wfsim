#!/usr/bin/env python3
"""Build the site's dictionary from Warframe's localized names.

Run with --fetch to refresh the source snapshot, or without it to rebuild from
vendor/. The site build serves the committed index and needs no upstream access.
"""

import argparse
import json
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256

import de_export


ROOT = de_export.ROOT
CLIENT = ROOT / "vendor" / "export-plus"
CLIENT_DICT = ROOT / "vendor" / "client-dict"
OUT = ROOT / "web" / "src" / "static" / "warframe-dictionary.json"
SOURCE = "https://browse.wf/warframe-public-export-plus/"
LANGUAGES = {
    "en": "English", "zh": "简体中文", "cn": "简体中文（国服）", "tc": "繁體中文",
    "de": "Deutsch", "es": "Español", "fr": "Français", "it": "Italiano",
    "ja": "日本語", "ko": "한국어", "pl": "Polski", "pt": "Português",
    "ru": "Русский", "th": "ไทย", "tr": "Türkçe", "uk": "Українська",
}
PUBLIC_LANGUAGES = tuple(lang for lang in LANGUAGES if lang != "cn")
CN_LANG_IDX = list(LANGUAGES).index("cn")
CN_ENTITIES = CLIENT_DICT / "cn-entity-translations.json"
EXPORTS = {
    "Abilities": "Ability", "Achievements": "Challenge", "Animals": "Wildlife",
    "Arcanes": "Arcane", "Avionics": "Mod", "Bounties": "Mission",
    "Bundles": "Item", "Challenges": "Challenge", "Codex": "Codex",
    "Customs": "Cosmetic", "Drones": "Item", "Enemies": "Enemy",
    "Factions": "Faction", "Flavour": "Cosmetic", "FocusUpgrades": "Ability",
    "Gear": "Item", "Intrinsics": "Intrinsic", "Keys": "Item",
    "MissionTypes": "Mission", "RailjackWeapons": "Weapon", "Regions": "Location",
    "Resources": "Resource", "Sentinels": "Companion", "Syndicates": "Syndicate",
    "Systems": "Location", "Upgrades": "Mod", "Warframes": "Warframe",
    "Weapons": "Weapon",
}
PUBLIC_EXPORTS = (
    ("ExportWarframes", "ExportWarframes", "Warframe", "uniqueName", "name"),
    ("ExportWarframes", "ExportAbilities", "Ability", "abilityUniqueName", "abilityName"),
    ("ExportWeapons", "ExportWeapons", "Weapon", "uniqueName", "name"),
    ("ExportWeapons", "ExportRailjackWeapons", "Weapon", "uniqueName", "name"),
    ("ExportUpgrades", "ExportUpgrades", "Mod", "uniqueName", "name"),
    ("ExportUpgrades", "ExportAvionics", "Mod", "uniqueName", "name"),
    ("ExportUpgrades", "ExportFocusUpgrades", "Ability", "uniqueName", "name"),
    ("ExportRelicArcane", "ExportRelicArcane", "Arcane", "uniqueName", "name"),
    ("ExportSentinels", "ExportSentinels", "Companion", "uniqueName", "name"),
    ("ExportResources", "ExportResources", "Resource", "uniqueName", "name"),
    ("ExportCustoms", "ExportCustoms", "Cosmetic", "uniqueName", "name"),
    ("ExportFlavour", "ExportFlavour", "Cosmetic", "uniqueName", "name"),
    ("ExportGear", "ExportGear", "Item", "uniqueName", "name"),
    ("ExportKeys", "ExportKeys", "Item", "uniqueName", "name"),
    ("ExportDrones", "ExportDrones", "Item", "uniqueName", "name"),
    ("ExportRegions", "ExportRegions", "Location", "uniqueName", "name"),
    ("ExportSortieRewards", "ExportOther", "Item", "uniqueName", "name"),
)
TEKTOLYST_ARTIFACTS = (
    "/Lotus/Language/Weapons/MaduraiBowName",
    "/Lotus/Language/Weapons/VazarinStaffName",
    "/Lotus/Language/Weapons/ZenurikGrimoireName",
    "/Lotus/Language/Weapons/NaramonBladeName",
    "/Lotus/Language/Weapons/UnairuHammerName",
)


def download(url):
    return subprocess.check_output(["curl", "-LfsS", "--retry", "3", "--max-time", "90", url])


def fetch_client(file):
    (CLIENT / file).write_bytes(download(SOURCE + file))


def fetch_public(lang):
    wanted = {f"{stem}_{lang}.json" for stem, *_ in PUBLIC_EXPORTS}
    if lang == "en":
        wanted.add("ExportRecipes_en.json")
    index = de_export._unlzma(download(de_export.ORIGIN.format(lang=lang))).decode("utf-8")
    out = de_export.CACHE / lang
    out.mkdir(parents=True, exist_ok=True)
    for line in index.split():
        name = line.split("!")[0]
        if name not in wanted:
            continue
        stamp = out / (name + ".hash")
        if stamp.exists() and stamp.read_text() == line and (out / name).exists():
            continue
        (out / name).write_bytes(download(de_export.CONTENT.format(file=line)))
        stamp.write_text(line)


def fetch():
    CLIENT.mkdir(parents=True, exist_ok=True)
    files = [f"dict.{lang}.json" for lang in PUBLIC_LANGUAGES]
    files += [f"Export{name}.json" for name in (*EXPORTS, "Recipes")]
    with ThreadPoolExecutor(max_workers=6) as pool:
        list(pool.map(fetch_client, files))
        list(pool.map(fetch_public, PUBLIC_LANGUAGES))


def display(value):
    # Icon markup has no text in the client. A name with unresolved parameters
    # or an unresolved localization path cannot be displayed.
    if not isinstance(value, str) or value.startswith("/") or "|" in value:
        return ""
    return " ".join(re.sub(r"<[^<>]+>", "", value).split())


def entries(source, export):
    if export == "Enemies":
        return source["avatars"].items()
    if export == "Codex":
        return (entry for group in source.values() for entry in group.items())
    if export == "Systems":
        return enumerate(source)
    return source.items()


def load_cn_entities():
    if not CN_ENTITIES.exists():
        raise FileNotFoundError(f"missing first-party CN entity translations: {CN_ENTITIES}")
    data = de_export._load(CN_ENTITIES)
    by_path = {}
    for row in data.get("entities", []):
        path = row.get("path")
        name = row.get("name_zh_cn", "")
        if not path or not name:
            continue
        by_path[path] = name
        if path.startswith("/Lotus/StoreItems/"):
            by_path.setdefault("/Lotus/" + path[len("/Lotus/StoreItems/"):], name)
    return by_path


def relic_cn_resolver(en_dict, cn_dict):
    template = cn_dict.get("/Lotus/Language/Relics/VoidProjectionName", "")
    eras = {
        en_dict[k]: cn_dict[k]
        for k in cn_dict
        if k.startswith("/Lotus/Language/Relics/Era_") and k in en_dict
    }
    categories = {
        en_dict[k]: cn_dict[k]
        for k in cn_dict
        if k.startswith("/Lotus/Language/Relics/Category_") and k in en_dict
    }

    def resolve(en_name):
        parts = en_name.split()
        if template and len(parts) == 3 and parts[2] == "Relic" and parts[0] in eras:
            cat = categories.get(parts[1], parts[1])
            return template.replace("|ERA|", eras[parts[0]]).replace("|CATEGORY|", cat)
        return ""

    return resolve


def load_public_exports(cn_entities, resolve_relic_cn):
    langs = list(PUBLIC_LANGUAGES)
    by_id = {}
    records = []
    relic_ids = set()

    def with_cn(uid, values, en_name, is_relic=False):
        cn_name = display(cn_entities.get(uid, ""))
        if not cn_name and is_relic:
            cn_name = resolve_relic_cn(en_name)
        row = list(values)
        row.insert(CN_LANG_IDX, cn_name)
        return row

    for file_stem, section, default_kind, id_field, name_field in PUBLIC_EXPORTS:
        per_lang = [
            de_export._load(de_export.CACHE / lang / f"{file_stem}_{lang}.json").get(section, [])
            for lang in langs
        ]
        maps = []
        abilities_maps = []
        for idx, items in enumerate(per_lang):
            m = {}
            ab_m = {}
            for r in items:
                uid = r.get(id_field)
                if not uid:
                    continue
                m[uid] = r.get(name_field, "")
                if idx == 0:
                    if section == "ExportRelicArcane" and "relicRewards" in r:
                        kind = "Relic"
                        relic_ids.add(uid)
                    elif section == "ExportKeys" and "KeyChain" in uid:
                        kind = "Quest"
                    else:
                        kind = default_kind
                    records.append((kind, uid))
                if section == "ExportWarframes":
                    for ab in r.get("abilities", []):
                        ab_uid = ab.get("abilityUniqueName")
                        if ab_uid:
                            ab_m[ab_uid] = ab.get("abilityName", "")
                            if idx == 0:
                                records.append(("Ability", ab_uid))
            maps.append(m)
            if section == "ExportWarframes":
                abilities_maps.append(ab_m)
        for uid in maps[0]:
            by_id[uid] = with_cn(uid, [m.get(uid, "") for m in maps], maps[0][uid], uid in relic_ids)
        if abilities_maps:
            for ab_uid in abilities_maps[0]:
                by_id[ab_uid] = with_cn(ab_uid, [m.get(ab_uid, "") for m in abilities_maps], abilities_maps[0][ab_uid])
    recipes_en = de_export._load(de_export.CACHE / "en" / "ExportRecipes_en.json").get("ExportRecipes", [])
    recipe_results = [r["resultType"] for r in recipes_en if r.get("resultType")]
    return by_id, records, relic_ids, recipe_results


def load_client_dicts():
    dicts = []
    for lang in LANGUAGES:
        if lang == "cn":
            cn_path = CLIENT_DICT / "dict.cn.json"
            if not cn_path.exists():
                raise FileNotFoundError(f"missing first-party CN client dictionary: {cn_path}")
            dicts.append(dict(de_export._load(cn_path)))
            continue
        words = dict(de_export._load(CLIENT / f"dict.{lang}.json"))
        override_path = CLIENT_DICT / f"dict.{lang}.json"
        if override_path.exists():
            words.update(de_export._load(override_path))
        dicts.append(words)
    return dicts


def prefer_names(live, raw):
    en_live = display(live[0]) if live else ""
    out = []
    for idx, (a, b) in enumerate(zip(live, raw)):
        da, db = display(a), display(b)
        if idx > 0 and da == en_live and db and db != en_live:
            out.append(b)
        else:
            out.append(a if da else b)
    return out


def build():
    dictionaries = load_client_dicts()
    cn_entities = load_cn_entities()
    resolve_relic_cn = relic_cn_resolver(dictionaries[0], dictionaries[CN_LANG_IDX])
    public_by_id, public_records, relic_ids, public_recipe_results = load_public_exports(
        cn_entities, resolve_relic_cn
    )
    rows = {}
    item_names = {}
    seen_ids = set()
    key_overrides = {}
    for export in EXPORTS:
        source = de_export._load(CLIENT / f"Export{export}.json")
        for item_id, record in entries(source, export):
            key = record.get("name")
            if isinstance(item_id, str) and item_id in public_by_id and isinstance(key, str) and "|" not in dictionaries[0].get(key, ""):
                key_overrides[key] = public_by_id[item_id]
            if export == "Warframes":
                for ab in record.get("abilities", []):
                    ab_key, ab_uid = ab.get("name"), ab.get("uniqueName", "")
                    if ab_uid in public_by_id and isinstance(ab_key, str) and "|" not in dictionaries[0].get(ab_key, ""):
                        key_overrides[ab_key] = public_by_id[ab_uid]

    def add(kind, key, names):
        names = tuple(map(display, names))
        if names[0] and any(names[1:]):
            row = (kind, *names)
            rows[row] = min(key, rows.get(row, key))
        return names

    def names_for(key):
        raw = [words.get(key, "") for words in dictionaries]
        live = key_overrides.get(key)
        return prefer_names(live, raw) if live else raw

    def identity_key(key, uid):
        if isinstance(key, str) and key and "|" not in dictionaries[0].get(key, "|"):
            return key
        return uid or key

    def merged_names(uid, key):
        fallback = names_for(key) if key else [""] * len(LANGUAGES)
        live = public_by_id.get(uid)
        if not live:
            return fallback
        seen_ids.add(uid)
        return prefer_names(live, fallback)

    for export, kind in EXPORTS.items():
        source = de_export._load(CLIENT / f"Export{export}.json")
        for item_id, record in entries(source, export):
            key = record.get("name")
            uid = item_id if isinstance(item_id, str) else ""
            if uid in relic_ids:
                continue
            entry_kind = "Quest" if export == "Keys" and "chainStages" in record else kind
            names = add(entry_kind, identity_key(key, uid), merged_names(uid, key))
            if uid.startswith("/Lotus/") and names[0]:
                item_names[uid] = names
            if export == "Warframes":
                for ab in record.get("abilities", []):
                    ab_key = ab.get("name")
                    ab_uid = ab.get("uniqueName", "")
                    add("Ability", identity_key(ab_key, ab_uid), merged_names(ab_uid, ab_key))
            if export in ("Intrinsics", "Syndicates"):
                for r in record.get("ranks", record.get("titles", [])):
                    r_key = r.get("name")
                    add(kind, r_key, names_for(r_key))

    for kind, uid in public_records:
        if uid in seen_ids:
            continue
        seen_ids.add(uid)
        names = add(kind, uid, public_by_id[uid])
        if uid.startswith("/Lotus/") and names[0]:
            item_names[uid] = names

    for key in TEKTOLYST_ARTIFACTS:
        add("Weapon", key, names_for(key))

    recipes = de_export._load(CLIENT / "ExportRecipes.json")
    blueprint_templates = names_for("/Lotus/Language/Items/BlueprintAndItem")
    result_ids = {r.get("resultType") for r in recipes.values() if r.get("resultType")}
    result_ids.update(public_recipe_results)
    for result_id in sorted(result_ids):
        names = item_names.get(result_id)
        if names:
            add("Blueprint", result_id, (template.replace("|ITEM|", name) if name and "|ITEM|" in template else ""
                              for template, name in zip(blueprint_templates, names)))

    if len(rows) < 10_000:
        raise ValueError("dictionary source lost its name records")
    # Links identify a source record and remain valid if its display name changes.
    results = []
    for row, key in sorted(rows.items(), key=lambda entry: (entry[0][1].casefold(), entry[0])):
        identity = sha256(f"{row[0]}\0{key}".encode("utf-8")).hexdigest()[:16]
        results.append((identity, *row))
    if len({row[0] for row in results}) != len(results):
        raise ValueError("duplicate dictionary entry id")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true", help="refresh the Warframe export snapshot")
    if parser.parse_args().fetch:
        fetch()
    rows = build()
    with OUT.open("w", encoding="utf-8", newline="\n") as out:
        def encode(value):
            return json.dumps(value, ensure_ascii=False, separators=(",", ":"))
        out.write('{"languages":' + encode(list(LANGUAGES.items())) + ',"rows":[\n')
        out.write(",\n".join(map(encode, rows)))
        out.write("\n]}\n")
    print(f"{len(rows)} terms in {len(LANGUAGES)} languages")


if __name__ == "__main__":
    main()
