#!/usr/bin/env python3
"""Phase 1 real-code detection bench: seed a body change, keep the doc.

Each row names a real function, a literal in its body, and the replacement.
The label is independent of the engine: the doc is untouched, the body now
disagrees. `violated` is the detection; `refused` is a named coverage gap (not
a pass); `holds` is a false admit and the only fatal outcome.

Usage: python3 bench/mutate.py [--json]
Env: RHEO_BIN.
"""

from __future__ import annotations

import json
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROWS = Path(__file__).with_name("mutations.json")
RHEO = Path(__import__("os").environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))


def verdict(text: str) -> str:
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("contract:"):
            rest = line[len("contract:") :].strip()
            for word in ("holds", "violated", "refused"):
                if rest.startswith(word):
                    return word
            return "unknown"
    return "none"


def check(target: Path, name: str) -> tuple[str, str]:
    run = subprocess.run(
        [str(RHEO), "ask", f"check {target}:{name}"],
        cwd=ROOT,
        text=True,
        capture_output=True,
    )
    text = (run.stdout + "\n" + run.stderr).strip()
    return verdict(text), text


def main() -> int:
    if not RHEO.is_file():
        print(f"missing {RHEO}; run cargo build -p rheo-cli", file=sys.stderr)
        return 2
    rows = json.loads(ROWS.read_text())["rows"]
    out, times = [], []
    for row in rows:
        source = (ROOT / row["file"]).read_text()
        if row["from"] not in source:
            raise SystemExit(f"{row['id']}: `{row['from']}` not in {row['file']}")
        with tempfile.TemporaryDirectory(prefix="rheo-mut-") as tmp:
            original = Path(tmp) / Path(row["file"]).name
            original.write_text(source)
            mutant = Path(tmp) / ("mutant_" + Path(row["file"]).name)
            mutant.write_text(source.replace(row["from"], row["to"], 1))
            start = time.perf_counter()
            before, _ = check(original, row["function"])
            after, detail = check(mutant, row["function"])
            elapsed = time.perf_counter() - start
        times.append(elapsed)
        out.append(
            {
                "id": row["id"],
                "function": row["function"],
                "original": before,
                "mutant": after,
                "detected": after == "violated",
                "false_admit": after == "holds",
                "gap": after in ("refused", "none"),
                "seconds": round(elapsed, 3),
                "predicted": row["expect"],
                "detail": detail.splitlines()[0] if detail else "",
            }
        )

    detected = sum(row["detected"] for row in out)
    refused = sum(row["gap"] for row in out)
    false = sum(row["false_admit"] for row in out)
    summary = {
        "rows": len(out),
        "detected": detected,
        "refused": refused,
        "false_admit": false,
        "p50_seconds": round(statistics.median(times), 3) if times else None,
        "results": out,
    }
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(
            f"mutations: {len(out)} rows | detected {detected} | "
            f"refused {refused} | false-admit {false}"
        )
        for row in out:
            mark = "ok  " if row["detected"] else ("FAIL" if row["false_admit"] else "gap ")
            print(
                f"  {mark} {row['id']:<22} original={row['original']:<6} "
                f"mutant={row['mutant']:<8} {row['seconds']:.2f}s"
            )
        print(f"  p50={summary['p50_seconds']}s")
    # A refusal is a measured gap; a false admit is the failure.
    return 1 if false else 0


if __name__ == "__main__":
    raise SystemExit(main())
