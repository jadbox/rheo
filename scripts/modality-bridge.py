#!/usr/bin/env python3
"""Map a specification's `must` / `should` / `may` sentences to code facts.

A `must` obligation requires at least one test naming the mapped term; a `may`
permission must not be hard-rejected in non-test source. Every sentence whose
terms are absent from the declared mapping is *refused* and counted rather than
guessed.

This is a laboratory instrument. The mapping is declared and inspectable; no
inference or similarity is used.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]

# Declared, inspectable mapping: (spec_cue, test_pattern, reject_pattern)
# - For `must`/`should`: `test_pattern` must appear in at least one test file.
# - For `may`: `reject_pattern` (if non-empty) must NOT appear in non-test source.
DEFAULT_MAP = [
    ("one sort", r"sort", ""),
    ("discovery certificate", r"discovery.*cert|cert.*discovery", ""),
    ("propose", r"propose", r"panic!\(.*propose"),
    ("page break", r"page_break|cross.*page", r"panic!\(.*page break"),
    ("temporary identity", r"soft_fact|identity", r"panic!\(.*temporary identity"),
]


def load_map(path: pathlib.Path | None) -> list[tuple[str, str, str]]:
    if path is None:
        return list(DEFAULT_MAP)
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 2:
            raise SystemExit(f"{path}: expected `cue\\ttest_pattern[\\treject_pattern]`")
        cue = parts[0].strip()
        test_pat = parts[1].strip()
        reject_pat = parts[2].strip() if len(parts) > 2 else ""
        rows.append((cue, test_pat, reject_pat))
    return rows


def modal_sentences(text: str) -> list[tuple[int, str, str]]:
    out = []
    for lineno, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#") or line.startswith("```"):
            continue
        for sent in re.split(r"(?<=[.!?])\s+", line):
            s = sent.strip()
            if not s:
                continue
            low = s.lower()
            if re.search(r"\bmust\b|\bmust not\b", low):
                out.append((lineno, "must", s))
            elif re.search(r"\bshould\b|\bshould not\b", low):
                out.append((lineno, "should", s))
            elif re.search(r"\bmay\b", low):
                out.append((lineno, "may", s))
    return out


def collect_rust_files(root: pathlib.Path) -> tuple[list[pathlib.Path], list[pathlib.Path]]:
    test_files, src_files = [], []
    for path in sorted(root.rglob("*.rs")):
        if "target" in path.parts:
            continue
        if "tests" in path.parts:
            test_files.append(path)
        else:
            src_files.append(path)
    return test_files, src_files


def find_match(paths: list[pathlib.Path], pattern: str, root: pathlib.Path) -> str | None:
    if not pattern:
        return None
    rx = re.compile(pattern, re.IGNORECASE)
    for path in paths:
        for lineno, line in enumerate(
            path.read_text(encoding="utf-8", errors="replace").splitlines(), 1
        ):
            if rx.search(line):
                try:
                    rel = path.relative_to(root)
                except ValueError:
                    rel = path
                return f"{rel}:{lineno}"
    return None


def evaluate(
    spec_path: pathlib.Path,
    mapping: list[tuple[str, str, str]],
    root: pathlib.Path,
) -> dict:
    text = spec_path.read_text(encoding="utf-8", errors="replace")
    modals = modal_sentences(text)
    test_files, src_files = collect_rust_files(root)

    mapped, refused, violations = [], [], []
    for lineno, modality, sent in modals:
        low = sent.lower()
        hit = next((row for row in mapping if row[0].lower() in low), None)
        if hit is None:
            refused.append({"line": lineno, "modality": modality, "sentence": sent})
            continue
        cue, test_pat, reject_pat = hit
        if modality in ("must", "should"):
            witness = find_match(test_files, test_pat, root)
            if witness is None:
                # Also check #[test] modules inside src_files
                witness = find_match(src_files, test_pat, root)
            entry = {
                "line": lineno,
                "modality": modality,
                "cue": cue,
                "sentence": sent,
                "witness": witness,
                "ok": witness is not None,
            }
            mapped.append(entry)
            if witness is None:
                violations.append(entry)
        else:
            rejected_at = find_match(src_files, reject_pat, root)
            entry = {
                "line": lineno,
                "modality": modality,
                "cue": cue,
                "sentence": sent,
                "rejected_at": rejected_at,
                "ok": rejected_at is None,
            }
            mapped.append(entry)
            if rejected_at is not None:
                violations.append(entry)

    total = len(modals)
    return {
        "spec": str(spec_path),
        "total_modals": total,
        "mapped": mapped,
        "refused": refused,
        "violations": violations,
        "refusal_rate": (len(refused) / total) if total else 0.0,
    }


def selftest() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / "src").mkdir()
        (root / "tests").mkdir()
        (root / "src" / "lib.rs").write_text(
            'pub fn f() { panic!("page break forbidden"); }\n', encoding="utf-8"
        )
        (root / "tests" / "basic.rs").write_text(
            "#[test] fn checks_sort() {}\n", encoding="utf-8"
        )
        spec = root / "spec.md"
        spec.write_text(
            "Values must stay in one sort.\n"
            "Values must satisfy phantom_invariant.\n"
            "A listing may cross a page break.\n"
            "An unmapped rule should hold.\n",
            encoding="utf-8",
        )
        mapping = [
            ("one sort", r"checks_sort", ""),
            ("phantom_invariant", r"checks_phantom", ""),
            ("page break", "", r"panic!\(.*page break"),
        ]
        res = evaluate(spec, mapping, root)
        assert res["total_modals"] == 4, res
        assert len(res["refused"]) == 1, res
        assert len(res["violations"]) == 2, res
        kinds = {v["modality"] for v in res["violations"]}
        assert kinds == {"must", "may"}, kinds
    print("selftest: ok (must-without-test flagged, enforced-may flagged, unmapped refused)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--spec", type=pathlib.Path, default=ROOT / "docs/whitepaper.md")
    parser.add_argument("--map", type=pathlib.Path)
    parser.add_argument("--root", type=pathlib.Path, default=ROOT)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return selftest()

    mapping = load_map(args.map)
    report = evaluate(args.spec, mapping, args.root)
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print(
            f"{report['spec']}: {report['total_modals']} modals, "
            f"{len(report['mapped'])} mapped, "
            f"{len(report['refused'])} refused ({100 * report['refusal_rate']:.0f}%), "
            f"{len(report['violations'])} violations"
        )
        for item in report["mapped"]:
            status = "ok" if item["ok"] else "VIOLATION"
            cite = item.get("witness") or item.get("rejected_at") or "none"
            print(
                f"  [{status}] {args.spec.name}:{item['line']} "
                f"({item['modality']} `{item['cue']}`) -> {cite}"
            )
    return 1 if report["violations"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
