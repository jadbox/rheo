#!/usr/bin/env python3
"""Report a Rust file as shared skeletons plus residual.

A function body is read as a token stream. Normalized (identifiers to `_id`,
numbers to `_num`, string and char literals to `_str`), it is a *shape*. Two
functions with one shape are instances of one skeleton; a shape that occurs once
is residual, which cannot fold without widening the contract.

The report also groups trait impls and says *what* differs, because that decides
the transform:

- identical bodies        -> parameterize or a blanket impl
- differ only in names    -> the types differ, so a blanket impl or a parameter
- differ only in literals -> the literal is the contract; keep it explicit, or
                             table it, but do not "merge" it away
- differ in structure     -> the scaffolding repeats, the bodies do not; a macro
                             can remove the repeat, nothing else

This is an analysis, not a transform. It reads tokens, not meaning, so it is a
laboratory tool, not the reasoner.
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

Token = tuple[str, str]  # (kind, text): id, num, str, punct


def tokens(text: str) -> list[Token]:
    """A Rust-ish token stream: comments dropped, literals kept whole."""
    out: list[Token] = []
    index = 0
    size = len(text)
    while index < size:
        char = text[index]
        if char.isspace():
            index += 1
        elif text.startswith("//", index):
            end = text.find("\n", index)
            index = size if end < 0 else end
        elif text.startswith("/*", index):
            depth = 1
            end = index + 2
            while end < size and depth:
                if text.startswith("/*", end):
                    depth += 1
                    end += 2
                elif text.startswith("*/", end):
                    depth -= 1
                    end += 2
                else:
                    end += 1
            index = end
        elif char == '"':
            end = index + 1
            while end < size:
                if text[end] == "\\":
                    end += 2
                elif text[end] == '"':
                    end += 1
                    break
                else:
                    end += 1
            out.append(("str", text[index:end]))
            index = end
        elif char == "r" and index + 1 < size and text[index + 1] in '#"':
            end = index + 1
            hashes = 0
            while end < size and text[end] == "#":
                hashes += 1
                end += 1
            if end < size and text[end] == '"':
                close = '"' + "#" * hashes
                found = text.find(close, end + 1)
                end = size if found < 0 else found + len(close)
                out.append(("str", text[index:end]))
                index = end
            else:
                out.append(("id", "r"))
                index += 1
        elif char == "'":
            # A char literal closes within four characters; otherwise a lifetime.
            if index + 2 < size and text[index + 1] != "\\" and text[index + 2] == "'":
                out.append(("str", text[index : index + 3]))
                index += 3
            elif index + 3 < size and text[index + 1] == "\\" and text[index + 3] == "'":
                out.append(("str", text[index : index + 4]))
                index += 4
            else:
                end = index + 1
                while end < size and (text[end].isalnum() or text[end] == "_"):
                    end += 1
                out.append(("id", text[index:end]))
                index = end
        elif char.isalpha() or char == "_":
            end = index + 1
            while end < size and (text[end].isalnum() or text[end] == "_"):
                end += 1
            out.append(("id", text[index:end]))
            index = end
        elif char.isdigit():
            end = index + 1
            while end < size and (text[end].isalnum() or text[end] in "._"):
                end += 1
            out.append(("num", text[index:end]))
            index = end
        else:
            out.append(("punct", char))
            index += 1
    return out


def body(toks: list[Token], open_at: int) -> int | None:
    depth = 0
    for index in range(open_at, len(toks)):
        if toks[index] == ("punct", "{"):
            depth += 1
        elif toks[index] == ("punct", "}"):
            depth -= 1
            if depth == 0:
                return index
    return None


def functions(toks: list[Token]) -> list[tuple[str, list[Token]]]:
    found = []
    index = 0
    while index + 1 < len(toks):
        if toks[index] == ("id", "fn") and toks[index + 1][0] == "id":
            opening = index + 2
            while opening < len(toks) and toks[opening] not in (
                ("punct", "{"),
                ("punct", ";"),
            ):
                opening += 1
            if opening >= len(toks):
                break
            if toks[opening] == ("punct", ";"):
                # A trait declaration has no body; do not borrow the next block.
                index = opening + 1
                continue
            closing = body(toks, opening)
            if closing is None:
                break
            found.append((toks[index + 1][1], toks[opening + 1 : closing]))
            index = closing + 1
        else:
            index += 1
    return found


def shape(toks: list[Token]) -> str:
    return " ".join(
        "_id"
        if kind == "id" and value not in KEYWORDS
        else "_num"
        if kind == "num"
        else "_str"
        if kind == "str"
        else value
        for kind, value in toks
    )


def identifiers(toks: list[Token]) -> list[str]:
    return [value for kind, value in toks if kind == "id" and value not in KEYWORDS]


def literals(toks: list[Token]) -> list[str]:
    return [value for kind, value in toks if kind in ("num", "str")]


def impls(toks: list[Token]) -> list[tuple[str | None, str, list[Token]]]:
    """`(trait, type, body)` for every impl block. Inherent impls have no trait."""
    out = []
    index = 0
    while index < len(toks):
        if toks[index] != ("id", "impl"):
            index += 1
            continue
        opening = index + 1
        while opening < len(toks) and toks[opening] != ("punct", "{"):
            opening += 1
        closing = body(toks, opening) if opening < len(toks) else None
        if closing is None:
            break
        header = [value for _, value in toks[index + 1 : opening]]
        trait, type_name = None, " ".join(header)
        if "for" in header:
            at = header.index("for")
            trait = " ".join(header[:at]).strip() or None
            type_name = " ".join(header[at + 1 :]).split(" where ")[0].strip()
        out.append((trait, type_name, toks[opening + 1 : closing]))
        index = closing + 1
    return out


def impl_groups(toks: list[Token]) -> list[tuple[str, list[tuple[str, dict[str, list[Token]]]]]]:
    grouped: dict[str, list[tuple[str, dict[str, list[Token]]]]] = collections.defaultdict(list)
    for trait, type_name, block in impls(toks):
        if trait is None:
            continue
        grouped[trait].append((type_name, dict(functions(block))))
    return sorted(
        ((trait, items) for trait, items in grouped.items() if len(items) >= 2),
        key=lambda item: -len(item[1]),
    )


def verdict(items: list[tuple[str, dict[str, list[Token]]]]) -> str:
    sets = [frozenset(methods) for _, methods in items]
    shared = sets[0].intersection(*sets[1:]) if sets else frozenset()
    if any(item != sets[0] for item in sets):
        names = ", ".join(sorted(shared)) or "none"
        return f"partial overlap: {names}"
    structure = names = literals_changed = False
    base = items[0][1]
    for _, methods in items[1:]:
        for name in shared:
            here, there = base[name], methods[name]
            if shape(here) != shape(there):
                structure = True
                continue
            if identifiers(here) != identifiers(there):
                names = True
            if literals(here) != literals(there):
                literals_changed = True
    if structure:
        return "shared scaffolding, bodies differ: a macro can remove the repetition"
    if names and literals_changed:
        return "differs in names and literals: parameterize only if the types unify"
    if names:
        return "differs only in names: a blanket impl or a parameter"
    if literals_changed:
        return "differs only in literals: the literal is the contract; keep it explicit or table it"
    return "identical bodies: parameterize or a blanket impl"


def selftest() -> int:
    cases = {
        "identical": "trait T { fn area(&self) -> f64; }\nstruct A(f64);\nimpl T for A { fn area(&self) -> f64 { self.0 * self.0 } }\nstruct B(f64);\nimpl T for B { fn area(&self) -> f64 { self.0 * self.0 } }\n",
        "literal": 'trait N { fn name(&self) -> &\'static str; }\nstruct A;\nimpl N for A { fn name(&self) -> &\'static str { "a" } }\nstruct B;\nimpl N for B { fn name(&self) -> &\'static str { "b" } }\n',
        "structure": "trait S { fn size(&self) -> usize; }\nstruct A;\nimpl S for A { fn size(&self) -> usize { 1 } }\nstruct B(usize);\nimpl S for B { fn size(&self) -> usize { self.0 } }\n",
    }
    found = {}
    for name, text in cases.items():
        groups = impl_groups(tokens(text))
        found[name] = verdict(groups[0][1]) if groups else "none"
    residual = sum(
        1
        for count in collections.Counter(
            shape(body_tokens) for _, body_tokens in functions(tokens("fn a(x: i32) -> i32 { x * 2 }\nfn b(x: i32) -> i32 { x + 3 }\nfn c() -> i32 { 7 }\n"))
        ).values()
        if count == 1
    )
    print("verdicts:", found)
    print("residual functions:", residual)
    ok = (
        "identical bodies" in found["identical"]
        and "differs only in literals" in found["literal"]
        and "macro can remove" in found["structure"]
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
    groups: dict[str, list[tuple[str, pathlib.Path]]] = collections.defaultdict(list)
    residual: list[tuple[str, pathlib.Path]] = []
    for path in args.files:
        text = path.read_text(encoding="utf-8", errors="replace")
        for name, body_tokens in functions(tokens(text)):
            total += 1
            groups[shape(body_tokens)].append((name, path))
    skeletons = {key: items for key, items in groups.items() if len(items) >= args.min}
    for key, items in groups.items():
        if len(items) < args.min:
            residual.extend(items)
    print(f"{total} functions: {len(skeletons)} skeletons, {len(residual)} residual")
    for key, items in sorted(skeletons.items(), key=lambda kv: -len(kv[1])):
        names = ", ".join(f"{path.name}:{name}" for name, path in items)
        print(f"\n  skeleton x{len(items)}: {names}")
        print(f"    shape: {key[:120]}")
    if residual:
        print("\n  residual:", ", ".join(f"{path.name}:{name}" for name, path in residual[:20]))
    reported = 0
    for path in args.files:
        text = path.read_text(encoding="utf-8", errors="replace")
        for trait, items in impl_groups(tokens(text)):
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
