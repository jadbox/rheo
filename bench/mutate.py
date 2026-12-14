#!/usr/bin/env python3
"""Phase 1 real-code bench: seed a change, keep the doc, judge both axes.

A **mutant** row changes the body's meaning; the doc now contradicts it, so the
expected verdict is `violated`. An **equivalent** row rewrites the body without
changing its meaning (operands exchanged); the expected verdict is `holds`.

Labels are independent of the engine: the mutation is the oracle.

- mutant -> `violated` (detected), `refused` (named gap), `holds` (false admit).
- equivalent -> `holds` (preserved), `refused` (named gap), `violated` (false alarm).

A false admit or a false alarm is the only failure; a refusal is a measured gap.

Usage: python3 bench/mutate.py [--json]
Env: RHEO_BIN.
"""

from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROWS = Path(__file__).with_name("mutations.json")
if "--rows" in sys.argv:
    ROWS = Path(sys.argv[sys.argv.index("--rows") + 1])
RHEO = Path(os.environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))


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
            changed = Path(tmp) / ("changed_" + Path(row["file"]).name)
            changed.write_text(source.replace(row["from"], row["to"], 1))
            start = time.perf_counter()
            before, _ = check(original, row["function"])
            after, detail = check(changed, row["function"])
            elapsed = time.perf_counter() - start
        times.append(elapsed)
        kind = row.get("kind", "mutant")
        if kind == "mutant":
            ok, wrong = after == "violated", after == "holds"
        else:
            ok, wrong = after == "holds", after == "violated"
        out.append(
            {
                "id": row["id"],
                "kind": kind,
                "function": row["function"],
                "original": before,
                "after": after,
                "ok": ok,
                "wrong": wrong,
                "gap": after in ("refused", "none"),
                "seconds": round(elapsed, 3),
                "detail": detail.splitlines()[0] if detail else "",
            }
        )

    mutants = [row for row in out if row["kind"] == "mutant"]
    equivalents = [row for row in out if row["kind"] == "equivalent"]
    detected = sum(row["ok"] for row in mutants)
    preserved = sum(row["ok"] for row in equivalents)
    gaps = sum(row["gap"] for row in out)
    wrong = sum(row["wrong"] for row in out)
    summary = {
        "rows": len(out),
        "mutants": len(mutants),
        "detected": detected,
        "equivalents": len(equivalents),
        "preserved": preserved,
        "gaps": gaps,
        "false": wrong,
        "p50_seconds": round(statistics.median(times), 3) if times else None,
        "results": out,
    }
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(
            f"mutations: {len(out)} rows | mutants {detected}/{len(mutants)} detected"
            f" | equivalents {preserved}/{len(equivalents)} preserved"
            f" | gaps {gaps} | false {wrong}"
        )
        for row in out:
            mark = "ok  " if row["ok"] else ("FAIL" if row["wrong"] else "gap ")
            print(
                f"  {mark} {row['id']:<24} {row['kind']:<10} "
                f"original={row['original']:<6} after={row['after']:<8} "
                f"{row['seconds']:.2f}s"
            )
        print(f"  p50={summary['p50_seconds']}s")
    # A refusal is a measured gap; a false verdict is the failure.
    return 1 if wrong else 0


if __name__ == "__main__":
    raise SystemExit(main())
