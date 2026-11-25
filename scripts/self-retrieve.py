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


def review_cost(row: dict) -> dict | None:
    trace = row.get("candidates") or []
    if not trace:
        return None
    chosen = next((item for item in trace if item.get("chosen")), None)
    return {
        "attempts": len(trace),
        "refused": trace.index(chosen) if chosen else len(trace),
        "inserted": chosen["inserted"] if chosen else 0,
        "winner": chosen["source"] if chosen else "none",
    }


def key_of(row: dict) -> str:
    if row.get("diagnostic"):
        return row["diagnostic"]
    return f"{row.get('rule','')}/{row.get('relation','')}/{row.get('schema','')}"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--diagnostic", default="")
    parser.add_argument("--language", default="")
    parser.add_argument("--oracle", default="")
    parser.add_argument("--rule", default="")
    parser.add_argument("--relation", default="")
    parser.add_argument("--schema", default="")
    parser.add_argument(
        "--by-cost",
        action="store_true",
        help="order matches by attempts, then inserted text, then case",
    )
    parser.add_argument(
        "--compare",
        action="store_true",
        help="report keys whose order changes under --by-cost",
    )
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
    order = {row["case"]: position for position, row in enumerate(matches)}
    if args.compare:
        keys = sorted({key_of(row) for row in matches})
        changed = 0
        for key in keys:
            group = [row for row in matches if key_of(row) == key]
            plain = [row["case"] for row in group]
            ordered = [
                row["case"]
                for row in sorted(
                    group,
                    key=lambda row: (
                        (review_cost(row) or {}).get("attempts", 9999),
                        (review_cost(row) or {}).get("inserted", 9999),
                        order[row["case"]],
                    ),
                )
            ]
            if plain != ordered:
                changed += 1
                print(f"{key}: order changes")
                print(f"  bank:  {', '.join(plain)}")
                print(f"  cost:  {', '.join(ordered)}")
        print(f"{len(keys)} keys, {changed} reorder under review cost")
        return 0
    if args.by_cost:
        matches.sort(
            key=lambda row: (
                (review_cost(row) or {}).get("attempts", 9999),
                (review_cost(row) or {}).get("inserted", 9999),
                order[row["case"]],
            )
        )
    for row in matches:
        seconds = timings.get(row["case"], row.get("seconds"))
        if "fixed" in row:
            cost = review_cost(row)
            review = (
                f" | attempts={cost['attempts']}"
                f" inserted={cost['inserted']}"
                f" refused={cost['refused']}"
                f" winner={cost['winner']}"
                if cost
                else ""
            )
            print(
                f"{row.get('diagnostic','') or row['case']} | {row['case']} | "
                f"fixed={row['fixed']} | {seconds}s | {row.get('action','')}"
                f"{review}"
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
