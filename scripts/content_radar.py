# SPDX-License-Identifier: AGPL-3.0-or-later
"""Read-only editorial radar over the unsampled usage log.

    python3 scripts/content_radar.py
    python3 scripts/content_radar.py --days 28 --trend-days 7 --market china --families
    python3 scripts/content_radar.py --slot melee --min-visitors 15 --prior 5 --json

Reads `record_usage_events` through `scripts/pgq.mjs` (`PG_URL`, including
`pglite:<dir>` for checks). Computes exact unique-browser reach, weapon test
depth, Riven-family deduplicated rollups, Bayesian-smoothed 7-day surge,
research-ratio quadrants, and mod/arcane lookup heat without emitting any
visitor identifiers.
"""

import argparse
import json
import os
import re
import subprocess
import sys
from collections import defaultdict
from datetime import date, datetime, timedelta, timezone
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent.parent
CHECK_RELEASE = "deploy-check"
REACH_EVENTS = {
    "weapon": (
        "view.weapon", "board.open", "share.open", "builder.weapon",
        "simulator.start", "optimizer.start", "simulator.run", "optimizer.run",
    ),
    "warframe": ("view.warframe", "builder.warframe"),
    "companion": ("view.companion", "builder.companion"),
    "operator": ("builder.operator", "operator.run"),
    "mod": ("view.mod",),
    "arcane": ("view.arcane",),
}
EXCLUDED_SUBJECTS = {
    "warframe": frozenset({"prototype"}),
    "companion": frozenset({"prototype_companion", "prototype_hound", "prototype_moa", "sentinel"}),
}
TESTED_EVENTS = frozenset({"simulator.run", "optimizer.run"})
ALL_EVENTS = tuple(dict.fromkeys(e for evs in REACH_EVENTS.values() for e in evs))
EVENT_TO_CATEGORY = {e: cat for cat, evs in REACH_EVENTS.items() for e in evs}
SLOTS = (
    "all", "primary", "secondary", "melee", "archgun", "robotic",
    "warframe", "companion", "operator", "mod", "arcane",
)
WEAPON_SLOTS = frozenset({"primary", "secondary", "melee", "archgun", "robotic"})
MARKETS = ("all", "china", "overseas")


def market_of(country):
    if country == "CN":
        return "china"
    return "overseas" if re.fullmatch(r"[A-Z]{2}", country or "") and country not in ("XX", "ZZ") else "unknown"


def _parse_yaml_scalar(raw):
    val = raw.strip()
    if not val or val in ("~", "null"):
        return ""
    if val[0] in ('"', "'"):
        q = val[0]
        m = re.match(rf"{q}((?:\\.|[^{q}])*){q}", val)
        return m.group(1) if m else val.strip(q)
    return val.split("#", 1)[0].strip()


def load_weapon_catalog(root=ROOT):
    """Read top-level id, name, slot and riven_family from data/weapons YAML."""
    weapons = {}
    base = root / "data" / "weapons"
    if not base.is_dir():
        return weapons
    for path in sorted(base.glob("*/*.yaml")):
        meta = {}
        try:
            text = path.read_text(encoding="utf-8")
        except OSError:
            continue
        for line in text.splitlines():
            m = re.match(r"^(id|name|slot|riven_family):\s*(.*)$", line)
            if m:
                meta[m.group(1)] = _parse_yaml_scalar(m.group(2))
        wid = meta.get("id")
        if not wid:
            continue
        raw_slot = meta.get("slot") or ""
        norm_slot = "robotic" if raw_slot == "sentinel" else raw_slot
        weapons[wid] = {
            "id": wid,
            "name": meta.get("name") or wid,
            "slot": norm_slot,
            "riven_family": meta.get("riven_family") or "",
        }
    return weapons


def fetch_rows(start, before):
    if not os.environ.get("PG_URL"):
        sys.exit('content_radar.py: PG_URL is not set — docs/BOARD.md §"Postgres"')
    placeholders = ", ".join(f"?{i}::text" for i in range(4, 4 + len(ALL_EVENTS)))
    sql = f"""SELECT points.* FROM generate_series((?1::text)::date::timestamp,
                (?3::text)::date::timestamp - INTERVAL '1 day', INTERVAL '1 day') AS days(d)
              CROSS JOIN LATERAL (
                SELECT day, visitor AS cid, event AS e, subject, country, COUNT(*) AS n
                FROM record_usage_events
                WHERE day >= ?1::text AND release != ?2::text AND day < ?3::text
                  AND day = to_char(days.d, 'YYYY-MM-DD')
                  AND subject != ''
                  AND event IN ({placeholders})
                GROUP BY day, visitor, event, subject, country
              ) AS points"""
    params = [start, CHECK_RELEASE, before, *ALL_EVENTS]
    proc = subprocess.run(
        ["node", str(ROOT / "scripts" / "pgq.mjs")],
        input=json.dumps({"sql": sql, "params": params}),
        capture_output=True, text=True, encoding="utf-8",
    )
    try:
        return json.loads(proc.stdout)["result"][0]["results"]
    except (ValueError, IndexError, KeyError):
        sys.exit(f"content_radar.py: postgres failed\n{proc.stdout[-400:]}{proc.stderr[-400:]}")


