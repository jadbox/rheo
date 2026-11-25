#!/usr/bin/env python3
"""Retrieve retained repair, definition, and scope cases by structure."""

from __future__ import annotations

import argparse
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
TIMINGS = ROOT / "experiments/self-improve/language-timings.json"
CASES = [
    ROOT / "experiments/self-improve/self-repair.jsonl",
    ROOT / "experiments/self-improve/self-repair-structural.jsonl",
    ROOT / "experiments/self-improve/language-cases.jsonl",
]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--diagnostic", default="")
    parser.add_argument("--language", default="")
    parser.add_argument("--oracle", default="")
    parser.add_argument("--rule", default="")
    parser.add_argument("--relation", default="")
    parser.add_argument("--schema", default="")
    args = parser.parse_args()
    rows = []
    for path in CASES:
        if path.is_file():
            rows.extend(
                json.loads(line)
                for line in path.read_text().splitlines()
                if line.strip()
            )
    timings = {}
    if TIMINGS.is_file():
        timings = json.loads(TIMINGS.read_text(encoding="utf-8"))
    matches = [
        row
        for row in rows
        if (not args.diagnostic or row.get("diagnostic") == args.diagnostic)
        and (not args.language or row.get("language") == args.language)
        and (not args.oracle or row.get("oracle") == args.oracle)
        and (not args.rule or row.get("rule") == args.rule)
        and (not args.relation or row.get("relation") == args.relation)
        and (not args.schema or row.get("schema") == args.schema)
    ]
    if not matches:
        print("no retained case")
        return 1
    for row in matches:
        seconds = timings.get(row["case"], row.get("seconds"))
        if "fixed" in row:
            print(
                f"{row.get('diagnostic','') or row['case']} | {row['case']} | "
                f"fixed={row['fixed']} | {seconds}s | {row.get('action','')}"
            )
        else:
            print(
                f"{row.get('rule','')}/{row.get('relation','')}/{row.get('schema','')} | "
                f"{row['case']} | {row['outcome']} | clean={row['clean']} | "
                f"supported={row['fully_supported']} | {seconds}s"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
