#!/usr/bin/env python3
"""Phase 1 pilot: run the contract corpus through `rheo ask "check ..."`.

This is the control, not the 30-50 real-task benchmark. Each task names a
function and the expected contract verdict; the runner reports the measured
verdict and the wall time.
"""

from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TASKS = Path(__file__).with_name("tasks.json")
RHEO = Path(os.environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))


def verdict(output: str) -> str:
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("contract:"):
            rest = line[len("contract:") :].strip()
            if rest.startswith("holds"):
                return "holds"
            if rest.startswith("violated"):
                return "violated"
            if rest.startswith("refused"):
                return "refused"
            return "unknown"
    return "none"


def main() -> int:
    if not RHEO.is_file():
        print(f"missing {RHEO}; run cargo build -p rheo-cli", file=sys.stderr)
        return 2
    tasks = json.loads(TASKS.read_text())["tasks"]
    rows = []
    times = []
    for task in tasks:
        target = f"{task['file']}:{task['function']}"
        start = time.perf_counter()
        run = subprocess.run(
            [str(RHEO), "ask", f"check {target}"],
            cwd=ROOT,
            text=True,
            capture_output=True,
        )
        elapsed = time.perf_counter() - start
        times.append(elapsed)
        got = verdict(run.stdout + "\n" + run.stderr)
        expected = task["expect"]
        rows.append(
            {
                "id": task["id"],
                "expected": expected,
                "got": got,
                "pass": got == expected,
                "seconds": round(elapsed, 3),
                "output": (run.stdout + run.stderr).strip(),
            }
        )

    passed = sum(row["pass"] for row in rows)
    summary = {
        "tasks": len(rows),
        "passed": passed,
        "failed": len(rows) - passed,
        "p50_seconds": round(statistics.median(times), 3) if times else None,
        "p95_seconds": round(
            sorted(times)[max(0, int(len(times) * 0.95) - 1)], 3
        )
        if times
        else None,
        "rows": rows,
    }
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(f"bench: {passed}/{len(rows)} tasks")
        for row in rows:
            mark = "ok  " if row["pass"] else "FAIL"
            print(
                f"  {mark} {row['id']:<22} expected={row['expected']:<8} "
                f"got={row['got']:<8} {row['seconds']:.2f}s"
            )
        print(f"  p50={summary['p50_seconds']}s p95={summary['p95_seconds']}s")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
