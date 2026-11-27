#!/usr/bin/env python3
"""Apply one obligation stated in a document to the code it governs.

`AGENTS.md` says the root is a virtual workspace and `members = ["crates/*"]`
covers every crate. The policy is *declared*, the code fact is *extracted*, and
the result cites the sentence and the manifest.

This is a laboratory instrument, not the reasoner. A policy that cannot be
mapped is refused, not approximated.
"""

from __future__ import annotations

import argparse
import fnmatch
import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]


def sentence(document: str, needle: str, requires: str) -> tuple[str, int] | None:
    """The line that states the obligation: both terms must occur."""
    for index, line in enumerate(document.splitlines()):
        if needle in line and requires in line:
            return line.strip().lstrip("> ").strip(), index + 1
    return None


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--policy", type=pathlib.Path, default=ROOT / "AGENTS.md")
    parser.add_argument("--manifest", type=pathlib.Path, default=ROOT / "Cargo.toml")
    args = parser.parse_args()

    found = sentence(args.policy.read_text(), "virtual workspace", "crates/*")
    if found is None:
        print("refused: no obligation about a `virtual workspace` with `crates/*`")
        return 2
    text, at = found

    workspace = tomllib.loads(args.manifest.read_text())["workspace"]
    members = workspace.get("members", [])
    crates = sorted(
        str(path.parent.relative_to(ROOT))
        for path in (ROOT / "crates").glob("*/Cargo.toml")
    )

    print(f"policy: {args.policy.name}:{at}  {text}")
    violations = []
    if "default-members" in workspace:
        violations.append("`default-members` is set; a virtual workspace defaults to all members")
    violations += [
        f"{crate} is a crate but no `members` pattern covers it"
        for crate in crates
        if not any(fnmatch.fnmatch(crate, member) for member in members)
    ]
    if not violations:
        print(f"ok: all {len(crates)} crates are covered by members")
        return 0
    for violation in violations:
        print(f"violation: {violation} ({args.manifest.name})")
    print(f"{len(violations)} violation(s)")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
