"""The backend precedes the channel and edge, from one build, and failure stops release."""
import argparse
import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import patch


def exercise(script, failure=False, readiness_failure=False, mirror_only=False, library_failure=None,
             git_status="", git_cached=""):
    spec = importlib.util.spec_from_file_location("ship_workers", script)
    ship = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ship)
    calls = []
    with tempfile.TemporaryDirectory(prefix="wfsim-ship-workers-") as directory:
        root = Path(directory)
        site = root / "site"
        site.mkdir()
        artifact = site / "index.html"
        artifact.write_bytes(b"validated CI artifact")
        release = {"release": "fixture", "engine": "engine", "wasm": "wasm"}
        (site / "release.json").write_text(json.dumps(release))
        manifest = root / "payload-manifest.json"
        manifest.write_bytes(b"{}")

        def fake_run(command, **kwargs):
            args = list(map(str, command))
            call = {"kind": "process", "args": args, "cwd": kwargs.get("cwd")}
            if "deploy" in args:
                config = Path(args[args.index("-c") + 1])
                call.update(config=config.relative_to(root).as_posix(),
                            artifact=hashlib.sha256(artifact.read_bytes()).hexdigest())
            calls.append(call)
            code, stdout = 0, ""
            if failure and call.get("config") == "wrangler.jsonc":
                code = 23
            if any(a.endswith("release_engine_lib.py") for a in args):
                if library_failure == ("stage" if "--stage" in args else "publish"):
                    code = 24
            if args[:3] == ["git", "status", "--porcelain"] and "--" in args:
                stdout = git_status
            elif args[:3] == ["git", "diff", "--cached"]:
                stdout = git_cached
            elif args[:2] == ["git", "commit"] and not git_cached:
                code = 1
            return subprocess.CompletedProcess(command, code, stdout=stdout, stderr="")

        def verify(bot=True):
            calls.append({"kind": "verify", "bot": bot})
            return 0

        def ready(expected):
            assert expected == release
            calls.append({"kind": "ready"})
            if readiness_failure:
                raise ValueError("backend contracts refused")

        modules = {"payload_manifest": SimpleNamespace(build=lambda **kwargs: b"{}"),
                   "release_stage": SimpleNamespace(promote=lambda *args: False,
                                                    prerequisites=lambda: calls.append({"kind": "prerequisites"})),
                   "release_readiness": SimpleNamespace(wait_backend=ready),
                   "ship_bot": SimpleNamespace(deploy=lambda: calls.append({"kind": "bot"}))}
        with patch.object(ship, "ROOT", root), patch.object(ship, "SITE", site), patch.object(ship, "BUILT_MANIFEST", manifest), \
                patch.object(ship.subprocess, "run", fake_run), \
                patch.object(ship.shutil, "which", return_value="npx"), \
                patch.object(ship, "verify", verify), patch.dict(sys.modules, modules), \
                patch.dict(os.environ, {"WEBSITE_TARGET": "" if mirror_only else "{}",
                                        "WEBSITE_MIRROR_TARGET": "{}" if mirror_only else ""}), \
                patch.object(sys, "argv", [str(script), "--built"]), \
                contextlib.redirect_stdout(io.StringIO()):
            try:
                ship.main()
            except SystemExit as error:
                exit_code = error.code
            except ValueError as error:
                if not readiness_failure:
                    raise
                exit_code = str(error)
            else:
                raise AssertionError("the publication path must return its verification status")

        deploys = [c for c in calls if "config" in c]
        stage = next(c for c in calls if any(a.endswith("release_engine_lib.py") for a in c.get("args", []))
                     and "--stage" in c["args"])
        if library_failure:
            assert "failed (24)" in str(exit_code), exit_code
            if library_failure == "stage":
                assert calls[-1] is stage and not deploys
                assert not any(c.get("args", [])[:2] in (["git", "commit"], ["git", "push"]) for c in calls)
            else:
                assert calls[-1]["args"][-1].endswith("release_engine_lib.py")
            return
        push = next(c for c in calls if c.get("args") == ["git", "push"])
        channels = [c for c in calls if any(a.endswith("release_desktop.py") for a in c.get("args", []))]
        assert calls.index(stage) < calls.index(push) < calls.index(deploys[0]), \
            "stage the native library, then land the source push before the backend publishes"
        prerequisites = next(c for c in calls if c["kind"] == "prerequisites")
        assert calls.index(prerequisites) < calls.index(stage)
        if failure or readiness_failure:
            expected_error = "backend contracts refused" if readiness_failure else "failed (23)"
            assert isinstance(exit_code, str) and expected_error in exit_code, exit_code
            assert [c["config"] for c in deploys] == ["wrangler.jsonc"], deploys
            assert not channels, "backend failure must leave the desktop channel unchanged"
            if readiness_failure:
                assert calls[-1]["kind"] == "ready", "failed contracts must stop every later release action"
            else:
                assert calls[-1] is deploys[0], "backend failure must stop every later release action"
        else:
            assert exit_code == 0, exit_code
            assert [c["config"] for c in deploys] == [
                "wrangler.jsonc", "wrangler.edge.jsonc", "mcp/wrangler.jsonc"], deploys
            for call in deploys:
                assert call["args"][:4] == ["npx", "--yes", ship.WRANGLER, "deploy"], call
                assert call["cwd"] == root, "every worker must publish from the same build checkout"
            assert len({c["artifact"] for c in deploys}) == 1, "the artifact changed between workers"
            assert len(channels) == 1, channels
            readiness = [c for c in calls if c["kind"] == "ready"]
            assert len(readiness) == 1, "backend readiness must run before any client pointer advances"
            assert calls.index(deploys[0]) < calls.index(readiness[0]) < calls.index(channels[0]) < calls.index(deploys[1]), \
                "the backend must accept the new client before the channel and edge advance"
            library = next(c for c in calls if c.get("args", [""])[-1].endswith("release_engine_lib.py"))
            assert calls.index(channels[0]) < calls.index(library) < calls.index(deploys[1]), \
                "publish the staged native library after the channel and before the edge"
            website = next(c for c in calls if any(a.endswith("ship_website.py") for a in c.get("args", [])))
            assert calls.index(deploys[1]) < calls.index(website) < calls.index(deploys[2]), calls
            indexnow = next(c for c in calls if any(a.endswith("ping_indexnow.py") for a in c.get("args", [])))
            assert calls.index(deploys[2]) < calls.index(indexnow) < len(calls) - 2, calls
            assert [c["kind"] for c in calls[-2:]] == ["bot", "verify"], calls[-2:]
            assert calls[-1]["bot"], "the full publication must verify the bot"
            adds = [c for c in calls if c.get("args", [])[:2] == ["git", "add"]]
            commits = [c for c in calls if c.get("args", [])[:2] == ["git", "commit"]]
            assert bool(adds) == bool(git_status), adds
            assert bool(commits) == bool(git_cached), commits
        builds = [c for c in calls if "build_site_app.py" in " ".join(c.get("args", []))]
        assert len(builds) == 1 and builds[0]["args"][-1] == "--board-files", builds


