#!/usr/bin/env python3
"""Check a public ranking page and look for a recent publication across all rankings."""
import argparse
from datetime import datetime, timedelta, timezone
import json
from itertools import chain
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request


def read_json(origin, path, **params):
    url = origin.rstrip("/") + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={
        "User-Agent": "wfsim-board-age-check/1 (+https://wfsim.app)", "Cache-Control": "no-cache"})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=30) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            if error.code not in (408, 429, 500, 502, 503, 504) or attempt == 2:
                raise
        except (urllib.error.URLError, TimeoutError):
            if attempt == 2:
                raise
        time.sleep(2 ** attempt)


def fetch(origin, path, **params):
    data = read_json(origin, "/api/board/pages" + path, **params)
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
            or len(page["rows"]) != min(128, entry["rows"])
            or any(row["benchmark"] != ruler for row in page["rows"])):
        raise ValueError("first page does not match the selected partition")
    return entry


def scenes(origin):
    yield ""
    generation = read_json(origin, "/pkg/generation.json")
    name, = (name for name in generation["names"] if re.fullmatch(r"meta\.[0-9a-f]+\.json", name))
    benchmarks = read_json(origin, "/pkg/" + name)["benchmarks"]
    if not benchmarks:
        raise ValueError("published benchmark catalog is empty")
    yield from sorted({bench["cell_dir"] for bench in benchmarks if bench["cell_dir"]})


def publications(origin):
    for scene in scenes(origin):
        after = ""
        while True:
            page = fetch(origin, "/catalog", scene=scene, after=after, limit=128)
            for entry in page["partitions"]:
                if entry["scene"] != scene:
                    raise ValueError("unexpected scene in catalog")
                yield entry
            cursor = page["next"]
            if cursor is None:
                break
            if cursor <= after or not page["partitions"]:
                raise ValueError("board catalog cursor did not advance")
            after = cursor


def recent_publication(origin, sample, max_age):
    def timestamp(entry):
        return datetime.fromisoformat(entry["published_at"].replace("Z", "+00:00"))

    latest = sample
    for entry in chain([sample], publications(origin)):
        stamp = timestamp(entry)
        age = datetime.now(timezone.utc) - stamp
        if age < timedelta(0):
            raise ValueError(f"publication timestamp is in the future: {stamp.isoformat()}")
        if age <= max_age:
            return entry
        if stamp > timestamp(latest):
            latest = entry
    raise ValueError(f"no board publication within {max_age}; newest selected revision is "
                     f"{latest['weapon']}/{latest['ruler']} at {latest['published_at']}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--origin", default="https://wfsim.app")
    ap.add_argument("--weapon", default="torid")
    ap.add_argument("--ruler", default="standard_single_target")
    ap.add_argument("--max-hours", type=float, default=4)
    args = ap.parse_args()
    try:
        sample = publication(args.origin, args.weapon, args.ruler)
        print(f"ok    readable {args.weapon}/{args.ruler} {sample['revision'][:12]} ({sample['rows']} rows)")
        fresh = recent_publication(args.origin, sample, timedelta(hours=args.max_hours))
        print(f"ok    recent publication: {fresh['weapon']}/{fresh['ruler']} at {fresh['published_at']}")
        return 0
    except Exception as exc:
        print(f"FAIL  {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
