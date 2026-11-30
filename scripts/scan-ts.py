#!/usr/bin/env python3
"""Exactness and token equality on authored TypeScript/JavaScript sources.

`exact` is a byte round trip: a sentence does not carry comments or blank
lines, so any body with a comment is capped below exact. That makes exact a
floor, not a measure of understanding. This prints both:

  exact   the written body is byte-identical to the source
  tokens  the written body has the same token stream once comments and blank
          lines are ignored — the program survived, the commentary did not

Token equality is measured over the whole file after one function is written:
the tool splices only that function, so an unchanged token stream means that
function was reproduced. No body locator is involved.

Usage:
  scripts/scan-ts.py [glob ...]
"""
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
rheo = root / "target" / "debug" / "rheo"


def strip_comments(text: str) -> str:
    out = []
    at = 0
    quote = None
    while at < len(text):
        ch = text[at]
        if quote:
            out.append(ch)
            if ch == "\\" and at + 1 < len(text):
                out.append(text[at + 1])
                at += 2
                continue
            if ch == quote:
                quote = None
            at += 1
            continue
        if ch in "\"'`":
            quote = ch
            out.append(ch)
            at += 1
            continue
        if text.startswith("//", at):
            end = text.find("\n", at)
            at = len(text) if end < 0 else end
            continue
        if text.startswith("/*", at):
            end = text.find("*/", at + 2)
            at = len(text) if end < 0 else end + 2
            continue
        out.append(ch)
        at += 1
    return "".join(out)


def tokens(text: str) -> list:
    # Program words, not punctuation: a brace, a semicolon or a line break is
    # form, not comprehension. Strings and numbers count as words. A quote
    # inside a string is data, so the literal pattern carries escapes; without
    # that, one `"` in a regex or message splits a string and invents a token
    # difference the program does not have.
    pattern = r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|`(?:\\.|[^`\\])*`|[\w$]+'
    return re.findall(pattern, strip_comments(text))


def sentences(source: Path) -> dict:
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
            current = head.split(":")[-1]
            found[current] = prose
            continue
        if current is not None and not line.startswith(str(source)) and " functions:" not in line:
            found[current] += "\n" + line
            continue
        current = None
    return {name: prose.rstrip(".") for name, prose in found.items()}


default = [
    "tmpagent/tinyglobby/src/*.ts",
    "tmpagent/report/src/*.ts",
    "tmpagent/paths/src/*.ts",
    "tmpagent/csv/src/*.ts",
    "tmpagent/nanoid/index.js",
    "tmpagent/nanoid/index.browser.js",
    "tmpagent/nanoid/non-secure/index.js",
]

patterns = sys.argv[1:] or default
files = []
for pattern in patterns:
    files.extend(sorted(root.glob(pattern)))

total = {"functions": 0, "exact": 0, "tokens": 0, "not_exact": 0, "refused": 0}
for file in files:
    out = subprocess.run(
        [str(rheo), "ask", f"check {file}"], capture_output=True, text=True
    ).stdout.splitlines()
    if not out or "functions" not in out[0]:
        continue
    found = re.search(
        r"(\d+) functions, (\d+) exact(?: \(\d+ byte-exact\))?, (\d+) not exact, (\d+) refused", out[0]
    )
    if not found:
        continue
    n, exact, not_exact, refused = map(int, found.groups())
    prose = sentences(file)
    original = file.read_text()
    same_tokens = 0
    for name, sentence in prose.items():
        scratch = Path(tempfile.mkdtemp(prefix="rheo-scan-"))
        (scratch / "package.json").write_text('{"type": "module"}\n')
        copy = scratch / ("a" + file.suffix)
        copy.write_text(original)
        wrote = subprocess.run(
            [str(rheo), "ask", f'write {copy}:{name} from "{sentence}"'],
            capture_output=True,
            text=True,
        )
        if wrote.returncode == 0 and tokens(original) == tokens(copy.read_text()):
            same_tokens += 1
        shutil.rmtree(scratch, ignore_errors=True)
    for key, value in (
        ("functions", n),
        ("exact", exact),
        ("tokens", same_tokens),
        ("not_exact", not_exact),
        ("refused", refused),
    ):
        total[key] += value
    print(
        f"{file.relative_to(root)}  {n} functions · {exact} exact · "
        f"{same_tokens} token-equal · {not_exact} not exact · {refused} refused"
    )

print(
    f"\n{total['functions']} functions · {total['exact']} exact · "
    f"{total['tokens']} token-equal · {total['not_exact']} not exact · "
    f"{total['refused']} refused"
)
