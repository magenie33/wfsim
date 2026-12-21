# SPDX-License-Identifier: AGPL-3.0-or-later
"""Estimate immutable board simulation costs on the GitHub M1 reference."""
import argparse
import ctypes
import hashlib
import json
import platform
import statistics
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

from bench_popular_dll import Native, answer, encode
from compute_rcs import digest

ROOT = Path(__file__).resolve().parents[1]
CHUNK = 4
REPEATS = 3
STRATA = 4
REFERENCE = {"runner": "macos-15", "arch": "arm64", "cpu": "Apple M1", "threads": 1}


def model_for(manifest):
    # Price rows are immutable under this version of the sampling procedure.
    return digest({"reference": REFERENCE, "procedure": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                   "controls": digest(json.loads((ROOT / "tests/rcs/reference.json").read_text())),
                   "adapter": hashlib.sha256((ROOT / "scripts/bench_popular_dll.py").read_bytes()).hexdigest(),
                   "engine": manifest["engine"], "binary": manifest["sha256"], "data": manifest["data_sha256"]})


def indexes(task, runs, repeat):
    if runs <= CHUNK * STRATA:
        return list(range(0, runs, CHUNK))
    starts = []
    for k in range(STRATA):
        lo, hi = k * runs // STRATA, (k + 1) * runs // STRATA
        seed = int(digest([task, repeat, k]), 16)
        starts.append(lo + seed % (hi - lo - CHUNK + 1))
    return starts


def duration(call):
    start = time.process_time_ns()
    result = call()
    return result, (time.process_time_ns() - start) / 1e6


def measure(native, task, row, full=False, repetitions=range(REPEATS)):
    def api(route, body):
        try:
            return answer(native.api(route, encode(body)))
        except ValueError as exc:
            # Native errors may contain private request data.
            raise ValueError(route.decode().split("/")[-1] + " rejected") from exc

    if "record" in row:
        order, setup = duration(lambda: api(b"/api/board/order", row))
        req = order["request"]
    else:
        # Build workflows queue the fight itself.
        req, setup = row, 0.0
    runs = req.get("runs")
    if type(runs) is not int or not 1 <= runs <= 1_000_000:
        raise ValueError("unsupported run count")
    estimates = []
    for rep in repetitions:
        acc, cpu, sampled = None, 0, 0
        starts = range(0, runs, CHUNK) if full else indexes(task, runs, rep)
        for start in starts:
            count = min(CHUNK, runs - start)
            def piece():
                shards = api(b"/api/board/runs", {"request": req, "from": start, "count": count})["shards"]
                if len(shards) != count:
                    raise ValueError("incomplete native sample")
                return api(b"/api/board/fold", {"request": req, "pieces": shards, "acc": acc})["acc"]
            acc, elapsed = duration(piece)
            cpu += elapsed
            sampled += count
        score = {"request": req, "acc": acc}
        if row.get("ruler") is not None:
            score["ruler"] = row["ruler"]
        _, finish = duration(lambda: api(b"/api/board/score", score))
        estimates.append(max(1, round(setup + cpu * runs / sampled + finish)))
    return estimates


def control_scale(ratios):
    if len(ratios) < 3 or not all(.5 <= r <= 2.0 for r in ratios):
        raise ValueError(f"Reference speed outside calibration range: {ratios}")
    for i, ratio in enumerate(ratios):
        other = statistics.median(ratios[:i] + ratios[i+1:])
        if abs(ratio / other - 1) > .20:
            raise ValueError(f"Reference controls disagree across workload types: {ratios}")
    return statistics.median(ratios)


class WindowDrift(ValueError):
    pass


