"""Sync China server names or check the checked-in differences offline.

sync --dict accepts a JSON object mapping uniqueName or English name to
Chinese, or an array of {uniqueName, name} or {en, cn} records.
"""

import argparse
import json
import re
import subprocess
from collections import defaultdict
from pathlib import Path

import yaml

DATA = Path(__file__).resolve().parents[1] / "data"
CN = DATA / "i18n/cn"
SECTIONS = (
    "warframes", "weapons", "mods", "arcanes", "warframe_mods", "warframe_arcanes",
    "warframe_abilities", "abilities", "auras", "companions", "companion_mods", "enemies",
)
LOADER = getattr(yaml, "CSafeLoader", yaml.SafeLoader)
LANG = "riven-mirror/dev/src/i18n/lang/"


class OverlayLoader(LOADER):
    def construct_mapping(self, node, deep=False):
        result = super().construct_mapping(node, deep)
        if len(result) != len(node.value):
            raise ValueError(f"duplicate key near {node.start_mark}")
        return result


def catalog():
    items = {section: {} for section in SECTIONS}
    for section, table in items.items():
        pattern = "**/*.yaml" if section in ("weapons", "mods", "arcanes") else "*.yaml"
        for path in sorted((DATA / section).glob(pattern)):
            row = yaml.load(path.read_text(encoding="utf8"), Loader=LOADER)
            if row["id"] == "prototype" or row.get("prototype_scope"):
                continue
            table[row["id"]] = row
    return items


def inherited():
    tables = defaultdict(dict)
    for path in sorted((CN.parent / "zh").glob("*.yaml")):
        for section, rows in yaml.load(path.read_text(encoding="utf8"), Loader=LOADER).items():
            if isinstance(rows, dict):
                tables[section].update(rows)
    return tables


def normalize(name):
    return re.sub("[^a-z0-9]", "", name.lower())


def usable(value):
    return (isinstance(value, str) and value == value.strip()
            and re.search("[一-鿿]", value) and not re.search("保留|暂无|占位|待翻译|未知|�", value))


def fetch(path):
    url = "https://raw.githubusercontent.com/pa001024/" + path + ".json"
    return json.loads(subprocess.check_output(["curl", "-fsSL", "--retry", "2", "--max-time", "45", url]))


def public_names():
    wegame = fetch(LANG + "zh-Hans-wegame")
    cy = fetch("riven-mirror-data/master/dist/zh-CY")
    english = fetch(LANG + "en")["messages"]
    chinese = fetch(LANG + "zh-Hans")["messages"]
    names = {}
    for key, value in (cy | wegame["messages"]).items():
        if usable(value):
            token = normalize(english.get(key, key))
            if token in names and names[token][0] != value:
                raise ValueError(f"conflicting dictionary entries for {key}")
            names[token] = (value, chinese.get(key))
    kit = wegame["kitgun"]
    ui = {"Kitgun": kit["title"], "Kitguns": kit["title"], "Chamber": kit["chamber"],
          "Grip": kit["grip"], "Loader": kit["loader"]}
    return names, ui


def clean(value):
    if not isinstance(value, str):
        return ""
    return " ".join(re.sub(r"<[^<>]+>", "", value).split())


def client_names(path):
    if not path:
        return {}, False
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    if isinstance(data, dict) and data.get("schema") == "warframe.cn-entity-translations":
        result = {}
        for row in data.get("entities", []):
            key = row.get("path")
            value = clean(row.get("name_zh_cn", ""))
            if key and usable(value):
                result[key] = value
        return result, True
    if isinstance(data, list):
        entries = ((r.get("uniqueName") or r["en"], r.get("cn") or r["name"]) for r in data)
    else:
        entries = data.items()
    result = {}
    for key, value in entries:
        value = clean(value)
        if not key or not usable(value) or result.get(key, value) != value:
            raise ValueError(f"invalid or conflicting local entry for {key!r}")
        result[key] = value
    return result, False


def form_names(weapons, zh, names):
    for key, row in weapons.items():
        form = zh.get(key, "")
        for base in (row.get("transforms_from"), row.get("transform_group"), row.get("inherits")):
            prefix = zh.get(base)
            if base == key or base not in names or names[base] == prefix:
                continue
            if not form and row["name"] == weapons[base]["name"]:
                names[key] = names[base]
                break
            if prefix and form.startswith(prefix):
                names[key] = names[base] + form[len(prefix):]
                break


def generate(items, zh, local, client_only=False):
    public, ui = ({}, {}) if client_only else public_names()
    categories = defaultdict(set)
    for section, table in items.items():
        for row in table.values():
            categories[normalize(row["name"])].add(section)

    output = {}
    for section, table in items.items():
        names = {}
        for key, row in table.items():
            token = normalize(row["name"])
            value, reference = public.get(token, (None, None))
            client = local.get(row.get("internal_name"))
            if not client_only:
                if len(categories[token]) == 1:
                    client = client or local.get(row["name"])
                elif not reference or reference != zh[section].get(key):
                    value = None
            if client or value:
                names[key] = client or value
        if section == "weapons":
            form_names(table, zh[section], names)
        diff = {k: v for k, v in sorted(names.items()) if v != zh[section].get(k)}
        if diff:
            output[section] = diff
    return {"locale": {"extends": "zh"}, "names": output,
            "ui": {"ui": {k: v for k, v in ui.items() if v != zh["ui"].get(k)}}}


def check(files, items, zh):
    if files["locale"] != {"extends": "zh"} or set(files["ui"]) != {"ui"}:
        raise ValueError("expected extends: zh in locale.yaml and ui in ui.yaml")
    if set(files["names"]) - items.keys() - {"damage_types"}:
        raise ValueError("unknown section in names.yaml")
    tables = files["names"] | files["ui"]
    for section, ids in (items | {"damage_types": zh["damage_types"], "ui": zh["ui"]}).items():
        rows = tables.get(section, {})
        for key, value in rows.items():
            if key not in ids or not usable(value) or value == zh[section].get(key):
                raise ValueError(f"unknown id, invalid text or redundant override: {section}.{key} = {value!r}")
        print(f"{section}: {len(rows)}/{len(ids)}")
    weapons = tables.get("weapons", {})
    expected = weapons.copy()
    form_names(items["weapons"], zh["weapons"], expected)
    for key, name in expected.items():
        if name != zh["weapons"].get(key) and weapons.get(key) != name:
            raise ValueError(f"expected weapons.{key} = {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check")
    commands.add_parser("sync").add_argument("--dict", type=Path)
    args = parser.parse_args()
    items, zh = catalog(), inherited()
    if args.command == "sync":
        local, client_only = client_names(args.dict)
        files = generate(items, zh, local, client_only=client_only)
        check(files, items, zh)
        CN.mkdir(exist_ok=True)
        for stem, data in files.items():
            text = yaml.safe_dump(data, allow_unicode=True, sort_keys=False)
            (CN / f"{stem}.yaml").write_text(text, encoding="utf8")
    else:
        files = {p.stem: yaml.load(p.read_text(encoding="utf8"), Loader=OverlayLoader)
                 for p in CN.glob("*.yaml")}
        if set(files) != {"locale", "names", "ui"}:
            raise ValueError("expected locale.yaml, names.yaml and ui.yaml")
        check(files, items, zh)


if __name__ == "__main__":
    main()
