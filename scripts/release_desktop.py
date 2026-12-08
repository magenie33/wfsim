#!/usr/bin/env python3
"""Publish a desktop update: manifest, signature, blobs, source archive.

WHAT A PUBLISH IS. The client compares a signed manifest with the one
describing its own `current/` and fetches whatever differs. So publishing is:
upload every file the manifest names that the bucket does not already hold,
then replace the manifest. The manifest is written LAST — until it changes, no
client is looking at the new blobs, so a half-finished upload is invisible
rather than broken.

CONTENT-ADDRESSED STORAGE. Files live at `blob/<sha256>`, not under a version
directory. Each distinct file is stored once for ever, a release uploads only
what is genuinely new (a typical one: the wasm module and `app.js`, ~1.5 MB out
of 29), and a reader who skipped ten versions still downloads only the files
they are actually missing.

THE FILE LIST IS NOT REPEATED HERE. `desktop/build.rs` declares it and writes
the manifest it built to `desktop/target/payload-manifest.json`; this reads that
back. Two hand-maintained lists that must agree eventually will not.

SOURCE GOES WITH IT. AGPL-3.0 requires the corresponding source to be offered
from the same place as the binary, so `source.zip` is published beside the
manifest on every release and the client's About panel links to the one matching
the version it is running. That also means the network drive only ever needs the
installer once — see docs/DESKTOP.md.

Usage:
    python scripts/release_desktop.py [--dry-run]
"""
import hashlib
import json
import os
import pathlib
import subprocess
import sys
import zipfile
import io

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import cos  # noqa: E402
import payload_manifest  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
BUILT_MANIFEST = ROOT / "desktop" / "target" / "payload-manifest.json"

# Where clients look, in order. Written INTO the manifest so the channel can be
# moved without shipping a new shell — a client adopts the list it is served.
SOURCES = [
    "https://wfsim-1388973035.cos.ap-shanghai.myqcloud.com",
    "https://wfsim.app",
]


