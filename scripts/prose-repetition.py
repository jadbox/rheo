#!/usr/bin/env python3
"""Measure how much of a prose document is repetition versus residual.

The generator thesis (`docs/brainstorming/2026-11-25-generator-as-implicate-order.md`)
says compression works by finding a law whose iterates reproduce the text, and
fails where the text is authored rather than generated. This script is the
probe: it partitions a document into what repeats exactly, what recurs as a
local pattern, and what is unique.

Three numbers, all cheap and all honest proxies:

- **exact duplication** — sentences repeated verbatim, compressible by a trivial
  generator (the sentence itself plus its count).
- **n-gram repetition** — the fraction of word n-grams that occur more than
  once. High means the text is patterned (the "differences of successive
  elements remain similar"); low means it is mostly explicate.
- **residual** — the fraction of n-grams that are singletons, and the fraction
  of characters in sentences that occur exactly once.

This is a laboratory measurement, not the engine: it uses surface tokens, which
the reasoner itself refuses to do. It decides whether the generator is worth
building, not what the answer is.
"""

from __future__ import annotations

import argparse
import collections
import pathlib
import re
import sys

SENTENCE_END = re.compile(r"(?<=[.!?])\s+|\n+")


def sentences(text: str) -> list[str]:
    return [part.strip() for part in SENTENCE_END.split(text) if part.strip()]


def tokens(sentence: str) -> list[str]:
    return [token for token in re.findall(r"[a-z0-9']+", sentence.lower()) if token]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("file", type=pathlib.Path)
    parser.add_argument("--ngram", type=int, default=4)
    parser.add_argument("--top", type=int, default=6)
    args = parser.parse_args()
    text = args.file.read_text(encoding="utf-8", errors="replace")
    parts = sentences(text)
    chars = sum(len(part) for part in parts)

    # Exact sentence duplication.
    counts = collections.Counter(parts)
    repeated = [part for part, count in counts.items() if count > 1]
    repeated_chars = sum(len(part) * count for part, count in counts.items() if count > 1)
    single_chars = sum(len(part) * count for part, count in counts.items() if count == 1)

    # Word n-gram repetition and residual.
    grams: collections.Counter = collections.Counter()
    for part in parts:
        words = tokens(part)
        grams.update(
            tuple(words[index : index + args.ngram])
            for index in range(len(words) - args.ngram + 1)
            if len(words) >= args.ngram
        )
    repeated_grams = sum(count for count in grams.values() if count > 1)
    singleton_grams = sum(1 for count in grams.values() if count == 1)

    print(f"{args.file.name}: {len(parts)} sentences, {chars} characters")
    print(
        f"exact duplicates: {len(repeated)} sentences ({repeated_chars}/{chars} chars = "
        f"{100 * repeated_chars / chars:.1f}%)"
    )
    print(
        f"unique sentences: {100 * single_chars / chars:.1f}% of characters"
    )
    print(
        f"{args.ngram}-grams: {len(grams)} total, {len(grams)} distinct; "
        f"{100 * repeated_grams / max(1, len(grams)):.1f}% of occurrences repeat; "
        f"{100 * singleton_grams / max(1, len(grams)):.1f}% are singletons"
    )
    for gram, count in grams.most_common(args.top):
        print(f"  x{count:<4} {' '.join(gram)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
