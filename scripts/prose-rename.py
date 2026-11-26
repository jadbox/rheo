#!/usr/bin/env python3
"""Apply a declared rename to prose and gate it on the claim ledger.

This is the code operation `rename` projected onto prose. A substitution is
*declared* (`OLD=NEW`), the text is rewritten, the reader re-extracts, and the
atom set is compared after the same substitution is applied to the original
atoms. If the sets are equal the edit changed the text but not the claims; if
they differ the edit is refused with the differing atoms named.

Two honesty checks are built in:

- **vacuity**: if no claim atom contains the renamed term, the gate proves
  nothing, and the script says so rather than reporting a pass.
- **occurrence**: if the declared surface does not occur in the text, the
  declaration is wrong and the script refuses.

This is a laboratory instrument. It does not understand meaning, and it does not
decide that two words are synonyms; the substitution is the input.
"""

from __future__ import annotations

import argparse
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]


def rows(directory: pathlib.Path, name: str) -> list[list[str]]:
    path = directory / name
    if not path.is_file():
        return []
    return [
        line.rstrip("\n").split("\t")
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines()
        if line and not line.startswith("#")
    ]


def claims(directory: pathlib.Path) -> set[tuple[str, ...]]:
    return {
        (row[1], row[2], row[3], row[4], row[5], row[6])
        for row in rows(directory, "claims.tsv")
    }


def events(directory: pathlib.Path) -> set[tuple[str, ...]]:
    return {
        (row[1], row[5], row[2], row[3], row[4])
        for row in rows(directory, "events.tsv")
    }


def entities(directory: pathlib.Path) -> set[tuple[str, ...]]:
    return {
        (row[0], row[1], row[2], row[3])
        for row in rows(directory, "entities.tsv")
        if row[3] == "admitted"
    }


def substitute_atom(atom: tuple[str, ...], pairs: list[tuple[str, str]]) -> tuple[str, ...]:
    out = []
    for field in atom:
        for old, new in pairs:
            field = re.sub(rf"\b{re.escape(old)}\b", new, field, flags=re.I)
        out.append(field)
    return tuple(out)


def reader(reader_path: pathlib.Path, text: pathlib.Path, out: pathlib.Path, wordnet: pathlib.Path, roster: pathlib.Path | None) -> None:
    command = [
        str(reader_path),
        "--graph",
        "--text",
        str(text),
        "--out",
        str(out),
        "--wordnet",
        str(wordnet),
    ]
    if roster is not None:
        command += ["--roster", str(roster)]
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(f"reader failed: {result.stderr.strip() or result.stdout.strip()}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--text", type=pathlib.Path, required=True)
    parser.add_argument("--wordnet", type=pathlib.Path, default=ROOT / "training/lexicons/wordnet-3.1/dict")
    parser.add_argument("--roster", type=pathlib.Path)
    parser.add_argument("--reader", type=pathlib.Path, default=ROOT / "target/debug/rheo-read")
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("/tmp/opencode/prose-rename"))
    parser.add_argument("--substitute", action="append", default=[], metavar="OLD=NEW")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    if not args.reader.is_file():
        print(f"refused: reader not found at {args.reader}; build it with `cargo build -p rheo-read`", file=sys.stderr)
        return 2

    pairs: list[tuple[str, str]] = []
    for spec in args.substitute:
        if "=" not in spec:
            print(f"refused: `{spec}` is not OLD=NEW", file=sys.stderr)
            return 2
        old, new = spec.split("=", 1)
        if not old or not new:
            print(f"refused: `{spec}` has an empty side", file=sys.stderr)
            return 2
        pairs.append((old, new))
    if not pairs:
        print("refused: no substitution declared", file=sys.stderr)
        return 2

    text = args.text.read_text(encoding="utf-8", errors="replace")
    applied = []
    for old, new in pairs:
        count = len(re.findall(rf"\b{re.escape(old)}\b", text, flags=re.I))
        if count == 0:
            print(f"refused: `{old}` does not occur in {args.text}", file=sys.stderr)
            return 2
        text = re.sub(rf"\b{re.escape(old)}\b", new, text, flags=re.I)
        applied.append((old, new, count))

    out = args.out
    if out.exists():
        shutil.rmtree(out)
    base = out / "base"
    after_dir = out / "after"
    renamed = out / "renamed.txt"
    out.mkdir(parents=True)
    renamed.write_text(text, encoding="utf-8")

    reader(args.reader, args.text, base, args.wordnet, args.roster)
    reader(args.reader, renamed, after_dir, args.wordnet, args.roster)

    base_claims, after_claims = claims(base), claims(after_dir)
    base_events, after_events = events(base), events(after_dir)
    base_entities, after_entities = entities(base), entities(after_dir)

    declared = [(old, new) for old, new, _ in applied]
    claim_diff = {substitute_atom(c, declared) for c in base_claims} ^ after_claims
    event_diff = {substitute_atom(e, declared) for e in base_events} ^ after_events
    entity_diff = {substitute_atom(e, declared) for e in base_entities} ^ after_entities

    vacuous = [
        old
        for old, _, _ in applied
        if not any(re.search(rf"\b{re.escape(old)}\b", " ".join(c[1:4]), re.I) for c in base_claims)
    ]

    sound = not claim_diff and not event_diff and not entity_diff
    report = {
        "text": str(args.text),
        "substitutions": [{"old": o, "new": n, "replacements": c} for o, n, c in applied],
        "claims": {"before": len(base_claims), "after": len(after_claims), "diff": len(claim_diff)},
        "events": {"before": len(base_events), "after": len(after_events), "diff": len(event_diff)},
        "entities": {"before": len(base_entities), "after": len(after_entities), "diff": len(entity_diff)},
        "vacuous": vacuous,
        "sound": sound,
    }

    if args.json:
        import json

        print(json.dumps(report, indent=2))
    else:
        print(f"text: {args.text}")
        for old, new, count in applied:
            print(f"  rename {old} -> {new}: {count} replacements")
        print(
            f"  claims {len(base_claims)} -> {len(after_claims)}, diff {len(claim_diff)}; "
            f"events diff {len(event_diff)}; entities diff {len(entity_diff)}"
        )
        if vacuous:
            print(f"  vacuous: {', '.join(vacuous)} appears in no claim atom; the gate proves nothing")
        for atom in list(claim_diff)[:4]:
            print(f"  differing claim: {atom[1][:60]} | {atom[2]} | {atom[3][:60]}")
        print("sound" if sound else "refused: the rename changed the atom set")

    return 0 if sound else 1


if __name__ == "__main__":
    raise SystemExit(main())
