#!/usr/bin/env python3
"""Anti-unify rule pairs and keep only the generalizations that add nothing.

The least general generalization (LGG) of two rules keeps the symbols they
share and replaces every difference with a fresh variable. It always exists,
so on its own it proves nothing: the empty-bodied top generalizes every rule in
the program. A proposal is admissible only when the engine agrees, twice:

- adding it derives nothing the program did not already derive; and
- replacing both originals with it leaves the model identical.

The second test is the useful one. When it passes, two laws became one and the
closure did not move.
"""

from __future__ import annotations

import argparse
import importlib.util
import itertools
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
ENGINE = ROOT / "target/debug/rheo-llm"
BANK = ROOT / "experiments/self-improve/cases.rhl"
SCRATCH = ROOT / ".self-unify.rhl"


def sibling(name: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


simplify = sibling("self-simplify")


def parse_atom(text: str) -> tuple[str, tuple[tuple[str, str], ...], bool]:
    """`pred(?x, a)` -> (name, ((kind, text), ...), negated). Function-free."""
    text = text.strip()
    negated = text.startswith("!")
    text = text.lstrip("!").strip()
    name, _, args = text.partition("(")
    args = args.rstrip(")")
    terms = []
    for arg in args.split(","):
        arg = arg.strip()
        terms.append(("var", arg[1:]) if arg.startswith("?") else ("const", arg))
    return name.strip(), tuple(terms), negated


def parse_rule(statement: str) -> tuple[tuple, list[tuple]]:
    text = re.sub(r"^rule\s+(?:@src\(\"[^\"]*\"\)\s*)?", "", statement.strip()).rstrip(".")
    head, _, body = text.partition(":-")
    atoms = [parse_atom(atom) for atom in body.split("),")] if body else []
    return parse_atom(head), atoms


def shape(parsed: tuple) -> tuple:
    """A rule's structure with variables erased, constants kept."""
    head, body = parsed
    flat = lambda atom: (
        atom[0],
        tuple("*" if kind == "var" else text for kind, text in atom[1]),
        atom[2],
    )
    return (flat(head), tuple(sorted(flat(atom) for atom in body)))


def lgg_term(a, b, memo: dict) -> tuple[str, str]:
    if a[0] == "const" and a == b:
        return a
    key = (a, b)
    if key not in memo:
        memo[key] = ("var", f"v{len(memo)}")
    return memo[key]


def lgg_atom(a, b, memo: dict) -> tuple | None:
    if a[0] != b[0] or len(a[1]) != len(b[1]) or a[2] != b[2]:
        return None
    return (a[0], tuple(lgg_term(x, y, memo) for x, y in zip(a[1], b[1])), a[2])


def lgg(r1: tuple, r2: tuple) -> tuple[str | None, str]:
    """Return (rendered rule, reason) where a None rule means refused."""
    (head1, body1), (head2, body2) = r1, r2
    if head1[0] != head2[0] or len(head1[1]) != len(head2[1]):
        return None, "heads differ"
    memo: dict = {}
    head = lgg_atom(head1, head2, memo)
    if head is None:
        return None, "heads differ"
    matched = []
    taken: set[int] = set()
    for atom in body1:
        for index, other in enumerate(body2):
            if index in taken:
                continue
            pair = lgg_atom(atom, other, memo)
            if pair is not None:
                taken.add(index)
                matched.append(pair)
                break
    if not matched:
        return None, "no shared body atom"
    unify = sorted({value for _, args, _ in [head] + matched for kind, value in args if kind == "var"})
    rename = {name: f"?{name}" for name in unify}
    render = lambda atom: (
        ("!" if atom[2] else "")
        + atom[0]
        + "("
        + ", ".join(rename[v] if k == "var" else v for k, v in atom[1])
        + ")"
    )
    return f"rule @src(\"lgg\") {render(head)} :- {', '.join(render(a) for a in matched)}.", "ok"


def run(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run([str(ENGINE), *args], capture_output=True, text=True)


def evaluate(path: pathlib.Path, extra: list[str], drop: set[int]) -> tuple | None:
    lines = path.read_text().splitlines(keepends=True)
    kept = [line for index, line in enumerate(lines) if index not in drop]
    text = "".join(kept)
    if text and not text.endswith("\n"):
        text += "\n"
    SCRATCH.write_text(text + "".join(extra))
    found = simplify.stats(SCRATCH)
    return None if found is None else simplify.model(found)


ORIGINAL = """sort s.
sort r.
sort b.
pred shared_borrow(s, r, b).
pred mutable_borrow(s, r, b).
pred overlap(s, r, r).
pred rejected(s, r).
fact @src("p105") mutable_borrow(s9, m1, b1).
fact @src("p105") overlap(s9, m1, m2).
rule @src("p105") rejected(?s, aliasing) :- shared_borrow(?s, ?r, ?b), mutable_borrow(?s, ?m, ?b), overlap(?s, ?r, ?m).
rule @src("p105") rejected(?s, aliasing) :- mutable_borrow(?s, ?a, ?b), mutable_borrow(?s, ?c, ?b), overlap(?s, ?a, ?c).
"""
PARENT = 'rule @src("lgg") rejected(?s, aliasing) :- mutable_borrow(?s, ?a, ?b), overlap(?s, ?c, ?d).\n'


def selftest() -> int:
    """The guard must refuse a parent that its own fixture accepts. On
    rust-ownership the two rules compress; on a snippet with one mutable
    borrow and one overlap the parent invents a rejection."""
    left = SCRATCH.with_suffix(".orig.rhl")
    right = SCRATCH.with_suffix(".lgg.rhl")
    left.write_text(ORIGINAL)
    right.write_text(ORIGINAL + PARENT)
    query = [str(ENGINE), "-p", "rejected(s9, aliasing)", "--json"]
    status = []
    for path in (left, right):
        done = subprocess.run([query[0], str(path), *query[1:]], capture_output=True, text=True)
        status.append(json.loads(done.stdout)["results"][0]["status"])
    left.unlink()
    right.unlink()
    print(f"originals: {status[0]}  parent: {status[1]}")
    return 0 if status == ["unknown", "proven"] else 1


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="*", type=pathlib.Path)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()
    if not ENGINE.is_file():
        print(f"{ENGINE} is missing; run cargo build", file=sys.stderr)
        return 1
    if args.selftest:
        return selftest()
    files = [path.resolve() for path in (args.files or [BANK])]
    report = []
    for path in files:
        lines = path.read_text().splitlines(keepends=True)
        spans = simplify.statements(lines)
        base = simplify.stats(path)
        if base is None:
            continue
        want = simplify.model(base)
        rules = []
        for start, stop in spans:
            statement = "".join(lines[start:stop]).strip()
            rules.append((statement, parse_rule(statement), set(range(start, stop))))
        rows = []
        for (text1, parsed1, span1), (text2, parsed2, span2) in itertools.combinations(rules, 2):
            proposed, reason = lgg(parsed1, parsed2)
            if proposed is None:
                continue
            proposal = parse_rule(proposed)
            if shape(proposal) in (shape(parsed1), shape(parsed2)):
                rows.append({"a": text1, "b": text2, "lgg": proposed, "state": "subsumes"})
                continue
            added = evaluate(path, [proposed + "\n"], set())
            if added != want:
                rows.append({"a": text1, "b": text2, "lgg": proposed, "state": "over"})
                continue
            swapped = evaluate(path, [proposed + "\n"], span1 | span2)
            state = "compressed" if swapped == want else "entailed-only"
            rows.append({"a": text1, "b": text2, "lgg": proposed, "state": state})
        report.append(
            {
                "file": path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else path.name,
                "rules": len(rules),
                "pairs": rows,
            }
        )
    SCRATCH.unlink(missing_ok=True)
    totals = {"compressed": 0, "entailed-only": 0, "over": 0, "subsumes": 0}
    for row in report:
        for pair in row["pairs"]:
            totals[pair["state"]] += 1
    if args.json:
        print(json.dumps({"report": report, "totals": totals}, indent=2))
    else:
        for row in report:
            useful = [pair for pair in row["pairs"] if pair["state"] != "over"]
            if not useful:
                continue
            print(f"{row['file']}: {row['rules']} rules")
            for pair in useful:
                print(f"  {pair['state']:<14} {pair['lgg']}")
        print(
            f"{totals['compressed']} compressed, {totals['entailed-only']} entailed but "
            f"not replaceable, {totals['subsumes']} already covered by one parent, "
            f"{totals['over']} refused as over-general, across {len(report)} programs"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
