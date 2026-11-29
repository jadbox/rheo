#!/usr/bin/env python3
"""Exactness on authored TypeScript/JavaScript sources.

The older scan globbed `node_modules/**/*.mjs`, which is mostly `dist/` output:
minified, tab-indented bundles. Their form misses measure a bundler, not the
reader. This scans sources a person wrote — the workspace fixtures and the
authored `src/` of a published package — and prints exact / not exact / refused
per file plus a total.

Usage:
  scripts/scan-ts.py [glob ...]
"""
import re
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
rheo = root / "target" / "debug" / "rheo"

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

total = {"functions": 0, "exact": 0, "not_exact": 0, "refused": 0}
for file in files:
    out = subprocess.run(
        [str(rheo), "ask", f"check {file}"], capture_output=True, text=True
    ).stdout.splitlines()
    if not out or "functions" not in out[0]:
        continue
    found = re.search(
        r"(\d+) functions, (\d+) exact, (\d+) not exact, (\d+) refused", out[0]
    )
    if not found:
        continue
    n, exact, not_exact, refused = map(int, found.groups())
    for key, value in (
        ("functions", n),
        ("exact", exact),
        ("not_exact", not_exact),
        ("refused", refused),
    ):
        total[key] += value
    print(
        f"{file.relative_to(root)}  {n} functions, {exact} exact, "
        f"{not_exact} not exact, {refused} refused"
    )

print(
    f"\n{total['functions']} functions · {total['exact']} exact · "
    f"{total['not_exact']} not exact · {total['refused']} refused"
)
