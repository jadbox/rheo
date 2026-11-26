#!/usr/bin/env python3
"""Score the reader's claim extraction against a hand-authored gold set.

Two layers are measured separately because they lose different things:

- **parse**: `--patterns` output, the raw sentence patterns;
- **claim**: `--graph` claims, the admitted claim ledger.

A gold row matches a candidate when the candidate's page is in the gold page
range and the candidate sentence contains the gold quote after normalization.
Recall is reported overall and by gold shape; precision is reported over the
candidates on the section pages. An extra candidate is printed for adjudication
rather than silently counted as a false positive, because the gold may have
missed a real claim.

The gold is authored before the extractor is run. This script only compares.
"""

from __future__ import annotations

import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]


def norm(text: str) -> str:
    text = text.lower().replace("\u2019", "'").replace("\u2018", "'")
    text = text.replace("\u201c", '"').replace("\u201d", '"')
    # PDF extraction leaves common Latin ligatures; fold them so a gold quote
    # written in ASCII matches the page.
    for ligature, plain in {
        "\ufb00": "ff",
        "\ufb01": "fi",
        "\ufb02": "fl",
        "\ufb03": "ffi",
        "\ufb04": "ffl",
        "\ufb05": "ft",
        "\ufb06": "st",
    }.items():
        text = text.replace(ligature, plain)
    text = re.sub(r"[^a-z0-9]+", " ", text)
    return " ".join(text.split())


def gold_rows(path: pathlib.Path) -> list[dict]:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) < 6:
            raise SystemExit(f"{path}: expected 6 columns, got {len(fields)}: {line[:60]}")
        rows.append(
            {
                "page": int(fields[0]),
                "shape": fields[1],
                "subject": fields[2],
                "verb": fields[3],
                "object": fields[4],
                "quote": fields[5],
                "quote_norm": norm(fields[5]),
            }
        )
    return rows


def tsv_rows(path: pathlib.Path) -> list[list[str]]:
    if not path.is_file():
        return []
    return [
        line.rstrip("\n").split("\t")
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines()
        if line and not line.startswith("#")
    ]


def candidates_claims(path: pathlib.Path, pages: range) -> list[dict]:
    out = []
    for row in tsv_rows(path):
        if len(row) < 8:
            continue
        page = int(row[5])
        if page not in pages:
            continue
        out.append(
            {
                "page": page,
                "shape": row[1],
                "subject": row[2],
                "verb": row[3],
                "object": row[4],
                "status": row[6],
                "sentence": row[7],
                "sentence_norm": norm(row[7]),
            }
        )
    return out


def candidates_patterns(path: pathlib.Path, pages: range) -> list[dict]:
    out = []
    for row in tsv_rows(path):
        if len(row) < 7:
            continue
        page = int(row[0])
        if page not in pages or row[5] == "true":
            continue
        out.append(
            {
                "page": page,
                "shape": row[1],
                "subject": row[2],
                "verb": row[3],
                "object": row[4],
                "status": "parse",
                "sentence": row[6],
                "sentence_norm": norm(row[6]),
            }
        )
    return out


def match(gold: list[dict], candidates: list[dict]) -> tuple[list[dict], list[dict], list[dict]]:
    """Match a gold claim to any candidate sentence that contains its quote.

    One sentence may state several claims; a candidate is evidence for every
    gold claim in it, so candidates are not consumed one-to-one. Precision still
    counts a candidate as correct when it supports at least one gold row.
    """
    matched, missed = [], []
    supported = set()
    for row in gold:
        hits = [
            index
            for index, cand in enumerate(candidates)
            if cand["page"] == row["page"]
            and row["quote_norm"]
            and row["quote_norm"] in cand["sentence_norm"]
        ]
        if not hits:
            missed.append(row)
            continue
        supported.update(hits)
        matched.append({"gold": row, "candidate": candidates[hits[0]]})
    extras = [c for index, c in enumerate(candidates) if index not in supported]
    return matched, missed, extras


