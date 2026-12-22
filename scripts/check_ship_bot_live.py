"""Exercise the actual live deployment path with local files and a simulated SSH service."""
import contextlib
import hashlib
import io
import json
import os
import pathlib
import shlex
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
from unittest.mock import patch


def exercise(ship, change=None):
    with tempfile.TemporaryDirectory(prefix="wfsim-live-ship-") as temporary:
        root = pathlib.Path(temporary).resolve()
        local, remote = root / "local", root / "remote"
        out = local / "target/live-linux"
        scripts = ["scripts/live_board.sh", "scripts/board_storage.mjs", "scripts/main.mjs"]
        rel = {"commit": "new-ui", "release": "new-release", "wasm": "abc", "engine": "engine",
               "packs": ["pack.data.def.json"], "data": "def", "protocol": 8, "unknown": {"kept": True}}
        bodies = {"scripts/live_board.sh": "board", "scripts/board_storage.mjs": "storage", "scripts/main.mjs": 'import "../worker/a.js";\nimport("../mcp/a.js");',
                  "worker/a.js": 'export { x } from "./nested.js";', "worker/nested.js": "export const x = 1;",
                  "mcp/a.js": "mcp", "worker/deadlines.js": "deadline", "worker/board_tasks.js": "text read",
                  "scripts/pg/package.json": "{}", "scripts/pg/package-lock.json": '{"lock":1}',
                  "site/release.json": json.dumps(rel), "site/index.html": '<script src="/asset/app.abc.js"></script>',
                  "site/asset/app.abc.js": 'const ENGINE_ID = "engine";',
                  "site/pkg/wfsim_wasm.abc.js": "glue", "site/pkg/wfsim_wasm_bg.abc.wasm": "wasm",
                  "site/pkg/pack.data.def.json": "pack", "target/live-linux/wfsim-intake": "intake",
                  "target/live-linux/wfsim-board": "binary"}
        for name, body in bodies.items():
            path = local / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(body)
        target = {"root": str(remote), "host": "fixture", "key": "fixture-key", "known_hosts": "fixture-hosts"}
        events, mode = [], {"pid": 123, "active": "active", "reload": "no", "calls": 0}
        proc = root / "proc/123"
        proc.mkdir(parents=True)
        (remote / "live").mkdir(parents=True)
        (proc / "cmdline").write_bytes(b"\0".join(str(x).encode() for x in
            ["/bin/bash", "scripts/live_board.sh", remote / "live", remote / "bin"]) + b"\0")
        (proc / "cwd").symlink_to(remote / "live")
        (proc / "exe").symlink_to("/bin/bash")
        (proc / "environ").write_bytes(b"")
        unit, environment = root / "unit.service", root / "service.env"
        unit.write_text("unit")
        environment.write_text("never read this secret fixture")

        def fake_command(command, **kwargs):
            assert command[0] in ("systemctl", "date", "node")
            if command[0] == "node":
                assert command[1] == str(remote / "scripts/board_storage.mjs")
                assert set(kwargs["env"]) <= {"PATH", "WFSIM_BOARD_WORK_ROOT", "WFSIM_BOARD_DATA_MOUNT", "WFSIM_BOARD_DATA_UUID", "WFSIM_BOARD_STORAGE_REQUIRED"}
                if mode.get("mount_missing"):
                    raise subprocess.CalledProcessError(1, command)
                return str(mode["storage_work"]) + "\n"
            if command[0] == "date":
                return str(mode["start"])
            assert "wfsim-live" in command and "--timestamp=us+utc" in command
            mode["calls"] += 1
            pid = mode["pid"] + (1 if mode.get("restart") and mode["calls"] > 1 else 0)
            return "\n".join(f"{key}={value}" for key, value in {
                "ActiveState": mode["active"], "MainPID": pid, "ExecMainStartTimestamp": "fixture-time",
                "WorkingDirectory": mode.get("cwd", str(remote)), "FragmentPath": str(unit),
                "DropInPaths": "", "EnvironmentFiles": f"{environment} (ignore_errors=no)",
                "NeedDaemonReload": mode["reload"]}.items())

        def fake_probe(command, **kwargs):
            request = json.loads(kwargs["input"])
            if request.get("storage_preflight"):
                events.append("storage")
                assert command[0] == "ssh" and kwargs["timeout"] == 30
                assert "sudo -n python3" in command[-1]
                if mode.get("preflight_failure"):
                    return subprocess.CompletedProcess(command, 1, "", "missing data mount")
                return subprocess.CompletedProcess(command, 0, json.dumps({"work": str(mode.get("storage_work", remote / "live"))}), "")
            events.append("probe")
            assert command[0] == "ssh" and kwargs["timeout"] == 45
            if mode.get("timeout"):
                raise subprocess.TimeoutExpired(command, 45)
            if mode.get("malformed"):
                return subprocess.CompletedProcess(command, 0, "{}", "")
            code = shlex.split(command[-1])[-1]
            output = io.StringIO()
            def fake_path(value):
                if mode.get("late_rewrite") and str(value) == str(environment) and not mode.get("rewritten"):
                    mode["rewritten"] = True
                    (remote / "scripts/main.mjs").write_bytes((local / "scripts/main.mjs").read_bytes())
                return root / "proc" if str(value) == "/proc" else pathlib.Path(value)
            with patch.dict(sys.modules, {"pathlib": SimpleNamespace(Path=fake_path)}), \
                    patch.object(subprocess, "check_output", fake_command), \
                    patch.object(sys, "stdin", io.StringIO(kwargs["input"])), contextlib.redirect_stdout(output):
                try:
                    exec(code, {})
                except (AssertionError, OSError, ValueError):
                    return subprocess.CompletedProcess(command, 1, "", "probe unavailable")
            return subprocess.CompletedProcess(command, 0, output.getvalue(), "")

        def fake_run(command):
            events.append(("write", list(map(str, command))))
            return "2" * 40 if command[0] == "git" else ""

        def build(directory):
            events.append("build")
            assert directory == out
            return not mode.get("build_failure")

        with patch.object(ship, "ROOT", local), patch.object(ship, "LIVE_SCRIPTS", scripts), \
                patch.object(ship, "live_binaries", build), patch.object(ship, "run", fake_run), \
                patch.object(ship, "send", lambda t, files, dest: events.append(("send", files, dest))), \
                patch.object(ship.subprocess, "run", fake_probe):
            files = ship.live_files(out, rel)
            for directory, sources in files.items():
                for source in sources:
                    dest = remote / directory / pathlib.Path(source).name
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    if dest.name == "VERSION":
                        dest.write_text("1" * 40 + "\n")
                    elif dest.name == "ENGINE":
                        dest.write_text("engine\n")
                    elif dest.name == "release.json":
                        dest.write_text(json.dumps({**rel, "commit": "old-ui", "release": "old-release"}, indent=2))
                    else:
                        dest.write_bytes((local / source).read_bytes())
                    if directory == "bin" and dest.name.startswith("wfsim-"):
                        dest.chmod(0o755)
            (remote / "scripts/pg/.installed-lock").write_bytes((local / "scripts/pg/package-lock.json").read_bytes())
            mode["start"] = time.time_ns()
            if change:
                change(local, remote, mode, unit, environment)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                try:
                    ship.deploy_live(target)
                except (OSError, SystemExit):
                    assert events in (["build"], ["build", "storage"]), events
                    raise
            assert events[0] == "build", events
            return {"events": events, "output": output.getvalue(), "version_written": (out / "VERSION").exists(),
                    "inventory": sorted(str(p) for sources in files.values() for p in sources)}


