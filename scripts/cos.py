"""Tencent COS: request signing and object upload, in about forty lines.

Shared by `cos_probe.py` (reachability and throughput) and `release_desktop.py`
(the update channel's publish step). Hand-written against COS's own spec rather
than pulled from an SDK, because the release job should not need a dependency
tree to push a few files, and because a signature is the one part of this
pipeline worth being able to read end to end.

Credentials come from `private/cos.json`, which is gitignored:

    { "secret_id": "...", "secret_key": "...",
      "bucket": "wfsim-1388973035", "region": "ap-shanghai" }
"""
import hashlib
import hmac
import json
import pathlib
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
CREDS = ROOT / "private" / "secrets" / "api" / "cos.json"
if not CREDS.exists():
    CREDS = ROOT / "private" / "cos.json"


# THE SAME FOUR VALUES FROM THE ENVIRONMENT, for a runner that has no `private/`
# and must not have a file written to disk to get them. The file wins where it
# exists, because a developer's own bucket should not be overridden by whatever
# is exported in their shell.
ENV = {"secret_id": "COS_SECRET_ID", "secret_key": "COS_SECRET_KEY",
       "bucket": "COS_BUCKET", "region": "COS_REGION"}


def _from_env() -> dict | None:
    import os
    got = {k: os.environ.get(v, "") for k, v in ENV.items()}
    return got if all(got.values()) else None


def configured() -> bool:
    """Is there anywhere to publish TO? Asked so an unconfigured runner can be
    silent and green rather than red for a job nobody asked it to run."""
    return CREDS.exists() or _from_env() is not None


def creds() -> dict:
    if CREDS.exists():
        return json.loads(CREDS.read_text(encoding="utf-8"))
    env = _from_env()
    if env:
        return env
    sys.exit(
        f"missing {CREDS}\n\nCreate it with:\n"
        '  { "secret_id": "...", "secret_key": "...",\n'
        '    "bucket": "wfsim-1388973035", "region": "ap-shanghai" }\n'
        f"…or set {', '.join(ENV.values())} in the environment."
    )


def host(c: dict) -> str:
    return f"{c['bucket']}.cos.{c['region']}.myqcloud.com"


# AN UPLOAD FROM OUTSIDE MAINLAND CHINA GOES THROUGH GLOBAL ACCELERATION
# (`COS_ACCELERATE=1`, set by ship.yml): measured from a runner and from Hetzner,
# a plain PUT to the Shanghai bucket ran ~20 KB/s and a 10 MB one stalled past
# its timeout; accelerated, 30 MB took 4 s. Reads and a mainland machine's
# writes keep the plain host, which costs nothing extra.
def put_host(c: dict) -> str:
    import os
    return f"{c['bucket']}.cos.accelerate.myqcloud.com" if os.environ.get("COS_ACCELERATE") == "1" else host(c)


def sign(method: str, path: str, secret_id: str, secret_key: str, expire: int = 900) -> str:
    """COS `q-sign-algorithm=sha1`. Empty header and param lists — nothing else
    is signed, so the request must not depend on a signed header."""
    now = int(time.time())
    key_time = f"{now - 60};{now + expire}"
    sign_key = hmac.new(secret_key.encode(), key_time.encode(), hashlib.sha1).hexdigest()
    http_string = f"{method.lower()}\n{path}\n\n\n"
    to_sign = "sha1\n" + key_time + "\n" + hashlib.sha1(http_string.encode()).hexdigest() + "\n"
    signature = hmac.new(sign_key.encode(), to_sign.encode(), hashlib.sha1).hexdigest()
    return (
        f"q-sign-algorithm=sha1&q-ak={secret_id}&q-sign-time={key_time}&q-key-time={key_time}"
        f"&q-header-list=&q-url-param-list=&q-signature={signature}"
    )


# The types the update channel actually publishes. `application/wasm` matters:
# a wasm module served as anything else is refused by instantiateStreaming, and
# the client would silently fall back to buffering 5.4 MB twice.
MIME = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json; charset=utf-8",
    ".wasm": "application/wasm",
    ".svg": "image/svg+xml",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".webp": "image/webp",
    ".zip": "application/zip",
    ".sig": "text/plain; charset=utf-8",
}