def normalize(receipt, before, after):
    first, last = control_scale(before["ratios"]), control_scale(after["ratios"])
    if max(first, last) / min(first, last) > 1.15:
        raise WindowDrift(f"Reference speed changed during batch: {first} -> {last}")
    scale = (first * last) ** .5
    for item in receipt["prices"]:
        item["raw_cpu_ms"] = item["rcs_ms"]
        item["rcs_ms"] = max(1, round(item["raw_cpu_ms"] / scale))
        if item["rcs_ms"] > 86_400_000:
            raise ValueError("Reference price exceeds the supported range")
    receipt["scale"] = scale
    receipt["control_before"] = before
    receipt["control_after"] = after
    return receipt


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("manifest", type=Path)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--control", action="store_true")
    parser.add_argument("--direct-recovery", type=Path)
    parser.add_argument("--normalize", nargs=2, metavar=("BEFORE", "AFTER"), type=Path)
    args = parser.parse_args()
    if args.normalize:
        receipt = normalize(json.loads(args.input.read_text()), *(json.loads(f.read_text()) for f in args.normalize))
        args.output.write_text(json.dumps(receipt, indent=2) + "\n")
        return
    chip = subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip()
    if platform.machine() != REFERENCE["arch"] or platform.mac_ver()[0].split(".")[0] != "15" or chip.removesuffix(" (Virtual)") != REFERENCE["cpu"]:
        raise ValueError(f"Reference mismatch: {chip}, {platform.platform()}")
    # Select a consistent macOS scheduler class for this serial compute lane.
    qos = ctypes.CDLL("/usr/lib/libSystem.B.dylib").pthread_set_qos_class_self_np
    if qos(0x19, 0) != 0:  # QOS_CLASS_USER_INITIATED
        raise RuntimeError("could not set reference thread QoS")
    manifest = json.loads(args.manifest.read_text())
    native = Native("reference", "official", args.manifest)
    if args.control:
        anchor = json.loads(args.input.read_text())
        if any(manifest[k] != anchor[k] for k in ("engine", "sha256", "data_sha256")):
            raise ValueError("Reference control artifacts changed")
        controls = anchor["controls"]
        for control in controls:
            measure(native, control["task"], control["request"], full=True, repetitions=[0])
        timings = [[] for _ in controls]
        # Rotate positions so warm-up and time-dependent drift are not confounded with task.
        for rep in range(REPEATS):
            for offset in range(len(controls)):
                i = (rep + offset) % len(controls)
                control = controls[i]
                timings[i].extend(measure(native, control["task"], control["request"], full=True, repetitions=[rep]))
        checks = [statistics.median(times) / c["cpu_ms"] for times, c in zip(timings, controls, strict=True)]
        args.output.write_text(json.dumps({"ratios": checks, "calibration_run": anchor["calibration_run"]}))
        control_scale(checks)
        print(f"Reference control ratios: {checks}")
        return
    rows = json.loads(args.input.read_text())
    # Prime the native registry and allocator outside the measured region.
    warm = json.loads((ROOT / "tests/gas/rows.json").read_text())[0]
    if rows:
        measure(native, "warm", warm)
    prices, checks, exact, rejected = [], [], {}, Counter()

    def write_receipt(direct):
        receipt = {"engine": manifest["engine"], "model": model_for(manifest), "reference": REFERENCE,
                   "os": platform.mac_ver()[0], "inputs": len(rows), "qualified": bool(prices),
                   "direct_measurement": direct, "checks": checks, "prices": prices,
                   "noisy_or_oversize": rejected["noisy_or_oversize"], "rejected": rejected}
        args.output.write_text(json.dumps(receipt, indent=2) + "\n")
        print(f"{len(rows)} inputs, {len(prices)} estimates, holdout errors {[c['error'] for c in checks]}, "
              f"qualified={bool(prices)}, rejected={dict(rejected)}")

    if args.direct_recovery:
        rejected_batch = json.loads(args.direct_recovery.read_text())
        if rejected_batch["model"] != model_for(manifest):
            raise ValueError("Recovery model mismatch")
        if rejected_batch["inputs"] != len(rows):
            raise ValueError("Recovery input count mismatch")
        rejected.update(rejected_batch["rejected"])
        # Bound the extra work. Only complete, newly timed tasks can be recovered.
        selected = sorted(rejected_batch["checks"], key=lambda check: check["observed"])[:2]
        for check in selected:
            task = check["task"]
            try:
                cpu = measure(native, task, rows[task], full=True)
            except ValueError as exc:
                rejected[str(exc)] += 1
                continue
            price = int(statistics.median(cpu))
            if (max(cpu) - min(cpu)) / price <= .50 and price <= 86_400_000:
                prices.append({"task": task, "rcs_ms": price, "complete_cpu_ms": cpu})
            else:
                rejected["noisy_or_oversize"] += 1
        write_receipt(True)
        return
    controls = {item["task"] for item in json.loads((ROOT / "tests/rcs/reference.json").read_text())["controls"]}
    ordered = sorted(rows, key=digest)
    independent = [task for task in ordered if task not in controls]
    direct = len(independent) < 3
    audits = set(ordered if direct else independent[:3])
    for task in ordered:
        row, samples, complete = rows[task], [], []
        try:
            for rep in range(REPEATS):
                if task in audits and rep % 2:
                    complete.extend(measure(native, task, row, True, [rep]))
                samples.extend(measure(native, task, row, False, [rep]))
                if task in audits and not rep % 2:
                    complete.extend(measure(native, task, row, True, [rep]))
        except ValueError as exc:
            rejected[str(exc)] += 1
            continue
        price = int(statistics.median(samples))
        if complete:
            actual = int(statistics.median(complete))
            checks.append({"task": task, "prediction": price, "observed": actual, "error": abs(price / actual - 1),
                           "complete_cpu_ms": complete})
            if (max(complete) - min(complete)) / actual <= .50 and actual <= 86_400_000:
                exact[task] = actual
        if (max(samples) - min(samples)) / price <= .50 and price <= 86_400_000:
            prices.append({"task": task, "rcs_ms": price, "samples": samples})
        else:
            rejected["noisy_or_oversize"] += 1
    errors = [row["error"] for row in checks]
    predictions_ok = len(exact) >= 3 and statistics.median(errors) <= .25 and max(errors) <= .50
    if direct or not predictions_ok:
        # A poor predictor cannot invalidate an independent full CPU measurement.
        prices = [{"task": task, "rcs_ms": value} for task, value in exact.items()]
        direct = True
    write_receipt(direct)


if __name__ == "__main__":
    try:
        main()
    except WindowDrift as exc:
        print(str(exc), file=sys.stderr)
        sys.exit(75)
