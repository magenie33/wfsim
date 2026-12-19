#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""THE ENGINE AS A LIBRARY FOR EVERY CLIENT, published beside the desktop channel.

    python scripts/release_engine_lib.py [--stage] [--dry-run]

A third-party client loads the library the served engine was built into rather
than building its own, so an engine that moves every day costs it a download,
never a rebuild (docs/CLIENTS.md §"The official engine library"). One library
per target, each under its own digest in `engine/<engine>/`, and
`engine/<engine>.json` naming them — signed with the update key the desktop
shell verifies, one object carrying its own signature as `channel.json` does —
then `engine/latest.json`, the same object, last.

STAGED BEFORE THE SITE (`--stage`): `ship.py` publishes the library and its
`engine/<engine>.json` before the push that serves the engine, so a client told
the new engine finds its library already there; `latest.json` moves after the
push, so it never names an engine the site does not serve yet.

BUILT ONLY FOR AN ENGINE NOT YET PUBLISHED: the Windows library is the one
`desktop/payload/native/` holds for this engine; the Linux one is built in
Docker on Debian bullseye, so it loads on any glibc from 2.31. CI builds Linux
and macOS slices beside validation; ship downloads them from that exact run
under `target/engine-lib/`, and checks their release identities and digests.
An absent Linux artifact falls back to Docker during publishing.
RCS requires a verified aarch64-macos library before the site advances.
An existing pointer gains missing checked targets without replacing other entries.

ITS DATA TRAVELS BESIDE IT (abi 2): the official data pack the site serves,
under `engine/<engine>/`, signed in the same body as `data`, and installed
by a client before the first call (docs/CLIENTS.md §"The official data pack").
"""
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys
import urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import cos  # noqa: E402
import data_packs  # noqa: E402
import native_artifact  # noqa: E402
from release_desktop import updatekit  # noqa: E402
from ship_bot import toolchain  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
NATIVE = ROOT / "desktop" / "payload" / "native"
OUT = ROOT / "target" / "engine-lib"


LINUX_PLATFORMS = {"x86_64": "linux/amd64", "aarch64": "linux/arm64"}


def linux_library(arch: str = "x86_64", *, prebuilt: bool = True) -> bytes | None:
    """`libwfsim_native.so` for one Linux arch (`x86_64` or `aarch64`), or None with the reason said."""
    platform_arg = LINUX_PLATFORMS.get(arch)
    if not platform_arg:
        print(f"engine library: unsupported Linux arch {arch}")
        return None
    if prebuilt:
        try:
            release = json.loads((ROOT / "site/release.json").read_text(encoding="utf-8"))
            candidates = [OUT / "linux" / arch / "libwfsim_native.so"]
            if arch == "x86_64":
                candidates.append(OUT / "linux/libwfsim_native.so")
            for candidate in candidates:
                body = native_artifact.load(candidate, release)
                if body is not None:
                    print(f"engine library: checked {arch}-linux CI artifact")
                    return body
        except (OSError, ValueError, KeyError) as error:
            print(f"engine library: invalid {arch}-linux CI artifact — {error}; using wasm")
            return None
    if subprocess.run(["docker", "version"], capture_output=True).returncode != 0:
        print(f"engine library: Docker is not running — no {arch}-linux library this time")
        return None
    out_dir = OUT / "linux" / arch
    out_dir.mkdir(parents=True, exist_ok=True)
    r = subprocess.run(["docker", "run", "--rm", f"--platform={platform_arg}", "-v", f"{ROOT}:/src:ro", "-v", f"{out_dir}:/out",
                        "-v", f"wfsim-lib-target-{arch}:/target", "-v", "wfsim-cargo-reg:/usr/local/cargo/registry",
                        "-e", "CARGO_TARGET_DIR=/target",
                        *(["-e", "WFSIM_DATA_APART=1"] if data_packs.apart() else []),
                        "-w", "/src", f"rust:{toolchain()}-bullseye", "bash", "-c",
                        "cargo build --release --locked -p wfsim-native && cp /target/release/libwfsim_native.so /out/"],
                       cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if r.returncode != 0:
        print(f"engine library: the {arch}-linux build failed — {r.stderr.strip()[-400:]}")
        return None
    return (out_dir / "libwfsim_native.so").read_bytes()


def linux_libraries(*, prebuilt_only: bool = False) -> dict:
    """Checked Linux slices (`x86_64-linux` and `aarch64-linux`)."""
    libs = {}
    release = json.loads((ROOT / "site/release.json").read_text(encoding="utf-8"))
    for arch in ("x86_64", "aarch64"):
        candidates = [OUT / "linux" / arch / "libwfsim_native.so"]
        if arch == "x86_64":
            candidates.append(OUT / "linux/libwfsim_native.so")
        body = None
        for candidate in candidates:
            try:
                body = native_artifact.load(candidate, release)
            except (OSError, ValueError, KeyError) as error:
                print(f"engine library: invalid {arch}-linux CI artifact — {error}; using wasm")
                body = None
                break
            if body is not None:
                print(f"engine library: checked {arch}-linux CI artifact")
                break
        if body is None and not prebuilt_only and arch == "x86_64":
            body = linux_library(arch, prebuilt=False)
        if body is not None:
            libs[f"{arch}-linux"] = ("so", body)
        else:
            print(f"engine library: no {arch}-linux library this time")
    return libs


def signed(body: str) -> bytes:
    """`{sig, signed}`: the body and its signature as one object, so a reader
    never meets a new body beside an old signature."""
    OUT.mkdir(parents=True, exist_ok=True)
    f = OUT / "engine-body.json"
    f.write_text(body, encoding="utf-8", newline="")
    updatekit("sign", str(f))
    sig = (OUT / "engine-body.json.sig").read_text(encoding="utf-8").strip()
    return json.dumps({"sig": sig, "signed": body}, ensure_ascii=False, separators=(",", ":")).encode("utf-8")


def macos_libraries() -> dict:
    """CI's macOS slices, each held to the checked wasm on its own architecture."""
    libs = {}
    release = json.loads((ROOT / "site/release.json").read_text(encoding="utf-8"))
    for arch in ("aarch64", "x86_64"):
        mac = OUT / "macos" / arch / "libwfsim_native.dylib"
        try:
            body = native_artifact.load(mac, release)
        except (OSError, ValueError, KeyError) as error:
            print(f"engine library: invalid {arch}-macos CI artifact — {error}")
            continue
        if body is not None:
            libs[f"{arch}-macos"] = ("dylib", body)
        else:
            print(f"engine library: no {arch}-macos library this time")
    return libs


