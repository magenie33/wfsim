#!/usr/bin/env python3
"""Localized names and card text from DE's Public Export (`scripts/de_export.py`).

The source of every zh display name (data/README.md "i18n") is DE's Public
Export in that language (`Export*_zh.json`), joined by internal_name ==
uniqueName. A string it cannot supply is read off the client or left empty.

A locale is a DIRECTORY (`data/i18n/<locale>/`) whose files are merged:
`names.yaml` and `ui.yaml` are hand-written, `descriptions.yaml` is written
by this script and never by hand.

Usage:
  python scripts/de_i18n.py check [--locale zh]
      Two questions, and the second is the one that matters more.
      (1) Does what we have DISAGREE with DE's export? A non-base FORM is expected
          to — DE names the weapon, ours names the form — and is reported as
          a form, not as a mismatch to re-approve every run.
      (2) COVERAGE: what can the UI name that has NO chinese name at all,
          across EVERY family — including enemies and Incarnon evolutions,
          which the export cannot supply and which the old check was therefore
          blind to. It is where a gap is most likely and was least visible.
  python scripts/de_i18n.py fill --section mods --section arcanes [--locale zh]
      ADD the ids the export can name that have no line yet. Existing lines are
      never touched — not the names, not the comments explaining them — so
      a deliberate divergence survives (`cernos_prime_uncharged` is
      西诺斯 Prime (速射) here and plain 西诺斯 Prime in DE's export).
      Disagreements are `check`'s business, and a human's.
  python scripts/de_i18n.py descriptions [--locale zh]
      Rewrite data/i18n/<locale>/descriptions.yaml from DE's per-rank
      localized card text (`levelStats`) for every mod and arcane.

      This is DE's OWN sentence, not a translation we assemble: a card is
      not a bag of terms, and "+30% Fire Rate (x2 for Bows)" is
      "+30% 射速（弓类武器效果加倍）" in their client. Phrase substitution
      gets the terms and leaves the idiom in English.

The export is read from vendor/public-export/ — `python scripts/de_export.py fetch`.
"""

import argparse
import difflib
import json
import re
import sys
from pathlib import Path

import yaml

import de_export

ROOT = Path(__file__).resolve().parent.parent
SECTIONS = {
    "weapons": "data/weapons/**/*.yaml",
    "mods": "data/mods/**/*.yaml",
    "arcanes": "data/arcanes/**/*.yaml",
    "auras": "data/auras/*.yaml",
    "warframe_mods": "data/warframe_mods/*.yaml",
    "warframe_arcanes": "data/warframe_arcanes/*.yaml",
    "artifact_mods": "data/artifact_mods/*.yaml",
    "companion_mods": ("data/companion_mods/*.yaml", "data/mods/beast_claws/*.yaml"),
}


def section_files(pattern):
    pats = (pattern,) if isinstance(pattern, str) else pattern
    for p in pats:
        yield from ROOT.glob(p)


def load_export(locale: str) -> dict:
    """uniqueName -> {locale: entry}: DE's export in that language, in the shape
    every reader below takes."""
    return {u: {locale: e} for u, e in de_export.items(locale).items()}


def our_ids(pattern) -> dict[str, str]:
    """id -> internal_name for every yaml matching the pattern."""
    out = {}
    for f in section_files(pattern):
        idv = iname = None
        for line in open(f, encoding="utf-8"):
            if m := re.match(r"^id: (\S+)", line):
                idv = m.group(1)
            if m := re.match(r"^internal_name: (\S+)", line):
                iname = m.group(1)
        if idv and iname:
            out[idv] = iname
    return out


def export_names(export: dict, locale: str, section: str) -> tuple[dict, list]:
    hits, missing = {}, []
    for idv, iname in sorted(our_ids(SECTIONS[section]).items()):
        name = export.get(iname, {}).get(locale, {}).get("name")
        if name:
            hits[idv] = name
        else:
            missing.append(idv)
    return hits, missing


# DE's client markup, present in BOTH the English and the localized strings:
# damage-type colour spans (`<DT_POISON_COLOR>`) and a `<LOWER_IS_BETTER>`
# flag. Stripped — the cards are plain text today. (If the UI ever colours
# damage types, this is the hook to keep instead of dropping.)
MARKUP = re.compile(r"<[^>]+>")


def clean_line(s: str) -> str:
    # DE writes a line break as CRLF, and in older strings as a literal "\n".
    return MARKUP.sub("", s.replace("\\n", "\n").replace("\r\n", "\n")).strip()


def card_text(stats: list) -> str:
    """One card, from DE's stat list for one rank.

    The list is NOT one line per entry. When a rank UNLOCKS extra bonuses,
    DE's first entry is the whole card — unlock lines included — and the
    remaining entries repeat those same lines on their own. Joining verbatim
    printed them twice on the top-rank card of Primary/Secondary Deadhead,
    Primary/Secondary Dexterity, Primary/Secondary Merciless, and on EVERY
    rank of Secondary Fortifier. So a line a LATER entry repeats is dropped.
    Within one entry every line is kept: Galvanized Scope's own card says
    "On Weak Point Hit:" twice, and dropping the second leaves its stacks
    with no trigger at all.
    """
    seen, out = set(), []
    for s in stats:
        lines = [x.strip() for x in clean_line(s).split("\n") if x.strip()]
        out += [x for x in lines if x not in seen]
        seen.update(lines)
    return "\n".join(out)


def _already_said(prefix: str, rank: str) -> bool:
    """True if the rank line already carries what `prefix` says.

    DE writes an augment's whole sentence in BOTH fields, `|val|` standing in
    for the rank's number, so prepending would print it twice. Compared with
    digits, the placeholder and whitespace removed, which is what makes those
    two spellings of one sentence compare equal.
    """
    norm = lambda s: re.sub(r"[\s\d.%|]|val", "", s)
    return norm(prefix) and norm(prefix) in norm(rank)


# DE'S OWN TYPOS, corrected after the join: (text, replacement, which occurrence).
# Galvanized Scope heads its KILL stacks "On Weak Point Hit" in every language;
# its pistol twin Galvanized Crosshairs, same mechanic, reads "Kill", and so
# does the wiki ("Headshot kills will grant"). The twin's own words replace it.
ERRATA = {
    ("galvanized_scope", "zh"): ("命中弱点时：", "弱点击杀时：", 2),
}


