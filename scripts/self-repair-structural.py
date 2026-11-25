#!/usr/bin/env python3
"""One structural self-repair: remove `pub` from a library function.

The error appears in another crate. Rust-analyzer's definition-side hint is the
candidate; the reproduction is `cargo check -p rheo-cli`.
"""

from __future__ import annotations

import json
import os
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/debug/rheo-llm"
MUTATION = "crates/plugin-calc/src/calculation.rs"
BEFORE = "pub fn parse(question: &str)"
AFTER = "fn parse(question: &str)"


def run(args: list[str], cwd: pathlib.Path, env: dict[str, str] | None = None):
    return subprocess.run(
        args, cwd=cwd, env=env, capture_output=True, text=True, check=False
    )


def main() -> int:
    if not BINARY.is_file():
        print(f"missing {BINARY}; build the workspace first", file=sys.stderr)
        return 2
    worktree = ROOT.parent / f"rheo-self-structural-{int(time.time())}"
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = "/tmp/opencode/rheo-self-target"
    try:
        added = run(["git", "worktree", "add", "--detach", str(worktree), "HEAD"], ROOT)
        if added.returncode != 0:
            print(added.stderr, file=sys.stderr)
            return 1
        source = worktree / MUTATION
        text = source.read_text()
        if BEFORE not in text:
            print(f"missing anchor in {MUTATION}", file=sys.stderr)
            return 1
        source.write_text(text.replace(BEFORE, AFTER, 1))
        check = run(["cargo", "check", "-p", "rheo-cli"], worktree, env)
        if check.returncode == 0:
            print("mutation did not break the build", file=sys.stderr)
            return 1
        started = time.time()
        fixed = run(
            [
                str(BINARY),
                "ask",
                "--root",
                str(worktree),
                "--repro",
                "cargo check -p rheo-cli",
                "--lsp",
                "auto",
                "--allow-unsandboxed",
                "--session",
                f"self-structural-{int(started)}",
                "Fix the failing code",
            ],
            worktree,
            env,
        )
        elapsed = round(time.time() - started, 2)
        fixed_source = source.read_text()
        restored = "pub fn parse(question: &str)" in fixed_source
        gate = restored and run(
            ["cargo", "test", "-p", "plugin-calc"], worktree, env
        ).returncode == 0
        diff = run(["git", "diff", "--", MUTATION], worktree).stdout.strip()
        row = {
            "case": "plugin-calc-private-parse",
            "fixed": restored and gate,
            "gate": gate,
            "exit": fixed.returncode,
            "seconds": elapsed,
            "diagnostic": "E0603",
            "language": "rust",
            "file": MUTATION,
            "oracle": "cargo check -p rheo-cli",
            "context": "missing pub on a cross-crate function",
            "action": next(
                (line.strip() for line in fixed.stdout.splitlines() if line.startswith("action:")),
                "",
            ),
            "unknown": next(
                (line.strip() for line in fixed.stdout.splitlines() if line.startswith("unknown:")),
                "",
            ),
            "diff": diff,
        }
        out = ROOT / "experiments/self-improve/self-repair-structural.jsonl"
        out.parent.mkdir(parents=True, exist_ok=True)
        with out.open("w", encoding="utf-8") as handle:
            handle.write(json.dumps(row, sort_keys=True) + "\n")
        print(json.dumps(row, indent=2))
        return 0
    finally:
        run(["git", "worktree", "remove", "--force", str(worktree)], ROOT)


if __name__ == "__main__":
    sys.exit(main())
