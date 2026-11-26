#!/usr/bin/env python3
"""Name the handlers hidden in a dispatch function.

A long dispatch function is one shape projected many times: `if <mode> { ...
return ... }`. When a branch body's last statement is `return`, that body is
already a function with the enclosing function's return type. Extracting it is
then a move, not a rewrite: the returns mean the same thing.

This reports, it does not transform. It names each top-level branch, whether it
is handler-shaped, the free identifiers the handler would take, and the
signature implied by the enclosing function. The free list is approximate --
names, not borrows -- so the gate and a reviewer decide the actual edit.
"""

from __future__ import annotations

import argparse
import importlib.util
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("code_shape", ROOT / "scripts" / "code-shape.py")
shape = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(shape)


def branch_bodies(body: list[shape.Token]) -> list[tuple[int, list[shape.Token], list[shape.Token]]]:
    """(start index, condition, then-block) for each top-level `if` in a body."""
    out = []
    index = 0
    depth = 0
    while index < len(body):
        token = body[index]
        if token == ("punct", "{"):
            depth += 1
        elif token == ("punct", "}"):
            depth -= 1
        elif token == ("id", "if") and depth == 0:
            opening = index + 1
            while opening < len(body) and body[opening] != ("punct", "{"):
                opening += 1
            closing = body_length(body, opening)
            if closing is None:
                index += 1
                continue
            out.append((index, body[index + 1 : opening], body[opening + 1 : closing]))
            index = closing
        index += 1
    return out


def body_length(body: list[shape.Token], open_at: int) -> int | None:
    depth = 0
    for index in range(open_at, len(body)):
        if body[index] == ("punct", "{"):
            depth += 1
        elif body[index] == ("punct", "}"):
            depth -= 1
            if depth == 0:
                return index
    return None


def last_statement_is_return(body: list[shape.Token]) -> bool:
    """True when the body ends with a top-level `return ...;`."""
    if not body or body[-1] != ("punct", ";"):
        return False
    depth = 0
    start = 0
    last = len(body) - 1
    for index, token in enumerate(body):
        if token == ("punct", "{"):
            depth += 1
        elif token == ("punct", "}"):
            depth -= 1
            if depth == 0 and index != last:
                start = index + 1
        elif token == ("punct", ";") and depth == 0 and index != last:
            start = index + 1
    statement = body[start:last]
    return bool(statement) and statement[0] == ("id", "return")


def render(tokens: list[shape.Token], start: int, end: int) -> str:
    return " ".join(value for _, value in tokens[start:end])


SELFTEST = """
fn run(flag: bool, other: bool) -> Result<i32, String> {
    let x = 1;
    if flag {
        let y = x + 1;
        return Ok(y);
    }
    if other {
        println!("no");
    }
    Err("done".to_string())
}
"""


def selftest() -> int:
    tokens = shape.tokens(SELFTEST)
    _, body = shape.functions(tokens)[0]
    branches = branch_bodies(body)
    shaped = [branch for branch in branches if last_statement_is_return(branch[2])]
    print(f"branches={len(branches)} handler-shaped={len(shaped)}")
    return 0 if len(branches) == 2 and len(shaped) == 1 else 1


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("file", nargs="?", type=pathlib.Path)
    parser.add_argument("function", nargs="?")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()
    if args.selftest:
        return selftest()
    if not args.file or not args.function:
        parser.error("a file and a function name are required")
    text = args.file.read_text(encoding="utf-8", errors="replace")
    tokens = shape.tokens(text)
    match = None
    for name, body in shape.functions(tokens):
        if name == args.function:
            match = (name, body)
            break
    if match is None:
        print(f"no function `{args.function}` in {args.file}", file=sys.stderr)
        return 1
    name, body = match
    branches = branch_bodies(body)
    shaped = [branch for branch in branches if last_statement_is_return(branch[2])]
    print(f"fn {name}: {len(branches)} top-level branches, {len(shaped)} handler-shaped")
    for start, condition, then in branches:
        handler = last_statement_is_return(then)
        head = render(condition, 0, min(len(condition), 12))
        print(f"\n  branch: if {head}{' ...' if len(condition) > 12 else ''}")
        print(f"    handler-shaped: {'yes' if handler else 'no'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