def upload(c, engine: str, libs: dict, dry: bool) -> dict:
    files = {}
    for target, (ext, body) in libs.items():
        sha = hashlib.sha256(body).hexdigest()
        path = f"engine/{engine}/wfsim_engine-{target}.{sha[:12]}.{ext}"
        if not dry:
            cos.put(c, path, body, "application/octet-stream")
        files[target] = {"path": path, "sha256": sha, "size": len(body)}
        print(f"engine library {target}: {len(body) / 1e6:.1f} MB")
    return files


REFERENCE = "aarch64-macos"


def public_bytes(c, path: str) -> bytes:
    with urllib.request.urlopen(f"https://{cos.host(c)}/{path}", timeout=90) as response:
        return response.read()


def verified(engine: str, pointer: bytes) -> dict:
    checked = subprocess.run(["node", "scripts/signed_engine.mjs", engine], cwd=ROOT, input=pointer,
                             stdout=subprocess.PIPE, check=True)
    return json.loads(checked.stdout)


def publish_pointer(c, engine: str, body: dict, stage: bool, pointer: bytes | None = None) -> None:
    """Check the public RCS binary before advancing either signed pointer."""
    entry = body["files"].get(REFERENCE)
    error = f"engine {engine}: required {REFERENCE} library"
    if not entry:
        sys.exit(f"{error} missing — supply a checked CI artifact")
    path = entry.get("path", "")
    if not path.startswith(f"engine/{engine}/") or ".." in path:
        sys.exit(f"{error} has an invalid path")
    try:
        data = public_bytes(c, path)
    except OSError as exc:
        sys.exit(f"{error} unavailable: {exc}")
    if len(data) != entry.get("size") or hashlib.sha256(data).hexdigest() != entry.get("sha256"):
        sys.exit(f"{error} size or SHA-256 mismatch")
    if pointer is None:
        pointer = signed(json.dumps(body, ensure_ascii=False, separators=(",", ":"), sort_keys=True))
        if verified(engine, pointer) != body:
            sys.exit(f"engine {engine}: signed library manifest differs from the checked manifest")
        key = f"engine/{engine}.json"
        cos.put(c, key, pointer, "application/json; charset=utf-8")
        if public_bytes(c, key) != pointer:
            sys.exit(f"engine {engine}: published library manifest differs from the signed manifest")
    if not stage:
        cos.put(c, "engine/latest.json", pointer, "application/json; charset=utf-8")