def _errata(idv: str, locale: str, text: str) -> str:
    fix = ERRATA.get((idv, locale))
    if not fix:
        return text
    old, new, nth = fix
    at = -1
    for _ in range(nth):
        at = text.find(old, at + 1)
        if at < 0:
            return text
    return text[:at] + new + text[at + len(old):]


def export_descriptions(export: dict, locale: str, section: str) -> tuple[dict, list]:
    """id -> one card text per rank (rank 0 first), from DE's own card text.

    TWO fields, and a card is both of them. `levelStats` carries the per-rank
    numbers; `description` carries the RULE the card opens with — "仅适用于半
    自动扳机。射速无法修改。", "当瞄准时，", "击中后：". Reading only the
    first dropped that opening line from 35 mods and arcanes, so the Cannonades
    printed their damage and punch through and said nothing about the trigger
    they need or the fire rate they lock (found 2026-08-03).

    Which field a rule lands in is DE's choice and not predictable: Primary
    Acuity's "多重射击无法变动。" is inside `levelStats`, the Cannonades' is in
    `description`. So both are read and joined, and neither is assumed.
    """
    hits, missing = {}, []
    for idv, iname in sorted(our_ids(SECTIONS[section]).items()):
        loc = export.get(iname, {}).get(locale, {})
        ranks = loc.get("levelStats")
        if not ranks:
            missing.append(idv)
            continue
        prefix = card_text(loc.get("description") or [])
        cards = []
        for r in ranks:
            body = card_text(r.get("stats", []))
            card = f"{prefix}\n{body}" if prefix and not _already_said(prefix, body) else body
            cards.append(_errata(idv, locale, card))
        # Drop cards whose DE export carries a broken "-0%" placeholder (e.g.
        # brain_storm / skull_shots in pt/es/ru) so the UI falls back to English.
        if any("-0%" in c or "-0 %" in c for c in cards):
            missing.append(idv)
            continue
        hits[idv] = cards
    return hits, missing


SLOT = re.compile(r"\|([A-Z_0-9]+)\|")


def frame_passives(en: dict, export: dict, locale: str) -> tuple[dict, list]:
    """frame id -> DE's passive in `locale`, its `|SLOT|`s filled from OUR English.

    DE's `passiveDescription` is a template in every language. A slot takes the
    number our passive states in the same place of DE's English template, and a
    frame is filled only when that English, so filled, IS our passive: every
    number lines up with the characters either side of it, and the prose differs
    by no more than a word (Bleed / Slash Status). Anything else stays English.
    """
    norm = lambda s: " ".join(s.split())
    out, left = {}, []
    for f in sorted(ROOT.glob("data/warframes/*.yaml")):
        text = f.read_text(encoding="utf-8")
        idv = re.search(r"^id: (\S+)", text, re.M).group(1)
        iname = re.search(r"^internal_name: (\S+)", text, re.M)
        ours = re.search(r"^passive: (\".*\")$", text, re.M)
        uniq = iname.group(1) if iname else ""
        en_t = en.get(uniq, {}).get("passiveDescription")
        loc_t = export.get(uniq, {}).get(locale, {}).get("passiveDescription")
        if not (ours and en_t and loc_t):
            left.append(idv)
            continue
        ours, en_t = norm(json.loads(ours.group(1))), norm(clean_line(en_t))
        tokens = list(re.finditer(r"\|([A-Z_0-9]+)\||\d+(?:\.\d+)?", en_t))
        nums = list(re.finditer(r"\d+(?:\.\d+)?", ours))
        vals, ok = {}, len(tokens) == len(nums)
        for t, n in zip(tokens, nums) if ok else []:
            v = n.group(0)
            if t.group(1):
                ok &= vals.setdefault(t.group(1), v) == v
            else:
                ok &= t.group(0) == v
            ok &= en_t[t.start() - 1:t.start()].lower() == ours[n.start() - 1:n.start()].lower()
            ok &= en_t[t.end():t.end() + 1].lower() == ours[n.end():n.end() + 1].lower()
        filled = SLOT.sub(lambda m: vals.get(m.group(1), m.group(0)), en_t)
        ok = ok and difflib.SequenceMatcher(None, filled.lower(), ours.lower()).ratio() >= 0.9
        loc = SLOT.sub(lambda m: vals.get(m.group(1), m.group(0)), clean_line(loc_t))
        if ok and not SLOT.search(loc):
            out[idv] = loc
        else:
            left.append(idv)
    return out, left


def write_descriptions(path: Path, locale: str, tables: dict[str, dict]) -> None:
    # A separate overlay owns its keys; available DE text replaces generated
    # text, while unavailable sources retain the last transcription (reported
    # by the caller). Never write a second copy of a manually maintained card.
    previous = yaml.safe_load(path.read_text(encoding="utf-8")) if path.exists() else {}
    elsewhere = {}
    for other in path.parent.glob("*.yaml"):
        if other == path:
            continue
        for table, rows in (yaml.safe_load(other.read_text(encoding="utf-8")) or {}).items():
            if isinstance(rows, dict):
                elsewhere.setdefault(table, set()).update(rows)
    tables = {table: dict(sorted((i, ranks) for i, ranks in {**previous.get(table, {}), **rows}.items()
                                if i not in elsewhere.get(table, set())))
              for table, rows in tables.items()}
    out = [
        f"# {locale} — mod and arcane card text, in DE's OWN words.",
        "#",
        "# GENERATED by scripts/de_i18n.py descriptions — DO NOT HAND-EDIT.",
        "# Source: DE's Public Export in this language, joined on",
        "# internal_name == uniqueName, one entry per rank (rank 0 first) with",
        "# DE's client markup (<DT_*_COLOR>, <LOWER_IS_BETTER>) stripped.",
        "#",
        "# TWO fields per card: `description` is the RULE it opens with (\"仅适用",
        "# 于半自动扳机。射速无法修改。\"), `levelStats` the rank's numbers. Which",
        "# one a rule lands in is DE's choice, not a pattern — so both are read.",
        "#",
        "# Whole sentences, already carrying that rank's numbers. This is what",
        "# supersedes phrase substitution for everything DE wrote: no table of",
        '# term replacements gets from "(x2 for Bows)" to "（弓类武器效果加倍）".',
        "",
    ]
    for table, rows in tables.items():
        out.append(f"{table}:")
        for idv, ranks in rows.items():
            out.append(f"  {idv}:")
            out += [f"    - {json.dumps(r, ensure_ascii=False)}" for r in ranks]
        out.append("")
    path.write_text("\n".join(out), encoding="utf-8", newline="\n")


