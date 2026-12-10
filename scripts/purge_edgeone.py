#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Invalidate EdgeOne cached HTML after a release publishes.

Reads TENCENTCLOUD_SECRET_ID, TENCENTCLOUD_SECRET_KEY and EDGEONE_ZONE_ID
(defaulting to private/secrets/api/edgeone.env when run locally). Exits 0
with a notice when credentials or zone id are absent.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import hmac
import json
import os
from pathlib import Path
import sys
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parent.parent
LOCAL_ENV = ROOT / "private" / "secrets" / "api" / "edgeone.env"
HOST = "teo.tencentcloudapi.com"
SERVICE = "teo"
VERSION = "2022-09-01"
DEFAULT_TARGETS = ("wfsim.app", "www.wfsim.app")


def load_env(path: Path) -> dict[str, str]:
    if not path.is_file():
        return {}
    out: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        out[key.strip()] = value.strip().strip("'\"")
    return out


def sign_request(secret_id: str, secret_key: str, action: str, payload: dict) -> urllib.request.Request:
    timestamp = int(time.time())
    date = datetime.datetime.fromtimestamp(timestamp, datetime.timezone.utc).strftime("%Y-%m-%d")
    body = json.dumps(payload, separators=(",", ":"))
    canonical_headers = f"content-type:application/json; charset=utf-8\nhost:{HOST}\nx-tc-action:{action.lower()}\n"
    signed_headers = "content-type;host;x-tc-action"
    canonical_request = (
        f"POST\n/\n\n{canonical_headers}\n{signed_headers}\n"
        f"{hashlib.sha256(body.encode('utf-8')).hexdigest()}"
    )
    scope = f"{date}/{SERVICE}/tc3_request"
    string_to_sign = (
        f"TC3-HMAC-SHA256\n{timestamp}\n{scope}\n"
        f"{hashlib.sha256(canonical_request.encode('utf-8')).hexdigest()}"
    )

    def hmac_sha256(key: bytes, msg: str) -> bytes:
        return hmac.new(key, msg.encode("utf-8"), hashlib.sha256).digest()

    signing_key = hmac_sha256(
        hmac_sha256(hmac_sha256(f"TC3{secret_key}".encode("utf-8"), date), SERVICE),
        "tc3_request",
    )
    signature = hmac.new(signing_key, string_to_sign.encode("utf-8"), hashlib.sha256).hexdigest()
    auth = f"TC3-HMAC-SHA256 Credential={secret_id}/{scope}, SignedHeaders={signed_headers}, Signature={signature}"
    return urllib.request.Request(
        f"https://{HOST}",
        data=body.encode("utf-8"),
        headers={
            "Authorization": auth,
            "Content-Type": "application/json; charset=utf-8",
            "Host": HOST,
            "X-TC-Action": action,
            "X-TC-Timestamp": str(timestamp),
            "X-TC-Version": VERSION,
        },
    )


def build_payload(zone_id: str, targets: list[str]) -> dict:
    # Invalidate marks cached HTML stale so unchanged immutable assets revalidate cheaply via ETag.
    return {
        "ZoneId": zone_id,
        "Type": "purge_host",
        "Method": "invalidate",
        "Targets": targets,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Invalidate EdgeOne cached documents after deploy.")
    parser.add_argument("--zone-id", default="", help="EdgeOne zone id (overrides EDGEONE_ZONE_ID).")
    parser.add_argument("--target", action="append", default=[], help="Host to invalidate (repeatable).")
    parser.add_argument("--dry-run", action="store_true", help="Print the payload without calling EdgeOne.")
    args = parser.parse_args()

    local = load_env(LOCAL_ENV)
    secret_id = os.environ.get("TENCENTCLOUD_SECRET_ID") or local.get("TENCENTCLOUD_SECRET_ID", "")
    secret_key = os.environ.get("TENCENTCLOUD_SECRET_KEY") or local.get("TENCENTCLOUD_SECRET_KEY", "")
    zone_id = args.zone_id or os.environ.get("EDGEONE_ZONE_ID") or local.get("EDGEONE_ZONE_ID", "")
    targets = args.target or list(DEFAULT_TARGETS)
    payload = build_payload(zone_id, targets)

    if args.dry_run:
        print(json.dumps(payload, sort_keys=True))
        return 0
    if not (secret_id and secret_key and zone_id):
        print("purge_edgeone: skipped (missing EDGEONE_ZONE_ID or Tencent Cloud credentials)")
        return 0

    req = sign_request(secret_id, secret_key, "CreatePurgeTask", payload)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            data = json.loads(resp.read().decode("utf-8"))
    except (urllib.error.URLError, TimeoutError, ValueError) as exc:
        print(f"purge_edgeone: failed ({exc})", file=sys.stderr)
        return 1

    response = data.get("Response") or {}
    if "Error" in response:
        err = response["Error"]
        print(f"purge_edgeone: API error {err.get('Code')}: {err.get('Message')}", file=sys.stderr)
        return 1
    print(f"purge_edgeone: submitted JobId={response.get('JobId')} targets={','.join(targets)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
