#!/usr/bin/env python3
"""Build the R6 HTML5 translator gold set from the local Pocket Reference text.

The gold is deterministic: every record cites a page span, the book field is
the basis, and complex or undefined values are refusals rather than drops.

Usage:
    scripts/build-html5-gold.py [source.txt] [output.gold]
"""

from __future__ import annotations

import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_SOURCE = ROOT / "corpora" / "text" / "html5-pocket-reference.txt"
DEFAULT_OUTPUT = ROOT / "tests" / "gold" / "html5-translator.gold"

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

# (kind, subject, constant, template). The record is emitted only when a
# matching positive book record exists; the book record supplies the span and
# the verbatim basis.
PARAPHRASES = [
    ("category", "a", "flow_content", "The {subject} element is {value}."),
    ("category", "a", "phrasing_content", "The {subject} element is {value}."),
    ("category", "a", "interactive_content", "The {subject} element is {value}."),
    ("category", "a", "palpable_content", "{subject} is {value}."),
    ("category", "abbr", "flow_content", "The {subject} element is {value}."),
    ("category", "abbr", "phrasing_content", "The {subject} element is {value}."),
    ("category", "abbr", "palpable_content", "{subject} is {value}."),
    ("category", "address", "flow_content", "The {subject} element is {value}."),
    ("context", "a", "phrasing_content_expected",
     "The {subject} element may appear where {value} is expected."),
    ("context", "a", "phrasing_content_expected",
     "{subject} may appear where {value} is expected."),
    ("context", "abbr", "phrasing_content_expected",
     "The {subject} element may appear where {value} is expected."),
    ("context", "address", "flow_content_expected",
     "The {subject} element may appear where {value} is expected."),
    ("context", "audio", "embedded_content_expected",
     "{subject} is allowed where {value} is expected."),
    ("content", "abbr", "phrasing_content",
     "The permitted content of {subject} is {value}."),
    ("content", "abbr", "phrasing_content",
     "The content of {subject} is {value}."),
    ("content", "abbr", "phrasing_content",
     "The {subject} element has {value}."),
    ("content", "div", "flow_content",
     "The permitted content of {subject} is {value}."),
    ("content", "div", "flow_content",
     "The {subject} element has {value}."),
    ("content", "p", "phrasing_content",
     "The permitted content of {subject} is {value}."),
    ("content", "p", "phrasing_content",
     "The {subject} element has {value}."),
]

# Subject/value combinations held out of the paraphrase list: the frames must
# generalize across the book, not memorize one surface per atom.
HOLDOUT = [
    ("category", "div", "flow_content", "The {subject} element is {value}."),
    ("context", "div", "flow_content_expected",
     "The {subject} element may appear where {value} is expected."),
    ("content", "div", "flow_content",
     "The permitted content of {subject} is {value}."),
]

# Hypothetical sentences outside the book's defined relations. The span and
# basis come from the subject's real entry; the undefined term is refused.
UNDEFINED = [
    ("a", "The a element is luminous."),
    ("a", "The a element may appear where whimsy is expected."),
    ("a", "The permitted content of a is recursive."),
    ("a", "The a element has a color."),
    ("a", "The a element is not flow content."),
    ("a", "The a element is flow content or phrasing content."),
    ("a", "The a element is flow content because it is a link."),
    ("abbr", "The abbr element is a kind of widget."),
    ("address", "The address element may appear in a sidebar."),
    ("p", "The p element contains magical text."),
]


def page_number(chunk: str) -> int | None:
    lines = [line.strip() for line in chunk.splitlines() if line.strip()]
    for line in lines[:4] + lines[-6:]:
        match = re.match(r"^(\d+)\s*\|\s*HTML5 Pocket Reference$", line)
        if match:
            return int(match.group(1))
        match = re.match(r"^Alphabetical List of Elements\s*\|\s*(\d+)\s*$", line)
        if match:
            return int(match.group(1))
    return None


def split_pages(text: str) -> tuple[list[str], list[int | None]]:
    """Return source lines and the printed page number for each line."""
    line_text: list[str] = []
    line_page: list[int | None] = []
    for chunk in text.split("\f"):
        page = page_number(chunk)
        for line in chunk.splitlines():
            line_text.append(line)
            line_page.append(page)
    return line_text, line_page


def clean(lines: list[str]) -> str:
    """Join wrapped lines, undo end-of-line hyphenation, collapse whitespace."""
    text = " ".join(line.strip() for line in lines)
    text = re.sub(r"(\w)- (\w)", r"\1\2", text)
    return re.sub(r"\s+", " ", text).strip()


def find_entries(lines: list[str]) -> list[tuple[str, int, int]]:
    """Return (element, heading line, tag line) for non-void elements."""
    entries: list[tuple[str, int, int]] = []
    seen: set[str] = set()
    for index, line in enumerate(lines):
        match = re.match(r"^<([a-z][a-z0-9]*)>\s*\.\s*\.\s*\.\s*</\1>$", line.strip())
        if not match:
            continue
        name = match.group(1)
        for heading in range(index - 1, max(-1, index - 10), -1):
            if lines[heading].strip() == name:
                if name not in seen:
                    entries.append((name, heading, index))
                    seen.add(name)
                break
    return entries


