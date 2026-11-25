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


IMPL = re.compile(r"\bimpl\b")


def impls(text: str) -> list[tuple[str | None, str, str]]:
    """`(trait, type, body)` for every impl block. Inherent impls have no trait."""
    stripped = strip_text(text)
    out = []
    for match in IMPL.finditer(stripped):
        opening = stripped.find("{", match.end())
        if opening < 0:
            continue
        header = stripped[match.end() : opening].strip()
        closing = body(stripped, opening)
        if closing is None:
            continue
        trait, type_name = None, header
        if " for " in header:
            left, right = header.split(" for ", 1)
            trait = re.sub(r"^<[^>]*>\s*", "", left).strip() or None
            type_name = right.split(" where ")[0].strip()
        out.append((trait, type_name, stripped[opening + 1 : closing - 1]))
    return out


def impl_groups(text: str) -> list[tuple[str, list[tuple[str, dict[str, str]]]]]:
    """Trait -> [(type, {method: shape})] for traits implemented twice or more."""
    grouped: dict[str, list[tuple[str, dict[str, str]]]] = collections.defaultdict(list)
    for trait, type_name, body_text in impls(text):
        if trait is None:
            continue
        grouped[trait].append((type_name, dict(functions(body_text))))
    return sorted(
        ((trait, items) for trait, items in grouped.items() if len(items) >= 2),
        key=lambda item: -len(item[1]),
    )


def verdict(items: list[tuple[str, dict[str, str]]]) -> str:
    sets = [frozenset(methods) for _, methods in items]
    shared = sets[0].intersection(*sets[1:]) if sets else frozenset()
    same_set = all(item == sets[0] for item in sets)
    if not same_set:
        names = ", ".join(sorted(shared)) or "none"
        return f"partial overlap: {names}"
    identical = all(
        shape(items[0][1][name]) == shape(methods[name])
        for _, methods in items[1:]
        for name in shared
    )
    if identical:
        return "same scaffolding and bodies: parameterize or a blanket impl"
    return "shared scaffolding, bodies differ: a macro can remove the repetition"


IDENTICAL = """trait Shape { fn area(&self) -> f64; }
struct A(f64);
impl Shape for A { fn area(&self) -> f64 { self.0 * self.0 } }
struct B(f64);
impl Shape for B { fn area(&self) -> f64 { self.0 * self.0 } }
"""

DIFFERENT = """trait Named { fn name(&self) -> &'static str; fn size(&self) -> usize; }
struct A;
impl Named for A { fn name(&self) -> &'static str { "a" } fn size(&self) -> usize { 1 } }
struct B(usize);
impl Named for B { fn name(&self) -> &'static str { "b" } fn size(&self) -> usize { self.0 } }
"""

UNIQUE = """pub fn a(x: i32) -> i32 { x * 2 }
pub fn b(x: i32) -> i32 { x + 3 }
pub fn c() -> i32 { 7 }
"""


def selftest() -> int:
    """The three verdicts must be distinguishable on known input."""
    def verdicts(text: str) -> list[str]:
        return [verdict(items) for _, items in impl_groups(text)]

    found = []
    found.extend(verdicts(IDENTICAL))
    found.extend(verdicts(DIFFERENT))
    shapes = collections.Counter(shape(body_text) for _, body_text in functions(strip_text(UNIQUE)))
    residual = sum(1 for count in shapes.values() if count == 1)
    print("impl verdicts:", found)
    print("residual functions:", residual)
    ok = (
        len(found) == 2
        and "parameterize" in found[0]
        and "macro" in found[1]
        and residual == 3
    )
    return 0 if ok else 1


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="*", type=pathlib.Path)
    parser.add_argument("--min", type=int, default=2, help="group size that counts as a skeleton")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()
    if args.selftest:
        return selftest()
    if not args.files:
        parser.error("no files given")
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
    reported = 0
    for path in args.files:
        text = path.read_text(encoding="utf-8", errors="replace")
        for trait, items in impl_groups(text):
            reported += 1
            types = ", ".join(type_name for type_name, _ in items)
            methods = ", ".join(sorted(items[0][1]))
            print(f"\n  impl {trait} x{len(items)}: {types}")
            print(f"    methods: {methods}")
            print(f"    {verdict(items)}")
    if reported:
        print(f"\n{reported} trait group(s) implemented twice or more")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