def overlay_section(text: str, section: str) -> dict:
    m = re.search(rf"^{section}:(.*?)(?=^\S|\Z)", text, re.M | re.S)
    if not m:
        return {}
    out = {}
    for line in m.group(1).splitlines():
        if mm := re.match(r"^\s+(\S+): (.+?)(?:\s+#.*)?$", line):
            out[mm.group(1)] = mm.group(2).strip()
    return out


# EVERY family the UI can show a Chinese name for, and where a name comes from.
#
# `SECTIONS` is only the export-joinable part of this: enemies carry no
# `internal_name` (DE's export has no entity to join them to) and Incarnon
# evolutions are not items at all, so neither can ever be filled from the
# export. They were therefore invisible to `check`, which only ever asked
# "what could the export name that we haven't filled" — a question that cannot
# report a gap in the two families where a gap is most likely.
#
# That is not hypothetical: five Boar Prime evolution names were simply absent,
# nothing said so, and they got TRANSLATED from the English instead — four of
# the five wrong (docs/DATA_SOURCES.md). A name that cannot be read
# must be left empty and asked for; being told it is empty is the first half.
#
#   family -> (ids glob, overlay file, table, the export can name it)
FAMILIES = {
    "weapons": ("data/weapons/**/*.yaml", "names.yaml", "weapons", True),
    "mods": ("data/mods/**/*.yaml", "names.yaml", "mods", True),
    "arcanes": ("data/arcanes/**/*.yaml", "names.yaml", "arcanes", True),
    "enemies": ("data/enemies/**/*.yaml", "names.yaml", "enemies", False),
    "evolutions": ("data/evolutions/**/*.yaml", "evolutions.yaml", "evolutions", False),
}
HAND_SOURCE = (
    "read off the Chinese client — never translate "
    "(docs/DATA_SOURCES.md §Chinese text)"
)


def weapon_forms() -> set:
    """Ids that are a non-base FORM of a transform group.

    DE's export names the WEAPON, so every form of it comes back with the base
    weapon's name — `boar_prime_incarnon` is 野猪 Prime, not 野猪 Prime (灵化
    形态). Ours says which form it is, because the UI shows the two side by
    side and one name for both is not a name. That difference is the RULE for
    a form, not an exception to be listed, so `check` reports it as a form
    rather than as a mismatch a human has to re-approve every run.
    """
    out = set()
    for f in ROOT.glob("data/weapons/**/*.yaml"):
        idv = group = None
        for line in open(f, encoding="utf-8"):
            if m := re.match(r"^id: (\S+)", line):
                idv = m.group(1)
            if m := re.match(r"^transform_group: (\S+)", line):
                group = m.group(1)
        if idv and group and idv != group:
            out.add(idv)
    return out


def data_ids(pattern: str) -> set:
    """Every `id:` under a glob, whether or not it has an internal_name."""
    out = set()
    for f in ROOT.glob(pattern):
        for line in open(f, encoding="utf-8"):
            if m := re.match(r"^id: (\S+)", line):
                out.add(m.group(1))
                break
    return out


def coverage(locale_dir: Path) -> int:
    """Report every id the UI can show that has no localized name."""
    gaps = 0
    for family, (glob, fname, table, from_export) in FAMILIES.items():
        path = locale_dir / fname
        named = overlay_section(path.read_text(encoding="utf-8"), table) if path.exists() else {}
        missing = sorted(data_ids(glob) - set(named))
        if not missing:
            print(f"  {family}: {len(named)} named, complete")
            continue
        gaps += len(missing)
        how = f"run `fill --section {family}`" if from_export else HAND_SOURCE
        print(f"  {family}: {len(missing)} UNNAMED — {how}")
        for idv in missing[:12]:
            print(f"      {idv}")
        if len(missing) > 12:
            print(f"      … and {len(missing) - 12} more")
    return gaps


# Official DE client damage type names (transcribed from DE's ExportUpgrades
# and <DT_*_COLOR> localization strings).
DAMAGE_TYPES_BY_LOCALE = {
    "tc": {
        "impact": "衝擊", "puncture": "穿刺", "slash": "切割",
        "cold": "冰凍", "electricity": "電擊", "heat": "火焰", "toxin": "毒素",
        "blast": "爆炸", "corrosive": "腐蝕", "gas": "毒氣", "magnetic": "磁力",
        "radiation": "輻射", "viral": "病毒", "true": "真實", "void": "虛空",
        "tau": "Tau", "tau_impact": "Tau 衝擊", "tau_puncture": "Tau 穿刺", "tau_slash": "Tau 切割",
    },
    "ja": {
        "impact": "衝撃", "puncture": "貫通", "slash": "切断",
        "cold": "冷気", "electricity": "電気", "heat": "火炎", "toxin": "毒",
        "blast": "爆発", "corrosive": "腐食", "gas": "ガス", "magnetic": "磁気",
        "radiation": "放射線", "viral": "感染", "true": "トゥルー", "void": "Void",
        "tau": "Tau", "tau_impact": "Tau 衝撃", "tau_puncture": "Tau 貫通", "tau_slash": "Tau 切断",
    },
    "ko": {
        "impact": "충격", "puncture": "관통", "slash": "베기",
        "cold": "냉기", "electricity": "전기", "heat": "화염", "toxin": "독성",
        "blast": "폭발", "corrosive": "부식", "gas": "가스", "magnetic": "자성",
        "radiation": "방사능", "viral": "바이러스", "true": "트루", "void": "보이드",
        "tau": "타우", "tau_impact": "타우 충격", "tau_puncture": "타우 관통", "tau_slash": "타우 베기",
    },
    "ru": {
        "impact": "Удар", "puncture": "Пронзание", "slash": "Разрез",
        "cold": "Холод", "electricity": "Электричество", "heat": "Огонь", "toxin": "Токсин",
        "blast": "Взрыв", "corrosive": "Коррозия", "gas": "Газ", "magnetic": "Магнит",
        "radiation": "Радиация", "viral": "Вирус", "true": "Истинный", "void": "Бездна",
        "tau": "Тау", "tau_impact": "Тау Удар", "tau_puncture": "Тау Пронзание", "tau_slash": "Тау Разрез",
    },
    "es": {
        "impact": "Impacto", "puncture": "Perforación", "slash": "Cortante",
        "cold": "Frío", "electricity": "Electricidad", "heat": "Calor", "toxin": "Toxina",
        "blast": "Explosión", "corrosive": "Corrosivo", "gas": "Gas", "magnetic": "Magnético",
        "radiation": "Radiación", "viral": "Viral", "true": "Verdadero", "void": "Vacío",
        "tau": "Tau", "tau_impact": "Tau Impacto", "tau_puncture": "Tau Perforación", "tau_slash": "Tau Cortante",
    },
    "pt": {
        "impact": "Colisivo", "puncture": "Perfurante", "slash": "Cortante",
        "cold": "Glacial", "electricity": "Elétrico", "heat": "Ígneo", "toxin": "Tóxico",
        "blast": "Explosivo", "corrosive": "Corrosivo", "gas": "Gasoso", "magnetic": "Magnético",
        "radiation": "Radioativo", "viral": "Viral", "true": "Verdadeiro", "void": "Void",
        "tau": "Tau", "tau_impact": "Tau Colisivo", "tau_puncture": "Tau Perfurante", "tau_slash": "Tau Cortante",
    },
}

