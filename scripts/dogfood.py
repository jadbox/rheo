#!/usr/bin/env python3
"""Dogfood: read a real file, throw each body away, write it back from the
reader prose, and run the project own tests.

This is the daily-use measure. `check` counts sentences; this counts bodies
that a test suite accepts after the body was removed and regenerated from what
the reader said about it.

Usage:
  scripts/dogfood.py <source-file> [--test "node --test"] [--only name]

Generation happens in a scratch copy with the source file alone and no tests,
so the write gate cannot confuse a dependency (another function calling this
one) with a regression in this body. The emitted body is then spliced into an
otherwise pristine copy of the project, where the real tests decide.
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


def body_span(text: str, name: str):
    # Both spellings the reader knows: `function name(…)` and `const name = (…) =>`.
    pattern = re.compile(
        r"\b(?:fn|function)\s+" + re.escape(name) + r"\b"
        r"|\b(?:const|let|var)\s+" + re.escape(name) + r"\s*="
    )
    found = pattern.search(text)
    if not found:
        return None
    # Skip the parameter list first: a default parameter may be an object
    # literal (`options = {}`), and its brace is not the body.
    params = text.find("(", found.end())
    start = found.end()
    # Only a paren directly after the name is its parameter list: `x => f(x)`
    # has none, and the first `(` there belongs to the call in the body.
    if params >= 0 and not text[found.end() : params].strip():
        depth = 0
        for at in range(params, len(text)):
            if text[at] == "(":
                depth += 1
            elif text[at] == ")":
                depth -= 1
                if depth == 0:
                    start = at + 1
                    break
    # A declaration with a parameter list has no arrow: its body is the first
    # `{` that ends its line. A return type may carry `{(` or `=>`.
    had_params = start > found.end()
    if had_params:
        at = start
        while True:
            brace = text.find("{", at)
            if brace < 0:
                return None
            line_end = text.find("\n", brace)
            if line_end < 0:
                line_end = len(text)
            if not text[brace + 1 : line_end].strip():
                break
            at = brace + 1
        depth = 0
        for at in range(brace, len(text)):
            if text[at] == "{":
                depth += 1
            elif text[at] == "}":
                depth -= 1
                if depth == 0:
                    return brace, at, True
        return None
    # An arrow's body starts after `=>`.
    arrow = text.find("=>", start)
    brace = text.find("{", start)
    if arrow >= 0 and (brace < 0 or arrow < brace):
        body = arrow + 2
        if not text[body:].lstrip().startswith("{"):
            # TODO: an expression body needs a splice that replaces an
            # expression with a block. The engine emits the right body (a hand
            # splice of the generated block passes the package suite), but the
            # harness's own splice reports false failures, so it is not
            # measured until that is fixed: a wrong measure is worse than a
            # gap.
            return None
            # An expression body has no block to blank. Return it with a
            # marker so the caller can wrap it; the tests judge semantics,
            # and `x => expr` and `x => { return expr; }` are the same body.
            # The expression ends at its terminator: a `;`, or the newline
            # in semicolon-free code, whichever comes first.
            marks = [at for at in (text.find(";", body), text.find("\n", body)) if at >= 0]
            end = min(marks) if marks else len(text)
            # A curried arrow (`x => (y) => { … }`) has a block of its own:
            # the expression span would cut it. Skip it rather than misread.
            segment = text[body:end]
            # A body that starts on the next line, or carries its own arrow,
            # is not one expression this harness can blank safely.
            if not segment.strip() or "=>" in segment:
                return None
            return body, end, False
        open_brace = text.find("{", arrow)
    else:
        open_brace = brace
    if open_brace < 0:
        return None
    depth = 0
    for at in range(open_brace, len(text)):
        if text[at] == "{":
            depth += 1
        elif text[at] == "}":
            depth -= 1
            if depth == 0:
                return open_brace, at, True
    return None


def sentences(source: pathlib.Path) -> dict:
    out = subprocess.run(
        [str(rheo), "ask", f"map {source}"], capture_output=True, text=True
    ).stdout
    found = {}
    current = None
    for line in out.splitlines():
        if "\t" in line and line.startswith(str(source)):
            head, prose = line.split("\t", 1)
            if prose.startswith("REFUSED"):
                current = None
                continue
            # A sentence may span lines: a fence keeps its newlines.
            current = head.split(":")[-1]
            found[current] = prose
            continue
        # Blank lines are part of a multi-line sentence: keep them.
        if current is not None and not line.startswith(str(source)) and " functions:" not in line:
            found[current] += "\n" + line
            continue
        current = None
    return {name: prose.rstrip(".") for name, prose in found.items()}


def project_of(source: pathlib.Path) -> pathlib.Path:
    project = source.parent
    while project != project.parent and not any(
        (project / name).exists() for name in ("package.json", "Cargo.toml")
    ):
        project = project.parent
    return project


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=pathlib.Path)
    parser.add_argument("--test", default="node --test")
    parser.add_argument("--only")
    options = parser.parse_args()
    source = options.source.resolve()
    project = project_of(source)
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
        start, end, block = span
        # The tool finds a project by its manifest and may compile the result,
        # so the scratch is the project itself: same manifest, same modules.
        # Only the build output is left behind.
        scratch = pathlib.Path(tempfile.mkdtemp(prefix="rheo-dogfood-gen-"))
        shutil.copytree(
            project,
            scratch / project.name,
            symlinks=True,
            ignore=shutil.ignore_patterns("target", "node_modules", ".git"),
        )
        blank = scratch / project.name / relative
        blank.write_text(original[: start + 1] + "\n  todo\n" + original[end:])
        wrote = subprocess.run(
            [str(rheo), "ask", f'write {blank}:{name} from "{prose[name]}"'],
            capture_output=True,
            text=True,
        )
        if wrote.returncode != 0:
            reason = (wrote.stdout + wrote.stderr).strip().splitlines()[-1]
            lost.append(name)
            print(f"LOST  {name}: {reason[:110]}")
            shutil.rmtree(scratch, ignore_errors=True)
            continue
        written = blank.read_text()
        emitted = body_span(written, name)
        shutil.rmtree(scratch, ignore_errors=True)
        if emitted is None:
            lost.append(name)
            print(f"LOST  {name}: no body after the write")
            continue
        generated = written[emitted[0] + 1 : emitted[1]]
        work = pathlib.Path(tempfile.mkdtemp(prefix="rheo-dogfood-test-"))
        shutil.copytree(
            project,
            work / project.name,
            symlinks=True,
            ignore=shutil.ignore_patterns("target", "node_modules", ".git"),
        )
        target = work / project.name / relative
        target.write_text(original[: start + 1] + generated + original[end:] if block else original[:start] + "{" + generated + "}" + original[end:])
        # The test phase needs the project's dependencies; link, do not copy.
        modules = project / "node_modules"
        if modules.exists():
            (work / project.name / "node_modules").symlink_to(modules)
        tests = subprocess.run(
            options.test,
            shell=True,
            cwd=work / project.name,
            capture_output=True,
            text=True,
        )
        if tests.returncode == 0:
            won += 1
            print(f"ok    {name}")
        else:
            lost.append(name)
            print(f"LOST  {name}: the tests fail on the regenerated body")
        shutil.rmtree(work, ignore_errors=True)
    print(f"\n{won} of {won + len(lost)} bodies regenerated and passed the tests")
    return 0 if not lost else 1


if __name__ == "__main__":
    sys.exit(main())
