#!/usr/bin/env python3
"""Human-labelled general prose definition measurement over the local library.

Each row in `bench/definitions.tsv` is a human label: either `unknown` (the
corpus has no attested definition; a broad mention or homonym is a miss) or
`definition` (the expected source book and at least one expected answer term).
The run records source routing, honest refusal, and whether the answer carries
a `definition:` line. The `definition:` line is reported separately because a
labelled passage is not yet a definition.

Usage: python3 bench/definitions.py [--json]
Env: RHEO_BIN, RHEO_LIBRARY_DIR.
"""

from __future__ import annotations

import json
import os
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RHEO = Path(os.environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))
CASES = ROOT / "bench" / "definitions.tsv"
OUT = ROOT / "bench" / "definitions-results.json"


def load_cases() -> list[dict[str, str]]:
    rows = []
    for line in CASES.read_text().splitlines():
        if not line.strip() or line.startswith("question\t"):
            continue
        question, label, source, terms = line.split("\t")
        rows.append(
            {
                "question": question,
                "label": label,
                "sources": [part for part in source.split("|") if part != "-"],
                "terms": [part for part in terms.split("|") if part != "-"],
            }
        )
    return rows


def ask(question: str) -> tuple[float, str, int]:
    start = time.perf_counter()
    run = subprocess.run(
        [str(RHEO), "ask", question],
        cwd=ROOT,
        env=os.environ,
        text=True,
        capture_output=True,
        timeout=120,
    )
    elapsed = time.perf_counter() - start
    return elapsed, run.stdout + run.stderr, run.returncode


def parse(text: str) -> dict[str, object]:
    source_match = re.search(r"(?m)^source:\s*(.+?)\s*$", text)
    library_match = re.search(r"(?m)^library:\s*(.+?)\s*$", text)
    source = source_match.group(1) if source_match else (
        library_match.group(1) if library_match else None
    )
    unknown = text.lstrip().startswith("unknown:")
    definition_line = bool(re.search(r"(?m)^\s+definition:\s*", text))
    return {
        "source": source,
        "unknown": unknown,
        "definition_line": definition_line,
    }


def main() -> int:
    if not RHEO.is_file():
        print(f"missing {RHEO}", file=sys.stderr)
        return 2
    rows = []
    for case in load_cases():
        seconds, text, code = ask(case["question"])
        parsed = parse(text)
        source = parsed["source"] or ""
        source_ok = bool(case["sources"]) and any(
            item.lower() in source.lower() for item in case["sources"]
        )
        text_lower = text.lower()
        terms_ok = bool(case["terms"]) and any(
            term.lower() in text_lower for term in case["terms"]
        )
        if case["label"] == "unknown":
            routed_ok = bool(parsed["unknown"])
        else:
            routed_ok = source_ok and terms_ok
        rows.append(
            {
                "question": case["question"],
                "label": case["label"],
                "expected_sources": case["sources"],
                "source": source,
                "unknown": parsed["unknown"],
                "definition_line": parsed["definition_line"],
                "source_ok": source_ok,
                "terms_ok": terms_ok,
                "routed_ok": routed_ok,
                "seconds": round(seconds, 2),
                "exit": code,
                "first_line": text.splitlines()[0] if text.splitlines() else "",
            }
        )

    def count(label: str, key: str) -> tuple[int, int]:
        subset = [row for row in rows if row["label"] == label]
        return sum(bool(row[key]) for row in subset), len(subset)

    def summary(label: str) -> dict[str, object]:
        subset = [row for row in rows if row["label"] == label]
        times = [row["seconds"] for row in subset]
        routed, total = count(label, "routed_ok")
        return {
            "routed": routed,
            "total": total,
            "definition_lines": sum(bool(row["definition_line"]) for row in subset),
            "unknown": sum(bool(row["unknown"]) for row in subset),
            "p50_seconds": round(statistics.median(times), 2) if times else None,
            "p95_seconds": round(
                sorted(times)[max(0, int(len(times) * 0.95) - 1)], 2
            ) if times else None,
        }

    report = {
        "library": os.environ.get(
            "RHEO_LIBRARY_DIR", "~/.config/rheo-llm/library"
        ),
        "questions": len(rows),
        "unknown": summary("unknown"),
        "definition": summary("definition"),
        "all": {
            "routed": sum(bool(row["routed_ok"]) for row in rows),
            "total": len(rows),
            "definition_lines": sum(bool(row["definition_line"]) for row in rows),
        },
        "rows": rows,
    }
    OUT.write_text(json.dumps(report, indent=2) + "\n")
    if "--json" in sys.argv:
        print(json.dumps(report, indent=2))
    else:
        print(f"definitions: {len(rows)} questions")
        for label in ("definition", "unknown"):
            m = report[label]
            print(
                f"  {label:<10} routed {m['routed']}/{m['total']} | "
                f"definition lines {m['definition_lines']} | unknown {m['unknown']} | "
                f"p50 {m['p50_seconds']}s p95 {m['p95_seconds']}s"
            )
        print(
            f"  all        routed {report['all']['routed']}/{report['all']['total']} | "
            f"definition lines {report['all']['definition_lines']}"
        )
        for row in rows:
            mark = "ok  " if row["routed_ok"] else "MISS"
            line = row["first_line"][:70]
            print(
                f"  {mark} {row['question']:<38} source={row['source']} "
                f"def={row['definition_line']} | {line}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
