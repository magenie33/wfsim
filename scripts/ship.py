#!/usr/bin/env python3
"""Ship a release: `site/` and the desktop channel, from one tree, in one act.

THE DESKTOP CLIENT IS THE SITE, and the promise is exact — same files, same
bugs. Two publish paths made that a promise nobody could keep: pushing `main`
deploys `site/` by itself while the channel waits for a command run by hand, so
a week of pushes reached the web and none of them reached an installed client.

So there is ONE command. It builds `site/`, rebuilds the payload that declares
what the client gets, commits, pushes, publishes the channel, deploys the MCP
server (`mcp/`, which bundles the same engine) and the QQ bot (`ship_bot.py`,
the same engine again) — and then VERIFIES, by fetching the manifest it just
published and hashing every file it names against `site/`. A mirror that is only
promised drifts; this one is read back, and the MCP server and the bot are each
asked which engine they run.

    python scripts/ship.py              # build, commit, push, publish, verify
    python scripts/ship.py --dry-run    # every build, neither publish
    python scripts/ship.py --verify     # only: do the two agree right now?
    python scripts/ship.py --no-push    # publish the channel, leave git alone
    python scripts/ship.py --no-bot     # everything but the QQ bot, said out loud
    python scripts/ship.py --built      # site/ is already built (CI's artifact): publish it

RUN BY `.github/workflows/ship.yml` once CI passes on main, the keys its
secrets; by hand only where that workflow cannot (docs/DISTRIBUTION.md).

A DIRTY TREE IS REFUSED, because what ships would then be in no commit and no
later checkout could reproduce it. `--dirty` says so out loud.
"""
import argparse
import hashlib
import http.client
import json
import os
import pathlib
import re
import shutil
import socket
import ssl
import subprocess
import sys
import urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
BUILT_MANIFEST = ROOT / "desktop" / "target" / "payload-manifest.json"
# The first source in `release_desktop.SOURCES`, which is where a client looks
# first and therefore what "published" means.
CHANNEL = "https://wfsim-1388973035.cos.ap-shanghai.myqcloud.com"
# The MCP server, and the file naming the engine it must be running.
MCP = "https://mcp.wfsim.app/mcp"
MCP_ENGINE = ROOT / "mcp" / "engine.js"
# PINNED: the release job holds the signing key, and an unpinned `npx wrangler`
# runs whatever the registry serves that minute.
WRANGLER = "wrangler@4.151.0"


def cargo() -> str:
    exe = pathlib.Path.home() / ".cargo" / "bin" / "cargo.exe"
    return str(exe) if exe.exists() else "cargo"


def run(*cmd: str) -> None:
    print(f"\n$ {' '.join(cmd)}", flush=True)
    r = subprocess.run(cmd, cwd=ROOT)
    if r.returncode != 0:
        sys.exit(f"ship: `{cmd[0]}` failed ({r.returncode}) — nothing after this ran")