def exercise_entrances(script):
    spec = importlib.util.spec_from_file_location("ship_entrances", script)
    ship = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ship)
    with tempfile.TemporaryDirectory(prefix="wfsim-ship-entrances-") as directory:
        site = Path(directory) / "site"
        site.mkdir()
        (site / "release.json").write_text(json.dumps({"release": "rel-1"}))
        seen = []

        def ok_probe(host, path, *, method="GET", body=None, ip=None, timeout=30):
            seen.append((host, ip, method, path))
            if path == "/release.json":
                return 200, json.dumps({"release": "rel-1"}).encode()
            return 400, b""

        with patch.object(ship, "SITE", site), \
                patch.object(ship, "_resolve_alidns_a", return_value="43.159.98.78"), \
                patch.object(ship, "_https_probe", ok_probe), \
                contextlib.redirect_stdout(io.StringIO()):
            assert ship.verify_entrances() == 0
        assert ("wfsim.app", "43.159.98.78", "POST", "/api/e") in seen, seen
        assert ("cn.wfsim.app", None, "POST", "/api/e") in seen, seen

        def broken_eo_post(host, path, *, method="GET", body=None, ip=None, timeout=30):
            if path == "/release.json":
                return 200, json.dumps({"release": "rel-1"}).encode()
            if ip == "43.159.98.78" and method == "POST":
                return 500, b"error code: 1101"
            return 400, b""

        with patch.object(ship, "SITE", site), \
                patch.object(ship, "_resolve_alidns_a", return_value="43.159.98.78"), \
                patch.object(ship, "_https_probe", broken_eo_post), \
                contextlib.redirect_stdout(io.StringIO()):
            assert ship.verify_entrances() == 1, "EdgeOne POST 500 must fail verification"