# Official DE "Incarnon Form" label (/Lotus/Language/Mods/ZarimanRifleAltFireUnlockEvo).
INCARNON_FORM_BY_LOCALE = {
    "tc": "應感形態",
    "ja": "インカーノン・フォーム",
    "ko": "인카논 폼",
    "ru": "Форма Инкарнон",
    "es": "Forma Incarnon",
    "pt": "Aspecto Encarnado",
}

# Archon Shard socket effect lines in each locale's official DE stat wording.
SHARD_EFFECTS_BY_LOCALE = {
    "tc": {
        "amber_archon_shard/energy_on_spawn": "初始能量",
        "amber_archon_shard/health_orbs": "生命球效果",
        "amber_archon_shard/energy_orbs": "能量球效果",
        "amber_archon_shard/casting_speed": "施放速度",
        "amber_archon_shard/parkour_velocity": "跑酷速度",
        "azure_archon_shard/max_health": "生命值",
        "azure_archon_shard/shield_capacity": "護盾容量",
        "azure_archon_shard/energy_max": "能量上限",
        "azure_archon_shard/armor": "護甲",
        "azure_archon_shard/health_regen": "每秒生命恢復",
        "crimson_archon_shard/melee_crit_damage": "近戰暴擊傷害",
        "crimson_archon_shard/primary_status_chance": "主要武器觸發機率",
        "crimson_archon_shard/secondary_crit_chance": "次要武器暴擊機率",
        "crimson_archon_shard/ability_strength": "技能強度",
        "crimson_archon_shard/ability_duration": "技能持續時間",
        "emerald_archon_shard/toxin_status_damage": "毒素狀態效果傷害",
        "emerald_archon_shard/toxin_health_steal": "毒素狀態每跳回復生命",
        "emerald_archon_shard/corrosion_ability_damage": "對受腐蝕影響敵人的技能傷害",
        "emerald_archon_shard/corrosion_stack_cap": "腐蝕狀態最大層數上限",
        "topaz_archon_shard/blast_kill_health": "爆炸擊殺獲得最大生命",
        "topaz_archon_shard/blast_kill_shield": "爆炸擊殺回復護盾",
        "topaz_archon_shard/heat_kill_crit": "火焰異常擊殺獲得次要武器暴擊機率",
        "topaz_archon_shard/radiation_ability_damage": "對受輻射影響敵人的技能傷害",
        "violet_archon_shard/electricity_ability_damage": "對受電擊影響敵人的技能傷害",
        "violet_archon_shard/primary_electricity_damage": "主要武器電擊傷害",
        "violet_archon_shard/melee_crit_damage": "近戰暴擊傷害",
        "violet_archon_shard/orb_conversion": "生命球與能量球互相轉換",
    },
    "ja": {
        "amber_archon_shard/energy_on_spawn": "ミッション開始時エネルギー",
        "amber_archon_shard/health_orbs": "ヘルスオーブ効果",
        "amber_archon_shard/energy_orbs": "エネルギーオーブ効果",
        "amber_archon_shard/casting_speed": "アビリティ発動速度",
        "amber_archon_shard/parkour_velocity": "パルクール速度",
        "azure_archon_shard/max_health": "最大ヘルス",
        "azure_archon_shard/shield_capacity": "シールド容量",
        "azure_archon_shard/energy_max": "最大エネルギー",
        "azure_archon_shard/armor": "装甲値",
        "azure_archon_shard/health_regen": "毎秒ヘルス回復",
        "crimson_archon_shard/melee_crit_damage": "近接クリティカルダメージ",
        "crimson_archon_shard/primary_status_chance": "プライマリ状態異常確率",
        "crimson_archon_shard/secondary_crit_chance": "セカンダリクリティカル率",
        "crimson_archon_shard/ability_strength": "アビリティ威力",
        "crimson_archon_shard/ability_duration": "アビリティ効果時間",
        "emerald_archon_shard/toxin_status_damage": "毒状態異常ダメージ",
        "emerald_archon_shard/toxin_health_steal": "毒状態異常ごとのヘルス回復",
        "emerald_archon_shard/corrosion_ability_damage": "腐食状態の敵へのアビリティダメージ",
        "emerald_archon_shard/corrosion_stack_cap": "腐食状態異常の最大スタック上限",
        "topaz_archon_shard/blast_kill_health": "爆発キルごとの最大ヘルス",
        "topaz_archon_shard/blast_kill_shield": "爆発キルごとのシールド回復",
        "topaz_archon_shard/heat_kill_crit": "火炎状態異常キルごとのセカンダリクリティカル率",
        "topaz_archon_shard/radiation_ability_damage": "放射線状態の敵へのアビリティダメージ",
        "violet_archon_shard/electricity_ability_damage": "電気状態の敵へのアビリティダメージ",
        "violet_archon_shard/primary_electricity_damage": "プライマリ電気ダメージ",
        "violet_archon_shard/melee_crit_damage": "近接クリティカルダメージ",
        "violet_archon_shard/orb_conversion": "ヘルス・エネルギーオーブ相互変換",
    },
    "ko": {
        "amber_archon_shard/energy_on_spawn": "시작 시 최대 에너지 충전",
        "amber_archon_shard/health_orbs": "체력 오브 효과",
        "amber_archon_shard/energy_orbs": "에너지 오브 효과",
        "amber_archon_shard/casting_speed": "시전 속도",
        "amber_archon_shard/parkour_velocity": "파쿠르 속도",
        "azure_archon_shard/max_health": "최대 체력",
        "azure_archon_shard/shield_capacity": "실드량",
        "azure_archon_shard/energy_max": "최대 에너지",
        "azure_archon_shard/armor": "방어력",
        "azure_archon_shard/health_regen": "초당 체력 재생",
        "crimson_archon_shard/melee_crit_damage": "근접 치명타 피해",
        "crimson_archon_shard/primary_status_chance": "주무기 상태 이상 확률",
        "crimson_archon_shard/secondary_crit_chance": "보조 무기 치명타 확률",
        "crimson_archon_shard/ability_strength": "어빌리티 위력",
        "crimson_archon_shard/ability_duration": "어빌리티 지속 시간",
        "emerald_archon_shard/toxin_status_damage": "독성 상태 이상 피해",
        "emerald_archon_shard/toxin_health_steal": "독성 상태 이상 틱당 체력 회복",
        "emerald_archon_shard/corrosion_ability_damage": "부식 상태의 적에게 어빌리티 피해",
        "emerald_archon_shard/corrosion_stack_cap": "부식 상태 이상 최대 중첩 증가",
        "topaz_archon_shard/blast_kill_health": "폭발 처치당 최대 체력",
        "topaz_archon_shard/blast_kill_shield": "폭발 처치당 실드 재생",
        "topaz_archon_shard/heat_kill_crit": "화염 상태 이상 처치당 보조 무기 치명타 확률",
        "topaz_archon_shard/radiation_ability_damage": "방사능 상태의 적에게 어빌리티 피해",
        "violet_archon_shard/electricity_ability_damage": "전기 상태의 적에게 어빌리티 피해",
        "violet_archon_shard/primary_electricity_damage": "주무기 전기 피해",
        "violet_archon_shard/melee_crit_damage": "근접 치명타 피해",
        "violet_archon_shard/orb_conversion": "체력·에너지 오브 상호 전환",
    },
    "ru": {
        "amber_archon_shard/energy_on_spawn": "Начальный запас энергии",
        "amber_archon_shard/health_orbs": "Эффективность сфер здоровья",
        "amber_archon_shard/energy_orbs": "Эффективность сфер энергии",
        "amber_archon_shard/casting_speed": "Скорость применения способностей",
        "amber_archon_shard/parkour_velocity": "Скорость паркура",
        "azure_archon_shard/max_health": "Макс. здоровье",
        "azure_archon_shard/shield_capacity": "Объём щитов",
        "azure_archon_shard/energy_max": "Макс. энергия",
        "azure_archon_shard/armor": "Броня",
        "azure_archon_shard/health_regen": "Восстановление здоровья в сек.",
        "crimson_archon_shard/melee_crit_damage": "Крит. урон ближнего боя",
        "crimson_archon_shard/primary_status_chance": "Шанс статуса основного оружия",
        "crimson_archon_shard/secondary_crit_chance": "Шанс крита вторичного оружия",
        "crimson_archon_shard/ability_strength": "Сила способностей",
        "crimson_archon_shard/ability_duration": "Длительность способностей",
        "emerald_archon_shard/toxin_status_damage": "Урон статуса Токсина",
        "emerald_archon_shard/toxin_health_steal": "Лечение за тик статуса Токсина",
        "emerald_archon_shard/corrosion_ability_damage": "Урон способностей по врагам с Коррозией",
        "emerald_archon_shard/corrosion_stack_cap": "Макс. зарядов статуса Коррозии",
        "topaz_archon_shard/blast_kill_health": "Макс. здоровье за убийство Взрывом",
        "topaz_archon_shard/blast_kill_shield": "Щиты за убийство Взрывом",
        "topaz_archon_shard/heat_kill_crit": "Шанс крита вторичного за убийство Огнём",
        "topaz_archon_shard/radiation_ability_damage": "Урон способностей по врагам с Радиацией",
        "violet_archon_shard/electricity_ability_damage": "Урон способностей по врагам с Электричеством",
        "violet_archon_shard/primary_electricity_damage": "Урон Электричеством основного оружия",
        "violet_archon_shard/melee_crit_damage": "Крит. урон ближнего боя",
        "violet_archon_shard/orb_conversion": "Взаимная конвертация сфер здоровья и энергии",
    },
    "es": {
        "amber_archon_shard/energy_on_spawn": "Energía máxima al aparecer",
        "amber_archon_shard/health_orbs": "Efectividad de orbes de salud",
        "amber_archon_shard/energy_orbs": "Efectividad de orbes de energía",
        "amber_archon_shard/casting_speed": "Velocidad de lanzamiento",
        "amber_archon_shard/parkour_velocity": "Velocidad de parkour",
        "azure_archon_shard/max_health": "Salud máxima",
        "azure_archon_shard/shield_capacity": "Capacidad de escudos",
        "azure_archon_shard/energy_max": "Energía máxima",
        "azure_archon_shard/armor": "Armadura",
        "azure_archon_shard/health_regen": "Salud regenerada por segundo",
        "crimson_archon_shard/melee_crit_damage": "Daño crítico cuerpo a cuerpo",
        "crimson_archon_shard/primary_status_chance": "Probabilidad de estado primaria",
        "crimson_archon_shard/secondary_crit_chance": "Probabilidad crítica secundaria",
        "crimson_archon_shard/ability_strength": "Fuerza de habilidad",
        "crimson_archon_shard/ability_duration": "Duración de habilidad",
        "emerald_archon_shard/toxin_status_damage": "Daño de efectos de estado de toxina",
        "emerald_archon_shard/toxin_health_steal": "Salud recuperada por cada efecto de toxina",
        "emerald_archon_shard/corrosion_ability_damage": "Daño de habilidad contra enemigos con corrosión",
        "emerald_archon_shard/corrosion_stack_cap": "Aumenta el máximo de acumulaciones de corrosión",
        "topaz_archon_shard/blast_kill_health": "Salud máxima por baja con explosión",
        "topaz_archon_shard/blast_kill_shield": "Escudo regenerado por baja con explosión",
        "topaz_archon_shard/heat_kill_crit": "Probabilidad crítica secundaria por baja con calor",
        "topaz_archon_shard/radiation_ability_damage": "Daño de habilidad contra enemigos con radiación",
        "violet_archon_shard/electricity_ability_damage": "Daño de habilidad contra enemigos con electricidad",
        "violet_archon_shard/primary_electricity_damage": "Daño de electricidad primario",
        "violet_archon_shard/melee_crit_damage": "Daño crítico cuerpo a cuerpo",
        "violet_archon_shard/orb_conversion": "Los orbes de salud dan energía y viceversa",
    },
    "pt": {
        "amber_archon_shard/energy_on_spawn": "Energia Máxima ao entrar na missão",
        "amber_archon_shard/health_orbs": "Eficiência de Orbes de Vida",
        "amber_archon_shard/energy_orbs": "Eficiência de Orbes de Energia",
        "amber_archon_shard/casting_speed": "Velocidade de Conjuração",
        "amber_archon_shard/parkour_velocity": "Velocidade de Parkour",
        "azure_archon_shard/max_health": "Vida Máxima",
        "azure_archon_shard/shield_capacity": "Capacidade de Escudo",
        "azure_archon_shard/energy_max": "Energia Máxima",
        "azure_archon_shard/armor": "Armadura",
        "azure_archon_shard/health_regen": "Regeneração de Vida por segundo",
        "crimson_archon_shard/melee_crit_damage": "Dano Crítico Corpo a Corpo",
        "crimson_archon_shard/primary_status_chance": "Chance de Status Primária",
        "crimson_archon_shard/secondary_crit_chance": "Chance Crítica Secundária",
        "crimson_archon_shard/ability_strength": "Força de Habilidade",
        "crimson_archon_shard/ability_duration": "Duração de Habilidade",
        "emerald_archon_shard/toxin_status_damage": "Dano de Status Tóxico",
        "emerald_archon_shard/toxin_health_steal": "Vida recuperada por dano de Status Tóxico",
        "emerald_archon_shard/corrosion_ability_damage": "Dano de Habilidade em inimigos sob Corrosivo",
        "emerald_archon_shard/corrosion_stack_cap": "Aumenta o máximo de acúmulos de Corrosivo",
        "topaz_archon_shard/blast_kill_health": "Vida Máxima por eliminação com Explosivo",
        "topaz_archon_shard/blast_kill_shield": "Escudo regenerado por eliminação com Explosivo",
        "topaz_archon_shard/heat_kill_crit": "Chance Crítica Secundária por eliminação com Ígneo",
        "topaz_archon_shard/radiation_ability_damage": "Dano de Habilidade em inimigos sob Radioativo",
        "violet_archon_shard/electricity_ability_damage": "Dano de Habilidade em inimigos sob Elétrico",
        "violet_archon_shard/primary_electricity_damage": "Dano Elétrico Primário",
        "violet_archon_shard/melee_crit_damage": "Dano Crítico Corpo a Corpo",
        "violet_archon_shard/orb_conversion": "Orbes de Vida concedem Energia e vice-versa",
    },
}


