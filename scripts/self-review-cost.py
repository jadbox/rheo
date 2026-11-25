#!/usr/bin/env python3
"""Clock a human review, one patch at a time.

    python3 scripts/self-review-cost.py list
    python3 scripts/self-review-cost.py start plugin-calc-missing-arc-import
    ...read the patch...
    python3 scripts/self-review-cost.py stop plugin-calc-missing-arc-import
    python3 scripts/self-review-cost.py report

Minutes are wall-clock between start and stop. They are not inferred from a
diffstat, an agent run, or a gate duration: only a person reading the patch can
produce them.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import statistics
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
LOG = ROOT / "experiments/self-improve/review-cost.jsonl"
OPEN = ROOT / "experiments/self-improve/review-open.json"
CASES = [
    ROOT / "experiments/self-improve/self-repair.jsonl",
    ROOT / "experiments/self-improve/self-repair-structural.jsonl",
]


def load_open() -> dict[str, float]:
    if OPEN.is_file():
        return json.loads(OPEN.read_text())
    return {}


def save_open(state: dict[str, float]) -> None:
    OPEN.write_text(json.dumps(state, indent=2, sort_keys=True) + "\n")


def rows() -> list[dict]:
    if not LOG.is_file():
        return []
    return [json.loads(line) for line in LOG.read_text().splitlines() if line.strip()]


def cases() -> list[str]:
    names = []
    for path in CASES:
        if not path.is_file():
            continue
        for line in path.read_text().splitlines():
            if line.strip():
                names.append(json.loads(line)["case"])
    return names


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["list", "start", "stop", "report", "clear"])
    parser.add_argument("patch", nargs="?")
    args = parser.parse_args()
    state = load_open()
    if args.command == "list":
        done = {row["patch"] for row in rows()}
        for name in cases():
            print(f"{'timed' if name in done else '     '}  {name}")
        return 0
    if args.command == "start":
        if not args.patch:
            print("start needs a patch name", file=sys.stderr)
            return 2
        if args.patch in state:
            print(f"{args.patch} is already running", file=sys.stderr)
            return 1
        state[args.patch] = time.time()
        save_open(state)
        print(f"started {args.patch}")
        return 0
    if args.command == "stop":
        if not args.patch:
            print("stop needs a patch name", file=sys.stderr)
            return 2
        if args.patch not in state:
            print(f"{args.patch} was never started", file=sys.stderr)
            return 1
        began = state.pop(args.patch)
        seconds = time.time() - began
        if seconds <= 0:
            print("clock ran backwards; nothing recorded", file=sys.stderr)
            return 1
        save_open(state)
        row = {"patch": args.patch, "start": round(began, 3), "seconds": round(seconds, 3)}
        with LOG.open("a") as log:
            log.write(json.dumps(row) + "\n")
        print(f"{args.patch}: {seconds / 60:.2f} min")
        return 0
    if args.command == "clear":
        if not args.patch or args.patch not in state:
            print("clear needs a running patch", file=sys.stderr)
            return 1
        state.pop(args.patch)
        save_open(state)
        print(f"dropped {args.patch}")
        return 0
    found = rows()
    if not found:
        print("no review minutes recorded")
        return 0
    for row in found:
        print(f"{row['patch']:<44} {row['seconds'] / 60:7.2f} min")
    minutes = [row["seconds"] / 60 for row in found]
    print(
        f"{len(minutes)} patches, {sum(minutes):.2f} min total, "
        f"{statistics.median(minutes):.2f} min median"
    )
    if state:
        print(f"{len(state)} still running: {', '.join(sorted(state))}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
