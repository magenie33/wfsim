# SPDX-License-Identifier: AGPL-3.0-or-later
"""Estimate immutable board simulation costs on the GitHub M1 reference."""
import argparse
import hashlib
import json
import platform
import statistics
import subprocess
import time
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


def measure(native, task, row, full=False):
    def api(route, body):
        return answer(native.api(route, encode(body)))
    order, setup = duration(lambda: api(b"/api/board/order", row))
    req = order["request"]
    runs = req["runs"]
    if type(runs) is not int or not 1 <= runs <= 1_000_000:
        raise ValueError("unsupported run count")
    estimates = []
    for rep in range(REPEATS):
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
        _, finish = duration(lambda: api(b"/api/board/score", {"request": req, "ruler": row["ruler"], "acc": acc}))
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


def normalize(receipt, before, after):
    first, last = control_scale(before["ratios"]), control_scale(after["ratios"])
    if max(first, last) / min(first, last) > 1.15:
        raise ValueError(f"Reference speed changed during batch: {first} -> {last}")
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
    parser.add_argument("--normalize", nargs=2, metavar=("BEFORE", "AFTER"), type=Path)
    args = parser.parse_args()
    if args.normalize:
        receipt = normalize(json.loads(args.input.read_text()), *(json.loads(f.read_text()) for f in args.normalize))
        args.output.write_text(json.dumps(receipt, indent=2) + "\n")
        return
    chip = subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip()
    if platform.machine() != REFERENCE["arch"] or platform.mac_ver()[0].split(".")[0] != "15" or chip.removesuffix(" (Virtual)") != REFERENCE["cpu"]:
        raise ValueError(f"Reference mismatch: {chip}, {platform.platform()}")
    manifest = json.loads(args.manifest.read_text())
    native = Native("reference", "official", args.manifest)
    if args.control:
        anchor = json.loads(args.input.read_text())
        if any(manifest[k] != anchor[k] for k in ("engine", "sha256", "data_sha256")):
            raise ValueError("Reference control artifacts changed")
        checks = []
        for control in anchor["controls"]:
            row, task = control["request"], control["task"]
            measure(native, task, row)
            observed = statistics.median(measure(native, task, row, full=True))
            checks.append(observed / control["cpu_ms"])
        args.output.write_text(json.dumps({"ratios": checks, "calibration_run": anchor["calibration_run"]}))
        control_scale(checks)
        print(f"Reference control ratios: {checks}")
        return
    rows = json.loads(args.input.read_text())
    # Prime the native registry and allocator outside the measured region.
    warm = json.loads((ROOT / "tests/gas/rows.json").read_text())[0]
    if rows:
        measure(native, "warm", warm)
    prices, checks, rejected = [], [], 0
    for task, row in sorted(rows.items(), key=lambda pair: digest(pair[0])):
        try:
            samples = measure(native, task, row)
        except ValueError:
            rejected += 1
            continue
        price = int(statistics.median(samples))
        if (max(samples) - min(samples)) / price > .50 or price > 86_400_000:
            rejected += 1
            continue
        prices.append({"task": task, "rcs_ms": price, "samples": samples})
    controls = {item["task"] for item in json.loads((ROOT / "tests/rcs/reference.json").read_text())["controls"]}
    independent = [item for item in prices if item["task"] not in controls]
    direct = len(independent) < 3
    for item in prices if direct else independent[:3]:
        task, price = item["task"], item["rcs_ms"]
        actual = statistics.median(measure(native, task, rows[task], full=True))
        checks.append({"task": task, "prediction": price, "observed": actual, "error": abs(price / actual - 1)})
        if direct:
            item["rcs_ms"] = actual
    errors = [row["error"] for row in checks]
    qualified = bool(prices) and (direct or (statistics.median(errors) <= .25 and max(errors) <= .50))
    receipt = {"engine": manifest["engine"], "model": model_for(manifest), "reference": REFERENCE,
               "os": platform.mac_ver()[0], "inputs": len(rows), "qualified": qualified, "direct_measurement": direct, "checks": checks,
               "noisy_or_oversize": rejected, "prices": prices}
    args.output.write_text(json.dumps(receipt, indent=2) + "\n")
    print(f"{len(rows)} inputs, {len(prices)} estimates, holdout errors {errors}, qualified={qualified}")


if __name__ == "__main__":
    main()