def fields(
    lines: list[str], line_page: list[int | None], tag_line: int
) -> dict[str, list[tuple[str, int, int]]]:
    """Extract Categories, Permitted contexts, and Permitted content."""
    output: dict[str, list[tuple[str, int, int]]] = {}
    current: str | None = None
    buffer: list[str] = []
    start: int | None = None

    def flush() -> None:
        nonlocal buffer, start
        if current and buffer and start is not None:
            page = line_page[start]
            if page is None:
                raise ValueError(f"no page for line {start + 1}")
            output.setdefault(current, []).append((clean(buffer), page, start + 1))
        buffer = []
        start = None

    for index in range(tag_line + 1, min(len(lines), tag_line + 90)):
        line = lines[index].strip()
        if not line:
            continue
        matched = False
        for label, key in (
            ("Categories:", "cat"),
            ("Permitted contexts:", "ctx"),
            ("Permitted content:", "cont"),
        ):
            if line.startswith(label):
                flush()
                current = key
                start = index
                rest = line[len(label):].strip()
                if rest:
                    buffer.append(rest)
                matched = True
                break
        if matched:
            continue
        if line.startswith(
            ("Start/end tags:", "Attributes", "Tag omission", "DOM interface")
        ):
            flush()
            break
        if current:
            if re.match(r"^\d+\s*\|\s*HTML5 Pocket Reference$", line):
                continue
            if line.startswith("Alphabetical List of Elements"):
                continue
            if start is None:
                start = index
            buffer.append(line)
    flush()
    return output


def category_atoms(text: str) -> str | None:
    """Return the expected clauses, or None when the line needs a refusal."""
    if any(mark in text for mark in ("\u201c", "\u201d", "(", ")", ";")):
        return None
    parts = [part.strip(" .").lower() for part in text.split(",")]
    if not parts or any(part not in CATEGORY for part in parts):
        return None
    return ";".join(f"category({{subject}},{CATEGORY[part]})" for part in parts)


def build(source: Path) -> tuple[list[dict[str, str]], Counter[str]]:
    lines, line_page = split_pages(source.read_text(encoding="utf-8", errors="replace"))
    entries = find_entries(lines)
    if len(entries) != 89:
        raise ValueError(f"expected 89 non-void entries, found {len(entries)}")

    records: list[dict[str, str]] = []
    positive_by_atom: dict[str, dict[str, str]] = {}
    by_subject: dict[str, list[dict[str, str]]] = {}
    counts: Counter[str] = Counter()

    def add(record: dict[str, str]) -> None:
        records.append(record)
        counts[record["kind"]] += 1
        if record["expected"] != "REFUSE":
            for atom in record["expected"].split(";"):
                positive_by_atom.setdefault(atom, record)
        by_subject.setdefault(record["subject"], []).append(record)

    for subject, _heading, tag_line in entries:
        extracted = fields(lines, line_page, tag_line)
        for key, label, kind in (
            ("cat", "Categories", "category"),
            ("ctx", "Permitted contexts", "context"),
            ("cont", "Permitted content", "content"),
        ):
            if key not in extracted:
                raise ValueError(f"{subject}: missing {label}")
            text, page, _line = extracted[key][0]
            span = f"html5:p{page}"
            if kind == "category":
                expected = category_atoms(text)
                if expected is not None:
                    expected = expected.replace("{subject}", subject)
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
            record = {
                "id": "",
                "kind": "book",
                "span": span,
                "subject": subject,
                "surface": f"{label}: {text}",
                "expected": expected if expected is not None else "REFUSE",
                "basis": text,
            }
            add(record)

    # Paraphrases: same clause, different surface, same book span and basis.
    for record_kind, plans in (("paraphrase", PARAPHRASES), ("holdout", HOLDOUT)):
        for kind, subject, constant, template in plans:
            atom = f"{kind}({subject},{constant})"
            source_record = positive_by_atom.get(atom)
            if source_record is None:
                raise ValueError(f"no positive book record for {atom}")
            display = FRAME_VALUE[constant]
            surface = template.format(subject=subject, value=display)
            add(
                {
                    "id": "",
                    "kind": record_kind,
                    "span": source_record["span"],
                    "subject": "-",
                    "surface": surface,
                    "expected": atom,
                    "basis": source_record["basis"],
                }
            )

    # Undefined terms: no mapping exists, so the translator must refuse.
    for subject, surface in UNDEFINED:
        source_record = by_subject[subject][0]
        add(
            {
                "id": "",
                "kind": "undefined",
                "span": source_record["span"],
                "subject": "-",
                "surface": surface,
                "expected": "REFUSE",
                "basis": source_record["basis"],
            }
        )

    if not 100 <= len(records) <= 300:
        raise ValueError(f"gold size {len(records)} is outside 100-300")
    for index, record in enumerate(records, 1):
        record["id"] = f"r{index:04d}"
    return records, counts


def write(records: list[dict[str, str]], output: Path) -> None:
    columns = ("id", "kind", "span", "subject", "surface", "expected", "basis")
    lines = [
        "# R6 HTML5 translator gold.",
        "# Generated by scripts/build-html5-gold.py from the local",
        "# corpora/text/html5-pocket-reference.txt. Every clause must carry the",
        "# record span; REFUSE means the lexicon has no exact mapping.",
        "\t".join(columns),
    ]
    for record in records:
        lines.append("\t".join(record[column] for column in columns))
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_SOURCE
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else DEFAULT_OUTPUT
    if not source.exists():
        print(f"missing source: {source}", file=sys.stderr)
        return 1
    records, counts = build(source)
    write(records, output)
    print(f"wrote {output} with {len(records)} records")
    print(
        "kinds:",
        ", ".join(f"{kind}={count}" for kind, count in sorted(counts.items())),
    )
    positive = sum(1 for record in records if record["expected"] != "REFUSE")
    atoms = sum(
        len(record["expected"].split(";"))
        for record in records
        if record["expected"] != "REFUSE"
    )
    print(f"positive records={positive}, expected atoms={atoms}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
