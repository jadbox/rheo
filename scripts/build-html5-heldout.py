#!/usr/bin/env python3
"""Build the R6.1 held-out HTML5 translator gold and split.

The dev split supplies the constant vocabulary; the held-out split is scored.
Element names are schema constants and stay in the lexicon; category/context/
content values must have been seen in dev or the translator must refuse.

Usage:
    scripts/build-html5-heldout.py [source.txt] [elements.txt] [output.gold]
"""

from __future__ import annotations

import importlib.util
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "corpora" / "text" / "html5-pocket-reference.txt"
ELEMENTS = ROOT / "tests" / "gold" / "html5-heldout-elements.txt"
OUTPUT = ROOT / "tests" / "gold" / "html5-heldout.gold"

spec = importlib.util.spec_from_file_location("base", ROOT / "scripts" / "build-html5-gold.py")
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)

CATEGORY = {
    "flow content": "flow_content",
    "phrasing content": "phrasing_content",
    "palpable content": "palpable_content",
    "metadata content": "metadata_content",
    "embedded content": "embedded_content",
    "interactive content": "interactive_content",
    "sectioning content": "sectioning_content",
    "heading content": "heading_content",
    "sectioning root": "sectioning_root",
    "labelable element": "labelable_element",
    "form-associated element": "form_associated_element",
    "none": "none",
}
CONTEXT = {
    "where phrasing content is expected": "phrasing_content_expected",
    "where flow content is expected": "flow_content_expected",
    "where embedded content is expected": "embedded_content_expected",
    "where metadata or phrasing content is expected": "metadata_or_phrasing_content_expected",
}
CONTENT = {
    "phrasing content": "phrasing_content",
    "flow content": "flow_content",
    "text": "text",
}
FRAME_VALUE = {
    "phrasing_content_expected": "phrasing content",
    "flow_content_expected": "flow content",
    "embedded_content_expected": "embedded content",
    "metadata_or_phrasing_content_expected": "metadata or phrasing content",
    "phrasing_content": "phrasing content",
    "flow_content": "flow content",
    "text": "text",
    "interactive_content": "interactive content",
    "palpable_content": "palpable content",
    "embedded_content": "embedded content",
    "metadata_content": "metadata content",
    "sectioning_content": "sectioning content",
    "heading_content": "heading content",
    "sectioning_root": "sectioning root",
    "labelable_element": "labelable element",
    "form_associated_element": "form-associated element",
    "none": "none",
}

TEMPLATES = {
    "category": "The {subject} element is {value}.",
    "context": "The {subject} element may appear where {value} is expected.",
    "content": "The permitted content of {subject} is {value}.",
}
UNDEFINED = [
    ("details", "The details element is luminous."),
    ("figure", "The figure element has a color."),
    ("section", "The section element may appear where whimsy is expected."),
    ("footer", "The permitted content of footer is recursive."),
    ("nav", "The nav element contains magical text."),
]


def atoms(expected: str) -> list[tuple[str, str]]:
    if expected == "REFUSE":
        return []
    out = []
    for atom in expected.split(";"):
        match = re.fullmatch(r"([a-z_]+)\([^,]+,([a-z_]+)\)", atom)
        if not match:
            raise ValueError(f"bad atom {atom}")
        out.append((match.group(1), match.group(2)))
    return out


def category_atoms(text: str, subject: str) -> str | None:
    if any(mark in text for mark in ("\u201c", "\u201d", "(", ")", ";")):
        return None
    parts = [part.strip(" .").lower() for part in text.split(",")]
    if not parts or any(part not in CATEGORY for part in parts):
        return None
    return ";".join(f"category({subject},{CATEGORY[part]})" for part in parts)


