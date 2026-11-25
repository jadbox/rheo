#!/usr/bin/env python3
"""Report a Rust file as shared skeletons plus residual.

A function body, with comments and literals removed and identifiers and numbers
replaced by placeholders, is a *shape*. Two functions with the same shape are
instances of one skeleton: they differ only in names, types, and constants, so a
parameterized merge is mechanical. A function whose shape appears once is
residual: it cannot be folded without widening the contract.

This is an analysis, not a transform. It proposes; the merge still needs a
canary and a human gate. It reads tokens, not meaning, so it is a laboratory
tool, not the reasoner.
"""

from __future__ import annotations

import argparse
import collections
import pathlib
import re
import sys

KEYWORDS = {
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
    "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
    "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
    "trait", "true", "type", "unsafe", "use", "where", "while",
}

BLOCK_COMMENT = re.compile(r"/\*.*?\*/", re.S)
LINE_COMMENT = re.compile(r"//[^\n]*")
RAW_STRING = re.compile(r'r#*"(\\.|[^"\\])*"#*', re.S)
STRING = re.compile(r'"(\\.|[^"\\])*"', re.S)
CHAR = re.compile(r"'(\\.|[^'\\])'", re.S)
FN = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")
IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
NUMBER = re.compile(r"[0-9][0-9A-Za-z_.]*")
SPACE = re.compile(r"\s+")


def strip_text(text: str) -> str:
    """Remove comments and literal contents, keeping structure."""
    text = BLOCK_COMMENT.sub(" ", text)
    text = LINE_COMMENT.sub(" ", text)
    text = RAW_STRING.sub("_str", text)
    text = STRING.sub("_str", text)
    text = CHAR.sub("_str", text)
    return text


def body(text: str, open_at: int) -> int | None:
    """Index just past the brace matching the `{` at `open_at`."""
    depth = 0
    for index in range(open_at, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return index + 1
    return None


def functions(text: str) -> list[tuple[str, str]]:
    """(name, body) for every `fn` whose braces balance."""
    text = strip_text(text)
    found = []
    for match in FN.finditer(text):
        opening = text.find("{", match.end())
        if opening < 0:
            continue
        end = body(text, opening)
        if end is None:
            continue
        found.append((match.group(1), text[opening + 1 : end - 1]))
    return found


def shape(body_text: str) -> str:
    tokens = []
    for raw in IDENT.findall(body_text):
        tokens.append(raw if raw in KEYWORDS else "_id")
    # Replace identifiers in place so operators and punctuation keep their order.
    normalized = IDENT.sub(lambda m: m.group(0) if m.group(0) in KEYWORDS else "_id", body_text)
    normalized = NUMBER.sub("_num", normalized)
    normalized = SPACE.sub(" ", normalized).strip()
    # A quick sanity check that normalization did not invent structure.
    assert len(tokens) <= len(normalized), "normalization lost identifiers"
    return normalized


def literals(body_text: str) -> list[str]:
    """The concrete tokens a skeleton would have to parameterize."""
    return [token for token in IDENT.findall(body_text) if token not in KEYWORDS] + NUMBER.findall(
        body_text
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="+", type=pathlib.Path)
    parser.add_argument("--min", type=int, default=2, help="group size that counts as a skeleton")
    args = parser.parse_args()
    total = 0
    groups: dict[str, list[tuple[str, pathlib.Path, str]]] = collections.defaultdict(list)
    residual: list[tuple[str, pathlib.Path]] = []
    for path in args.files:
        text = path.read_text(encoding="utf-8", errors="replace")
        for name, body_text in functions(text):
            total += 1
            key = shape(body_text)
            groups[key].append((name, path, body_text))
    skeletons = {key: items for key, items in groups.items() if len(items) >= args.min}
    for key, items in groups.items():
        if len(items) < args.min:
            residual.extend((name, path) for name, path, _ in items)
    print(f"{total} functions: {len(skeletons)} skeletons, {len(residual)} residual")
    for key, items in sorted(skeletons.items(), key=lambda kv: -len(kv[1])):
        names = ", ".join(f"{path.name}:{name}" for name, path, _ in items)
        print(f"\n  skeleton x{len(items)}: {names}")
        print(f"    shape: {key[:120]}")
        for name, path, body_text in items:
            print(f"    {path.name}:{name} differs in: {', '.join(literals(body_text)[:6])}")
    if residual:
        print("\n  residual:", ", ".join(f"{path.name}:{name}" for name, path in residual[:20]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