def updatekit(*args: str) -> None:
    cargo = pathlib.Path.home() / ".cargo" / "bin" / "cargo.exe"
    exe = str(cargo) if cargo.exists() else "cargo"
    # UTF-8, NOT THE LOCALE. `text=True` alone decodes with the console codepage,
    # which on a Chinese Windows is GBK — and cargo emits UTF-8. The mismatch
    # raises inside the reader thread, so `stdout` and `stderr` arrive as None
    # and the failure below reports the word "None" instead of the error. An
    # error path that destroys the error is worse than no error path.
    prepared = os.environ.get("WFSIM_UPDATEKIT")
    command = [prepared, *args] if prepared else [exe, "run", "--quiet", "--manifest-path", str(ROOT / "desktop" / "Cargo.toml"),
                                                "--example", "updatekit", "--", *args]
    environment = dict(os.environ)
    if prepared:
        key_path = ROOT / "private/secrets/signing/wfsim_update_key"
        environment["WFSIM_UPDATE_KEY_PATH"] = str(key_path if key_path.exists() else ROOT / "private/wfsim_update_key")
    r = subprocess.run(
        command, env=environment,
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if r.returncode != 0:
        sys.exit(f"updatekit {' '.join(args)} failed:\n{r.stdout}\n{r.stderr}")
    print(r.stdout.strip())


def source_zip() -> bytes:
    """The repository as AGPL requires it, minus what is generated.

    `site/` and `desktop/payload/` are build products of this very tree, 80 MB
    of them; shipping them as "source" would be both wrong and enormous.
    Everything needed to rebuild them is here.
    """
    tracked = subprocess.run(
        ["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.split("\n")
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for rel in tracked:
            rel = rel.strip()
            if not rel or rel.startswith(("site/", "vendor/", "desktop/payload/")):
                continue
            p = ROOT / rel
            if p.is_file():
                z.write(p, f"wfsim/{rel}")
    return buf.getvalue()


def main() -> None:
    dry = "--dry-run" in sys.argv

    if not BUILT_MANIFEST.exists():
        sys.exit(
            f"missing {BUILT_MANIFEST}\n"
            "Build the shell first so it can declare the payload:\n"
            "  cargo build --manifest-path desktop/Cargo.toml"
        )
    manifest = json.loads(BUILT_MANIFEST.read_text(encoding="utf-8"))
    manifest["sources"] = SOURCES
    version = manifest["version"]
    files = manifest["files"]
    print(f"version {version}: {len(files)} files, "
          f"{sum(f['n'] for f in files) / 1e6:.1f} MB total")

    c = cos.creds()
    print(f"bucket  {cos.host(c)}\n")

    # 1. blobs. Skipped when the bucket already holds that exact content, which
    #    after the first release is almost all of them. ONE list rather than a
    #    HEAD per file: 764 round trips was four and a half minutes of a publish
    #    that uploads 1.5 MB.
    have = cos.list_keys(c, "blob/")
    print(f"bucket holds {len(have)} blobs")
    new, kept, sent = 0, 0, 0
    for f in files:
        key = f"blob/{f['h']}"
        if key in have:
            kept += 1
            continue
        body = payload_manifest.source(f["p"]).read_bytes()
        if hashlib.sha256(body).hexdigest() != f["h"]:
            sys.exit(f"{f['p']} does not match the manifest — rebuild the shell")
        if not dry:
            cos.put(c, key, body, cos.MIME.get("." + f["p"].rsplit(".", 1)[-1]))
        new += 1
        sent += len(body)
    print(f"blobs   {new} uploaded ({sent / 1e6:.2f} MB), {kept} already present")

    # 2. source archive, named by version so the About panel can link the exact
    #    tree the reader is running.
    src = source_zip()
    if not dry:
        cos.put(c, f"src/{version}/source.zip", src, "application/zip")
        cos.put(c, "src/source.zip", src, "application/zip")
    print(f"source  source.zip {len(src) / 1e6:.2f} MB")

    # 3. the manifest, signed, LAST. Until this lands no client sees any of the
    #    above; once it lands, everything it references is already there.
    body = json.dumps(manifest, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    out = ROOT / "desktop" / "target" / "manifest.json"
    out.write_bytes(body)
    updatekit("sign", str(out))
    sig = (out.parent / "manifest.json.sig").read_bytes()
    digest = hashlib.sha256(body).hexdigest()

    # THE MANIFEST, ADDRESSED BY ITS OWN DIGEST. Immutable, so it is cacheable
    # for ever and a client that verified a digest can check that what came back
    # is the thing it verified.
    if not dry:
        cos.put(c, f"manifest/{digest}.json", body, "application/json; charset=utf-8")

    # 4. THE POINTER, which is what a current client actually reads.
    #
    # ONE OBJECT CARRYING ITS OWN SIGNATURE. `manifest.json` and its detached
    # `.sig` are two mutable objects fetched separately, so a client reading
    # between the two puts of a publish gets a new manifest beside an old
    # signature and is told its update FAILED VERIFICATION — an alarming
    # message for a publish landing mid-fetch. A pointer cannot be torn.
    signed = json.dumps(
        {"manifest": digest, "release": site_release(), "version": version,
         "sources": SOURCES},
        ensure_ascii=False, separators=(",", ":"), sort_keys=True,
    )
    ptr = ROOT / "desktop" / "target" / "channel-body.json"
    ptr.write_text(signed, encoding="utf-8", newline="")
    updatekit("sign", str(ptr))
    ptr_sig = (ptr.parent / "channel-body.json.sig").read_text(encoding="utf-8").strip()
    pointer = json.dumps({"sig": ptr_sig, "signed": signed},
                         ensure_ascii=False, separators=(",", ":")).encode("utf-8")

    if not dry:
        cos.put(c, "manifest.json", body, "application/json; charset=utf-8")
        cos.put(c, "manifest.json.sig", sig, "text/plain; charset=utf-8")
        # THE POINTER GOES LAST OF ALL. It is the only object a current client
        # consults, so nothing it names may be missing by the time it lands.
        cos.put(c, "channel.json", pointer, "application/json; charset=utf-8")
    print(f"manifest {len(body)} bytes, signed — {digest[:12]}")
    print(f"pointer  {len(pointer)} bytes, signed"
          + ("  [DRY RUN — nothing uploaded]" if dry else ""))
    print(f"\nlive at {SOURCES[0]}/channel.json")


def site_release() -> str:
    """WHICH RELEASE these files are, as `site/release.json` computed it.

    The manifest's digest names the exact FILE SET a client must hold; this
    names the CODE, which is the identifier that is comparable across shells
    that ship different art — docs/DISTRIBUTION.md §Identity. Absent on a tree
    whose `site/` predates the stamp, and an empty string says so rather than
    inventing one.
    """
    f = SITE / "release.json"
    if not f.exists():
        return ""
    return json.loads(f.read_text(encoding="utf-8")).get("release", "")


if __name__ == "__main__":
    main()
