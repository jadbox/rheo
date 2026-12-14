#!/usr/bin/env python3
"""Measure the all-library reader default against a scoped source.

Four local books; twenty terms that occur once in exactly one book (a term is
its own label). Each question is `what is <term>`; the correct citation names
the book that holds the term. The all-library run uses the library default;
the scoped run passes the book path (the `--reader NAME` surface is not
implemented yet).

Usage: python3 bench/library.py [--json]
Env: RHEO_BIN, RHEO_LEXICONS, TMPDIR.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RHEO = Path(os.environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))
LIB = Path(os.environ.get("RHEO_LIBRARY_DIR", "/tmp/opencode/lib-measure"))
BOOKS = [
    ROOT / "corpora/text/html5-pocket-reference.txt",
    ROOT / "corpora/text/dzogchen-atiyoga.txt",
    ROOT / "corpora/text/dzogchen-introduction.txt",
    ROOT / "corpora/text/The_Undivided_universe.md",
]
PER_BOOK = 5


def digest(paths: list[Path]) -> str:
    sha = hashlib.sha256()
    for path in paths:
        sha.update(path.name.encode())
        sha.update(path.read_bytes())
    return sha.hexdigest()[:16]


def add_books() -> None:
    shutil.rmtree(LIB, ignore_errors=True)
    LIB.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "RHEO_LIBRARY_DIR": str(LIB)}
    for book in BOOKS:
        subprocess.run(
            [str(RHEO), "add", str(book)],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
        )


def terms() -> list[tuple[str, str]]:
    texts = {book.name: book.read_text(errors="ignore").lower() for book in BOOKS}
    counts = {
        name: {word: len(re.findall(rf"\b{re.escape(word)}\b", text)) for word in set(re.findall(r"[a-z]{6,}", text))}
        for name, text in texts.items()
    }
    chosen: list[tuple[str, str]] = []
    for book in BOOKS:
        others = [name for name in texts if name != book.name]
        unique = [
            word
            for word, count in counts[book.name].items()
            if count == 1 and all(word not in counts[other] for other in others)
        ]
        unique.sort(key=lambda word: (-len(word), word))
        for word in unique[:PER_BOOK]:
            chosen.append((word, book.name))
    return chosen[:20]


def ask(question: str, source: Path | None) -> tuple[float, str]:
    env = {**os.environ, "RHEO_LIBRARY_DIR": str(LIB)}
    args = [str(RHEO), "ask"]
    if source is None:
        args += ["-p", question]
    else:
        args += ["-p", question, "--reader", source.name]
    start = time.perf_counter()
    run = subprocess.run(args, cwd=ROOT, env=env, text=True, capture_output=True)
    elapsed = time.perf_counter() - start
    return elapsed, run.stdout + run.stderr


def source_of(text: str) -> str | None:
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("source:"):
            return line[len("source:") :].strip()
    # A scoped (`--reader`) answer cites inline: `— <book> pN`.
    hits = [book.name for book in BOOKS if book.name in text]
    return hits[0] if hits else None


def main() -> int:
    if not RHEO.is_file():
        print(f"missing {RHEO}", file=sys.stderr)
        return 2
    add_books()
    rows = []
    for word, expected in terms():
        question = f"what is {word}"
        all_time, all_text = ask(question, None)
        scoped_time, scoped_text = ask(question, ROOT / "corpora/text" / expected)
        rows.append(
            {
                "term": word,
                "expected": expected,
                "all_source": source_of(all_text),
                "scoped_source": source_of(scoped_text),
                "all_seconds": round(all_time, 2),
                "scoped_seconds": round(scoped_time, 2),
            }
        )

    def report(key: str, seconds: str) -> dict:
        correct = sum(row[key] == row["expected"] for row in rows)
        refused = sum(row[key] is None for row in rows)
        wrong = len(rows) - correct - refused
        times = [row[seconds] for row in rows]
        return {
            "correct": correct,
            "refused": refused,
            "wrong": wrong,
            "p50_seconds": round(statistics.median(times), 2) if times else None,
            "p95_seconds": round(sorted(times)[max(0, int(len(times) * 0.95) - 1)], 2) if times else None,
        }

    summary = {
        "corpus": digest(BOOKS),
        "books": [book.name for book in BOOKS],
        "questions": len(rows),
        "all": report("all_source", "all_seconds"),
        "scoped": report("scoped_source", "scoped_seconds"),
        "rows": rows,
    }
    (ROOT / "bench/library-results.json").write_text(json.dumps(summary, indent=2) + "\n")
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(f"library: {len(rows)} questions, corpus {summary['corpus']}")
        for name in ("all", "scoped"):
            m = summary[name]
            print(
                f"  {name:<7} correct {m['correct']}/{len(rows)} | refused {m['refused']} | "
                f"wrong {m['wrong']} | p50 {m['p50_seconds']}s p95 {m['p95_seconds']}s"
            )
        for row in rows:
            mark = "ok  " if row["all_source"] == row["expected"] else "MISS"
            print(
                f"  {mark} {row['term']:<20} expected={row['expected']:<30} "
                f"all={row['all_source']} scoped={row['scoped_source']}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
