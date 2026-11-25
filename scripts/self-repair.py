#!/usr/bin/env python3
"""Guarded self-repair measurements on Rheo's own code.

Each case appends one small compiler error to a detached sibling worktree.
Rheo fixes it with the workspace gate as the oracle. Main is never touched.
"""

from __future__ import annotations

import json
import pathlib
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/debug/rheo-llm"
MUTATION = "crates/plugin-calc/src/calculation.rs"
PROBES = [
    ("HashMap", "HashMap<u8, u8> = HashMap::new()"),
    ("BTreeMap", "BTreeMap<u8, u8> = BTreeMap::new()"),
    ("VecDeque", "VecDeque<u8> = VecDeque::new()"),
]


def run(args: list[str], cwd: pathlib.Path, env: dict[str, str] | None = None):
    return subprocess.run(
        args, cwd=cwd, env=env, capture_output=True, text=True, check=False
    )


def main() -> int:
    if not BINARY.is_file():
        print(f"missing {BINARY}; build the workspace first", file=sys.stderr)
        return 2
    worktree = ROOT.parent / f"rheo-self-{ROOT.name}-{int(time.time())}"
    target = pathlib.Path("/tmp/opencode/rheo-self-target")
    env = {"PATH": str(pathlib.Path.home() / ".cargo/bin") + ":/usr/bin:/bin"}
    env["CARGO_TARGET_DIR"] = str(target)
    rows = []
    try:
        added = run(["git", "worktree", "add", "--detach", str(worktree), "HEAD"], ROOT)
        if added.returncode != 0:
            print(added.stderr, file=sys.stderr)
            return 1
        source = worktree / MUTATION
        original = source.read_text()
        for name, expression in PROBES:
            probe = f"\nfn __self_repair_{name.lower()}() {{\n    let _: {expression};\n}}\n"
            source.write_text(original + probe)
            check = run(["cargo", "check", "-p", "plugin-calc"], worktree, env)
            check_text = check.stdout + check.stderr
            if check.returncode == 0:
                print(f"mutation {name} did not break the build", file=sys.stderr)
                return 1
            started = time.time()
            fixed = run(
                [
                    str(BINARY),
                    "ask",
                    "--root",
                    str(worktree),
                    "--repro",
                    "cargo check -p plugin-calc",
                    "--lsp",
                    "none",
                    "--allow-unsandboxed",
                    "--session",
                    f"self-repair-{name.lower()}-{int(started)}",
                    "Fix the failing code",
                ],
                worktree,
                env,
            )
            elapsed = round(time.time() - started, 2)
            fixed_source = source.read_text()
            restored = f"use std::collections::{name};" in fixed_source
            diff = run(["git", "diff", "--", MUTATION], worktree).stdout.strip()
            diagnostic = next(
                iter(re.findall(r"error\[(E\d+)\]", check_text)), ""
            )
            row = {
                "case": f"plugin-calc-missing-{name.lower()}-import",
                "fixed": restored,
                "exit": fixed.returncode,
                "seconds": elapsed,
                "diagnostic": diagnostic,
                "language": "rust",
                "file": MUTATION,
                "oracle": "cargo check -p plugin-calc",
                "context": f"missing {name} type import",
                "action": next(
                    (
                        line.strip()
                        for line in fixed.stdout.splitlines()
                        if line.startswith("action:")
                    ),
                    "",
                ),
                "diff": diff,
            }
            rows.append(row)
            print(json.dumps(row, indent=2))
            run(["git", "checkout", "--", MUTATION], worktree)
        out = ROOT / "experiments/self-improve/self-repair.jsonl"
        out.parent.mkdir(parents=True, exist_ok=True)
        with out.open("w", encoding="utf-8") as handle:
            for row in rows:
                handle.write(json.dumps(row, sort_keys=True) + "\n")
        return 0 if all(row["fixed"] for row in rows) else 1
    finally:
        run(["git", "worktree", "remove", "--force", str(worktree)], ROOT)


if __name__ == "__main__":
    sys.exit(main())
