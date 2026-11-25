#!/usr/bin/env python3
"""Project the retained case bank to `.rhl` and let the engine decide it.

Python writes the facts; the reasoner scans each predicate once with variable
binding. The checker fails when the engine's scan differs from the bank.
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
OUT = ROOT / "experiments/self-improve/cases.rhl"
REPAIR = [
    ROOT / "experiments/self-improve/self-repair.jsonl",
    ROOT / "experiments/self-improve/self-repair-structural.jsonl",
]
LANGUAGE = ROOT / "experiments/self-improve/language-cases.jsonl"
BINARY = ROOT / "target/debug/rheo-llm"

CROSS = ("retained(?c, ?key, ?value)", "retained")
SCANS = [
    ("retrievable(?c, ?d)", "retrievable"),
    ("actionable(?c)", "actionable"),
    ("unattested(?c)", "unattested"),
    ("answered_clean(?c)", "answered_clean"),
    ("attested(?c)", "attested"),
    ("self_knowledge(?c, ?r, ?rel, ?s)", "self_knowledge"),
]


def ident(name: str) -> str:
    slug = re.sub(r"[^A-Za-z0-9]+", "_", name).strip("_").lower()
    return slug if not slug[:1].isdigit() else f"x_{slug}"


def load(path: pathlib.Path) -> list[dict]:
    if not path.is_file():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def review_cost(row: dict) -> dict | None:
    """The trace a repair left: attempts, refusals before the winner, and the
    winner's inserted text. `None` when the case has no trace."""
    trace = row.get("candidates") or []
    if not trace:
        return None
    chosen = next((item for item in trace if item.get("chosen")), None)
    return {
        "attempts": len(trace),
        "refused": trace.index(chosen) if chosen else len(trace),
        "inserted": chosen["inserted"] if chosen else 0,
        "winner": ident(chosen["source"]) if chosen else "none",
    }


def project() -> tuple[str, dict[str, set[str]], set[str]]:
    """Return the program text, the atoms per predicate, and the one-scan set."""
    facts: list[str] = []
    expected: dict[str, set[str]] = {name: set() for _, name in SCANS}
    retained: set[str] = set()
    seen: set[str] = set()

    for row in [row for path in REPAIR for row in load(path)]:
        case = ident(row["case"])
        if case in seen:
            raise SystemExit(f"duplicate case id: {case}")
        seen.add(case)
        span = row["case"]
        diagnostic = ident(row["diagnostic"])
        language = ident(row["language"])
        facts.append(f'fact @src("{span}") case_diagnostic({case}, {diagnostic}).')
        facts.append(f'fact @src("{span}") case_language({case}, {language}).')
        retained.add(f"retained({case},diagnostic,{diagnostic})")
        retained.add(f"retained({case},language,{language})")
        if row["fixed"]:
            facts.append(f'fact @src("{span}") repaired({case}).')
            expected["retrievable"].add(f"retrievable({case},{diagnostic})")
            retained.add(f"retained({case},repaired,yes)")
            retained.add(f"retained({case},retrievable,{diagnostic})")
        if row.get("gate"):
            facts.append(f'fact @src("{span}") gate_passed({case}).')
            expected["actionable"].add(f"actionable({case})")
            retained.add(f"retained({case},gate,yes)")
            retained.add(f"retained({case},actionable,yes)")
        if row["fixed"] and not row.get("gate"):
            expected["unattested"].add(f"unattested({case})")
            retained.add(f"retained({case},unattested,yes)")
        if not row["fixed"]:
            facts.append(f'fact @src("{span}") refused({case}).')
        cost = review_cost(row)
        if cost:
            for key in ("attempts", "refused", "inserted", "winner"):
                value = cost[key]
                literal = f"n{value}" if isinstance(value, int) else value
                facts.append(
                    f'fact @src("{span}") cost({case}, {key}, {literal}).'
                )
                retained.add(f"retained({case},{key},{literal})")

    for row in load(LANGUAGE):
        case = ident(row["case"])
        if case in seen:
            raise SystemExit(f"duplicate case id: {case}")
        seen.add(case)
        span = row["case"]
        answered = row["outcome"] == "answered"
        if answered:
            facts.append(f'fact @src("{span}") answered({case}).')
        if row["clean"]:
            facts.append(f'fact @src("{span}") clean({case}).')
        if row["fully_supported"]:
            facts.append(f'fact @src("{span}") fully_supported({case}).')
        rule, relation, schema = (ident(row[key]) for key in ("rule", "relation", "schema"))
        facts.append(f'fact @src("{span}") defined({case}, {rule}, {relation}, {schema}).')
        retained.add(f"retained({case},rule,{rule})")
        retained.add(f"retained({case},relation,{relation})")
        retained.add(f"retained({case},schema,{schema})")
        if answered:
            retained.add(f"retained({case},answered,yes)")
        if row["clean"]:
            retained.add(f"retained({case},clean,yes)")
        if row["fully_supported"]:
            retained.add(f"retained({case},supported,yes)")
        if answered and row["clean"]:
            expected["answered_clean"].add(f"answered_clean({case})")
            expected["self_knowledge"].add(
                f"self_knowledge({case},{rule},{relation},{schema})"
            )
            retained.add(f"retained({case},answered_clean,yes)")
        if answered and row["clean"] and row["fully_supported"]:
            expected["attested"].add(f"attested({case})")
            retained.add(f"retained({case},attested,yes)")

    text = f"""% Generated by scripts/self-cases-rhl.py from the retained case bank.
% Do not edit by hand: `python3 scripts/self-cases-rhl.py` rewrites it.

sort case.
sort key.
sort value.

pred case_diagnostic(case, value).
pred case_language(case, value).
pred repaired(case).
pred gate_passed(case).
pred refused(case).
pred answered(case).
pred clean(case).
pred fully_supported(case).
pred defined(case, value, value, value).
pred retrievable(case, value).
pred actionable(case).
pred answered_clean(case).
pred attested(case).
pred self_knowledge(case, value, value, value).
pred unattested(case).
pred cost(case, key, value).
pred retained(case, key, value).

closed gate_passed/1.

{chr(10).join(facts)}

rule @src("bank") retrievable(?c, ?d) :- case_diagnostic(?c, ?d), repaired(?c).
rule @src("bank") actionable(?c) :- repaired(?c), gate_passed(?c).
rule @src("bank") answered_clean(?c) :- answered(?c), clean(?c).
rule @src("bank") attested(?c) :- answered(?c), clean(?c), fully_supported(?c).
rule @src("bank") self_knowledge(?c, ?r, ?rel, ?s) :- defined(?c, ?r, ?rel, ?s), answered(?c), clean(?c).
rule @src("bank") unattested(?c) :- repaired(?c), !gate_passed(?c).
rule @src("bank") retained(?c, ?k, ?v) :- cost(?c, ?k, ?v).
rule @src("bank") retained(?c, diagnostic, ?d) :- case_diagnostic(?c, ?d).
rule @src("bank") retained(?c, language, ?l) :- case_language(?c, ?l).
rule @src("bank") retained(?c, repaired, yes) :- repaired(?c).
rule @src("bank") retained(?c, gate, yes) :- gate_passed(?c).
rule @src("bank") retained(?c, answered, yes) :- answered(?c).
rule @src("bank") retained(?c, clean, yes) :- clean(?c).
rule @src("bank") retained(?c, supported, yes) :- fully_supported(?c).
rule @src("bank") retained(?c, rule, ?r) :- defined(?c, ?r, ?rel, ?s).
rule @src("bank") retained(?c, relation, ?rel) :- defined(?c, ?r, ?rel, ?s).
rule @src("bank") retained(?c, schema, ?s) :- defined(?c, ?r, ?rel, ?s).
rule @src("bank") retained(?c, retrievable, ?d) :- retrievable(?c, ?d).
rule @src("bank") retained(?c, actionable, yes) :- actionable(?c).
rule @src("bank") retained(?c, unattested, yes) :- unattested(?c).
rule @src("bank") retained(?c, answered_clean, yes) :- answered_clean(?c).
rule @src("bank") retained(?c, attested, yes) :- attested(?c).
"""
    return text, expected, retained