def self_test(ship):
    failures = 0
    cases = [(None, True, "matching runtime and UI-only metadata retain the actual old VERSION")]
    expired = {"engine": "45c72a39833c", "until": "1970-01-01T00:00:00.000Z", "join": True}
    active = {"engine": "0c3ee2cd6e0a", "until": "9999-01-01T00:00:00.000Z", "join": True}
    def acceptance(local_rows, remote_rows):
        def change(local, remote, mode, unit, environment):
            for path, rows in [(local / "site/release.json", local_rows), (remote / "bin/witness/release.json", remote_rows)]:
                value = json.loads(path.read_text())
                value["accepted"] = rows
                path.write_text(json.dumps(value))
            mode["start"] = time.time_ns()
        return change
    cases += [
        (acceptance([], [expired]), True, "removing an expired acceptance preserves the loaded runtime and VERSION"),
        (acceptance([active], [expired, active]), True, "expired cleanup retains identical active acceptance and all loaded bytes"),
        (acceptance([], [{"engine": "45c72a39833c", "until": expired["until"], "changed": ["torid"]}]), True,
         "expired per-weapon acceptance also has no remaining runtime effect"),
        (acceptance([], [active]), False, "removing a still-active acceptance deploys"),
        (acceptance([{**active, "join": False}], [active]), False, "changing active join semantics deploys"),
        (acceptance([{**active, "until": "9998-01-01T00:00:00.000Z"}], [active]), False, "changing an active deadline deploys"),
        (acceptance([{**active, "engine": "7bd3c7f00f18"}], [active]), False, "changing an active engine deploys"),
        (acceptance([], [{**expired, "unknown": True}]), False, "unknown expired policy fields cannot bypass deployment"),
        (acceptance([], [{**expired, "join": 1}]), False, "numeric join is not a valid boolean acceptance"),
        (acceptance([], [{**expired, "join": False}]), False, "false join without per-weapon rules is not an accepted policy"),
        (acceptance([], [{**expired, "until": "not-a-date"}]), False, "invalid expiration cannot bypass deployment"),
        (acceptance([], [{**expired, "until": "1970-02-30T00:00:00.000Z"}]), False, "an impossible calendar date cannot bypass deployment"),
        (acceptance([], [{**expired, "until": None}]), False, "missing expiration cannot bypass deployment"),
        (acceptance({}, {}), False, "a malformed acceptance container prevents skip even when equal"),
        (acceptance([], [expired, expired]), False, "duplicate engine policies prevent skip"),
    ]
    for path in ["bin/wfsim-board", "bin/wfsim-intake", "scripts/main.mjs", "worker/nested.js", "mcp/a.js",
                 "worker/deadlines.js", "worker/board_tasks.js", "scripts/pg/package.json", "scripts/pg/package-lock.json",
                 "scripts/pg/.installed-lock", "bin/witness/pkg/wfsim_wasm.abc.js", "bin/witness/pkg/wfsim_wasm_bg.abc.wasm",
                 "bin/witness/pkg/pack.data.def.json", "bin/ENGINE"]:
        def drift(local, remote, mode, unit, environment, path=path):
            (remote / path).write_bytes(b"drift")
            mode["start"] = time.time_ns()
        cases.append((drift, False, f"actual {path} byte drift deploys"))
    cases += [
        (lambda l, r, m, u, e: (r / "worker/nested.js").unlink(), False, "a missing imported file deploys"),
        (lambda l, r, m, u, e: (r / "bin/VERSION").unlink(), False, "missing provenance deploys"),
        (lambda l, r, m, u, e: m.update(active="inactive"), False, "inactive service deploys"),
        (lambda l, r, m, u, e: m.update(timeout=True), False, "unknown SSH timeout deploys"),
        (lambda l, r, m, u, e: m.update(malformed=True), False, "incomplete probe response deploys"),
        (lambda l, r, m, u, e: m.update(late_rewrite=True), False, "a file replaced after hashing prevents skip"),
        (lambda l, r, m, u, e: m.update(restart=True), False, "PID changes during the probe deploy"),
        (lambda l, r, m, u, e: m.update(cwd="/wrong-root"), False, "a service on another deployment root deploys"),
        (lambda l, r, m, u, e: m.update(reload="yes"), False, "unloaded unit edits deploy"),
        (lambda l, r, m, u, e: u.write_text("changed"), False, "unit changes after process start deploy"),
        (lambda l, r, m, u, e: e.write_text("changed secret fixture"), False, "environment changes after process start deploy"),
        (lambda l, r, m, u, e: (r / "mcp/a.js").write_text("mcp"), False, "co-host bot rewrite after process start deploys"),
    ]
    def mounted_storage(local, remote, mode, unit, environment):
        work = remote.parent / "data/board"
        work.mkdir(parents=True)
        process = remote.parent / "proc/123"
        (process / "cwd").unlink()
        (process / "cwd").symlink_to(work)
        (process / "environ").write_bytes(("WFSIM_BOARD_STORAGE_REQUIRED=1\0WFSIM_BOARD_WORK_ROOT=" + str(work)
            + "\0WFSIM_BOARD_DATA_MOUNT=" + str(work.parent) + "\0WFSIM_BOARD_DATA_UUID=fixture\0UNRELATED_SECRET=not-returned\0").encode())
        mode.update(storage_work=work)
        mode["start"] = time.time_ns()
    cases.append((mounted_storage, True, "configured data root retains actual loaded provenance without exposing unrelated environment"))
    def missing_storage(local, remote, mode, unit, environment):
        mounted_storage(local, remote, mode, unit, environment)
        mode.update(mount_missing=True)
    cases.append((missing_storage, False, "a lost configured mount cannot qualify the loaded runtime"))
    def release_drift(local, remote, mode, unit, environment):
        path = remote / "bin/witness/release.json"
        value = json.loads(path.read_text())
        value["unknown"]["kept"] = False
        path.write_text(json.dumps(value))
        mode["start"] = time.time_ns()
    cases.append((release_drift, False, "unknown runtime release field changes deploy"))
    def release_type_drift(local, remote, mode, unit, environment):
        path = remote / "bin/witness/release.json"
        value = json.loads(path.read_text())
        value["unknown"]["kept"] = 1
        path.write_text(json.dumps(value))
        mode["start"] = time.time_ns()
    cases.append((release_type_drift, False, "JSON true never equals numeric one in runtime metadata"))
    def symlink(local, remote, mode, unit, environment):
        path = remote / "worker/nested.js"
        alias = remote / "same-bytes.js"
        alias.write_bytes(path.read_bytes())
        path.unlink()
        path.symlink_to(alias)
        mode["start"] = time.time_ns()
    cases.append((symlink, False, "same-byte symlink or retarget ambiguity prevents skip"))
    for name in ["wfsim-board", "wfsim-intake"]:
        def no_execute(local, remote, mode, unit, environment, name=name):
            (remote / "bin" / name).chmod(0o644)
            mode["start"] = time.time_ns()
        cases.append((no_execute, False, f"{name} without execute bits before process start deploys"))
    for change, skip, title in cases:
        try:
            result = exercise(ship, change)
            writes = [event for event in result["events"] if event not in ("build", "probe", "storage")]
            assert (not writes) == skip, result["events"]
            assert result["version_written"] is not skip, result
            if skip:
                assert "actual VERSION " + "1" * 40 in result["output"]
            else:
                assert any(event[0] == "write" and "restart wfsim-live" in event[1][-1] for event in writes)
                assert sorted(str(p) for event in writes if event[0] == "send" for p in event[1]) == result["inventory"]
            print(f"  ok    {title}")
        except (AssertionError, OSError, SystemExit) as error:
            print(f"FAIL    {title}: {str(error)[:180]}")
            failures += 1
    try:
        exercise(ship, lambda l, r, m, u, e: m.update(preflight_failure=True))
        raise AssertionError("missing storage allowed deployment")
    except SystemExit:
        print("  ok    missing configured storage refuses before any remote write or live restart")
    except (AssertionError, OSError) as error:
        print(f"FAIL    storage admission: {str(error)[:180]}")
        failures += 1
    for name, target, expected in [
        ("scripts/missing.mjs", "./missing.mjs", "LIVE_SCRIPTS"),
        ("other/helper.js", "../other/helper.js", "matching deployed path"),
        ("worker/sub/helper.js", "../worker/sub/helper.js", "matching deployed path"),
    ]:
        def new_import(local, remote, mode, unit, environment, name=name, target=target):
            path = local / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("export const x = 1;")
            (local / "scripts/main.mjs").write_text(f'import "{target}";')
        try:
            exercise(ship, new_import)
        except SystemExit as error:
            assert expected in str(error), error
            print(f"  ok    unshipped import {name} refuses before remote writes")
        else:
            print(f"FAIL    unshipped import {name} was ignored")
            failures += 1
    result = exercise(ship, lambda l, r, m, u, e: m.update(build_failure=True))
    if result["events"] == ["build"] and not result["version_written"]:
        print("  ok    a failed Linux build still leaves the live deployment untouched")
    else:
        print("FAIL    a failed Linux build attempted live operations")
        failures += 1
    failures += test_native_pin_sync(ship)
    return failures


