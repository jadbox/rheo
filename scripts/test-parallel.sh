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
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

root = Path(__file__).resolve().parent.parent
jobs = int(os.environ.get("GATE_JOBS", "8"))
# An empty GATE_TEST_THREADS keeps every binary at its default (nproc).
threads = os.environ.get("GATE_TEST_THREADS", "2")
serial = [part for part in os.environ.get("GATE_SERIAL", "").split(",") if part]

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

def run(exe: str, package: str, count: int) -> tuple:
    log = Path(tempfile.mkdtemp(prefix="rheo-test-")) / "log"
    # A suite with many tests needs the machine's threads; a handful of tests is
    # spawn-bound, so many small suites run at once instead.
    if threads:
        limit = [f"--test-threads={threads}"]
    elif count >= 20:
        limit = []
    else:
        limit = ["--test-threads=2"]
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
    results.append(run(exe, pkg, counts[exe]))
heavy = [(exe, pkg) for exe, pkg in ordered if (exe, pkg) not in serial_suites and counts[exe] >= 20]
light = [(exe, pkg) for exe, pkg in ordered if (exe, pkg) not in serial_suites and counts[exe] < 20]
if heavy:
    heavy_jobs = int(os.environ.get("GATE_HEAVY_JOBS", "4"))
    with concurrent.futures.ThreadPoolExecutor(max_workers=min(heavy_jobs, len(heavy))) as pool:
        futures = [pool.submit(run, exe, pkg, counts[exe]) for exe, pkg in heavy]
        results.extend(future.result() for future in concurrent.futures.as_completed(futures))
if light:
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs * 2) as pool:
        futures = [pool.submit(run, exe, pkg, counts[exe]) for exe, pkg in light]
        results.extend(future.result() for future in concurrent.futures.as_completed(futures))
wall = time.monotonic() - started
failed = [name for code, _, name in results if code != 0]
work = sum(spent for _, spent, _ in results)
print(
    f"{len(results)} binaries ({len(heavy)} heavy, {len(light)} light), "
    f"{work:.1f}s of work in {wall:.1f}s wall"
)
for spent, name in sorted((spent, name) for _, spent, name in results)[-8:][::-1]:
    print(f"  {spent:6.2f}s  {name}")
if failed:
    print("failed: " + ", ".join(sorted(failed)))
    sys.exit(1)
