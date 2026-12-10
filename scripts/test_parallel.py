#!/usr/bin/env python3
"""Run every workspace test binary in parallel.

`cargo test` runs test binaries one at a time. The workspace has 147 test
binaries; the longest is about 9 s, but the serial sum is about 91 s. The
binaries are independent processes, so a bounded pool runs them in a fraction
of that.

This is the fast triage loop, not the gate. Doctests belong to cargo, and a
gate must report its denominator: use `cargo test --workspace --no-fail-fast`
for the strict run. A few corpus tests share an external cache and can fail
only under concurrency (measured: `missing_conclusion` passes serially); run
with fewer workers or a serial corpus pass before calling such a failure real.

Usage:
  python3 scripts/test_parallel.py [workers]
"""

import concurrent.futures
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def build() -> list[str]:
    """Build every test target once and return its executable path."""
    started = time.time()
    run = subprocess.run(
        ["cargo", "test", "--workspace", "--no-run", "--message-format=json"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if run.returncode != 0:
        sys.stderr.write(run.stderr[-6000:])
        sys.exit(1)
    # Every workspace test target is reported, including the ones cargo's
    # fail-fast serial run never reaches. 455 targets this tree; a complete
    # serial run is several minutes.
    executables: set[str] = set()
    for line in run.stdout.splitlines():
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (
            message.get("reason") == "compiler-artifact"
            and message.get("target", {}).get("test")
            and message.get("executable")
        ):
            # `profile.test` selects a libtest binary; a build script has
            # `profile.test = false`. The workspace's target layout keeps the
            # executables under `build/<crate>/<hash>/out/`, so no `deps/`.
            executables.add(message["executable"])
    print(f"built {len(executables)} test binaries in {time.time() - started:.1f}s")
    return sorted(executables)


def run_one(executable: str, threads: int) -> tuple[str, int, str]:
    env = dict(os.environ)
    # Each binary gets its share of the cores; the workspace default (13) would
    # oversubscribe when several run at once.
    env["RUST_TEST_THREADS"] = str(max(1, threads))
    try:
        finished = subprocess.run(
            [executable, "--quiet"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            env=env,
            timeout=900,
        )
    except subprocess.TimeoutExpired:
        return executable, 124, "timed out after 900s"
    return executable, finished.returncode, (finished.stdout + finished.stderr)[-3000:]


def main() -> int:
    cores = os.cpu_count() or 4
    workers = int(sys.argv[1]) if len(sys.argv) > 1 else min(12, cores)
    workers = max(1, workers)
    threads = max(1, cores // workers)
    executables = build()
    started = time.time()
    failures: list[tuple[str, int, str]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
        futures = {
            pool.submit(run_one, executable, threads): executable
            for executable in executables
        }
        for future in concurrent.futures.as_completed(futures):
            executable, code, output = future.result()
            if code != 0:
                failures.append((executable, code, output))
    elapsed = time.time() - started
    print(
        f"ran {len(executables)} binaries in {elapsed:.1f}s "
        f"({workers} workers, {threads} threads each); {len(failures)} failed"
    )
    for executable, code, output in failures[:5]:
        print(f"\nFAIL ({code}) {executable}\n{output}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