def _new_acc(num_buckets):
    return {
        "all": set(),
        "recent": set(),
        "buckets": [set() for _ in range(num_buckets)],
        "tested": set(),
        "tested_recent": set(),
        "points": 0,
        "variants": set(),
    }


def _finalize_entry(key_fields, acc, *, is_weapon, min_visitors, prior):
    reach = len(acc["all"])
    recent = len(acc["recent"])
    prior_counts = [len(b) for b in acc["buckets"]]
    baseline_weekly = (sum(prior_counts) / len(prior_counts)) if prior_counts else 0.0
    denom = baseline_weekly + prior
    surge = round(recent / denom, 4) if denom > 0 else 0.0
    entry = {
        **key_fields,
        "reach": reach,
        "recent": recent,
        "prior_buckets": prior_counts,
        "baseline_weekly": round(baseline_weekly, 2),
        "surge": surge,
        "points": acc["points"],
        "low_confidence": reach < min_visitors,
    }
    if is_weapon:
        tested = len(acc["tested"])
        entry["tested"] = tested
        entry["tested_recent"] = len(acc["tested_recent"])
        entry["research_ratio"] = round(tested / reach, 4) if reach > 0 else 0.0
    return entry


def build_radar(rows, start_iso, before_iso, *, days=28, trend_days=7, market="all",
                slot="all", families=False, min_visitors=15, prior=5.0, weapons=None):
    start = date.fromisoformat(start_iso)
    before = date.fromisoformat(before_iso)
    weapons = weapons if weapons is not None else load_weapon_catalog()
    trend_start = before - timedelta(days=trend_days)

    prior_ranges = []
    cur = trend_start
    while cur - timedelta(days=trend_days) >= start:
        prior_ranges.append((cur - timedelta(days=trend_days), cur))
        cur -= timedelta(days=trend_days)
    prior_ranges.reverse()
    num_buckets = len(prior_ranges)

    def bucket_of(d):
        for i, (lo, hi) in enumerate(prior_ranges):
            if lo <= d < hi:
                return i
        return -1

    entities = {}
    family_accs = {}
    observed_days = set()

    for r in rows:
        day_str = str(r["day"])[:10]
        if not (start_iso <= day_str < before_iso):
            continue
        if market != "all" and market_of(r.get("country") or "") != market:
            continue
        ev = r["e"]
        cat = EVENT_TO_CATEGORY.get(ev)
        if not cat:
            continue
        subj = r.get("subject") or ""
        if not subj or subj in EXCLUDED_SUBJECTS.get(cat, ()):
            continue
        observed_days.add(day_str)
        d = date.fromisoformat(day_str)
        cid = r["cid"]
        pts = int(float(r.get("n") or 1))
        in_recent = d >= trend_start
        b_idx = -1 if in_recent else bucket_of(d)

        key = (cat, subj)
        acc = entities.get(key)
        if acc is None:
            acc = _new_acc(num_buckets)
            entities[key] = acc
        acc["all"].add(cid)
        if in_recent:
            acc["recent"].add(cid)
        elif b_idx >= 0:
            acc["buckets"][b_idx].add(cid)
        acc["points"] += pts
        if cat == "weapon" and ev in TESTED_EVENTS:
            acc["tested"].add(cid)
            if in_recent:
                acc["tested_recent"].add(cid)

        if families and cat == "weapon":
            wmeta = weapons.get(subj) or {}
            wslot = wmeta.get("slot") or "weapon"
            if slot == "all" or slot == wslot:
                fam = wmeta.get("riven_family") or wmeta.get("name") or subj
                facc = family_accs.get(fam)
                if facc is None:
                    facc = _new_acc(num_buckets)
                    family_accs[fam] = facc
                facc["all"].add(cid)
                if in_recent:
                    facc["recent"].add(cid)
                elif b_idx >= 0:
                    facc["buckets"][b_idx].add(cid)
                facc["points"] += pts
                facc["variants"].add(subj)
                if ev in TESTED_EVENTS:
                    facc["tested"].add(cid)
                    if in_recent:
                        facc["tested_recent"].add(cid)

    all_items = []
    for (cat, subj), acc in entities.items():
        wmeta = weapons.get(subj) or {} if cat == "weapon" else {}
        item_slot = (wmeta.get("slot") or "weapon") if cat == "weapon" else cat
        name = wmeta.get("name") if cat == "weapon" else subj
        item = _finalize_entry(
            {
                "category": cat,
                "slot": item_slot,
                "subject": subj,
                "name": name or subj,
                **({"riven_family": wmeta.get("riven_family") or ""} if cat == "weapon" else {}),
            },
            acc,
            is_weapon=(cat == "weapon"),
            min_visitors=min_visitors,
            prior=prior,
        )
        all_items.append(item)

    filtered = [x for x in all_items if slot == "all" or x["slot"] == slot]
    popularity = sorted(filtered, key=lambda x: (-x["reach"], -x["recent"], x["subject"]))
    rising = sorted(
        [x for x in filtered if x["recent"] > 0],
        key=lambda x: (-x["surge"], -x["recent"], -x["reach"], x["subject"]),
    )

    family_rows = []
    rising_families = []
    if families:
        for fam, acc in family_accs.items():
            variants = sorted(acc["variants"])
            fslots = sorted({(weapons.get(v) or {}).get("slot") or "weapon" for v in variants})
            row = _finalize_entry(
                {"family": fam, "slots": fslots, "variants": variants},
                acc,
                is_weapon=True,
                min_visitors=min_visitors,
                prior=prior,
            )
            family_rows.append(row)
        family_rows.sort(key=lambda x: (-x["reach"], -x["recent"], x["family"]))
        rising_families = sorted(
            [x for x in family_rows if x["recent"] > 0],
            key=lambda x: (-x["surge"], -x["recent"], -x["reach"], x["family"]),
        )

    weapon_items = [x for x in filtered if x["category"] == "weapon" and x["reach"] > 0]
    confident_weapons = [x for x in weapon_items if not x["low_confidence"]]
    basis = confident_weapons or weapon_items
    reach_cut = float(median([x["reach"] for x in basis])) if basis else 0.0
    ratio_cut = float(median([x["research_ratio"] for x in basis])) if basis else 0.0
    quadrants = {
        "thresholds": {
            "reach_median": round(reach_cut, 2),
            "research_ratio_median": round(ratio_cut, 4),
            "confident_count": len(confident_weapons),
        },
        "high_reach_high_research": [],
        "high_reach_low_research": [],
        "low_reach_high_research": [],
        "low_reach_low_research": [],
    }
    for x in sorted(weapon_items, key=lambda item: (-item["reach"], -item["research_ratio"], item["subject"])):
        hi_reach = x["reach"] >= reach_cut
        hi_res = x["research_ratio"] >= ratio_cut
        bucket = (
            "high_reach_high_research" if hi_reach and hi_res else
            "high_reach_low_research" if hi_reach and not hi_res else
            "low_reach_high_research" if not hi_reach and hi_res else
            "low_reach_low_research"
        )
        quadrants[bucket].append(x)

    mods = sorted(
        [x for x in all_items if x["category"] == "mod" and (slot in ("all", "mod"))],
        key=lambda x: (-x["reach"], -x["recent"], x["subject"]),
    )
    arcanes = sorted(
        [x for x in all_items if x["category"] == "arcane" and (slot in ("all", "arcane"))],
        key=lambda x: (-x["reach"], -x["recent"], x["subject"]),
    )

    return {
        "source": "usage_points",
        "unit": "browsers",
        "timezone": "UTC",
        "from": start_iso,
        "before": before_iso,
        "days": days,
        "trend_days": trend_days,
        "prior_buckets_count": num_buckets,
        "market": market,
        "slot": slot,
        "families_enabled": families,
        "min_visitors": min_visitors,
        "prior": prior,
        "observed_from": min(observed_days) if observed_days else None,
        "observed_to": max(observed_days) if observed_days else None,
        "popularity": popularity,
        **({"families": family_rows, "rising_families": rising_families} if families else {}),
        "rising": rising,
        "quadrants": quadrants,
        "lookups": {"mods": mods, "arcanes": arcanes},
    }


