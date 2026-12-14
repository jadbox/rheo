#!/usr/bin/env python3
"""Harvest real mutation rows from the contract census.

The census lists the doc/body pairs the checker proves on this tree
(`bench/corpus/proofs.tsv`). For each pair the harvester proposes one literal
change in the body:

- a numeric comparison bound (`> 0` -> `> 1`), or
- a membership set swap in an `is_<noun>` predicate.

It then runs `check` on the untouched file and on the mutant. A pair counts as
a **detection row** only when the original holds and the mutant is violated;
an original that refuses, a mutation that does not change the verdict, and a
mutant that still holds are reported in the funnel. The labels are the
mutation, not the engine.

Usage: python3 bench/harvest.py [--json]
Writes bench/scale.json and prints the funnel.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROOFS = ROOT / "bench/corpus/proofs.tsv"
OUT = ROOT / "bench/scale.json"
RHEO = Path(__import__("os").environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))

COMPARE = re.compile(r"([A-Za-z_][\w.()\[\]&* ]*?)\s*([<>]=?|==|!=)\s*(\d+)\b")
SET = re.compile(r"\b([A-Z][A-Z0-9_]{2,})\.contains\b")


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


def check(path: Path, name: str) -> str:
    run = subprocess.run(
        [str(RHEO), "ask", f"check {path}:{name}"],
        cwd=ROOT,
        text=True,
        capture_output=True,
    )
    return verdict(run.stdout + "\n" + run.stderr)


def literal_mutations(body: str):
    for match in COMPARE.finditer(body):
        lhs, op, value = match.group(1).strip(), match.group(2), match.group(3)
        new = str(int(value) + 1)
        yield f"{lhs} {op} {value}", f"{lhs} {op} {new}"


def set_mutation(file: Path, name: str, body: str) -> tuple[str, str] | None:
    if not name.startswith("is_"):
        return None
    current = SET.search(body)
    if not current:
        return None
    text = file.read_text()
    others = [
        ident
        for ident in re.findall(r"\b(?:const|static)\s+([A-Z][A-Z0-9_]{2,})\b", text)
        if ident != current.group(1)
    ]
    if not others:
        return None
    # The set name also appears at its definition; the usage is unique.
    return f"{current.group(1)}.contains", f"{others[0]}.contains"


def main() -> int:
    rows = []
    for line in PROOFS.read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        name, _law, rel, _doc, body_line = line.split("\t")
        file = ROOT / rel
        lines = file.read_text().splitlines()
        start = int(body_line) - 1
        indent = len(lines[start]) - len(lines[start].lstrip())
        end = start
        while end + 1 < len(lines):
            end += 1
            stripped = lines[end].strip()
            if stripped == "}" and len(lines[end]) - len(lines[end].lstrip()) <= indent:
                break
        body = "\n".join(lines[start : end + 1])
        rows.append((name, file, body))

    candidates = len(rows)
    holds = 0
    mutated = 0
    detected = 0
    gaps = []
    false = []
    chosen = []
    for name, file, body in rows:
        if check(file, name) != "holds":
            continue
        holds += 1
        text = file.read_text()
        mutation = next(
            (pair for pair in literal_mutations(body) if text.count(pair[0]) == 1),
            None,
        ) or set_mutation(file, name, body)
        if mutation is None:
            continue
        before, after = mutation
        if text.count(before) != 1:
            continue
        mutated += 1
        with tempfile.TemporaryDirectory(prefix="rheo-scale-") as tmp:
            mutant = Path(tmp) / file.name
            mutant.write_text(text.replace(before, after, 1))
            got = check(mutant, name)
        if got == "violated":
            detected += 1
            chosen.append(
                {
                    "id": f"scale-{len(chosen) + 1:02d}-{name}",
                    "kind": "mutant",
                    "file": str(file.relative_to(ROOT)),
                    "function": name,
                    "from": before,
                    "to": after,
                    "note": "one literal body change from the contract census",
                }
            )
        elif got == "holds":
            false.append({"name": name, "file": str(file), "from": before, "to": after})
        else:
            gaps.append(
                {"name": name, "file": str(file), "from": before, "to": after, "got": got}
            )

    summary = {
        "candidates": candidates,
        "hold": holds,
        "mutated": mutated,
        "detected": detected,
        "gaps": len(gaps),
        "false_admit": len(false),
        "rows": chosen,
    }
    OUT.write_text(json.dumps({"rows": chosen}, indent=2) + "\n")
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(
            f"harvest: {candidates} proofs -> {holds} hold -> {mutated} mutated -> "
            f"{detected} detected | gaps {len(gaps)} | false-admit {len(false)}"
        )
        for gap in gaps[:8]:
            print(f"  gap  {gap['name']:<28} {gap['from']} -> {gap['to']} ({gap['got']})")
        for row in false[:4]:
            print(f"  FAIL {row['name']:<28} {row['from']} -> {row['to']} still holds")
        print(f"  wrote {OUT.relative_to(ROOT)} ({len(chosen)} rows)")
    return 1 if false else 0


if __name__ == "__main__":
    raise SystemExit(main())
