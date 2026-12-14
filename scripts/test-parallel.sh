#!/usr/bin/env python3
"""Run the workspace test binaries concurrently, under a hard resource cap.

"cargo test" runs the binaries one after another; they are mostly spawn-bound,
so a sequential run wastes most of the machine. This builds once, then packs
the binaries into a fixed thread budget:

  * a heavy suite (>= GATE_HEAVY_TESTS tests) runs with GATE_TEST_THREADS
    test threads and costs that many slots;
  * a light suite runs one test at a time and costs one slot.

The budget is a ceiling, not a target: the machine is a workstation and a gate
that eats every core makes the desktop stutter. When the wall deadline passes,
suites that have not started are reported skipped and the gate fails, so a
wedged test cannot hang the terminal.

Environment:
  GATE_THREADS       thread ceiling (default 13: 40% of a 32-thread
                     workstation, so the desktop keeps breathing room)
  GATE_TEST_THREADS  test threads for a heavy suite (default 2)
  GATE_HEAVY_TESTS   minimum tests for a heavy suite (default 8; a
                     9-test corpus suite timed out serialized at 120 s)
  GATE_SUITE_TIMEOUT seconds per suite (default 120)
  GATE_WALL_LIMIT    seconds for the test phase (default 170)
  GATE_SERIAL        binaries to run alone first (default "serve")
"""
import concurrent.futures
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

root = Path(__file__).resolve().parent.parent
budget = max(1, int(os.environ.get("GATE_THREADS", "13")))
threads = max(1, min(int(os.environ.get("GATE_TEST_THREADS", "2")), budget))
heavy_tests = max(1, int(os.environ.get("GATE_HEAVY_TESTS", "8")))
suite_limit = float(os.environ.get("GATE_SUITE_TIMEOUT", "120"))
wall_limit = float(os.environ.get("GATE_WALL_LIMIT", "170"))
serial = [part for part in os.environ.get("GATE_SERIAL", "serve").split(",") if part]

scope = sys.argv[1:]
build_began = time.monotonic()
built = subprocess.run(
    ["cargo", "test", "--no-run", "--message-format=json", *(scope or ["--workspace"])],
    cwd=root,
    stdout=subprocess.PIPE,
    check=False,
)
build_spent = time.monotonic() - build_began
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


def run(exe: str, package: str, limit: list[str], timeout: float) -> tuple:
    log = Path(tempfile.mkdtemp(prefix="rheo-test-")) / "log"
    began = time.monotonic()
    code = 1
    # The fixture tests spawn `cargo test` in throwaway crates of the same
    # package name. An inherited CARGO_TARGET_DIR makes those crates share one
    # target dir, and the verifier can then run another crate's stale test
    # binary (a write was kept because someone else's tests "passed").
    env = {key: value for key, value in os.environ.items() if key != "CARGO_TARGET_DIR"}
    with log.open("w") as handle:
        try:
            code = subprocess.run(
                [exe] + limit,
                cwd=package,
                stdout=handle,
                stderr=subprocess.STDOUT,
                env=env,
                timeout=timeout,
            ).returncode
        except subprocess.TimeoutExpired:
            code = 124
    spent = time.monotonic() - began
    name = Path(exe).name
    if code != 0:
        reason = f" (timeout {timeout:.0f}s)" if code == 124 else ""
        print(f"FAIL {name}{reason}\n" + log.read_text()[-4000:])
    return code, spent, name


started = time.monotonic()
deadline = started + wall_limit
counts = {}
with concurrent.futures.ThreadPoolExecutor(max_workers=budget) as pool:
    futures = {pool.submit(count_tests, exe, pkg): exe for exe, pkg in targets.items()}
    for future in concurrent.futures.as_completed(futures):
        counts[futures[future]] = future.result()

results = []
serial_suites = [(exe, pkg) for exe, pkg in targets.items() if any(s in exe for s in serial)]
for exe, pkg in serial_suites:
    results.append(run(exe, pkg, [f"--test-threads={threads}"], suite_limit))

rest = [(exe, pkg) for exe, pkg in targets.items() if (exe, pkg) not in serial_suites]
heavy = sorted(
    [(exe, pkg) for exe, pkg in rest if counts[exe] >= heavy_tests],
    key=lambda pair: -counts[pair[0]],
)
light = [(exe, pkg) for exe, pkg in rest if counts[exe] < heavy_tests]

slots = threading.Semaphore(budget)


def scheduled(exe: str, package: str, weight: int) -> tuple:
    limit = [f"--test-threads={weight}"] if weight > 1 else ["--test-threads=1"]
    remaining = deadline - time.monotonic()
    if remaining <= 0 or not slots.acquire(timeout=remaining):
        print(f"SKIP {Path(exe).name}: gate wall limit {wall_limit:.0f}s")
        return 1, 0.0, Path(exe).name
    try:
        return run(exe, package, limit, min(suite_limit, max(remaining, 1.0)))
    finally:
        slots.release(weight)


# Heavy first so the longest suites start early; light suites fill the slack
# while a heavy suite is mid-run, so both shapes share one budget.
plan = [(exe, pkg, threads) for exe, pkg in heavy] + [(exe, pkg, 1) for exe, pkg in light]
with concurrent.futures.ThreadPoolExecutor(max_workers=len(plan)) as pool:
    futures = [pool.submit(scheduled, exe, pkg, weight) for exe, pkg, weight in plan]
    results.extend(future.result() for future in concurrent.futures.as_completed(futures))

wall = time.monotonic() - started
failed = [name for code, _, name in results if code != 0]
work = sum(spent for _, spent, _ in results)
print(
    f"{len(results)} binaries ({len(heavy)} heavy, {len(light)} light), "
    f"{work:.1f}s of work in {wall:.1f}s wall (build {build_spent:.1f}s)"
)
for spent, name in sorted((spent, name) for _, spent, name in results)[-8:][::-1]:
    print(f"  {spent:6.2f}s  {name}")
if failed:
    print("failed: " + ", ".join(sorted(failed)))
    sys.exit(1)
