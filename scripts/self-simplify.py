#!/usr/bin/env python3
"""Find rules a program no longer needs, and say which proof each one has.

Four states, never conflated:

- **duplicate**: another rule in the same file shares this rule's canonical
  key. The engine's compaction already merges it; not a new finding.
- **redundant**: the rule fires, its key is unique, and deleting it leaves
  every derived atom still derived by the other rules. The closure is
  identical, so the deletion is exact *for this program*.
- **unwitnessed**: the rule fires nowhere on this program. Deleting it also
  leaves the closure identical, but only because nothing exercised it. That is
  a coverage gap, not dead weight, and the tool refuses to remove it.
- **load-bearing**: neither.

Witness counts come from the engine's fold view, which lists exactly the rules
that produced an instance. The model comparison uses `pointwise_hash` (the
atom set), never `proof_hash`, which digests the program and so moves whenever
a rule is removed.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
ENGINE = ROOT / "target/debug/rheo-llm"
BANK = ROOT / "experiments/self-improve/cases.rhl"
SCRATCH = ROOT / ".self-simplify.rhl"
RULE = re.compile(r"^rule\b")
FOLD = re.compile(r"^rule \d+: (.*?)  instances=(\d+)")


def run(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run([str(ENGINE), *args], capture_output=True, text=True)


def stats(path: pathlib.Path) -> dict | None:
    """Exit status is not the signal: `--stats` exits 1 when a default query is
    unknown, which is an answer, not a refusal. Parse the report instead."""
    done = run(str(path), "--stats", "--json")
    try:
        return json.loads(done.stdout)["stats"]
    except (json.JSONDecodeError, KeyError):
        return None


def model(found: dict) -> tuple:
    return (found["pointwise_hash"], found["facts"], found["inferred"])


def statements(lines: list[str]) -> list[tuple[int, int]]:
    """Line spans of rule statements, joining continuations."""
    spans = []
    index = 0
    while index < len(lines):
        if not RULE.match(lines[index]):
            index += 1
            continue
        start = index
        while index < len(lines) and not lines[index].rstrip().endswith("."):
            index += 1
        spans.append((start, min(index, len(lines) - 1) + 1))
        index += 1
    return spans


def atoms(text: str) -> list[tuple[str, tuple[str, ...], bool]]:
    """Split a body into (name, args with variables erased, negated)."""
    parts = re.split(r",(?![^()]*\))", text)
    out = []
    for part in parts:
        part = part.strip()
        negated = part.startswith("!")
        part = part.lstrip("!").strip()
        match = re.match(r"^([a-z_]\w*)\s*\((.*)\)$", part)
        if not match:
            raise ValueError(f"unparsed atom: {part!r}")
        args = tuple(
            "*" if arg.strip().startswith("?") else arg.strip()
            for arg in re.split(r",(?![^()]*\))", match.group(2))
        )
        out.append((match.group(1), args, negated))
    return out


def key(statement: str) -> tuple:
    """A rule's identity without variable names, so the engine's canonical
    text and the source line agree."""
    text = re.sub(r"^rule\s+(?:@src\(\"[^\"]*\"\)\s*)?", "", statement.strip())
    head_text, body_text = text.rstrip(".").split(":-", 1)
    head = re.match(r"^\s*([a-z_]\w*)\s*\((.*)\)\s*$", head_text, re.S)
    if not head:
        raise ValueError(f"unparsed head: {head_text!r}")
    head_args = tuple(
        "*" if arg.strip().startswith("?") else arg.strip()
        for arg in re.split(r",(?![^()]*\))", head.group(2))
    )
    body = tuple(sorted(atoms(body_text), key=repr))
    return (head.group(1), head_args, body)


def witnesses(path: pathlib.Path) -> dict[tuple, int] | None:
    done = run("fold", str(path))
    if done.returncode != 0:
        return None
    counts: dict[tuple, int] = {}
    for line in done.stdout.splitlines():
        match = FOLD.match(line)
        if not match:
            continue
        ident = key(f"rule {match.group(1)}.")
        counts[ident] = counts.get(ident, 0) + int(match.group(2))
    return counts


def unity(files: list[pathlib.Path]) -> int:
    """How far one law reaches: derived atoms per kept rule, and the single
    schema with the most instances. A high ratio is a fold worth naming; a
    rule with one instance is a fact wearing a rule's clothes."""
    totals = [0, 0]
    for path in files:
        path = path.resolve()
        found, counts = stats(path), witnesses(path)
        if found is None or counts is None:
            continue
        kept = found["rules"]
        totals[0] += kept
        totals[1] += found["inferred"]
        widest = max(counts.items(), key=lambda item: item[1]) if counts else None
        reach = f"{found['inferred'] / kept:.1f}" if kept else "-"
        name = path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else path.name
        best = f"widest {widest[0][0]} x{widest[1]}" if widest else "no fold"
        print(f"{name}: {kept} rules, {found['inferred']} derived, {reach} each, {best}")
    if totals[0]:
        print(f"{totals[1]} derived atoms from {totals[0]} kept rules "
              f"({totals[1] / totals[0]:.1f} each)")
    return 0


