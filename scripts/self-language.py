#!/usr/bin/env python3
"""Compose the retained language/scope case bank from measured artifacts.

No row is authored by hand. Definition rows come from the two self-knowledge
runs; scope rows come from the reader's scope tests, each timed and re-run.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "experiments/self-improve/language-cases.jsonl"
BASELINE = ROOT / "experiments/self-improve/language-baseline.json"
TIMINGS = ROOT / "experiments/self-improve/language-timings.json"
SOURCES = {
    "contract": ROOT / "experiments/self-improve/self-knowledge.jsonl",
    "full-docs": ROOT / "experiments/self-improve/self-knowledge-full.jsonl",
}
SCOPE = "cargo test -p rheo-read --test scope"


def definition_rows() -> list[dict]:
    rows = []
    for document, path in SOURCES.items():
        if not path.is_file():
            continue
        for line in path.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            item = json.loads(line)
            rows.append(
                {
                    "family": f"definition-{document}",
                    "case": f"{document}-{item['term']}",
                    "document": document,
                    "rule": "definition_selection",
                    "relation": "property",
                    "schema": "term-definition",
                    "oracle": f"rheo-read ask {document}",
                    "outcome": item["outcome"],
                    "clean": item["clean"],
                    "fully_supported": item["supported"],
                    "_seconds": item["seconds"],
                }
            )
    return rows


def scope_names() -> list[str]:
    listed = subprocess.run(
        [*SCOPE.split(), "--", "--list"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    return [
        line.rsplit(": test", 1)[0]
        for line in listed.stdout.splitlines()
        if line.endswith(": test")
    ]


def scope_rows() -> list[dict]:
    # Warm the binary once; per-test time then means harness startup, not a build.
    subprocess.run(
        [*SCOPE.split(), "--", "--test-threads", "1"],
        cwd=ROOT,
        capture_output=True,
        check=False,
    )
    rows = []
    for name in scope_names():
        started = time.time()
        run = subprocess.run(
            [*SCOPE.split(), "--", name, "--exact"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        rows.append(
            {
                "family": "scope-fold",
                "case": name,
                "document": "scope-test",
                "rule": "scope_quantifier",
                "relation": "coverage",
                "schema": "scoped-property",
                "oracle": SCOPE,
                "outcome": "pass" if run.returncode == 0 else "fail",
                "clean": True,
                "fully_supported": run.returncode == 0,
                "_seconds": round(time.time() - started, 2),
            }
        )
    return rows


def summarize(rows: list[dict]) -> dict[str, dict[str, int]]:
    summary: dict[str, dict[str, int]] = {}
    for row in rows:
        family = summary.setdefault(row["family"], {"cases": 0, "clean": 0, "supported": 0})
        family["cases"] += 1
        family["clean"] += bool(row["clean"])
        family["supported"] += bool(row["fully_supported"])
    return summary


def split_timings(rows: list[dict]) -> dict[str, float]:
    timings = {}
    for row in rows:
        seconds = row.pop("_seconds", None)
        if seconds is not None:
            timings[row["case"]] = seconds
    return timings


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail when a family drops below its recorded baseline",
    )
    args = parser.parse_args()
    rows = definition_rows() + scope_rows()
    timings = split_timings(rows)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(
        "".join(json.dumps(row, sort_keys=True) + "\n" for row in rows),
        encoding="utf-8",
    )
    TIMINGS.write_text(
        json.dumps(timings, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT.relative_to(ROOT)} ({len(rows)} cases)")
    summary = summarize(rows)
    for family, counts in sorted(summary.items()):
        print(
            f"  {family}: {counts['cases']} cases, {counts['clean']} clean, "
            f"{counts['supported']} supported"
        )
    if not args.check:
        return 0
    if not BASELINE.is_file():
        print(f"no baseline: {BASELINE.relative_to(ROOT)}", file=sys.stderr)
        return 1
    baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    drops = []
    for family, counts in summary.items():
        base = baseline.get(family)
        if not base:
            continue
        if counts["clean"] < base["clean"]:
            drops.append(f"{family}: clean {counts['clean']} < {base['clean']}")
        if counts["supported"] < base["supported"]:
            drops.append(f"{family}: supported {counts['supported']} < {base['supported']}")
    if drops:
        print("regressed:\n  " + "\n  ".join(drops), file=sys.stderr)
        return 1
    print("baseline held")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