def binding(matched: list[dict]) -> tuple[int, int]:
    subject_hits = object_hits = 0
    for pair in matched:
        g, c = pair["gold"], pair["candidate"]
        if norm(g["subject"]) and norm(g["subject"]) in norm(c["subject"]):
            subject_hits += 1
        if not norm(g["object"]) or norm(g["object"]) in norm(c["object"]):
            object_hits += 1
    return subject_hits, object_hits


CLAIM_SHAPES = {"definition", "has", "requires", "depends_on", "rule"}


def report(name: str, gold: list[dict], candidates: list[dict]) -> dict:
    matched, missed, extras = match(gold, candidates)
    used_candidates = len(candidates) - len(extras)
    shapes = sorted({row["shape"] for row in gold})
    by_shape = {
        shape: {
            "gold": sum(1 for row in gold if row["shape"] == shape),
            "matched": sum(1 for pair in matched if pair["gold"]["shape"] == shape),
        }
        for shape in shapes
    }
    subject_hits, object_hits = binding(matched)
    precision = used_candidates / len(candidates) if candidates else 0.0
    recall = len(matched) / len(gold) if gold else 0.0
    f1 = (2 * precision * recall / (precision + recall)) if (precision + recall) else 0.0
    gap = [row for row in gold if row["shape"] not in CLAIM_SHAPES]
    return {
        "layer": name,
        "candidates": len(candidates),
        "matched_candidates": used_candidates,
        "matched": len(matched),
        "gold": len(gold),
        "precision": precision,
        "recall": recall,
        "f1": f1,
        "grammar_gap": len(gap),
        "grammar_gap_rate": len(gap) / len(gold) if gold else 0.0,
        "by_shape": by_shape,
        "subject_bound": subject_hits,
        "object_bound": object_hits,
        "extras": extras,
        "missed": missed,
    }


def show(result: dict) -> None:
    print(
        f"{result['layer']}: {result['candidates']} candidates, "
        f"P={result['matched_candidates']}/{result['candidates']} ({100 * result['precision']:.0f}%), "
        f"R={result['matched']}/{result['gold']} ({100 * result['recall']:.0f}%), "
        f"F1={100 * result['f1']:.0f}%"
    )
    if result["layer"] == "claim":
        print(
            f"  grammar gap: {result['grammar_gap']}/{result['gold']} "
            f"({100 * result['grammar_gap_rate']:.0f}%) outside {sorted(CLAIM_SHAPES)}"
        )
    for shape, counts in result["by_shape"].items():
        print(f"  {shape:12s} {counts['matched']}/{counts['gold']}")
    if result["matched"]:
        print(
            f"  binding: subject {result['subject_bound']}/{result['matched']}, "
            f"object {result['object_bound']}/{result['matched']}"
        )
    if result["extras"]:
        print(f"  extras on section pages: {len(result['extras'])} (adjudicate)")
        for extra in result["extras"][:6]:
            print(f"    + p{extra['page']} [{extra['shape']}] {extra['sentence'][:88]}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--gold", type=pathlib.Path, required=True)
    parser.add_argument("--claims", type=pathlib.Path)
    parser.add_argument("--patterns", type=pathlib.Path)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    gold = gold_rows(args.gold)
    if not gold:
        print("refused: empty gold", file=sys.stderr)
        return 2
    pages = range(min(row["page"] for row in gold), max(row["page"] for row in gold) + 1)

    results = []
    if args.patterns:
        results.append(report("parse", gold, candidates_patterns(args.patterns, pages)))
    if args.claims:
        results.append(report("claim", gold, candidates_claims(args.claims, pages)))

    if args.json:
        import json

        print(
            json.dumps(
                [
                    {k: v for k, v in result.items() if k not in ("extras", "missed")}
                    for result in results
                ],
                indent=2,
            )
        )
    else:
        print(f"gold: {len(gold)} claims on pages {pages.start}-{pages.stop - 1}")
        for result in results:
            show(result)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
