#!/usr/bin/env python3
"""Apply one obligation stated in a document to the code it governs.

The first bridge, deliberately narrow: `AGENTS.md` says that every workspace
package must be listed in `default-members`. The policy is *declared*, the code
fact is *extracted*, and the result cites the sentence and the manifest line.

This is a laboratory instrument, not the reasoner. It exists to measure one
join: a prose obligation, a code fact, and a proof that names both. A policy
that cannot be mapped is refused, not approximated.
"""

from __future__ import annotations

import argparse
import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]


def sentence(document: str, needle: str, requires: str) -> tuple[str, int] | None:
    """The line that states the obligation: both terms must occur."""
    for index, line in enumerate(document.splitlines()):
        if needle in line and requires in line:
            return line.strip().lstrip("> ").strip(), index + 1
    return None


def line_of(document: str, text: str) -> int | None:
    for index, line in enumerate(document.splitlines()):
        if text in line:
            return index + 1
    return None


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--policy", type=pathlib.Path, default=ROOT / "AGENTS.md")
    parser.add_argument("--manifest", type=pathlib.Path, default=ROOT / "Cargo.toml")
    args = parser.parse_args()

    policy = args.policy.read_text()
    manifest = args.manifest.read_text()
    found = sentence(policy, "default-members", "add")
    if found is None:
        print("refused: no obligation about `default-members` in the policy")
        return 2
    text, at = found

    workspace = tomllib.loads(manifest)["workspace"]
    members = workspace["members"]
    defaults = set(workspace["default-members"])
    violations = [member for member in members if member not in defaults]

    print(f"policy: {args.policy.name}:{at}  {text}")
    if not violations:
        print(f"ok: all {len(members)} members are default members")
        return 0
    for member in violations:
        line = line_of(manifest, member)
        print(f"violation: {member} is a member but not a default member ({args.manifest.name}:{line})")
    print(f"{len(violations)} of {len(members)} members missing from default-members")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
