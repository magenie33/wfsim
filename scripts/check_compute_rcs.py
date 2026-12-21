# SPDX-License-Identifier: AGPL-3.0-or-later
"""Exercise offline RCS calibration, FIFO replay and bounded tuning."""

import copy
import hashlib
import subprocess
import sys
from pathlib import Path

from compute_rcs import calibrate, digest, file_sha256, measure, replay, tune


def rejects(run, data):
    try:
        run(data)
    except ValueError:
        return
    raise AssertionError("expected rejection")


reference = {"version": "test", "environment": "fixture"}
rows = []
for estimator, training, holdout in (("simulate-v1", 125, 125), ("optimize-v1", 75, 125)):
    for split, observed in (("train", training), ("holdout", holdout)):
        for index in range(3):
            task = f"{estimator}/{split}/{index}"
            rows.append({"task": task, "input_sha256": digest(task), "estimator": estimator,
                         "split": split, "base_rcs_ms": 100, "cpu_ms": [observed, observed, 90_000]})
priced = calibrate({"reference": reference, "measurements": rows})
assert priced["model"]["factors"] == {"simulate-v1": [5, 4]}
assert priced["evaluation"]["optimize-v1"]["status"] == "retain"
underpriced = [{**row, "base_rcs_ms": 10} for row in rows if row["estimator"] == "simulate-v1"]
assert calibrate({"reference": reference, "measurements": underpriced})["model"]["factors"] == {}
assert priced == calibrate({"reference": reference, "measurements": rows})
assert calibrate({"reference": reference, "measurements": rows[:2]})["evaluation"]["simulate-v1"]["status"] == "insufficient_samples"
rejects(calibrate, {"reference": reference, "measurements": rows + [{**rows[0], "task": "alias"}]})

eligible = [{"task": f"s{index}", "estimator": "simulate-v1", "base_rcs_ms": 120_000,
             "zone": 1, "position": index + 1} for index in range(5)]
eligible.insert(2, {"task": "heavy", "estimator": "optimize-v1", "base_rcs_ms": 1_800_000,
                    "zone": 1, "position": 3})
eligible[3:] = [{**row, "position": row["position"] + 1} for row in eligible[3:]]
queue = {"reference": reference, "model": priced["model"], "target_rcs_ms": 600_000,
         "max_rcs_ms": 700_000, "max_rows": 40, "eligible": eligible}
assert replay(queue)["packs"] == [{"tasks": ["s0", "s1"], "rcs_ms": 300_000},
                                  {"tasks": ["heavy"], "rcs_ms": 1_800_000},
                                  {"tasks": ["s2", "s3", "s4"], "rcs_ms": 450_000}]
assert len(replay({**queue, "max_rows": 1})["packs"]) == 6
rejects(replay, {**queue, "eligible": eligible[::-1]})
rejects(replay, {**queue, "model": {**priced["model"], "version": "changed"}})
sample = {"accounts": 10, "foreground_grants": 10, "eligible_slot_ms": 100_000,
          "idle_slot_ms": 1_500, "first_grant_p95_ms": 100, "spare_hold_p95_ms": 200,
          "lease_expiry_bp": 1, "requests_per_1000_rcs": 3}
policy = {"incumbent_rcs_ms": 600_000, "minimum_windows": 3, "minimum_accounts_per_arm": 5,
          "minimum_foreground_grants_per_arm": 5, "minimum_eligible_slot_ms_per_arm": 100_000,
          "max_idle_bp": 100,
          "guardrails": {**sample, "spare_hold_p95_ms": 300}, "windows": []}
for target in (480_000, 720_000):
    for index in range(3):
        policy["windows"].append({"candidate_rcs_ms": target, "window": str(index),
                                  "dispatch_healthy": True, "baseline": sample.copy(),
                                  "trial": {**sample, "idle_slot_ms": 700, "spare_hold_p95_ms": 250}})
assert tune(policy)["target_rcs_ms"] == 480_000
adverse = copy.deepcopy(policy)
adverse["windows"][0]["trial"]["first_grant_p95_ms"] = 110
assert tune(adverse)["target_rcs_ms"] == 720_000
adverse["windows"][3]["trial"]["accounts"] = 1
assert tune(adverse)["status"] == "retain"
adverse["windows"][4]["dispatch_healthy"] = False
assert tune(adverse)["status"] == "hold_unhealthy_dispatch"
rejects(tune, {**policy, "windows": policy["windows"] + policy["windows"][:1]})

binary = Path(sys.executable).resolve()
command = [str(binary), "-c", "print(sum(i*i for i in range(150_000)))"]
output = subprocess.check_output(command)
task = {"task": "generic", "estimator": "generic-v1", "split": "train", "base_rcs_ms": 30,
        "command": command, "stdin": "", "input": {"integers": 150_000},
        "stdout_sha256": hashlib.sha256(output).hexdigest(), "executable_sha256": file_sha256(binary)}