def publish_existing(c, engine: str, stage: bool) -> None:
    """Carry the verified pointer forward, adding checked native targets when available."""
    pointer = public_bytes(c, f"engine/{engine}.json")
    body = verified(engine, pointer)
    new = {t: lib for t, lib in {**macos_libraries(), **linux_libraries(prebuilt_only=True)}.items() if t not in body["files"]}
    if new:
        body["files"].update(upload(c, engine, new, False))
    publish_pointer(c, engine, body, stage, None if new else pointer)
    if new:
        print(f"engine library {engine}: gained {', '.join(new)}")


def ci_source(commit: str, env) -> dict:
    source, run = env.get("WFSIM_RELEASE_SOURCE"), env.get("WFSIM_RELEASE_RUN")
    if not source and not run:
        return {}
    short = commit.removesuffix("+")
    if (not re.fullmatch(r"[0-9a-f]{7,40}", short) or not re.fullmatch(r"[0-9a-f]{40}", source or "")
            or not source.startswith(short) or not re.fullmatch(r"[1-9][0-9]*", run or "")):
        raise ValueError("engine manifest and selected CI source differ")
    return {"ci": {"sha": source, "run": run}}


def main() -> None:
    dry, stage = "--dry-run" in sys.argv, "--stage" in sys.argv
    release = json.loads((ROOT / "site" / "release.json").read_text(encoding="utf-8"))
    engine, commit = release["engine"], release["commit"]
    provenance = ci_source(commit, os.environ)
    c = None if dry else cos.creds()
    if not dry and cos.head(c, f"engine/{engine}.json") is not None:
        publish_existing(c, engine, stage)
        return
    libs = {}
    named = json.loads((NATIVE / "engine.json").read_text(encoding="utf-8")) if (NATIVE / "engine.json").is_file() else {}
    if named.get("engine") == engine and (NATIVE / str(named.get("file"))).is_file():
        libs["x86_64-windows"] = ("dll", (NATIVE / named["file"]).read_bytes())
    libs.update(macos_libraries())
    if not dry and REFERENCE not in libs:
        sys.exit(f"engine {engine}: required {REFERENCE} library missing — supply a checked CI artifact")
    libs.update(linux_libraries(prebuilt_only=dry))
    if not libs:
        print(f"engine library {engine}: nothing built — not published")
        return
    files = upload(c, engine, libs, dry)
    data_name = f"pack.data.{release['data']}.json"
    pack = (ROOT / "site" / "pkg" / data_name).read_bytes()
    data = {"path": f"engine/{engine}/{data_name}", "sha256": hashlib.sha256(pack).hexdigest(), "size": len(pack)}
    if not dry:
        cos.put(c, data["path"], pack, "application/json; charset=utf-8")
    print(f"engine library data: {data_name}, {len(pack) / 1e6:.1f} MB")
    if not dry:
        body = {"engine": engine, "commit": commit, "abi": 2, "files": files, "data": data, **provenance}
        publish_pointer(c, engine, body, stage)
    print(f"engine library {engine}: {', '.join(files)}" + ("  [DRY RUN — nothing uploaded]" if dry else ""))


if __name__ == "__main__":
    main()