def _flag(item):
    return " [low]" if item.get("low_confidence") else ""


def print_radar(report, top=20):
    print(f"UTC {report['from']} .. {report['before']} exclusive ({report['days']}d, trend {report['trend_days']}d)"
          f" | market={report['market']} | slot={report['slot']} | unit={report['unit']}")
    print(f"observed {report['observed_from']} .. {report['observed_to']} | min_visitors={report['min_visitors']} | prior={report['prior']:g}\n")

    print(f"=== 1. {report['days']}-Day Popularity (Breadth / Unique Visitors) ===")
    if report["popularity"]:
        print(f"{'subject':26}  {'slot':10}  {'reach':>6}  {'tested':>6}  {'ratio':>6}  {'7d':>5}  {'pts':>6}")
        for x in report["popularity"][:top]:
            tested = f"{x['tested']:6}" if "tested" in x else "     -"
            ratio = f"{100 * x['research_ratio']:5.1f}%" if "research_ratio" in x else "     -"
            print(f"{x['subject']:26}  {x['slot']:10}  {x['reach']:6}  {tested}  {ratio}  {x['recent']:5}  {x['points']:6}{_flag(x)}")
    else:
        print("  (no observations)")

    if report.get("families_enabled"):
        print(f"\n=== 1b. {report['days']}-Day Weapon Families (True Deduplicated Reach) ===")
        fams = report.get("families") or []
        if fams:
            print(f"{'family':24}  {'reach':>6}  {'tested':>6}  {'ratio':>6}  {'7d':>5}  {'surge':>6}  variants")
            for f in fams[:top]:
                ratio = f"{100 * f['research_ratio']:5.1f}%"
                print(f"{f['family']:24}  {f['reach']:6}  {f['tested']:6}  {ratio}  {f['recent']:5}  {f['surge']:6.2f}  {', '.join(f['variants'])}{_flag(f)}")
        else:
            print("  (no weapon family observations)")

    print(f"\n=== 2. {report['trend_days']}-Day Rising / Surge Radar ===")
    if report["rising"]:
        print(f"{'subject':26}  {'slot':10}  {'7d':>5}  {'base/wk':>7}  {'surge':>6}  {'28d':>6}")
        for x in report["rising"][:top]:
            print(f"{x['subject']:26}  {x['slot']:10}  {x['recent']:5}  {x['baseline_weekly']:7.1f}  {x['surge']:6.2f}  {x['reach']:6}{_flag(x)}")
    else:
        print("  (no recent observations)")

    q = report["quadrants"]
    t = q["thresholds"]
    print(f"\n=== 3. Research Ratio Quadrants (reach median={t['reach_median']:g}, ratio median={100 * t['research_ratio_median']:.1f}%) ===")
    labels = (
        ("high_reach_high_research", "High Reach / High Research (deep theorycrafting)"),
        ("high_reach_low_research", "High Reach / Low Research (broad copy-build guides)"),
        ("low_reach_high_research", "Low Reach / High Research (niche deep dives)"),
        ("low_reach_low_research", "Low Reach / Low Research (watch list)"),
    )
    for key, title in labels:
        items = q[key][:max(5, top // 2)]
        summary = ", ".join(f"{x['subject']} ({x['reach']}/{x['tested']}={100 * x['research_ratio']:.0f}%{_flag(x)})" for x in items)
        print(f"  {title}: {summary or '(none)'}")

    print("\n=== 4. Mod & Arcane Lookup Heat ===")
    for label, key in (("Mods", "mods"), ("Arcanes", "arcanes")):
        items = report["lookups"][key][:top]
        line = ", ".join(f"{x['subject']} {x['reach']} (7d:{x['recent']}, surge:{x['surge']:.2f}{_flag(x)})" for x in items)
        print(f"  {label}: {line or '(none)'}")


def main():
    ap = argparse.ArgumentParser(description="Read-only editorial content radar over WFSim usage points.")
    ap.add_argument("--days", type=int, default=28, help="full calendar window in UTC days (default: 28)")
    ap.add_argument("--trend-days", type=int, default=7, help="recent surge window in UTC days (default: 7)")
    ap.add_argument("--before", type=date.fromisoformat, help="exclusive UTC end date (default: today UTC)")
    ap.add_argument("--market", choices=MARKETS, default="all")
    ap.add_argument("--slot", choices=SLOTS, default="all")
    ap.add_argument("--families", action="store_true", help="roll up weapons by riven_family using true distinct visitors")
    ap.add_argument("--min-visitors", type=int, default=15, help="minimum unique visitors before low-confidence tag")
    ap.add_argument("--prior", type=float, default=5.0, help="Bayesian smoothing prior for surge ratio")
    ap.add_argument("--top", type=int, default=20, help="rows to print per section in text output")
    ap.add_argument("--json", action="store_true", help="emit machine-readable JSON without visitor identifiers")
    args = ap.parse_args()

    today = datetime.now(timezone.utc).date()
    before = args.before or today
    if args.days < 1 or args.trend_days < 1 or args.min_visitors < 0 or args.prior < 0:
        ap.error("--days and --trend-days must be positive; --min-visitors and --prior must be non-negative")
    if before > today + timedelta(days=1):
        ap.error("--before cannot be later than tomorrow UTC")

    start = (before - timedelta(days=args.days)).isoformat()
    rows = fetch_rows(start, before.isoformat())
    report = build_radar(
        rows, start, before.isoformat(),
        days=args.days, trend_days=args.trend_days, market=args.market,
        slot=args.slot, families=args.families, min_visitors=args.min_visitors, prior=args.prior,
    )
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print_radar(report, top=args.top)


if __name__ == "__main__":
    main()
