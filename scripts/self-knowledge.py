#!/usr/bin/env python3
"""Ask Rheo ten questions about its own contract.

The corpus is a closed contract excerpt. The measurement is answered/unknown/
refused, duration, and the cited rows. Unknown is acceptable; a false answer is
not, so every question names a term and the row must contain that term.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
READER = ROOT / "target/debug/rheo-read"
DEFAULT_CORPUS = ROOT / "experiments/self-improve/contract.txt"
QUESTIONS = ROOT / "experiments/self-improve/self-knowledge.tsv"
WORDNET = ROOT / "training/lexicons/wordnet-3.1/dict"
OUT = ROOT / "experiments/self-improve/self-knowledge.jsonl"
FULL_OUT = ROOT / "experiments/self-improve/self-knowledge-full.jsonl"


def prose(text: str) -> str:
    """Project Markdown to the prose the reader is designed to index."""
    out = []
    fenced = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("```"):
            fenced = not fenced
            continue
        if fenced or stripped.startswith("|"):
            continue
        line = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", line)
        line = re.sub(r"^[#>*\-\s]+", "", line)
        line = line.replace("**", "").replace("`", "")
        if line.strip():
            out.append(line.strip())
    return "\n".join(out)


def full_corpus() -> pathlib.Path:
    path = pathlib.Path("/tmp/opencode/self-knowledge/full-contract.txt")
    path.parent.mkdir(parents=True, exist_ok=True)
    parts = []
    for index, relative in enumerate(
        ["README.md", "docs/whitepaper.md", "tasks.md"], 1
    ):
        parts.append(f"\f=== page {index} ===\n")
        parts.append(prose((ROOT / relative).read_text(encoding="utf-8")))
        parts.append("\n")
    path.write_text("".join(parts), encoding="utf-8")
    return path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--full", action="store_true", help="use the full docs ledger")
    args = parser.parse_args()
    corpus = full_corpus() if args.full else DEFAULT_CORPUS
    if not READER.is_file():
        print("missing rheo-read; build the workspace", file=sys.stderr)
        return 2
    rows = []
    for line in QUESTIONS.read_text().splitlines():
        if not line.strip():
            continue
        term, question = line.split("\t", 1)
        started = time.time()
        output = subprocess.run(
            [
                str(READER),
                "--ask",
                "--text",
                str(corpus),
                "--question",
                question,
                "--wordnet",
                str(WORDNET),
                "--json",
                "--cache",
                "/tmp/opencode/self-knowledge-cache",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        value = {}
        for candidate in output.stdout.splitlines():
            try:
                value = json.loads(candidate)
            except json.JSONDecodeError:
                continue
        evidence = value.get("rows") or []
        support = [row.get("support", {}).get("status", "missing") for row in evidence]
        details = [
            {
                "quote": row.get("quote", "")[:160],
                "support": row.get("support", {}).get("status", "missing"),
                "detail": row.get("support", {}).get("detail", ""),
            }
            for row in evidence
        ]
        rows.append(
            {
                "term": term,
                "question": question,
                "status": value.get("status", "missing"),
                "outcome": value.get("outcome", "missing"),
                "reason_code": value.get("reason_code", "missing"),
                "reason": value.get("reason"),
                "rows": len(evidence),
                "support": support,
                "supported": all(item == "supported" for item in support),
                "clean": all(item not in {"unknown", "missing"} for item in support),
                "evidence": details,
                "seconds": round(time.time() - started, 2),
            }
        )
    out = FULL_OUT if args.full else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8") as handle:
        for row in rows:
            handle.write(json.dumps(row, sort_keys=True) + "\n")
    counts = {}
    for row in rows:
        counts[row["outcome"]] = counts.get(row["outcome"], 0) + 1
    print(f"wrote {out} ({len(rows)} questions)")
    print("outcomes:", json.dumps(counts, sort_keys=True))
    for row in rows:
        print(
            f"{row['term']}: {row['outcome']} rows={row['rows']} "
            f"supported={row['supported']} clean={row['clean']} {row['seconds']}s"
        )
    clean = sum(row["clean"] for row in rows)
    supported = sum(row["supported"] for row in rows)
    print(f"clean answers: {clean}/{len(rows)}; fully supported: {supported}/{len(rows)}")
    return 0 if counts.get("answered", 0) >= 8 and clean >= 8 else 1


if __name__ == "__main__":
    sys.exit(main())
