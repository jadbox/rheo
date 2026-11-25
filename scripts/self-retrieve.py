#!/usr/bin/env python3
"""Retrieve retained self-repair cases by structure, not string similarity."""

from __future__ import annotations

import argparse
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
CASES = ROOT / "experiments/self-improve/self-repair.jsonl"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--diagnostic", default="")
    parser.add_argument("--language", default="")
    parser.add_argument("--oracle", default="")
    args = parser.parse_args()
    rows = []
    if CASES.is_file():
        rows = [json.loads(line) for line in CASES.read_text().splitlines() if line.strip()]
    matches = [
        row
        for row in rows
        if (not args.diagnostic or row.get("diagnostic") == args.diagnostic)
        and (not args.language or row.get("language") == args.language)
        and (not args.oracle or row.get("oracle") == args.oracle)
    ]
    if not matches:
        print("no retained case")
        return 1
    for row in matches:
        print(
            f"{row['diagnostic'] or row['case']} | {row['case']} | "
            f"fixed={row['fixed']} | {row['seconds']}s | {row.get('action','')}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
