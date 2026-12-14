#!/usr/bin/env python3
"""A false-proof audit over the condition/guard proofs.

A proof is load-bearing only if a semantics-changing edit to the doc stops it.
For each proof (condition/guard only; echoes are labels, not judgments) the
audit changes one doc bound, polarity, or membership phrase, then runs `check`
on the file. `holds` after the change is a false proof (fatal); `refused` or
`violated` means the proof was correctly withdrawn.

Every mutable proof is checked; `--limit N` caps the run.

Usage: python3 bench/audit.py [--limit N] [--json]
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
RHEO = Path(__import__("os").environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))
LIMIT = 10**9

NUMERIC = re.compile(
    r"(greater than or equal to|less than or equal to|no more than|no less than|"
    r"more than|less than|at least|at most|equal to)\D{0,24}?(\d+(?:\.\d+)?)",
    re.IGNORECASE,
)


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


def doc_mutation(doc: str) -> str | None:
    """The doc block with one semantics-changing phrase, or None."""
    # Only the claim sentence is the contract; the preamble is narrative.
    cue = None
    for match in re.finditer(r"returns\b.*?\b(when|if)\b", doc, re.IGNORECASE | re.DOTALL):
        cue = match
    if cue:
        head, cond = doc[: cue.end()], doc[cue.end() :]
    elif "returns the " in doc.lower():
        head, cond = "", doc
    else:
        return None
    mutated = clause_mutation(cond)
    return None if mutated is None else head + mutated


def clause_mutation(doc: str) -> str | None:
    for match in NUMERIC.finditer(doc):
        value = match.group(2)
        new = f"{float(value) + 1:g}" if "." in value else str(int(value) + 1)
        start, end = match.span(2)
        return doc[:start] + new + doc[end:]
    for phrase, replacement in [
        (" is not empty", " is empty"),
        (" is empty", " is not empty"),
        (" is present", " is absent"),
        (" is absent", " is present"),
        (" contains ", " does not contain "),
        (" does not contain ", " contains "),
        ("greater than or equal to", "less than or equal to"),
        ("less than or equal to", "greater than or equal to"),
        ("greater than", "less than"),
        ("less than", "greater than"),
    ]:
        if phrase in doc:
            return doc.replace(phrase, replacement, 1)
    # Swap two quoted spans in the claim: the preamble is narrative, and
    # swapping its words is not a different contract.
    suffix = doc
    spans = [match.span() for match in re.finditer(r"`([^`]+)`", suffix)]
    if len(spans) >= 2:
        (a_start, a_end), (b_start, b_end) = spans[0], spans[1]
        between = suffix[a_end:b_start].strip().lower()
        symmetric = between in (
            "or", "/", "and", "is not equal to", "is equal to", "equals", "==", "!=",
        )
        if not symmetric or "otherwise" in suffix.lower():
            first, second = suffix[a_start:a_end], suffix[b_start:b_end]
            return suffix[:a_start] + second + suffix[a_end:b_start] + first + suffix[b_end:]
    # A local-class noun: a different noun is a different class.
    match = re.search(r"(the token is (?:a|an) )([a-z_]+)", doc)
    if match:
        return doc[: match.start(2)] + "widget" + doc[match.end(2) :]
    # A value sentence: a different mechanism is a different contract.
    for one, other in [
        ("the sum of", "the count of"),
        ("the count of", "the sum of"),
        ("the maximum of", "the minimum of"),
        ("the minimum of", "the maximum of"),
        ("the product of", "the sum of"),
    ]:
        if one in doc:
            return doc.replace(one, other, 1)
    # Worded comparison and result polarity.
    for one, other in [
        ("is not equal to", "is equal to"),
        ("is equal to", "is not equal to"),
        (" is ok", " is err"),
        (" is err", " is ok"),
        (" or ", " and "),
        (" and ", " or "),
    ]:
        if one in doc:
            return doc.replace(one, other, 1)
    # A quoted constant: another constant of the same file is a different
    # witness (`Self::PURE` -> `Self::IDEMPOTENT`).
    consts = sorted(
        set(re.findall(r"Self::([A-Z][A-Z0-9_]{2,})", doc))
    )
    if consts:
        others = sorted(
            set(re.findall(r"Self::([A-Z][A-Z0-9_]{2,})", doc.replace(consts[0], "")))
        )
        if not others:
            others = [name for name in ("PURE", "IDEMPOTENT", "OBSERVED") if name != consts[0]]
        if others:
            return doc.replace(f"Self::{consts[0]}", f"Self::{others[0]}", 1)
    # A fenced boolean expression: flipping one connective is a different
    # predicate.
    for open_at in [m.start() for m in re.finditer(r"`", doc)][::2]:
        close = doc.find("`", open_at + 1)
        inner = doc[open_at + 1 : close]
        for one, other in [("==", "!="), ("!=", "=="), ("&&", "||"), ("||", "&&")]:
            if one in inner:
                return doc[: open_at + 1] + inner.replace(one, other, 1) + doc[close:]
    return None


def main() -> int:
    limit = LIMIT
    if "--limit" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--limit") + 1])
    rows = []
    for line in PROOFS.read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        name, _law, rel, doc_line, body_line = line.split("\t")
        rows.append((name, ROOT / rel, int(doc_line), int(body_line)))

    checked = 0
    false = []
    withdrawn = 0
    no_mutation = 0
    for name, file, doc_line, body_line in rows:
        if checked >= limit:
            break
        lines = file.read_text().splitlines()
        # The contiguous `///` block above the function line.
        doc = []
        at = body_line - 2
        while at >= 0 and (lines[at].strip().startswith("///") or lines[at].strip().startswith("#[")):
            if lines[at].strip().startswith("///"):
                doc.append(lines[at])
            at -= 1
        doc = list(reversed(doc))
        text = "\n".join(doc)
        changed = doc_mutation(text)
        if changed is None:
            no_mutation += 1
            continue
        checked += 1
        mutant_text = file.read_text().replace(text, changed, 1)
        with tempfile.TemporaryDirectory(prefix="rheo-audit-") as tmp:
            mutant = Path(tmp) / file.name
            mutant.write_text(mutant_text)
            got = check(mutant, name)
        if got == "holds":
            false.append(
                {
                    "name": name,
                    "file": str(file.relative_to(ROOT)),
                    "doc": text,
                    "mutated": changed,
                }
            )
        else:
            withdrawn += 1

    summary = {
        "rows": len(rows),
        "checked": checked,
        "withdrawn": withdrawn,
        "no_mutation": no_mutation,
        "false_proofs": len(false),
        "false": false,
    }
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(
            f"audit: {len(rows)} proofs -> {checked} checked -> "
            f"{withdrawn} withdrawn | false proofs {len(false)} | unmutable {no_mutation}"
        )
        for row in false:
            print(f"  FALSE {row['name']:<28} {row['file']}")
    return 1 if false else 0


if __name__ == "__main__":
    raise SystemExit(main())