def scan(
    queries: list[str], names: list[str]
) -> tuple[dict[str, set[str]], float]:
    args = [str(BINARY), str(OUT), "--json"]
    for query in queries:
        args.extend(["-p", query])
    started = time.time()
    run = subprocess.run(args, capture_output=True, text=True, check=False)
    elapsed = time.time() - started
    if not run.stdout.strip():
        raise SystemExit(f"engine refused: {run.stderr.strip() or run.returncode}")
    results = json.loads(run.stdout)["results"]
    if len(results) != len(queries):
        raise SystemExit(f"expected {len(queries)} results, got {len(results)}")
    out = {}
    for name, result in zip(names, results):
        out[name] = {row["atom"] for row in result.get("matches", [])}
    return out, elapsed


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="compare the engine with the bank")
    parser.add_argument(
        "--no-rebuild",
        action="store_true",
        help="verify the committed program instead of regenerating it",
    )
    args = parser.parse_args()
    text, expected, retained = project()
    if args.no_rebuild:
        print(f"verifying {OUT.relative_to(ROOT)}")
    else:
        OUT.write_text(text, encoding="utf-8")
        print(f"wrote {OUT.relative_to(ROOT)}")
    if not args.check:
        return 0
    if not BINARY.is_file():
        print(f"missing binary: {BINARY}", file=sys.stderr)
        return 2
    found, elapsed = scan([query for query, _ in SCANS], [name for _, name in SCANS])
    mismatches = []
    for _, name in SCANS:
        missing = expected[name] - found[name]
        extra = found[name] - expected[name]
        mismatches.extend(f"{name}: missing {atom}" for atom in sorted(missing))
        mismatches.extend(f"{name}: unexpected {atom}" for atom in sorted(extra))
        print(f"  {name}: {len(found[name])} proved, {len(expected[name])} expected")
    total = sum(len(atoms) for atoms in found.values())
    print(f"{len(SCANS)} scans, {total} matches, {elapsed * 1000:.1f} ms")
    cross, cross_elapsed = scan([CROSS[0]], [CROSS[1]])
    missing = retained - cross["retained"]
    extra = cross["retained"] - retained
    mismatches.extend(f"retained: missing {atom}" for atom in sorted(missing))
    mismatches.extend(f"retained: unexpected {atom}" for atom in sorted(extra))
    print(
        f"1 cross-key scan, {len(cross['retained'])} matches, "
        f"{len(retained)} expected, {cross_elapsed * 1000:.1f} ms"
    )
    if mismatches:
        print("disagreements:\n  " + "\n  ".join(mismatches), file=sys.stderr)
        return 1
    print("engine agrees with the bank")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
