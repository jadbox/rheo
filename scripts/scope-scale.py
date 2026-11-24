#!/usr/bin/env python3
"""Measure the multi-document scope on a warm ledger cache.

Usage: scripts/scope-scale.py [documents...]

Peak RSS is sampled from /proc/<pid>/status while the reader runs. The cache is
content-addressed and isolated under the work directory, so a second run is a
warm-cache measurement.
"""

import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
READER = Path(os.environ.get("RHEO_READ_BIN", ROOT / "target/debug/rheo-read"))
WORDNET = Path(os.environ.get("RHEO_WORDNET", ROOT / "training/lexicons/wordnet-3.1/dict"))
WORK = Path(os.environ.get("RHEO_SCOPE_SCALE_DIR", ROOT / "tmpagent/scope-scale"))


def generate(count: int, directory: Path) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    for index in range(1, count + 1):
        (directory / f"doc-{index}.txt").write_text(
            f"=== page 1 ===\nAlpha{index} is a distinct test entity number {index}.\n"
        )


def peak_rss_kb(pid: int) -> int:
    try:
        with open(f"/proc/{pid}/status") as status:
            for line in status:
                if line.startswith("VmHWM:"):
                    return int(line.split()[1])
    except FileNotFoundError:
        pass
    return 0


def measure(count: int, runs: int) -> str:
    directory = WORK / str(count)
    cache = WORK / "cache"
    generate(count, directory)
    times = []
    rss = 0
    cache_line = ""
    for _ in range(runs):
        started = time.monotonic()
        process = subprocess.Popen(
            [
                str(READER),
                "--ask",
                "--scope",
                str(directory),
                "--any",
                "--question",
                "what is alpha1?",
                "--wordnet",
                str(WORDNET),
                "--cache",
                str(cache),
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            text=True,
        )
        while process.poll() is None:
            rss = max(rss, peak_rss_kb(process.pid))
            time.sleep(0.005)
        stderr = process.stderr.read() if process.stderr else ""
        times.append((time.monotonic() - started) * 1000.0)
        found = re.search(r"cache (\d+) hits, (\d+) misses", stderr)
        if found:
            cache_line = found.group(0)
    cold = times[0]
    warm = sorted(times[1:]) or [cold]

    def rank(percentile: float) -> float:
        index = max(0, min(len(warm) - 1, int(round((len(warm) - 1) * percentile))))
        return warm[index]

    return (
        f"documents={count} runs={len(times)} cold={cold:.0f}ms "
        f"warm_p50={rank(0.50):.0f}ms warm_p95={rank(0.95):.0f}ms "
        f"max_rss={rss}KB {cache_line}"
    )


def main() -> int:
    if not READER.is_file():
        print(f"scope-scale: {READER} is not built", file=sys.stderr)
        return 2
    if not WORDNET.is_dir():
        print(f"scope-scale: {WORDNET} is missing", file=sys.stderr)
        return 2
    sizes = [int(value) for value in sys.argv[1:]] or [100, 1000]
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir(parents=True, exist_ok=True)
    for size in sizes:
        runs = 3 if size >= 1000 else 5
        print(measure(size, runs), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
