#!/usr/bin/env python3
"""Structural self-repairs of two kinds, each in a detached worktree.

Case 1: a missing `pub` reported in another file (E0603).
Case 2: an owned `String` where `&str` is expected (E0308).

Each case mutates, proves the reproduction red, lets Rheo repair, then proves
the reproduction green and runs the package gate. A patch that compiles but is
not the exact revert is recorded as `restored: false`, so minimality is visible.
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
OUT = ROOT / "experiments/self-improve/self-repair-structural.jsonl"
ORACLE = "cargo check -p rheo-cli"

CASES = [
    {
        "case": "plugin-calc-private-parse",
        "diagnostic": "E0603",
        "context": "missing pub on a cross-crate function",
        "file": "crates/plugin-calc/src/calculation.rs",
        "before": "pub fn parse(question: &str)",
        "after": "fn parse(question: &str)",
    },
    {
        "case": "plugin-calc-borrowed-question",
        "diagnostic": "E0308",
        "context": "owned String where &str is expected",
        "file": "crates/plugin-calc/src/calculation.rs",
        "before": "parse_conversion(question)?",
        "after": "parse_conversion(question.to_string())?",
    },
    {
        "case": "rheo-read-extra-argument",
        "diagnostic": "E0061",
        "context": "extra argument in a call",
        "file": "crates/rheo-read/src/query/mod.rs",
        "before": "passages(document, &term)",
        "after": "passages(document, &term, 1)",
        "gate": "cargo test -p rheo-read",
    },
    {
        "case": "rheo-serve-extra-argument",
        "diagnostic": "E0061",
        "context": "extra argument in a call in rheo-serve",
        "file": "crates/rheo-serve/src/lib.rs",
        "before": "Some(_) => pid_on_port(&options.bind),",
        "after": "Some(_) => pid_on_port(&options.bind, 1),",
        "gate": "cargo test -p rheo-serve",
    },
]


def read_trace(path: pathlib.Path) -> list[dict]:
    if not path.is_file():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def run(args: list[str], cwd: pathlib.Path, env: dict[str, str] | None = None):
    return subprocess.run(
        args, cwd=cwd, env=env, capture_output=True, text=True, check=False
    )


def repair(case: dict, env: dict[str, str]) -> dict:
    worktree = ROOT.parent / f"rheo-self-{case['case']}-{int(time.time())}"
    row = dict(case)
    try:
        added = run(["git", "worktree", "add", "--detach", str(worktree), "HEAD"], ROOT)
        if added.returncode != 0:
            raise SystemExit(added.stderr)
        # Local corpora and lexicons are git-ignored; link them so the gate runs
        # as it does in the checkout instead of skipping or failing on a
        # smaller held-out sample.
        # `corpora/` and `training/` also hold tracked files, so link the
        # missing entries instead of replacing the directory.
        for relative in ("corpora", "training/lexicons", "training/books"):
            source = ROOT / relative
            target = worktree / relative
            if not source.is_dir():
                continue
            target.mkdir(parents=True, exist_ok=True)
            for entry in source.iterdir():
                link = target / entry.name
                if not link.exists():
                    link.symlink_to(entry)
        source = worktree / case["file"]
        text = source.read_text()
        if case["before"] not in text:
            raise SystemExit(f"missing anchor in {case['file']}")
        source.write_text(text.replace(case["before"], case["after"], 1))
        check = run(["cargo", "check", "-p", "rheo-cli"], worktree, env)
        if check.returncode == 0:
            raise SystemExit(f"{case['case']}: mutation did not break the build")
        trace = worktree / "candidates.jsonl"
        started = time.time()
        fixed = run(
            [
                str(BINARY),
                "ask",
                "--root",
                str(worktree),
                "--repro",
                ORACLE,
                "--lsp",
                "auto",
                "--trace",
                str(trace),
                "--allow-unsandboxed",
                "--session",
                f"self-{case['case']}-{int(started)}",
                "Fix the failing code",
            ],
            worktree,
            env,
        )
        row["seconds"] = round(time.time() - started, 2)
        repaired = source.read_text()
        row["restored"] = case["before"] in repaired
        row["minimal"] = row["restored"]
        row["verified"] = run(
            ["cargo", "check", "-p", "rheo-cli"], worktree, env
        ).returncode == 0
        command = case.get("gate", "cargo test -p plugin-calc")
        gate = run(command.split(), worktree, env) if row["verified"] else None
        row["gate_command"] = command
        row["gate"] = bool(gate and gate.returncode == 0)
        row["gate_tail"] = (
            (gate.stdout + gate.stderr)[-1500:].strip() if gate else ""
        )
        row["fixed"] = row["gate"]
        row["exit"] = fixed.returncode
        row["action"] = next(
            (line.strip() for line in fixed.stdout.splitlines() if line.startswith("action:")),
            "",
        )
        row["unknown"] = next(
            (line.strip() for line in fixed.stdout.splitlines() if line.startswith("unknown:")),
            "",
        )
        row["candidates"] = read_trace(trace)
        row["oracle"] = ORACLE
        row["language"] = "rust"
        row["diff"] = run(["git", "diff", "--", case["file"]], worktree).stdout.strip()
        return row
    finally:
        run(["git", "worktree", "remove", "--force", str(worktree)], ROOT)


def main() -> int:
    if not BINARY.is_file():
        print(f"missing {BINARY}; build the workspace first", file=sys.stderr)
        return 2
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = "/tmp/opencode/rheo-self-target"
    rows = [repair(case, env) for case in CASES]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", encoding="utf-8") as handle:
        for row in rows:
            handle.write(json.dumps(row, sort_keys=True) + "\n")
    for row in rows:
        print(
            f"{row['case']}: fixed={row['fixed']} verified={row['verified']} "
            f"minimal={row['minimal']} gate={row['gate']} {row['seconds']}s "
            f"{row['action']}"
        )
    return 0 if all(row["fixed"] for row in rows) else 1


if __name__ == "__main__":
    sys.exit(main())
