#!/usr/bin/env python3
"""Run every test binary at once instead of one after another.

`cargo test` builds the same binaries but runs them sequentially: 194 targets,
~0.7 s of startup each, dominated by process spawn rather than by assertions.
This runs GATE_JOBS of them concurrently, each with GATE_TEST_THREADS threads,
from its own package root (the cwd cargo would use) and with the inherited
environment, so a corpus gate still sees RHEO_REQUIRE_INPUTS.

GATE_SERIAL names binaries (substring match) to run alone first, for suites
that contend on a shared resource.
"""
import concurrent.futures
import json
import threading
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

root = Path(__file__).resolve().parent.parent
# A hard ceiling on CPU threads, not a target: this is a workstation, and a
# gate that eats every core makes the desktop stutter. Heavy suites share the
# budget; light suites are spawn-bound and run one test at a time each.
budget = max(1, int(os.environ.get("GATE_THREADS", "16")))
heavy_jobs = max(
    1, int(os.environ.get("GATE_HEAVY_JOBS", str(max(1, budget // 2))))
)
threads = max(
    1, min(int(os.environ.get("GATE_TEST_THREADS", "2")), budget // heavy_jobs)
)
# Suites that bind a port or drive an external tool must not race their
# siblings: they run alone, first.
serial = [
    part
    for part in os.environ.get("GATE_SERIAL", "serve").split(",")
    if part
]

scope = sys.argv[1:]
built = subprocess.run(
    ["cargo", "test", "--no-run", "--message-format=json", *(scope or ["--workspace"])],
    cwd=root,
    stdout=subprocess.PIPE,
    check=False,
)
if built.returncode != 0:
    sys.exit(built.returncode)

targets = {}
for line in built.stdout.decode().splitlines():
    try:
        artifact = json.loads(line)
    except ValueError:
        continue
    if artifact.get("reason") != "compiler-artifact":
        continue
    exe = artifact.get("executable")
    if not exe or not artifact.get("profile", {}).get("test"):
        continue
    targets.setdefault(exe, str(Path(artifact["manifest_path"]).parent))

def count_tests(exe: str, package: str) -> int:
    listed = subprocess.run(
        [exe, "--list"],
        cwd=package,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        env=os.environ,
    )
    return sum(1 for line in listed.stdout.decode().splitlines() if line.endswith(": test"))

def run(exe: str, package: str, count: int, limit: list[str]) -> tuple:
    log = Path(tempfile.mkdtemp(prefix="rheo-test-")) / "log"
    began = time.monotonic()
    with log.open("w") as handle:
        code = subprocess.run(
            [exe] + limit,
            cwd=package,
            stdout=handle,
            stderr=subprocess.STDOUT,
            env=os.environ,
        ).returncode
    spent = time.monotonic() - began
    name = Path(exe).name
    if code != 0:
        print(f"FAIL {name}\n" + log.read_text()[-4000:])
    return code, spent, name

started = time.monotonic()
ordered = list(targets.items())
counts = {}
with concurrent.futures.ThreadPoolExecutor(max_workers=16) as pool:
    futures = {pool.submit(count_tests, exe, pkg): exe for exe, pkg in ordered}
    for future in concurrent.futures.as_completed(futures):
        counts[futures[future]] = future.result()
results = []
serial_suites = [(exe, pkg) for exe, pkg in ordered if any(s in exe for s in serial)]
for exe, pkg in serial_suites:
    results.append(run(exe, pkg, counts[exe], [f"--test-threads={threads}"]))
heavy = [(exe, pkg) for exe, pkg in ordered if (exe, pkg) not in serial_suites and counts[exe] >= 20]
light = [(exe, pkg) for exe, pkg in ordered if (exe, pkg) not in serial_suites and counts[exe] < 20]
# One budget, weighted: a heavy suite costs a thread per test thread it runs,
# a light suite one. A semaphore packs both phases together, so the cheap
# suites fill the slack while a heavy suite is mid-run instead of waiting for
# the whole heavy phase to drain.
slots = threading.Semaphore(budget)


def scheduled(exe: str, package: str, count: int, weight: int) -> tuple:
    limit = [f"--test-threads={weight}"] if weight > 1 else ["--test-threads=1"]
    with slots_guard:
        slots.acquire(weight)
    try:
        return run(exe, package, count, limit)
    finally:
        with slots_guard:
            slots.release(weight)


slots_guard = threading.Lock()
heavy.sort(key=lambda pair: -counts[pair[0]])
plan = [(exe, pkg, counts[exe], threads) for exe, pkg in heavy]
plan += [(exe, pkg, counts[exe], 1) for exe, pkg in light]
phase = time.monotonic()
with concurrent.futures.ThreadPoolExecutor(max_workers=len(plan)) as pool:
    futures = [pool.submit(scheduled, exe, pkg, n, w) for exe, pkg, n, w in plan]
    results.extend(future.result() for future in concurrent.futures.as_completed(futures))
phase_wall = time.monotonic() - phase
wall = time.monotonic() - started
failed = [name for code, _, name in results if code != 0]
work = sum(spent for _, spent, _ in results)
print(
    f"{len(results)} binaries ({len(heavy)} heavy, {len(light)} light), "
    f"{work:.1f}s of work in {wall:.1f}s wall"
)
print(f"  {len(heavy)} heavy + {len(light)} light in {phase_wall:.1f}s")
for spent, name in sorted((spent, name) for _, spent, name in results)[-8:][::-1]:
    print(f"  {spent:6.2f}s  {name}")
if failed:
    print("failed: " + ", ".join(sorted(failed)))
    sys.exit(1)