def build(source: Path, elements: Path) -> list[dict[str, str]]:
    heldout = {
        line.strip()
        for line in elements.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.startswith("#")
    }
    lines, line_page = base.split_pages(source.read_text(encoding="utf-8", errors="replace"))
    entries = base.find_entries(lines)
    if len(entries) != 89:
        raise ValueError(f"expected 89 non-void entries, found {len(entries)}")

    book: list[dict[str, str]] = []
    for subject, _heading, tag_line in entries:
        fields = base.fields(lines, line_page, tag_line)
        split = "heldout" if subject in heldout else "dev"
        for key, label, kind in (
            ("cat", "Categories", "category"),
            ("ctx", "Permitted contexts", "context"),
            ("cont", "Permitted content", "content"),
        ):
            text, page, _line = fields[key][0]
            if kind == "category":
                expected = category_atoms(text, subject)
            elif kind == "context":
                expected = (
                    f"context({subject},{CONTEXT[text.lower()]})"
                    if text.lower() in CONTEXT
                    else None
                )
            else:
                expected = (
                    f"content({subject},{CONTENT[text.lower()]})"
                    if text.lower() in CONTENT
                    else None
                )
            book.append(
                {
                    "id": "",
                    "kind": "book",
                    "split": split,
                    "span": f"html5:p{page}",
                    "subject": subject,
                    "surface": f"{label}: {text}",
                    "expected": expected if expected is not None else "REFUSE",
                    "coverage": "-",
                    "basis": text,
                }
            )

    dev_values = {
        pair
        for record in book
        if record["split"] == "dev"
        for pair in atoms(record["expected"])
    }
    for record in book:
        if record["expected"] == "REFUSE":
            record["coverage"] = "refusal"
        elif record["split"] == "heldout":
            record["coverage"] = (
                "covered"
                if all(pair in dev_values for pair in atoms(record["expected"]))
                else "uncovered"
            )

    # Paraphrases: test elements whose expected atom is covered by dev.
    paraphrases: list[dict[str, str]] = []
    seen: set[str] = set()
    for record in book:
        if (
            record["split"] != "heldout"
            or record["coverage"] != "covered"
            or record["expected"] == "REFUSE"
        ):
            continue
        for atom in record["expected"].split(";"):
            match = re.fullmatch(r"([a-z_]+)\(([^,]+),([a-z_]+)\)", atom)
            if not match:
                continue
            pred, subject, value = match.groups()
            key = f"{pred}({subject},{value})"
            if key in seen or pred not in TEMPLATES or value not in FRAME_VALUE:
                continue
            seen.add(key)
            paraphrases.append(
                {
                    "id": "",
                    "kind": "paraphrase",
                    "split": "heldout",
                    "span": record["span"],
                    "subject": "-",
                    "surface": TEMPLATES[pred].format(
                        subject=subject, value=FRAME_VALUE[value]
                    ),
                    "expected": key,
                    "coverage": "covered",
                    "basis": record["basis"],
                }
            )
            if len(paraphrases) >= 15:
                break
        if len(paraphrases) >= 15:
            break

    undefined = []
    for subject, surface in UNDEFINED:
        source_record = next(
            record
            for record in book
            if record["split"] == "heldout" and record["subject"] == subject
        )
        undefined.append(
            {
                "id": "",
                "kind": "undefined",
                "split": "heldout",
                "span": source_record["span"],
                "subject": "-",
                "surface": surface,
                "expected": "REFUSE",
                "coverage": "refusal",
                "basis": source_record["basis"],
            }
        )

    records = book + paraphrases + undefined
    for index, record in enumerate(records, 1):
        record["id"] = f"h{index:04d}"
    counts = Counter(
        (record["split"], record["kind"], record["coverage"]) for record in records
    )
    print("dev heldout values:", len(dev_values))
    for key, count in sorted(counts.items()):
        print(key, count)
    heldout_covered = sum(
        1
        for record in records
        if record["split"] == "heldout" and record["coverage"] == "covered"
    )
    heldout_refusal = sum(
        1
        for record in records
        if record["split"] == "heldout"
        and record["coverage"] in ("uncovered", "refusal")
    )
    print("heldout covered records:", heldout_covered)
    print("heldout expected refusals:", heldout_refusal)
    if heldout_covered == 0 or heldout_refusal == 0:
        raise ValueError("held-out split needs both covered and refusal records")
    if not 100 <= len(records) <= 300:
        raise ValueError(f"gold size {len(records)} outside 100-300")
    return records


def write(records: list[dict[str, str]], output: Path) -> None:
    columns = ("id", "kind", "split", "span", "subject", "surface", "expected", "coverage", "basis")
    lines = [
        "# R6.1 held-out HTML5 translator gold.",
        "# Dev supplies the constant vocabulary; held-out records are scored.",
        "# Coverage: covered | uncovered | refusal. Element names are schema.",
        "\t".join(columns),
    ]
    for record in records:
        lines.append("\t".join(record[column] for column in columns))
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else SOURCE
    elements = Path(sys.argv[2]) if len(sys.argv) > 2 else ELEMENTS
    output = Path(sys.argv[3]) if len(sys.argv) > 3 else OUTPUT
    records = build(source, elements)
    write(records, output)
    print(f"wrote {output} with {len(records)} records")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
