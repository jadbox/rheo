#!/usr/bin/env python3
"""Collect a work ledger for Rheo's own repository.

Observations have a kind, a file, a line, and text. The ledger is JSONL so a
repair loop or a human queue can consume it. This is observation, not a score.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
DEFAULT_OUT = ROOT / "experiments/self-improve/audit.jsonl"
PATTERNS = [
    ("todo", re.compile(r"\b(TODO|FIXME)(?::|\()")),
    ("todo_macro", re.compile(r"\b(todo!|unimplemented!)")),
    ("dbg", re.compile(r"\bdbg!")),
    ("allow_dead_code", re.compile(r"#\[allow\(dead_code\)\]")),
]
SKIP = {".git", "target", "training", "tmpagent", "corpora", "experiments/optimization/target"}


def rust_files() -> list[pathlib.Path]:
    files = []
    for path in ROOT.rglob("*.rs"):
        rel = path.relative_to(ROOT)
        if any(part in SKIP for part in rel.parts):
            continue
        files.append(path)
    return files


def rank(kind: str, severity: str | None = None) -> tuple[str, str]:
    if kind in {"todo", "todo_macro", "dbg"}:
        return ("high", "low")
    if kind == "clippy":
        return ("high" if severity == "error" else "medium", "low")
    if kind == "allow_dead_code":
        return ("medium", "low")
    if kind == "large_file":
        return ("low", "high")
    return ("low", "medium")


def observations() -> list[dict]:
    rows = []
    sizes = []
    for path in rust_files():
        rel = path.relative_to(ROOT).as_posix()
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        lines = text.splitlines()
        sizes.append((len(lines), rel))
        for number, line in enumerate(lines, 1):
            for kind, pattern in PATTERNS:
                if kind == "todo_macro" and '"' in line:
                    continue
                if pattern.search(line):
                    impact, cost = rank(kind)
                    rows.append(
                        {
                            "kind": kind,
                            "impact": impact,
                            "cost": cost,
                            "file": rel,
                            "line": number,
                            "text": line.strip()[:200],
                        }
                    )
    for lines, rel in sorted(sizes, reverse=True)[:20]:
        impact, cost = rank("large_file")
        rows.append(
            {
                "kind": "large_file",
                "impact": impact,
                "cost": cost,
                "file": rel,
                "line": 0,
                "lines": lines,
            }
        )
    return rows


def clippy_observations() -> list[dict]:
    command = [
        "cargo",
        "clippy",
        "--workspace",
        "--all-targets",
        "--message-format=json",
    ]
    try:
        output = subprocess.run(
            command, cwd=ROOT, capture_output=True, text=True, check=False
        )
    except OSError as error:
        return [{"kind": "clippy_error", "text": str(error), "file": "", "line": 0}]
    rows = []
    for line in output.stdout.splitlines():
        try:
            value = json.loads(line)
        except json.JSONDecodeError:
            continue
        if value.get("reason") != "compiler-message":
            continue
        message = value.get("message") or {}
        if message.get("level") not in {"warning", "error"}:
            continue
        span = next(iter(message.get("spans") or []), {})
        impact, cost = rank("clippy", message.get("level"))
        rows.append(
            {
                "kind": "clippy",
                "impact": impact,
                "cost": cost,
                "severity": message.get("level"),
                "file": span.get("file_name", ""),
                "line": span.get("line_start", 0),
                "text": message.get("message", "")[:200],
            }
        )
    return rows


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--clippy", action="store_true", help="include clippy warnings")
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    args = parser.parse_args()
    rows = observations()
    if args.clippy:
        rows.extend(clippy_observations())
    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8") as handle:
        for row in rows:
            handle.write(json.dumps(row, sort_keys=True) + "\n")
    counts: dict[str, int] = {}
    for row in rows:
        counts[row["kind"]] = counts.get(row["kind"], 0) + 1
    print(f"wrote {out} ({len(rows)} observations)")
    print("counts:", json.dumps(counts, sort_keys=True))
    for row in rows:
        if row["kind"] in {"todo", "todo_macro", "dbg", "allow_dead_code"}:
            print(f"{row['kind']}: {row['file']}:{row['line']} {row['text']}")
    order = {"high": 0, "medium": 1, "low": 2}
    work = sorted(
        (row for row in rows if row["kind"] not in {"large_file"}),
        key=lambda row: (order[row["impact"]], order[row["cost"]]),
    )
    print("top work (impact then cost):")
    for row in work[:10]:
        print(
            f"  {row['impact']}/{row['cost']} {row['kind']} "
            f"{row['file']}:{row['line']} {row['text']}"
        )
    print("largest files:")
    for lines, rel in sorted(
        ((row["lines"], row["file"]) for row in rows if row["kind"] == "large_file"),
        reverse=True,
    )[:10]:
        print(f"  {lines:6} {rel}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