def run_pin_sync_fixture(ship, root, payload, *, fail_active=()):
    """Execute LIVE_NATIVE_PIN_SYNC against temporary filesystem roots and a mocked systemctl."""
    prefix_map = {
        "/etc/systemd/system": root / "etc/systemd/system",
        "/etc": root / "etc",
        "/opt/wfsim-board-requested": root / "opt/wfsim-board-requested",
        "/opt/wfsim-board-read": root / "opt/wfsim-board-read",
    }
    def map_path(value):
        s = str(value)
        for src, dst in prefix_map.items():
            if s == src or s.startswith(src + "/"):
                return pathlib.Path(str(dst) + s[len(src):])
        return pathlib.Path(value)
    calls = []
    def fake_sys_run(cmd, **kwargs):
        assert cmd[0] == "systemctl", cmd
        calls.append(cmd)
        if cmd[1] == "is-active":
            rc = 1 if cmd[-1] in fail_active else 0
            return subprocess.CompletedProcess(cmd, rc, "", "")
        if cmd[1] == "show":
            unit, prop = cmd[2], cmd[3].split("=", 1)[1]
            dropins = sorted((root / "etc/systemd/system" / f"{unit}.d").glob("*.conf"))
            if prop == "Environment":
                vals = []
                for f in dropins:
                    for line in f.read_text().splitlines():
                        k, sep, v = line.strip().partition("=")
                        if sep and k.strip() == "Environment":
                            vals.append(v.strip())
                return subprocess.CompletedProcess(cmd, 0, " ".join(vals) + "\n", "")
            if prop == "ExecStart":
                for f in reversed(dropins):
                    for line in f.read_text().splitlines():
                        k, sep, v = line.strip().partition("=")
                        if sep and k.strip() == "ExecStart" and v.strip():
                            return subprocess.CompletedProcess(cmd, 0, v.strip() + "\n", "")
                return subprocess.CompletedProcess(cmd, 0, "", "")
        return subprocess.CompletedProcess(cmd, 0, "", "")
    out, err = io.StringIO(), io.StringIO()
    exit_code = 0
    with patch.dict(sys.modules, {"pathlib": SimpleNamespace(Path=map_path)}), \
            patch.object(subprocess, "run", fake_sys_run), \
            patch.object(os, "chown", lambda *a, **k: None), \
            patch.object(sys, "stdin", io.StringIO(json.dumps({**payload, "settle_seconds": 0}))), \
            contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        try:
            exec(ship.LIVE_NATIVE_PIN_SYNC, {})
        except SystemExit as exc:
            exit_code = exc.code if isinstance(exc.code, int) else 1
    return exit_code, out.getvalue(), err.getvalue(), calls


