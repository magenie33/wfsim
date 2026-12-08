# SPDX-License-Identifier: AGPL-3.0-or-later
"""Offline checks for IndexNow payload generation, key verification, and sitemap lastmod."""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))

import ping_indexnow  # noqa: E402


def main() -> None:
    assert re.fullmatch(r"[0-9a-f]{32}", ping_indexnow.INDEXNOW_KEY), ping_indexnow.INDEXNOW_KEY

    with tempfile.TemporaryDirectory(prefix="wfsim-indexnow-") as td:
        site = Path(td)
        (site / "sitemap.xml").write_text(
            '<?xml version="1.0" encoding="UTF-8"?>\n'
            '<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
            '  <sitemap><loc>https://wfsim.app/sitemap-en.xml</loc><lastmod>2026-12-08</lastmod></sitemap>\n'
            '</sitemapindex>\n',
            encoding="utf-8",
        )
        (site / "sitemap-en.xml").write_text(
            '<?xml version="1.0" encoding="UTF-8"?>\n'
            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
            '  <url><loc>https://wfsim.app/</loc></url>\n'
            '  <url><loc>https://wfsim.app/weapons/Torid</loc></url>\n'
            '  <url><loc>https://wfsim.app/weapons/Torid</loc></url>\n'
            '</urlset>\n',
            encoding="utf-8",
        )

        # Missing key file must fail cleanly.
        missing = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ping_indexnow.py"), "--site", str(site), "--all", "--dry-run"],
            capture_output=True, text=True,
        )
        assert missing.returncode != 0, "missing key file must be rejected"

        # Matching key file succeeds in dry-run and deduplicates URLs.
        (site / f"{ping_indexnow.INDEXNOW_KEY}.txt").write_text(f"{ping_indexnow.INDEXNOW_KEY}\n", encoding="utf-8")
        urls = ping_indexnow.collect_sitemap_urls(site)
        assert urls == ["https://wfsim.app/", "https://wfsim.app/weapons/Torid"], urls
        ok = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ping_indexnow.py"), "--site", str(site), "--all", "--dry-run"],
            capture_output=True, text=True,
        )
        assert ok.returncode == 0 and "2 URLs" in ok.stdout, ok.stdout + ok.stderr

    # Chunking respects the 10,000-URL IndexNow batch limit.
    many = [f"https://wfsim.app/p/{i}" for i in range(10_005)]
    batches = ping_indexnow.build_payloads(many)
    assert [len(b["urlList"]) for b in batches] == [10_000, 5], [len(b["urlList"]) for b in batches]
    assert batches[0]["keyLocation"] == f"https://wfsim.app/{ping_indexnow.INDEXNOW_KEY}.txt"

    # sitemap_lastmod never falls behind the archived board date and returns an ISO date.
    assert ping_indexnow.sitemap_lastmod("2099-01-01") == "2099-01-01"
    fresh = ping_indexnow.sitemap_lastmod("2026-11-07")
    assert re.fullmatch(r"\d{4}-\d{2}-\d{2}", fresh) and fresh >= "2026-12-08", fresh

    print("indexnow checks passed: key guard, url dedup, 10k chunking, and sitemap lastmod")


if __name__ == "__main__":
    main()