suite = {"reference": reference, "samples": 3, "timeout_seconds": 10, "tasks": [task]}
assert len(measure(suite)["measurements"][0]["cpu_ms"]) == 3
rejects(measure, {**suite, "tasks": [{**task, "stdout_sha256": "changed"}]})
print("RCS measurements, held-out calibration, FIFO packing and tuning guardrails pass")

# Reference time uses the same scale when the entire runner slows down.
from rcs_reference import control_scale, indexes, normalize
for count in [1, 16, 17, 101, 1000]:
    idx = indexes("row", count, 0)
    assert len(idx) == len(set(idx)) and all(0 <= i < count for i in idx)
assert control_scale([1.4, 1.4, 1.4]) == 1.4
priced = normalize({"prices":[{"rcs_ms":1400}]}, {"ratios":[1.4]*3}, {"ratios":[1.4]*3})
assert priced["prices"] == [{"rcs_ms":1000, "raw_cpu_ms":1400}]
for ratios in ([1, 1, 1.4], [.4]*3):
    try:
        control_scale(ratios)
    except ValueError:
        continue
    raise AssertionError("unstable reference admitted")

# Exercise both queue input shapes through the receipt and recovery paths.
import json
import tempfile
from unittest.mock import patch
import rcs_reference as rcs


class ReferenceEngine:
    def api(self, route, raw):
        body = json.loads(raw)
        if route == b"/api/board/order":
            assert "record" in body and "ruler" in body
            result = {"request": {"runs": 1, "weapon": "board"}}
        elif route == b"/api/board/runs":
            if body["request"]["weapon"] == "bad":
                return b'{"ok":false,"error":"private input"}'
            result = {"shards": [1] * body["count"]}
        elif route == b"/api/board/fold":
            result = {"acc": sum(body["pieces"])}
        else:
            assert route == b"/api/board/score" and body["acc"] == 1
            if body["request"]["weapon"] == "board":
                assert body["ruler"]
            else:
                assert "ruler" not in body and body["request"]["metric"] == "kpm"
            result = {"score": 1}
        return json.dumps({"ok": True, **result})


def reference_batch(rows, recovery=None):
    with tempfile.TemporaryDirectory() as directory:
        manifest, source, output, prior = [Path(directory) / name for name in ("manifest", "rows", "prices", "prior")]
        manifest.write_text(json.dumps({"engine": "test", "sha256": "lib", "data_sha256": "data"}))
        source.write_text(json.dumps(rows))
        argv = ["rcs_reference.py", str(manifest), str(source), str(output)]
        if recovery is not None:
            prior.write_text(json.dumps(recovery))
            argv.extend(["--direct-recovery", str(prior)])
        with patch.object(sys, "argv", argv), patch.object(rcs, "Native", return_value=ReferenceEngine()), \
                patch.object(rcs.subprocess, "check_output", return_value="Apple M1"), \
                patch.object(rcs.platform, "machine", return_value="arm64"), \
                patch.object(rcs.platform, "mac_ver", return_value=("15.0",)), \
                patch.object(rcs.ctypes, "CDLL") as library, patch.object(rcs, "duration", lambda call: (call(), 1)):
            library.return_value.pthread_set_qos_class_self_np.return_value = 0
            rcs.main()
        return json.loads(output.read_text())


fight = {"runs": 1, "weapon": "test", "metric": "kpm"}
order = {"record": {}, "ruler": "standard_single_target", "mode": "cycle"}
assert reference_batch({"a": fight})["prices"] == [{"task": "a", "rcs_ms": 2}]
mixed_rows = {"a": fight, "b": order, "c": fight}
mixed = reference_batch(mixed_rows)
assert mixed["qualified"] and not mixed["direct_measurement"]
assert {p["task"]: p["rcs_ms"] for p in mixed["prices"]} == {"a": 2, "b": 3, "c": 2}
retry = reference_batch(mixed_rows, mixed)
assert retry["inputs"] == 3 and retry["qualified"] and retry["direct_measurement"]
assert len(retry["prices"]) == 2 and all("complete_cpu_ms" in p for p in retry["prices"])
bad_rows = {"a": {**fight, "runs": 0}, "b": {**fight, "runs": False}, "c": {**fight, "weapon": "bad"}}
failed = reference_batch(bad_rows)
assert failed["rejected"] == {"unsupported run count": 2, "runs rejected": 1}
assert not failed["checks"] and not failed["qualified"]
recovered = reference_batch(bad_rows, failed)
assert recovered["inputs"] == 3 and not recovered["qualified"] and not recovered["prices"]
assert recovered["rejected"] == failed["rejected"]
workflow = (rcs.ROOT / ".github/workflows/rcs-reference.yml").read_text()
assert "jq -e '.qualified == true'" in workflow
print("RCS fight and order pricing, rejection counts and recovery evidence pass")