def test_native_pin_sync(ship):
    failures = 0
    with tempfile.TemporaryDirectory(prefix="wfsim-pin-sync-") as tmp:
        root = pathlib.Path(tmp).resolve()
        live = root / "opt/wfsim-board"
        (live / "bin").mkdir(parents=True)
        intake1, board1 = b"intake-v1", b"board-v1"
        (live / "bin/wfsim-intake").write_bytes(intake1)
        (live / "bin/wfsim-board").write_bytes(board1)
        (live / "bin/wfsim-intake").chmod(0o755)
        (live / "bin/wfsim-board").chmod(0o755)
        sha_i1 = hashlib.sha256(intake1).hexdigest()
        sha_b1 = hashlib.sha256(board1).hexdigest()
        # 1. Clean no-op when optional board services are absent.
        code, out, err, calls = run_pin_sync_fixture(ship, root, {
            "root": str(live), "engine": "111111111111", "intake_sha256": sha_i1, "board_sha256": sha_b1})
        ok = code == 0 and json.loads(out)["synced"] == [] and not calls
        print(f"  {'ok  ' if ok else 'FAIL'}  native pin sync is a clean no-op when services are absent")
        failures += 0 if ok else 1
        # Provision all 3 services with old pins.
        systemd = root / "etc/systemd/system"
        for unit in ("wfsim-board-requested.service", "wfsim-board-read.service", "wfsim-board-producer-1120.service"):
            (systemd / f"{unit}.d").mkdir(parents=True, exist_ok=True)
            (systemd / unit).write_text("[Unit]\n")
        (root / "opt/wfsim-board-requested").mkdir(parents=True)
        (root / "opt/wfsim-board-read").mkdir(parents=True)
        old_pins = root / "etc/wfsim-board-requested-000000000000.pins"
        old_pins.write_text("WFSIM_REQUESTED_ENGINE=000000000000\nWFSIM_REQUESTED_INTAKE_SHA256=" + "0" * 64 + "\n")
        req_dropin = systemd / "wfsim-board-requested.service.d/zzzz-current-typed-native.conf"
        req_dropin.write_text(f"[Service]\nEnvironmentFile={old_pins}\n")
        read_base_dropin = systemd / "wfsim-board-read.service.d/95-batch-window-1210.conf"
        read_base_dropin.write_text("[Service]\nEnvironment=WFSIM_BOARD_DESCRIBE_BIN=/old\nEnvironment=WFSIM_BOARD_DESCRIBE_SHA256=" + "0" * 64 + "\n")
        cfg_path = root / "srv/config.json"
        cfg_path.parent.mkdir(parents=True)
        cfg_path.write_text(json.dumps({"describe_binary": "/old", "describe_sha256": "0" * 64, "native": "/keep"}) + "\n")
        (systemd / "wfsim-board-producer-1120.service.d/98-priority.conf").write_text(
            f"[Service]\nExecStart=/usr/bin/python3 run.py priority-run {cfg_path}\n")
        # 2. Initial rollover updates all 3 services and verifies staged binaries.
        code, out, err, calls = run_pin_sync_fixture(ship, root, {
            "root": str(live), "engine": "7658629dbf9e", "intake_sha256": sha_i1, "board_sha256": sha_b1})
        summary = json.loads(out) if code == 0 else {}
        staged_i1 = root / f"opt/wfsim-board-requested/current-7658629dbf9e-{sha_i1[:12]}/bin/wfsim-intake"
        staged_b1 = root / f"opt/wfsim-board-read/current-7658629dbf9e-{sha_b1[:12]}/wfsim-board"
        cfg_after = json.loads(cfg_path.read_text())
        ok = (code == 0 and summary.get("synced") == ["wfsim-board-requested", "wfsim-board-read", "wfsim-board-producer-1120"]
              and staged_i1.read_bytes() == intake1 and staged_b1.read_bytes() == board1
              and sha_b1 in (systemd / "wfsim-board-read.service.d/99-describe-native.conf").read_text()
              and cfg_after["describe_sha256"] == sha_b1 and cfg_after["native"] == "/keep")
        print(f"  {'ok  ' if ok else 'FAIL'}  native pin sync rolls all three services atomically on new engine")
        failures += 0 if ok else 1
        # 3. Second run with same engine and digests is an idempotent no-op.
        code, out, err, calls = run_pin_sync_fixture(ship, root, {
            "root": str(live), "engine": "7658629dbf9e", "intake_sha256": sha_i1, "board_sha256": sha_b1})
        summary = json.loads(out) if code == 0 else {}
        restarted = [c for c in calls if c[1] in ("restart", "daemon-reload")]
        ok = (code == 0 and summary.get("synced") == []
              and summary.get("unchanged") == ["wfsim-board-requested", "wfsim-board-read", "wfsim-board-producer-1120"]
              and not restarted)
        print(f"  {'ok  ' if ok else 'FAIL'}  unchanged engine and digests trigger zero writes and zero restarts")
        failures += 0 if ok else 1
        # 4. Same engine with rebuilt binary stages into a distinct directory without touching old inode.
        board2 = b"board-v2-rebuilt"
        (live / "bin/wfsim-board").write_bytes(board2)
        sha_b2 = hashlib.sha256(board2).hexdigest()
        old_ino = staged_b1.stat().st_ino
        code, out, err, calls = run_pin_sync_fixture(ship, root, {
            "root": str(live), "engine": "7658629dbf9e", "intake_sha256": sha_i1, "board_sha256": sha_b2})
        summary = json.loads(out) if code == 0 else {}
        staged_b2 = root / f"opt/wfsim-board-read/current-7658629dbf9e-{sha_b2[:12]}/wfsim-board"
        ok = (code == 0 and summary.get("synced") == ["wfsim-board-read", "wfsim-board-producer-1120"]
              and summary.get("unchanged") == ["wfsim-board-requested"]
              and staged_b1.stat().st_ino == old_ino and staged_b2.read_bytes() == board2)
        print(f"  {'ok  ' if ok else 'FAIL'}  rebuilt binary under same engine stages immutably without overwriting active inode")
        failures += 0 if ok else 1
        # 5. Failed post-restart health check restores previous drop-ins and config.json.
        board3 = b"board-v3-broken"
        (live / "bin/wfsim-board").write_bytes(board3)
        sha_b3 = hashlib.sha256(board3).hexdigest()
        prev_dropin = (systemd / "wfsim-board-read.service.d/99-describe-native.conf").read_text()
        prev_cfg = cfg_path.read_text()
        code, out, err, calls = run_pin_sync_fixture(ship, root, {
            "root": str(live), "engine": "abcdef012345", "intake_sha256": sha_i1, "board_sha256": sha_b3},
            fail_active=("wfsim-board-read.service",))
        ok = (code == 1 and "restored previous pins" in err
              and (systemd / "wfsim-board-read.service.d/99-describe-native.conf").read_text() == prev_dropin
              and cfg_path.read_text() == prev_cfg)
        print(f"  {'ok  ' if ok else 'FAIL'}  failed health check automatically rolls back pins and exits non-zero")
        failures += 0 if ok else 1
        # 6. Outer SSH wrapper grants enough timeout for slow drain restarts and exits cleanly on timeout.
        target = {"root": str(live), "host": "fixture", "key": "fixture-key", "known_hosts": "fixture-hosts"}
        seen = []
        def fake_ssh_ok(cmd, **kwargs):
            seen.append((cmd, kwargs))
            return subprocess.CompletedProcess(cmd, 0, json.dumps({"synced": [], "unchanged": ["wfsim-board-read"]}), "")
        with patch.object(ship.subprocess, "run", fake_ssh_ok):
            summary = ship.sync_board_native_pins(target, live / "bin", "7658629dbf9e")
        cmd, kw = seen[-1]
        ok = (summary["unchanged"] == ["wfsim-board-read"]
              and kw.get("timeout", 0) >= 420
              and "ServerAliveInterval=15" in cmd and "ServerAliveCountMax=4" in cmd)
        print(f"  {'ok  ' if ok else 'FAIL'}  native pin sync SSH call keeps keepalive and >=420s timeout")
        failures += 0 if ok else 1
        def fake_ssh_timeout(cmd, **kwargs):
            raise subprocess.TimeoutExpired(cmd, kwargs.get("timeout", 0))
        try:
            with patch.object(ship.subprocess, "run", fake_ssh_timeout):
                ship.sync_board_native_pins(target, live / "bin", "7658629dbf9e")
        except SystemExit as exc:
            ok = "board native pin sync timed out" in str(exc)
        else:
            ok = False
        print(f"  {'ok  ' if ok else 'FAIL'}  native pin sync timeout exits cleanly without dumping remote script")
        failures += 0 if ok else 1
    return failures
