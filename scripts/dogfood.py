#!/usr/bin/env python3
"""Dogfood: read a real file, blank each body, write it back from its prose,
and run the project's own tests after every write.

This is the daily-use measure. `check` counts sentences; this counts bodies
that a test suite accepts after the body was thrown away and regenerated from
what the reader said about it.

Usage:
  scripts/dogfood.py <source-file> [--test "node --test"] [--only name]

The file is copied into a scratch directory with the whole project, so the
original is never touched. A write that the tool reverts counts as a loss, and
its reason is printed.
"""
import argparse
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
rheo = root / "target" / "debug" / "rheo"


def body_span(text: str, name: str) -> tuple[int, int] | None:
    """The braces of `name`'s body, as byte offsets."""
    pattern = re.compile(r"\b(?:fn|function)\s+" + re.escape(name) + r"\b")
    found = pattern.search(text)
    if not found:
        return None
    open_brace = text.find("{", found.end())
    if open_brace < 0:
        return None
    depth = 0
    for at in range(open_brace, len(text)):
        if text[at] == "{":
            depth += 1
        elif text[at] == "}":
            depth -= 1
            if depth == 0:
                return open_brace, at
    return None


def sentences(source: pathlib.Path) -> dict[str, str]:
    out = subprocess.run(
        [str(rheo), "ask", f"map {source}"], capture_output=True, text=True
    ).stdout
    found = {}
    for line in out.splitlines():
        if "\t" not in line:
            continue
        head, prose = line.split("\t", 1)
        found[head.split(":")[-1]] = prose.rstrip(".")
    return found


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=pathlib.Path)
    parser.add_argument("--test", default="node --test")
    parser.add_argument("--only")
    options = parser.parse_args()
    source = options.source.resolve()
    project = source.parent
    while project != project.parent and not any(
        (project / name).exists() for name in ("package.json", "Cargo.toml")
    ):
        project = project.parent
    relative = source.relative_to(project)
    original = source.read_text()
    prose = sentences(source)
    names = [options.only] if options.only else list(prose)
    won, lost = 0, []
    for name in names:
        if name not in prose:
            continue
        span = body_span(original, name)
        if span is None:
            continue
        work = pathlib.Path(tempfile.mkdtemp(prefix="rheo-dogfood-"))
        shutil.copytree(project, work / project.name, symlinks=True)
        target = work / project.name / relative
        start, end = span
        target.write_text(original[: start + 1] + "\n  todo\n" + original[end:])
        wrote = subprocess.run(
            [
                str(rheo),
                "ask",
                f'write {target}:{name} from "{prose[name]}"',
            ],
            capture_output=True,
            text=True,
        )
        tests = subprocess.run(
            options.test,
            shell=True,
            cwd=work / project.name,
            capture_output=True,
            text=True,
        )
        if wrote.returncode == 0 and tests.returncode == 0:
            won += 1
            print(f"ok    {name}")
        else:
            reason = (wrote.stdout + wrote.stderr).strip().splitlines()[-1]
            lost.append(name)
            print(f"LOST  {name}: {reason[:110]}")
        shutil.rmtree(work, ignore_errors=True)
    print(f"\n{won} of {won + len(lost)} bodies regenerated and passed the tests")
    return 0 if not lost else 1


if __name__ == "__main__":
    sys.exit(main())