def exercise_library(existing=False, artifact=None, stage=True, corrupt=False, dry=False):
    import release_engine_lib as lib

    engine = "abcdef012345"
    target = "aarch64-macos"
    key = f"engine/{engine}.json"
    release = {"engine": engine, "commit": "abc12345", "wasm": "wasm", "data": "data"}
    objects = {}
    original = {"x86_64-linux": {"path": "retained"}} if existing else {}
    if existing:
        objects[key] = json.dumps({"engine": engine, "files": original}).encode()

    def put(c, path, body, mime):
        objects[path] = b"bad" if corrupt and path.endswith(".dylib") else body

    def fetch(url, **kwargs):
        path = url.removeprefix("https://fixture/")
        if path not in objects:
            raise FileNotFoundError(path)
        return io.BytesIO(objects[path])

    def verify(command, **kwargs):
        assert command == ["node", "scripts/signed_engine.mjs", engine] and kwargs["check"]
        return subprocess.CompletedProcess(command, 0, stdout=kwargs["input"])

    with tempfile.TemporaryDirectory() as directory, contextlib.redirect_stdout(io.StringIO()):
        root = Path(directory)
        (root / "site/pkg").mkdir(parents=True)
        (root / "site/release.json").write_text(json.dumps(release))
        (root / "site/pkg/pack.data.data.json").write_bytes(b"data")
        mac = root / "macos/aarch64/libwfsim_native.dylib"
        if artifact:
            mac.parent.mkdir(parents=True)
            mac.write_bytes(b"mac")
            lib.native_artifact.stamp(mac, release)
            if artifact == "invalid":
                mac.write_bytes(b"bad")
        argv = ["release_engine_lib.py"] + (["--stage"] if stage else []) + (["--dry-run"] if dry else [])
        with (patch.object(lib, "ROOT", root), patch.object(lib, "OUT", root), patch.object(lib, "NATIVE", root),
              patch.object(lib, "linux_libraries", return_value={}),
              patch.object(lib, "signed", side_effect=str.encode) as sign,
              patch.object(lib.subprocess, "run", side_effect=verify) as checked,
              patch.object(lib.urllib.request, "urlopen", side_effect=fetch),
              patch.multiple(lib.cos, creds=lambda: {}, host=lambda c: "fixture", put=put,
                             head=lambda c, k: len(objects[k]) if k in objects else None),
              patch.dict(os.environ, {}, clear=True), patch.object(sys, "argv", argv)):
            before = objects.copy()
            if dry:
                lib.main()
                assert objects == before and not sign.called
                return
            if artifact != "valid" or corrupt:
                try:
                    lib.main()
                except SystemExit as error:
                    assert engine in str(error) and target in str(error), error
                else:
                    raise AssertionError(f"{engine} published without verified {target}")
                assert objects.get(key) == before.get(key) and "engine/latest.json" not in objects
                return
            lib.main()
            files = json.loads(objects[key])["files"]
            assert original.items() <= files.items() and objects[files[target]["path"]] == b"mac"
            assert sign.call_count == 1 and checked.call_count == (2 if existing else 1)
            assert "engine/latest.json" not in objects
            mac.unlink()
            mac.with_name("manifest.json").unlink()
            sys.argv.remove("--stage")
            lib.main()
            assert objects["engine/latest.json"] == objects[key] and sign.call_count == 1
            del objects["engine/latest.json"]
            for damaged in (b"bad", None):
                path = files[target]["path"]
                if damaged is None:
                    del objects[path]
                else:
                    objects[path] = damaged
                try:
                    lib.main()
                except SystemExit as error:
                    assert target in str(error) and "engine/latest.json" not in objects
                else:
                    raise AssertionError("corrupt or missing stored library accepted")


def exercise_rcs():
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        for name in ("site/release.json", "tests/rcs/reference.json"):
            path = root / name
            path.parent.mkdir(parents=True)
            path.write_text('{"engine":"abcdef012345"}')
        script = Path(__file__).with_name("rcs_reference_engine.mjs")
        (root / script.name).write_bytes(script.read_bytes())
        (root / "signed_engine.mjs").write_text(
            "export const signedEngine = () => ({files:{}}), fetchBytes = () => {}")
        result = subprocess.run(["node", script.name, "out"], cwd=root, capture_output=True, text=True)
        assert result.returncode and "abcdef012345" in result.stderr and "aarch64-macos" in result.stderr, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ship-script", type=Path, default=Path(__file__).with_name("ship.py"))
    args = parser.parse_args()
    exercise(args.ship_script)
    exercise(args.ship_script, git_status=" M site/ru/mechanics/beam-weapons.md\n", git_cached="")
    exercise(args.ship_script, git_status=" M site/release.json\n", git_cached="site/release.json\n")
    exercise(args.ship_script, failure=True)
    exercise(args.ship_script, readiness_failure=True)
    exercise(args.ship_script, mirror_only=True)
    exercise(args.ship_script, library_failure="stage")
    exercise(args.ship_script, library_failure="publish")
    for existing in (False, True):
        exercise_library(existing)
        exercise_library(existing, "invalid", stage=False)
        exercise_library(existing, "valid", corrupt=True)
        exercise_library(existing, "valid")
    exercise_library(artifact="valid", dry=True)
    exercise_rcs()
    exercise_entrances(args.ship_script)
    subprocess.run([sys.executable, str(Path(__file__).with_name("check_indexnow.py"))], check=True)
    print("publication checks passed: verified RCS library, one build, backend before channel and edge, release failures stop publication")


if __name__ == "__main__":
    main()