def without(lines: list[str], spans: list[tuple[int, int]]) -> str:
    drop = {index for start, stop in spans for index in range(start, stop)}
    return "".join(line for index, line in enumerate(lines) if index not in drop)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="*", type=pathlib.Path)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--write", type=pathlib.Path)
    parser.add_argument(
        "--unity",
        action="store_true",
        help="report atoms per kept rule and the widest fold",
    )
    args = parser.parse_args()
    if not ENGINE.is_file():
        print(f"{ENGINE} is missing; run cargo build", file=sys.stderr)
        return 1
    files = args.files or [BANK]
    if args.unity:
        return unity(files)
    report, skipped = [], []
    for path in files:
        path = path.resolve()
        lines = path.read_text().splitlines(keepends=True)
        spans = statements(lines)
        found, counts = stats(path), witnesses(path)
        if found is None or counts is None:
            skipped.append(path.name)
            continue
        want = model(found)
        idents = [key("".join(lines[start:stop])) for start, stop in spans]
        rows = []
        for (start, stop), ident, statement in zip(
            spans, idents, ("".join(lines[start:stop]).strip() for start, stop in spans)
        ):
            SCRATCH.write_text(without(lines, [(start, stop)]))
            trial = stats(SCRATCH)
            same = trial is not None and model(trial) == want
            hit = counts.get(ident, 0)
            if idents.count(ident) > 1:
                state = "duplicate"
            elif hit and same:
                state = "redundant"
            elif not hit:
                state = "unwitnessed"
            else:
                state = "load-bearing"
            rows.append(
                {
                    "rule": statement,
                    "witnesses": hit,
                    "state": state,
                    "line": start + 1,
                    "span": (start, stop),
                }
            )
        candidate = [row["span"] for row in rows if row["state"] == "redundant"]
        SCRATCH.write_text(without(lines, candidate))
        joint = stats(SCRATCH) is not None and model(stats(SCRATCH)) == want
        report.append(
            {
                "file": path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else str(path),
                "rules": len(spans),
                "engine_subsumed": found.get("subsumed_rules", 0),
                "joint": joint,
                "rows": rows,
            }
        )
    SCRATCH.unlink(missing_ok=True)
    totals = {state: 0 for state in ("duplicate", "redundant", "unwitnessed", "load-bearing")}
    for row in report:
        for item in row["rows"]:
            totals[item["state"]] += 1
    if args.json:
        for row in report:
            for item in row["rows"]:
                del item["span"]
        print(json.dumps({"report": report, "totals": totals, "skipped": skipped}, indent=2))
    else:
        for row in report:
            notable = [item for item in row["rows"] if item["state"] != "load-bearing"]
            print(
                f"{row['file']}: {row['rules']} rules, "
                f"engine subsumed {row['engine_subsumed']}"
            )
            for item in notable:
                print(
                    f"  {item['state']:<12} witnesses={item['witnesses']} "
                    f"line {item['line']}: {item['rule']}"
                )
            if not notable:
                print("  all load-bearing")
            if not row["joint"]:
                print("  (removing every redundant rule together changes the model)")
        print(
            f"{totals['duplicate']} duplicate, {totals['redundant']} redundant on input, "
            f"{totals['unwitnessed']} unwitnessed, {totals['load-bearing']} load-bearing "
            f"across {len(report)} programs"
        )
        if skipped:
            print(f"{len(skipped)} invalid fixtures skipped: {', '.join(skipped)}")
    if args.write:
        source = files[0].resolve()
        lines = source.read_text().splitlines(keepends=True)
        drop = [
            row["span"]
            for row in report[0]["rows"]
            if row["state"] == "redundant"
        ]
        reduced = without(lines, drop)
        SCRATCH.write_text(reduced)
        ok = stats(SCRATCH) is not None and model(stats(SCRATCH)) == model(stats(source))
        SCRATCH.unlink(missing_ok=True)
        if not ok:
            print("refused: the reduced model differs", file=sys.stderr)
            return 1
        args.write.write_text(reduced)
        print(f"wrote {args.write}: model identical, {len(drop)} rules fewer")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
