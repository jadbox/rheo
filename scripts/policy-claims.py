#!/usr/bin/env python3
"""Measure what a claim grammar can express in a real document.

Three shapes only — obligation, universal, definition — each with a span. A
claim is *mapped* when a declared predicate lexicon recognises the code fact it
governs; otherwise it is *refused*, and the refusal is reported with its
sentence. The refusal rate is the honest measure of the grammar's coverage.

This is a laboratory instrument. It reads words, not meaning; it decides nothing
and checks nothing. The check lives in `policy-check.py`; this only measures how
much of a document the bridge can even reach.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys

# A declared, inspectable lexicon: predicate -> the words that select it.
PREDICATES = {
    "default_members": ["default-members"],
    "fmt_scope": ["cargo fmt"],
    "core_deps": ["wgpu", "bevy", "rheo-dzog"],
    "storage": ["/mnt/storage"],
    "gate": ["RHEO_REQUIRE_INPUTS", "cargo test --workspace"],
}

OBLIGATION = ("must", "never", "always", "do not", "should", "add it to", "keep ", "run ")
UNIVERSAL = ("every ", "all ", "any ")
DEFINITION = (" is a ", " is an ", " means ", "refers to ")


def sentences(text: str) -> list[tuple[int, str]]:
    out = []
    for index, line in enumerate(text.splitlines(), 1):
        stripped = line.strip().lstrip("> ").strip()
        if not stripped or stripped.startswith("#") or stripped.startswith("|"):
            continue
        for part in re.split(r"(?<=[.!?])\s+", stripped):
            if part.strip():
                out.append((index, part.strip()))
    return out


def kind(sentence: str) -> str | None:
    lower = sentence.lower()
    if any(cue in lower for cue in OBLIGATION):
        return "obligation"
    if any(cue in lower for cue in UNIVERSAL):
        return "universal"
    if any(cue in lower for cue in DEFINITION):
        return "definition"
    return None


def predicate(sentence: str) -> str | None:
    lower = sentence.lower()
    for name, cues in PREDICATES.items():
        if any(cue.lower() in lower for cue in cues):
            return name
    return None


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="*", type=pathlib.Path)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    files = args.files or [pathlib.Path("AGENTS.md")]
    report = []
    for path in files:
        text = path.read_text(encoding="utf-8", errors="replace")
        claims, mapped, refused = [], [], []
        counts = {"obligation": 0, "universal": 0, "definition": 0}
        for line, sentence in sentences(text):
            shape = kind(sentence)
            if shape is None:
                continue
            counts[shape] += 1
            hit = predicate(sentence)
            claim = {"line": line, "kind": shape, "sentence": sentence, "predicate": hit}
            claims.append(claim)
            (mapped if hit else refused).append(claim)
        rate = len(refused) / len(claims) if claims else 0.0
        report.append(
            {
                "file": str(path),
                "claims": len(claims),
                "counts": counts,
                "mapped": mapped,
                "refused": refused,
                "refusal_rate": rate,
            }
        )
    if args.json:
        print(json.dumps(report, indent=2))
        return 0
    for row in report:
        print(
            f"{row['file']}: {row['claims']} claims "
            f"({row['counts']['obligation']} obligation, "
            f"{row['counts']['universal']} universal, "
            f"{row['counts']['definition']} definition)"
        )
        print(
            f"  mapped {len(row['mapped'])}  refused {len(row['refused'])}  "
            f"({100 * row['refusal_rate']:.0f}% refused)"
        )
        for claim in row["mapped"]:
            print(f"  mapped  {row['file']}:{claim['line']} [{claim['predicate']}] {claim['sentence'][:80]}")
        for claim in row["refused"][:8]:
            print(f"  refused {row['file']}:{claim['line']} [{claim['kind']}] {claim['sentence'][:80]}")
        if len(row["refused"]) > 8:
            print(f"  ... {len(row['refused']) - 8} more refused")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