# A DROPPED CONNECTION IS ASKED AGAIN: a run reaching COS from a hosted runner
# loses one now and then ("Remote end closed connection without response"),
# and a list or a put is safe to repeat. An HTTP answer is final, never retried.
TRIES = 3


def _open(req: urllib.request.Request, timeout: int):
    for tried in range(1, TRIES + 1):
        try:
            return urllib.request.urlopen(req, timeout=timeout)
        except urllib.error.HTTPError:
            raise
        except OSError:
            if tried == TRIES:
                raise
            time.sleep(2 * tried)


def put(c: dict, key: str, body: bytes, content_type: str | None = None) -> int:
    """Upload one object. `key` has no leading slash."""
    url = f"https://{put_host(c)}/{key}"
    req = urllib.request.Request(url, data=body, method="PUT")
    req.add_header("Authorization", sign("put", "/" + key, c["secret_id"], c["secret_key"]))
    ext = "." + key.rsplit(".", 1)[-1] if "." in key else ""
    req.add_header("Content-Type", content_type or MIME.get(ext, "application/octet-stream"))
    try:
        with _open(req, 300) as r:
            return r.status
    except urllib.error.HTTPError as e:
        raise SystemExit(
            f"upload failed for {key}: HTTP {e.code}\n{e.read().decode('utf-8', 'replace')[:600]}"
        ) from e


def get(c: dict, key: str) -> bytes | None:
    """One object's bytes, or None where the bucket has none."""
    req = urllib.request.Request(f"https://{host(c)}/{key}", method="GET")
    req.add_header("Authorization", sign("get", "/" + key, c["secret_id"], c["secret_key"]))
    try:
        with _open(req, 600) as r:
            return r.read()
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        raise SystemExit(f"download failed for {key}: HTTP {e.code}") from e


def delete(c: dict, key: str) -> None:
    """Remove one object; one the bucket does not hold is already removed."""
    req = urllib.request.Request(f"https://{put_host(c)}/{key}", method="DELETE")
    req.add_header("Authorization", sign("delete", "/" + key, c["secret_id"], c["secret_key"]))
    try:
        with _open(req, 60):
            pass
    except urllib.error.HTTPError as e:
        if e.code != 404:
            raise SystemExit(f"delete failed for {key}: HTTP {e.code}") from e


def head(c: dict, key: str) -> int | None:
    """Object size if it exists, else None."""
    url = f"https://{host(c)}/{key}"
    req = urllib.request.Request(url, method="HEAD")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return int(r.headers.get("Content-Length", 0))
    except urllib.error.HTTPError:
        return None
    except OSError:
        return None


def list_keys(c: dict, prefix: str = "") -> set[str]:
    """Every object key under `prefix`, in as few requests as COS allows.

    ONE LIST BEATS N HEADS, and by a lot: asking whether each of 764 blobs
    already exists took 4m35s of round trips, where listing them all takes two
    requests and about a second. It is the same question — the release step
    only needs to know which content the bucket already holds — asked in the
    shape the API is good at.
    """
    import xml.etree.ElementTree as ET

    keys: set[str] = set()
    marker = ""
    while True:
        q = f"?prefix={urllib.parse.quote(prefix)}&max-keys=1000"
        if marker:
            q += f"&marker={urllib.parse.quote(marker)}"
        req = urllib.request.Request(f"https://{host(c)}/{q}", method="GET")
        req.add_header("Authorization", sign("get", "/", c["secret_id"], c["secret_key"]))
        try:
            with _open(req, 120) as r:
                body = r.read()
        except urllib.error.HTTPError as e:
            raise SystemExit(
                f"list failed: HTTP {e.code}\n{e.read().decode('utf-8', 'replace')[:600]}"
            ) from e
        root = ET.fromstring(body)
        # COS returns the S3-style listing without a namespace.
        page = [k.text for k in root.iter("Key") if k.text]
        keys.update(page)
        truncated = (root.findtext("IsTruncated") or "false").lower() == "true"
        if not truncated or not page:
            return keys
        marker = root.findtext("NextMarker") or page[-1]