def _load_dictionary(locale: str) -> dict[str, str]:
    """English lowercase -> official localized name from `warframe-dictionary.json`."""
    p = ROOT / "web" / "src" / "static" / "warframe-dictionary.json"
    if not p.exists():
        return {}
    wd = json.loads(p.read_text(encoding="utf-8"))
    langs = [c for c, _ in wd.get("languages") or []]
    if locale not in langs:
        return {}
    idx = langs.index(locale) + 2
    out = {}
    for row in wd.get("rows") or []:
        en = (row[2] or "").strip().lower()
        val = (row[idx] or "").strip() if idx < len(row) else ""
        if en and val and en not in out:
            out[en] = val
    return out


def _yaml_key(k: str) -> str:
    return json.dumps(k, ensure_ascii=False) if k in ("true", "false", "null", "yes", "no") or ":" in k else k


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["check", "fill", "descriptions", "bootstrap"])
    ap.add_argument("--locale", default="zh")
    ap.add_argument("--section", action="append", choices=list(SECTIONS),
                    help="(fill) sections to rewrite")
    args = ap.parse_args()

    export = load_export(args.locale)
    locale_dir = ROOT / "data" / "i18n" / args.locale

    if args.mode in ("descriptions", "bootstrap"):
        locale_dir.mkdir(parents=True, exist_ok=True)
        if args.mode == "bootstrap":
            # Generate a complete DE-backed names.yaml for a locale, covering
            # every entity whose `internal_name` joins against DE's Public Export,
            # supplemented by DE's official multilingual dictionary and weapon form
            # inheritance (`transform_group`).
            dict_names = _load_dictionary(args.locale)
            by_unique_ab = {}
            for entry in export.values():
                e = (entry or {}).get(args.locale, {})
                for a in (e.get("abilities") or []) + ([e] if "abilityUniqueName" in e else []):
                    ab_name = a.get("abilityName") or a.get("name")
                    if a.get("abilityUniqueName") and ab_name:
                        by_unique_ab.setdefault(a["abilityUniqueName"], ab_name)
            named_tables = {}
            for section in SECTIONS:
                hits, _ = export_names(export, args.locale, section)
                named_tables[section] = hits
            # Fill weapon forms that share a base weapon's `transform_group`
            # (all melee/exalted forms plus `(Incarnon Form)` variants).
            weapons_meta = {}
            for f in sorted(ROOT.glob("data/weapons/**/*.yaml")):
                txt = f.read_text(encoding="utf-8")
                m_id = re.search(r"^id:\s*(\S+)", txt, re.M)
                m_name = re.search(r"^name:\s*[\"']?(.+?)[\"']?\s*$", txt, re.M)
                m_grp = re.search(r"^transform_group:\s*(\S+)", txt, re.M)
                if m_id and m_name:
                    weapons_meta[m_id.group(1)] = (m_name.group(1), m_grp.group(1) if m_grp else None)
            incarnon_label = INCARNON_FORM_BY_LOCALE.get(args.locale, "Incarnon Form")
            for wid, (wname, grp) in sorted(weapons_meta.items()):
                if wid in named_tables["weapons"]:
                    continue
                if wname.lower() in dict_names and dict_names[wname.lower()] != wname:
                    named_tables["weapons"][wid] = dict_names[wname.lower()]
                elif grp and grp in named_tables["weapons"]:
                    base_loc = named_tables["weapons"][grp]
                    base_en = weapons_meta.get(grp, ("", None))[0]
                    if wname == base_en:
                        named_tables["weapons"][wid] = base_loc
                    elif wname == f"{base_en} (Incarnon Form)":
                        named_tables["weapons"][wid] = f"{base_loc} ({incarnon_label})"
            if args.locale in DAMAGE_TYPES_BY_LOCALE:
                named_tables["damage_types"] = dict(DAMAGE_TYPES_BY_LOCALE[args.locale])
            # Abilities (`data/abilities/*.yaml`): DE official name + Helminth suffix.
            ab_buffs = {}
            for f in sorted(ROOT.glob("data/abilities/*.yaml")):
                d = yaml.safe_load(f.read_text(encoding="utf-8")) or {}
                aid, aname = d.get("id"), d.get("name")
                if not aid or not aname:
                    continue
                if aname.endswith(" (Helminth)"):
                    base = aname[:-11]
                    loc = dict_names.get(base.lower())
                    if loc:
                        ab_buffs[aid] = f"{loc} (Helminth)"
                elif aname.lower() in dict_names:
                    ab_buffs[aid] = dict_names[aname.lower()]
            if ab_buffs:
                named_tables["abilities"] = ab_buffs
            # Artifact arcanes (`data/artifact_arcanes/*.yaml`).
            aa_hits = {}
            for f in sorted(ROOT.glob("data/artifact_arcanes/*.yaml")):
                d = yaml.safe_load(f.read_text(encoding="utf-8")) or {}
                aid, aname = d.get("id"), d.get("name")
                if aid and aname and aname.lower() in dict_names:
                    aa_hits[aid] = dict_names[aname.lower()]
            if aa_hits:
                named_tables["artifact_arcanes"] = aa_hits
            # Archon Shards (6 colours from DE dictionary + 27 socket lines).
            shard_hits = {}
            for f in sorted(ROOT.glob("data/shards/*.yaml")):
                d = yaml.safe_load(f.read_text(encoding="utf-8")) or {}
                sid, sname = d.get("id"), d.get("name")
                if sid and sname and sname.lower() in dict_names:
                    shard_hits[sid] = dict_names[sname.lower()]
            shard_hits.update(SHARD_EFFECTS_BY_LOCALE.get(args.locale, {}))
            if shard_hits:
                named_tables["shards"] = shard_hits
            # Enemies (`data/enemies/**/*.yaml`) from DE official dictionary.
            enemy_hits = {}
            for f in sorted(ROOT.glob("data/enemies/**/*.yaml")):
                d = yaml.safe_load(f.read_text(encoding="utf-8")) or {}
                eid, ename = d.get("id"), d.get("name")
                if eid and ename and ename.lower() in dict_names:
                    enemy_hits[eid] = dict_names[ename.lower()]
            if enemy_hits:
                named_tables["enemies"] = enemy_hits
            comp_hits = {}
            for idv, iname in sorted(our_ids("data/companions/*.yaml").items()):
                n = export.get(iname, {}).get(args.locale, {}).get("name")
                if n:
                    comp_hits[idv] = n
            for f in sorted(ROOT.glob("data/companions/*.yaml")):
                d = yaml.safe_load(f.read_text(encoding="utf-8")) or {}
                cid, cname = d.get("id"), d.get("name")
                if cid and cid not in comp_hits and cname and cname.lower() in dict_names:
                    comp_hits[cid] = dict_names[cname.lower()]
            named_tables["companions"] = comp_hits
            parts_raw = yaml.safe_load((ROOT / "data" / "companion_parts.yaml").read_text(encoding="utf-8")) or {}
            part_hits = {}
            for group in parts_raw.values():
                if not isinstance(group, list):
                    continue
                for p in group:
                    if isinstance(p, dict) and p.get("id") and p.get("internal_name"):
                        n = export.get(p["internal_name"], {}).get(args.locale, {}).get("name")
                        if n:
                            part_hits[p["id"]] = n
            named_tables["companion_parts"] = dict(sorted(part_hits.items()))
            ab_hits = {i: by_unique_ab[u] for i, u in sorted(our_ids("data/warframe_abilities/*.yaml").items())
                       if u in by_unique_ab}
            named_tables["warframe_abilities"] = ab_hits
            lines = [
                f"# {args.locale} — entity names from DE's Public Export.",
                "#",
                "# GENERATED by scripts/de_i18n.py bootstrap — joined on internal_name == uniqueName.",
                "",
            ]
            for tbl, rows in named_tables.items():
                if not rows:
                    continue
                lines.append(f"{tbl}:")
                for idv, name in sorted(rows.items()):
                    lines.append(f"  {_yaml_key(idv)}: {json.dumps(name, ensure_ascii=False)}")
                lines.append("")
            (locale_dir / "names.yaml").write_text("\n".join(lines), encoding="utf-8", newline="\n")
            print(f"wrote {locale_dir / 'names.yaml'} (" + ", ".join(f"{k}={len(v)}" for k, v in named_tables.items() if v) + ")")
        tables, report = {}, []
        for section, table in [("mods", "mod_descriptions"), ("arcanes", "arcane_descriptions")]:
            hits, missing = export_descriptions(export, args.locale, section)
            ranks = {}
            for x in section_files(SECTIONS[section]):
                txt = x.read_text(encoding="utf-8")
                mid = re.search(r"^id: (\S+)", txt, re.M)
                mr = re.search(r"^max_rank: (\d+)", txt, re.M)
                if mid and mr:
                    ranks[mid.group(1)] = int(mr.group(1))
            off = sorted(i for i, r in hits.items() if i in ranks and len(r) != ranks[i] + 1)
            hits = dict(sorted((i, r) for i, r in hits.items() if i not in off))
            tables[table] = hits
            report.append(f"{table}: {len(hits)} entries, "
                          f"{sum(len(v) for v in hits.values())} ranks"
                          + (f" — NO localized text for {missing}" if missing else "")
                          + (f" — rank count differs, left out: {off}" if off else ""))
        write_descriptions(locale_dir / "descriptions.yaml", args.locale, tables)
        print("\n".join(report))
        print(f"wrote {locale_dir / 'descriptions.yaml'}")
        # THE WARFRAME BUILDER'S, in a file of its own: same source, same join.
        wf_tables = {}
        # An AURA is a Warframe mod on the builder's page (`mod_by_id` holds
        # both), so its card shares the mods' table.
        for sections, table in [(["warframe_mods", "auras"], "warframe_mod_descriptions"),
                                (["warframe_arcanes"], "warframe_arcane_descriptions"),
                                # The companion builder's cards: the same builder over another pool.
                                (["companion_mods"], "companion_mod_descriptions")]:
            hits, missing, ranks = {}, [], {}
            for section in sections:
                h, m = export_descriptions(export, args.locale, section)
                # A LADDER OF ANOTHER LENGTH IS LEFT OUT, never trimmed: the wiki's
                # `max_rank` is the one we state, and a card of DE's with a different
                # count would show one rank's numbers on another. It falls back to
                # English, and the report names it.
                ranks.update({x.stem: int(re.search(r"^max_rank: (\d+)", x.read_text(encoding="utf-8"), re.M).group(1))
                              for x in section_files(SECTIONS[section])})
                # A card with NO numbers (Peculiar Bloom) has no `levelStats`,
                # only its `description`: the one sentence reads at every rank.
                for i in list(m):
                    rule = card_text(export.get(our_ids(SECTIONS[section])[i], {}).get(args.locale, {}).get("description") or [])
                    if rule:
                        h[i] = [rule] * (ranks[i] + 1)
                        m.remove(i)
                hits.update(h)
                missing += m
            off = sorted(i for i, r in hits.items() if len(r) != ranks.get(i, -1) + 1)
            wf_tables[table] = dict(sorted((i, r) for i, r in hits.items() if i not in off))
            print(f"{table}: {len(wf_tables[table])} entries"
                  + (f" — NO localized text for {missing}" if missing else "")
                  + (f" — rank count differs from ours, left out: {off}" if off else ""))
        write_descriptions(locale_dir / "warframe_descriptions.yaml", args.locale, wf_tables)
        # An ability's text sits on its FRAME's entry, keyed by the ability's own
        # uniqueName, one string rather than a rank ladder.
        # The Helminth's own abilities are a category of their own, keyed the same.
        by_unique = {}
        for entry in export.values():
            e = (entry or {}).get(args.locale, {})
            for a in (e.get("abilities") or []) + ([e] if "abilityUniqueName" in e else []):
                if a.get("abilityUniqueName") and a.get("description"):
                    by_unique.setdefault(a["abilityUniqueName"], clean_line(a["description"]))
        abilities = {i: by_unique[u] for i, u in sorted(our_ids("data/warframe_abilities/*.yaml").items())
                     if u in by_unique}
        with open(locale_dir / "warframe_descriptions.yaml", "a", encoding="utf-8", newline="\n") as fh:
            fh.write("warframe_ability_descriptions:\n")
            fh.writelines(f"  {i}: {json.dumps(t, ensure_ascii=False)}\n" for i, t in abilities.items())
        print(f"warframe_ability_descriptions: {len(abilities)} entries")
        passives, left = frame_passives(de_export.items("en"), export, args.locale)
        with open(locale_dir / "warframe_descriptions.yaml", "a", encoding="utf-8", newline="\n") as fh:
            fh.write("warframe_passives:\n")
            fh.writelines(f"  {i}: {json.dumps(t, ensure_ascii=False)}\n" for i, t in passives.items())
        print(f"warframe_passives: {len(passives)} entries — left English: {left}")
        return 0

    # `check` / `fill` operate on the hand-written NAMES file.
    overlay_path = locale_dir / "names.yaml"
    text = overlay_path.read_text(encoding="utf-8")

    if args.mode == "check":
        bad = 0
        forms = weapon_forms()
        for section in SECTIONS:
            ours = overlay_section(text, section)
            theirs, missing = export_names(export, args.locale, section)
            for idv, name in sorted(ours.items()):
                if idv not in theirs or theirs[idv] == name:
                    continue
                if idv in forms:
                    print(f"form     {section}.{idv}: '{name}' (DE names the weapon: '{theirs[idv]}')")
                    continue
                print(f"MISMATCH {section}.{idv}: overlay='{name}' export='{theirs[idv]}'")
                bad += 1
            unfilled = sorted(set(theirs) - set(ours))
            if unfilled:
                print(f"unfilled {section}: {len(unfilled)} ids the export could name: {unfilled[:8]}{' ...' if len(unfilled) > 8 else ''}")
            if missing:
                print(f"no export name for {section}: {missing}")
        print("\ncoverage — every id the UI can name, in every family:")
        gaps = coverage(locale_dir)
        print("\ncheck done" + (f" — {bad} mismatches" if bad else " — no mismatches")
              + (f", {gaps} unnamed" if gaps else ", nothing unnamed"))
        return 1 if bad else 0

    # FILL IS ADDITIVE. Rewriting the whole section from the export
    # destroyed two things a generated list cannot carry: the COMMENTS (where
    # the Acolytes' names came from, "the tapped form, same weapon") and the
    # DELIBERATE DIVERGENCES they explain — `cernos_prime_uncharged` is
    # 西诺斯 Prime (速射) here and plain 西诺斯 Prime in DE's export, because a
    # FORM has no name of its own and ours says which form it is.
    #
    # So an existing line is never touched. `check` is where a disagreement
    # with the export gets reported and a human decides; `fill` only ever adds ids
    # that have no line at all.
    for section in args.section or []:
        theirs, missing = export_names(export, args.locale, section)
        pat = re.compile(rf"^{section}:( \{{\}})?\n?((?:^[ \t]+.*\n?|^\n)*)", re.M)
        m = pat.search(text)
        kept = overlay_section(text, section) if m else {}
        fresh = {i: n for i, n in theirs.items() if i not in kept}
        fmt = lambda n: json.dumps(n, ensure_ascii=False) if (": " in n or n.startswith(("'", '"', "[", "{", "@", "&", "*"))) else n
        if m:
            body = m.group(2).rstrip("\n")
            lines = ([body] if body else []) + [f"  {i}: {fmt(n)}" for i, n in sorted(fresh.items())]
            text = text[: m.start()] + f"{section}:\n" + "\n".join(lines) + "\n\n" + text[m.end():]
        else:
            text += f"\n{section}:\n" + "".join(f"  {i}: {fmt(n)}\n" for i, n in sorted(fresh.items()))
        differs = sorted(i for i, n in kept.items() if i in theirs and theirs[i] != n)
        print(f"filled {section}: +{len(fresh)} new, {len(kept)} kept"
              + (f" ({len(differs)} of them differ from the export: {differs[:4]} — see `check`)" if differs else "")
              + (f" (no export name: {missing})" if missing else ""))
    overlay_path.write_text(text, encoding="utf-8", newline="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
