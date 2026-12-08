# SPDX-License-Identifier: AGPL-3.0-or-later
"""Submit updated wfsim.app URLs to IndexNow (Bing, Yandex, Naver, Seznam).

IndexNow requires no account registration: ownership is proven by hosting
`site/<INDEXNOW_KEY>.txt` containing `INDEXNOW_KEY` at the site root.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
SITE_DIR = ROOT / "site"
HOST = "wfsim.app"
SITE = f"https://{HOST}"
ENDPOINT = "https://api.indexnow.org/indexnow"
INDEXNOW_KEY = "c4e7a91b6f3d820e5a1f4c9d7b2e8360"
BATCH_MAX = 10_000
NS = {"sm": "http://www.sitemaps.org/schemas/sitemap/0.9"}


def sitemap_lastmod(archived_at: str = "") -> str:
    """Most recent ISO date across the board archive and latest source commit."""
    try:
        commit_date = subprocess.check_output(
            ("git", "log", "-1", "--format=%cs", "--", ".",
             ":!site", ":!desktop/payload", ":!mcp/engine.js", ":!data/board_state.yaml"),
            cwd=ROOT, text=True, stderr=subprocess.DEVNULL,
        ).strip()
    except (OSError, subprocess.SubprocessError):
        commit_date = ""
    dates = [d for d in (archived_at, commit_date) if re.fullmatch(r"\d{4}-\d{2}-\d{2}", d or "")]
    return max(dates) if dates else ""


def collect_sitemap_urls(site_dir: Path = SITE_DIR) -> list[str]:
    """Read every `<loc>` URL from the site's sitemap index and child urlsets."""
    index_path = site_dir / "sitemap.xml"
    if not index_path.is_file():
        return []
    root = ET.fromstring(index_path.read_text(encoding="utf-8"))
    children = [el.text.strip() for el in root.findall("sm:sitemap/sm:loc", NS) if el.text]
    seen: set[str] = set()
    urls: list[str] = []
    for child in children:
        name = child.removeprefix(SITE + "/")
        path = site_dir / name
        if not path.is_file():
            continue
        doc = ET.fromstring(path.read_text(encoding="utf-8"))
        for el in doc.findall("sm:url/sm:loc", NS):
            loc = (el.text or "").strip()
            if loc and loc not in seen:
                seen.add(loc)
                urls.append(loc)
    return urls


def _url_for_site_file(rel: str) -> str | None:
    if not rel.startswith("site/"):
        return None
    sub = rel.removeprefix("site/")
    if sub == "index.html":
        return f"{SITE}/"
    if sub.endswith("/index.html"):
        return f"{SITE}/{sub.removesuffix('/index.html')}"
    return None


def changed_urls(site_dir: Path, base: str | None, all_urls: list[str]) -> list[str]:
    """Return URLs changed since `base`, or all sitemap URLs on broad changes."""
    if not base:
        return all_urls
    try:
        diff = subprocess.check_output(
            ("git", "diff", "--name-only", base, "HEAD", "--", "site/"),
            cwd=ROOT, text=True, stderr=subprocess.DEVNULL,
        )
    except (OSError, subprocess.SubprocessError):
        return all_urls
    files = [ln.strip() for ln in diff.splitlines() if ln.strip()]
    if not files:
        return []
    global_triggers = {"site/index.html", "site/seo-i18n.json", "site/release.json"}
    if any(f in global_triggers or f.startswith("site/asset/") for f in files):
        return all_urls
    known = set(all_urls)
    picked = [u for f in files if (u := _url_for_site_file(f)) and u in known]
    return list(dict.fromkeys(picked)) or all_urls


def build_payloads(urls: list[str], key: str = INDEXNOW_KEY, host: str = HOST) -> list[dict]:
    """Chunk `urls` into IndexNow JSON request bodies (at most 10,000 each)."""
    key_location = f"https://{host}/{key}.txt"
    return [
        {"host": host, "key": key, "keyLocation": key_location, "urlList": urls[i:i + BATCH_MAX]}
        for i in range(0, len(urls), BATCH_MAX)
    ]


def submit(payloads: list[dict], endpoint: str = ENDPOINT, dry_run: bool = False) -> int:
    if not payloads:
        print("indexnow: no URLs to submit")
        return 0
    for idx, body in enumerate(payloads, 1):
        count = len(body["urlList"])
        if dry_run:
            print(f"indexnow [dry-run] batch {idx}/{len(payloads)}: {count} URLs -> {endpoint}")
            continue
        req = urllib.request.Request(
            endpoint,
            data=json.dumps(body).encode("utf-8"),
            headers={"content-type": "application/json; charset=utf-8", "user-agent": "wfsim-ship"},
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                status = resp.status
        except urllib.error.HTTPError as err:
            print(f"indexnow: batch {idx}/{len(payloads)} failed ({err.code}): {err.read().decode('utf-8', 'replace')[:200]}")
            return 1
        except Exception as err:  # noqa: BLE001
            print(f"indexnow: batch {idx}/{len(payloads)} unreachable: {err}")
            return 1
        if status not in (200, 202):
            print(f"indexnow: batch {idx}/{len(payloads)} unexpected status {status}")
            return 1
        print(f"indexnow: batch {idx}/{len(payloads)} accepted ({status}, {count} URLs)")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--site", type=Path, default=SITE_DIR)
    ap.add_argument("--base", default=None, help="git base revision for diffing changed site/ URLs")
    ap.add_argument("--all", action="store_true", help="submit every URL in site/sitemap-*.xml")
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()

    key_file = args.site / f"{INDEXNOW_KEY}.txt"
    if not key_file.is_file() or key_file.read_text(encoding="utf-8").strip() != INDEXNOW_KEY:
        print(f"indexnow: missing or mismatched key file {key_file}")
        return 1
    all_urls = collect_sitemap_urls(args.site)
    urls = all_urls if args.all else changed_urls(args.site, args.base, all_urls)
    return submit(build_payloads(urls), dry_run=args.dry_run)


if __name__ == "__main__":
    sys.exit(main())
