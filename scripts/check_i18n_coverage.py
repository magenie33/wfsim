#!/usr/bin/env python3
"""i18n coverage, placeholder parity, and DE entity table ratchet across all locales.

Enforces against `data/locales.json` and `data/i18n/zh/` (the reference full
overlay):
  1. Every non-English standalone locale (no `base`) translates 100% of `zh` UI
     keys with non-empty strings.
  2. Every `{placeholder}` token in an English UI key is preserved verbatim in
     every locale's translation.
  3. Brand casing stays `WFSim` across all locales.
  4. Every standalone overlay populates all required DE-backed entity tables
     (`weapons`, `mods`, `arcanes`, `auras`, `abilities`, `warframe_mods`,
     `warframe_arcanes`, `warframe_abilities`, `artifact_mods`,
     `artifact_arcanes`, `companion_mods`, `companions`, `companion_parts`,
     `damage_types`, `shards`, `enemies`, `catalogue`, `catalogue_descriptions`,
     `mod_descriptions`, `arcane_descriptions`, `warframe_mod_descriptions`,
     `warframe_arcane_descriptions`, `companion_mod_descriptions`,
     `warframe_ability_descriptions`, `warframe_passives`), plus
     `effect_phrases`, `riven_words`, and `riven_query_words`.
  5. `worker/world_names.json` carries official DE strings for every DE locale.
"""
from __future__ import annotations

import json
import pathlib
import re
import sys
import yaml

ROOT = pathlib.Path(__file__).resolve().parent.parent
PH_RE = re.compile(r"\{[a-zA-Z0-9_]+\}")
BAD_BRAND_RE = re.compile(r"\b(Wfsim|WFSIM|wfSim|WfSim)\b")
REQUIRED_ENTITY_TABLES = (
    "weapons",
    "mods",
    "arcanes",
    "auras",
    "abilities",
    "warframe_mods",
    "warframe_arcanes",
    "warframe_abilities",
    "artifact_mods",
    "artifact_arcanes",
    "companion_mods",
    "companions",
    "companion_parts",
    "damage_types",
    "shards",
    "enemies",
    "catalogue",
    "catalogue_descriptions",
    "mod_descriptions",
    "arcane_descriptions",
    "warframe_mod_descriptions",
    "warframe_arcane_descriptions",
    "companion_mod_descriptions",
    "warframe_ability_descriptions",
    "warframe_passives",
    "riven_words",
    "riven_query_words",
)
VALID_RIVEN_QUERY_KEYS = {"malus", "any_malus", "no_malus", "with_riven"}


def load_locale(code: str) -> dict:
    merged: dict = {}
    d = ROOT / "data" / "i18n" / code
    if not d.is_dir():
        return merged
    for f in sorted(d.glob("*.yaml")):
        raw = yaml.safe_load(f.read_text(encoding="utf-8")) or {}
        for k, v in raw.items():
            if isinstance(v, dict):
                dst = merged.setdefault(k, {})
                for kk, vv in v.items():
                    key_s = str(kk).lower() if isinstance(kk, bool) else str(kk)
                    if key_s in dst:
                        raise ValueError(f"i18n/{code}: duplicate {k} key {key_s!r} in {f.name}")
                    dst[key_s] = vv
            elif isinstance(v, list):
                merged.setdefault(k, []).extend(v)
            else:
                merged[k] = v
    return merged


def main() -> int:
    spec = json.loads((ROOT / "data" / "locales.json").read_text(encoding="utf-8"))["locales"]
    standalone = [x["code"] for x in spec if x["code"] != "en" and not x.get("base")]
    de_non_en = [x["code"] for x in spec if x.get("de_export") and x["code"] != "en"]

    zh = load_locale("zh")
    zh_ui: dict[str, str] = zh.get("ui") or {}
    errors: list[str] = []

    for code in standalone:
        loc = load_locale(code)
        ui = loc.get("ui") or {}
        missing_ui = sorted(set(zh_ui) - set(ui))
        if missing_ui:
            errors.append(f"{code}: missing {len(missing_ui)} UI keys vs zh (sample: {missing_ui[:5]})")

        bad_ph = []
        bad_brand = []
        empty_ui = []
        for k, v in ui.items():
            if not isinstance(v, str) or not v.strip():
                empty_ui.append(k)
                continue
            en_ph = sorted(set(PH_RE.findall(k)))
            tr_ph = sorted(set(PH_RE.findall(v)))
            if en_ph != tr_ph:
                bad_ph.append((k, en_ph, tr_ph))
            if BAD_BRAND_RE.search(v):
                bad_brand.append((k, v))
        if empty_ui:
            errors.append(f"{code}: {len(empty_ui)} empty UI values (sample: {empty_ui[:5]})")
        if bad_ph:
            errors.append(f"{code}: {len(bad_ph)} UI placeholder mismatches (sample: {bad_ph[:5]})")
        if bad_brand:
            errors.append(f"{code}: {len(bad_brand)} brand casing errors (sample: {bad_brand[:5]})")

        ep = loc.get("effect_phrases") or []
        if len(ep) < 50:
            errors.append(f"{code}: effect_phrases has only {len(ep)} rules (need >= 50)")
        for row in ep:
            if not isinstance(row, list) or len(row) not in (2, 3) or not all(isinstance(x, str) for x in row):
                errors.append(f"{code}: malformed effect_phrases entry {row!r}")
                break

        for tbl in REQUIRED_ENTITY_TABLES:
            val = loc.get(tbl)
            if not isinstance(val, dict) or not val:
                errors.append(f"{code}: empty or missing required table `{tbl}`")

        rqw = loc.get("riven_query_words") or {}
        if not VALID_RIVEN_QUERY_KEYS.issubset(set(rqw.keys())):
            errors.append(f"{code}: riven_query_words missing keys {sorted(VALID_RIVEN_QUERY_KEYS - set(rqw.keys()))}")

        if len(loc.get("damage_types") or {}) < 19:
            errors.append(f"{code}: damage_types has {len(loc.get('damage_types') or {})} entries (need 19)")
        if len(loc.get("weapons") or {}) < 2000:
            errors.append(f"{code}: weapons has {len(loc.get('weapons') or {})} entries (need >= 2000 incl. forms)")

        print(
            f"  {code}: ui={len(ui)}/{len(zh_ui)} ep={len(ep)} "
            f"weapons={len(loc.get('weapons') or {})} riven_words={len(loc.get('riven_words') or {})}"
        )

    # Check worker/world_names.json covers all DE export locales.
    wn = json.loads((ROOT / "worker" / "world_names.json").read_text(encoding="utf-8"))
    for bucket in ("tiers", "missions", "factions", "planets"):
        rows = wn.get(bucket) or {}
        for lang in de_non_en:
            hits = sum(1 for v in rows.values() if isinstance(v, dict) and v.get(lang))
            if hits == 0:
                errors.append(f"worker/world_names.json:{bucket} has no `{lang}` translations")

    if errors:
        print("\nFAIL i18n coverage checks:", file=sys.stderr)
        for e in errors:
            print("  -", e, file=sys.stderr)
        return 1

    print("\nall i18n coverage and placeholder checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
