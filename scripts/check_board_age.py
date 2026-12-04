#!/usr/bin/env python3
"""Check publication freshness and the first revision-bound page of a live partition."""
import argparse
from datetime import datetime, timezone
import json
import re
import sys
import urllib.parse
import urllib.request


def fetch(origin, path, **params):
    url = f"{origin.rstrip('/')}/api/board/pages{path}?{urllib.parse.urlencode(params)}"
    req = urllib.request.Request(url, headers={
        "User-Agent": "wfsim-board-age-check/1 (+https://wfsim.app)", "Cache-Control": "no-cache"})
    with urllib.request.urlopen(req, timeout=60) as response:
        data = json.load(response)
    if data.get("ok") is not True:
        raise ValueError(f"board read refused: {path}")
    return data


def publication(origin, weapon, ruler):
    keys = dict(weapon=weapon, ruler=ruler)
    catalog = fetch(origin, "/catalog", scene="", **keys)
    entry, = catalog["partitions"]
    revision = entry["revision"]
    if (any(entry[k] != v for k, v in keys.items()) or not re.fullmatch("[0-9a-f]{64}", revision)
            or entry["rows"] < 1):
        raise ValueError("unexpected or empty monitored partition")
    page = fetch(origin, "", **keys, revision=revision, after=0)
    if (any(page[k] != v for k, v in keys.items()) or page["revision"] != revision
            or page["after"] != 0 or page["count"] != entry["rows"]
            or not page["rows"] or any(row["benchmark"] != ruler for row in page["rows"])):
        raise ValueError("first page does not match the selected partition")
    return datetime.fromisoformat(entry["published_at"].replace("Z", "+00:00")), revision


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--origin", default="https://wfsim.app")
    ap.add_argument("--weapon", default="torid")
    ap.add_argument("--ruler", default="standard_single_target")
    ap.add_argument("--max-hours", type=float, default=4)
    args = ap.parse_args()
    try:
        stamp, revision = publication(args.origin, args.weapon, args.ruler)
        hours = (datetime.now(timezone.utc) - stamp).total_seconds() / 3600
        detail = f"{args.weapon}/{args.ruler} {revision[:12]} published {stamp.isoformat()} ({hours:.2f} h)"
        if not 0 <= hours <= args.max_hours:
            raise ValueError(f"{detail}, outside 0–{args.max_hours:g} h")
        print(f"ok    {detail}")
        return 0
    except Exception as exc:
        print(f"FAIL  {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