def git(*a: str) -> str:
    return subprocess.run(
        ("git", *a), cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.strip()


def verify(bot: bool = True) -> int:
    """Hash every file the LIVE manifest names against `site/` and
    `desktop/payload/`, the two places a payload path is read from.

    The manifest is fetched rather than read off disk: what a client sees is
    the bucket's copy, and a local file that was never uploaded looks identical
    to one that was.
    """
    with urllib.request.urlopen(f"{CHANNEL}/manifest.json", timeout=60) as r:
        live = json.loads(r.read())
    import payload_manifest  # noqa: E402
    bad = []
    for e in live["files"]:
        f = payload_manifest.source(e["p"])
        if not f.exists() or hashlib.sha256(f.read_bytes()).hexdigest() != e["h"]:
            bad.append(e["p"])
    head = git("rev-parse", "--short=8", "HEAD")
    print(f"\nchannel {live['version']}: {len(live['files'])} files   HEAD {head}")
    if bad:
        print(f"MIRROR BROKEN — {len(bad)} file(s) differ from what this tree built:")
        for p in bad[:10]:
            print(f"  {p}")
        return 1
    print("mirror ok — every file the channel names is the file this tree built")
    if verify_entrances():
        return 1
    if verify_mcp():
        return 1
    if not bot:
        print("bot not checked (--no-bot)")
        return 0
    import ship_bot  # noqa: E402
    return ship_bot.verify()


def _https_probe(host: str, path: str, *, method: str = "GET", body: bytes | None = None,
                 ip: str | None = None, timeout: int = 30) -> tuple[int, bytes]:
    """Send one HTTPS request to `host`, optionally pinned to a specific IP with SNI."""
    ctx = ssl.create_default_context()
    headers = {"host": host, "user-agent": "wfsim-ship"}
    if body is not None:
        headers["content-type"] = "application/json"
        headers["origin"] = f"https://{host}"
    conn = http.client.HTTPSConnection(ip or host, 443, timeout=timeout, context=ctx)
    if ip:
        sock = socket.create_connection((ip, 443), timeout=timeout)
        conn.sock = ctx.wrap_socket(sock, server_hostname=host)
    try:
        conn.request(method, path, body=body, headers=headers)
        resp = conn.getresponse()
        return resp.status, resp.read(8192)
    finally:
        conn.close()


def _resolve_alidns_a(host: str, timeout: int = 10) -> str | None:
    req = urllib.request.Request(
        f"https://dns.alidns.com/resolve?name={host}&type=A",
        headers={"user-agent": "wfsim-ship"},
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            data = json.loads(r.read())
    except Exception:  # noqa: BLE001 — optional GeoDNS entrance lookup
        return None
    for ans in data.get("Answer") or []:
        if ans.get("type") == 1 and re.fullmatch(r"\d+\.\d+\.\d+\.\d+", ans.get("data", "")):
            return ans["data"]
    return None


def verify_entrances() -> int:
    """Confirm each public entrance serves this release and forwards POST bodies cleanly."""
    rel_file = SITE / "release.json"
    want = json.loads(rel_file.read_text(encoding="utf-8")).get("release") if rel_file.exists() else None
    targets: list[tuple[str, str, str | None]] = [("wfsim.app", "wfsim.app", None)]
    eo_ip = _resolve_alidns_a("wfsim.app")
    if eo_ip:
        targets.append((f"wfsim.app@{eo_ip}", "wfsim.app", eo_ip))
    targets.append(("cn.wfsim.app", "cn.wfsim.app", None))
    for label, host, ip in targets:
        try:
            st, raw = _https_probe(host, "/release.json", ip=ip)
            got = json.loads(raw).get("release") if st == 200 else None
        except Exception as e:  # noqa: BLE001 — any failure is not verified
            print(f"ENTRANCE UNREACHABLE — {label} /release.json: {e}")
            return 1
        if st != 200 or (want and got != want):
            print(f"ENTRANCE STALE — {label} /release.json returned HTTP {st} release={got}, expected {want}")
            return 1
        try:
            pst, pbody = _https_probe(host, "/api/e", method="POST", body=b"{}", ip=ip)
        except Exception as e:  # noqa: BLE001 — any failure is not verified
            print(f"ENTRANCE POST FAILED — {label} POST /api/e: {e}")
            return 1
        if pst != 400:
            snippet = pbody.decode("utf-8", errors="replace").strip()[:120]
            print(f"ENTRANCE POST BROKEN — {label} POST /api/e returned HTTP {pst} ({snippet!r}), expected 400")
            return 1
        print(f"entrance ok — {label} release {got} and POST /api/e forwarded (400)")
    return 0


def verify_mcp() -> int:
    """Ask the MCP server which engine it runs, against the one `site/` serves.

    It is deployed apart from the site, so it can lag it silently: an agent
    would then read last release's numbers from a server that still answers."""
    want = re.search(r'ENGINE_DIGEST = "(\w+)"', MCP_ENGINE.read_text(encoding="utf-8")).group(1)
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "ship", "version": "0"}}})
    # A UA OF ITS OWN: the zone's browser integrity check refuses urllib's.
    req = urllib.request.Request(MCP, data=body.encode(),
                                 headers={"content-type": "application/json", "user-agent": "wfsim-ship"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            got = json.loads(r.read())["result"]["serverInfo"]["version"]
    except Exception as e:  # noqa: BLE001 — any failure is the answer "not verified"
        print(f"MCP UNREACHABLE — {MCP}: {e}")
        return 1
    if got != want:
        print(f"MCP STALE — it runs engine {got}, site/ serves {want}")
        return 1
    print(f"mcp ok — {MCP} runs engine {got}, the one site/ serves")
    return 0


def prepare_desktop() -> None:
    import release_stage
    import payload_manifest
    prepared = release_stage.promote("desktop", BUILT_MANIFEST.parent)
    # Validate every supplied component before any push or production write.
    release_stage.promote("live", ROOT / "target/live-linux")
    if not prepared:
        os.environ.pop("WFSIM_UPDATEKIT", None)
        run(cargo(), "build", "--locked", "--manifest-path", str(ROOT / "desktop/Cargo.toml"))
    version = os.environ["WFSIM_RELEASE_SOURCE"][:8] if prepared else None
    if not BUILT_MANIFEST.exists() or payload_manifest.build(version_override=version) != BUILT_MANIFEST.read_bytes():
        sys.exit("ship: desktop/build.rs and Python describe different payloads")
    if prepared:
        os.environ["WFSIM_UPDATEKIT"] = str(BUILT_MANIFEST.parent / "updatekit")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--no-push", action="store_true")
    ap.add_argument("--dirty", action="store_true")
    ap.add_argument("--no-bot", action="store_true")
    ap.add_argument("--built", action="store_true")
    args = ap.parse_args()

    if args.verify:
        sys.exit(verify(bot=not args.no_bot))

    # `site/` and `desktop/payload/` are build products and expected to differ;
    # anything else means the tree holds work that no commit records.
    #
    # NOT `git()`, which strips: a porcelain line BEGINS with its two status
    # columns, so stripping the block eats the first line's leading space and
    # shifts exactly one path by one character — which is enough to make
    # `site/app.js` look like a file outside `site/`.
    porcelain = subprocess.run(
        ("git", "status", "--porcelain"), cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout
    dirty = [ln[2:].strip() for ln in porcelain.splitlines() if ln.strip()]
    unrecorded = [p for p in dirty if not p.startswith(("site/", "desktop/payload/")) and p != "mcp/engine.js"]
    if unrecorded and not args.dirty:
        print("ship: the tree carries changes outside site/ and desktop/payload/:")
        for p in unrecorded[:20]:
            print(f"  {p}")
        sys.exit(
            "\nCommit them first — what ships has to be a tree somebody can check "
            "out again.\nPass --dirty to publish anyway."
        )

    # BUILT ALREADY (`--built`): CI's `site` job built and checked this tree's
    # site/, and ship.yml laid it here — all but the board, the bots', which is
    # made the roster's shape and stamped again over what this checkout holds.
    if args.built:
        run(sys.executable, str(ROOT / "scripts" / "build_site_app.py"), "--board-files")
    else:
        run(sys.executable, str(ROOT / "scripts" / "build_site_app.py"))
    prepare_desktop()

    release = [sys.executable, str(ROOT / "scripts" / "release_desktop.py")]
    if args.dry_run:
        run(*release, "--dry-run")
        print("\n[DRY RUN] site/ built, payload rebuilt, nothing published or committed")
        return

    import release_stage
    release_stage.prerequisites()

    # THE ENGINE LIBRARY BEFORE THE SITE that serves its engine, so a client told
    # the new engine finds the library waiting (`release_engine_lib.py --stage`).
    run(sys.executable, str(ROOT / "scripts" / "release_engine_lib.py"), "--stage")

    # GIT GOES FIRST, and the publish only follows a push that landed. A
    # parallel push rejects this one, and a channel published before that is a
    # channel ahead of the repository — the divergence this script exists to
    # end, arrived at from the other side.
    if not args.no_push:
        # `mcp/engine.js` names the wasm `site/pkg/` holds, so it moves with it.
        paths = ("site", "desktop/payload", "mcp/engine.js")
        if git("status", "--porcelain", "--", *paths):
            run("git", "add", *paths)
        # Check staged paths after `git add` so CRLF-only normalization leaves nothing to commit.
        if git("diff", "--cached", "--name-only", "--", *paths):
            # The one commit `.githooks/pre-commit` lets carry site/.
            os.environ["WFSIM_SHIP"] = "1"
            run("git", "commit", "-m", "site: regenerate, and the desktop channel with it")
            if os.environ.get("WFSIM_VERIFY_GENERATED_CI") == "1":
                run("node", str(ROOT / "scripts/verify_release_commit.mjs"))
        else:
            print("\nsite/ is unchanged — nothing to commit")
        # A PUSH REJECTED IN THE SHIP WORKFLOW IS A NEWER MAIN, not a failure:
        # the workflow builds main again (`.github/workflows/ship.yml`, exit 75).
        print("\n$ git push", flush=True)
        if subprocess.run(("git", "push"), cwd=ROOT).returncode != 0:
            if (os.environ.get("GITHUB_ACTIONS")
                    and git("ls-remote", "origin", "refs/heads/main").split()[0] != git("rev-parse", "origin/main")):
                print("::notice::ship: main moved while this built — the workflow builds it again")
                sys.exit(75)
            sys.exit("ship: `git push` failed — nothing after this ran")

    # BOTH WORKERS USE THIS BUILD: routes passed to BACKEND also serve its HTML.
    # A failed backend deploy must stop before the channel and edge advance.
    run(shutil.which("npx") or "npx", "--yes", WRANGLER, "deploy", "-c", str(ROOT / "wrangler.jsonc"))
    from release_readiness import wait_backend
    wait_backend(json.loads((SITE / "release.json").read_text(encoding="utf-8")))
    run(*release)
    # …AND `latest.json` NAMES IT once the site serves it.
    run(sys.executable, str(ROOT / "scripts" / "release_engine_lib.py"))
    run(shutil.which("npx") or "npx", "--yes", WRANGLER, "deploy", "-c", str(ROOT / "wrangler.edge.jsonc"))
    if os.environ.get("WEBSITE_TARGET") or os.environ.get("WEBSITE_MIRROR_TARGET"):
        run(sys.executable, str(ROOT / "scripts" / "ship_website.py"))
    if os.environ.get("EDGEONE_ZONE_ID"):
        subprocess.run([sys.executable, str(ROOT / "scripts" / "purge_edgeone.py")], cwd=ROOT)
    # THE MCP SERVER AFTER THE PUSH, from the same tree: its engine is the one
    # just published, and a server deployed ahead of the site answers with it.
    run(shutil.which("npx") or "npx", "--yes", WRANGLER, "deploy", "-c", str(ROOT / "mcp" / "wrangler.jsonc"))
    # Notify IndexNow-participating search engines once the live site and key
    # file are deployed. Non-fatal so a transient ping error never blocks ship.
    ping_cmd = [sys.executable, str(ROOT / "scripts" / "ping_indexnow.py")]
    if os.environ.get("WFSIM_RELEASE_BASE"):
        ping_cmd += ["--base", os.environ["WFSIM_RELEASE_BASE"]]
    subprocess.run(ping_cmd, cwd=ROOT)
    # …AND THE BOT, the same engine on a server nothing else deploys to.
    if not args.no_bot:
        import ship_bot  # noqa: E402
        ship_bot.deploy()
    sys.exit(verify(bot=not args.no_bot))


if __name__ == "__main__":
    # --verify only reads; everything else holds the checkout (scripts/checkout_lock.py).
    if "--verify" in sys.argv:
        main()
    else:
        import checkout_lock
        with checkout_lock.hold("ship.py"):
            main()
