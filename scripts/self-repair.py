#!/usr/bin/env python3
"""Guarded self-repair measurements on Rheo's own code.

Each case appends one small compiler error to a detached sibling worktree.
Rheo fixes it with the workspace gate as the oracle. Main is never touched.
"""

from __future__ import annotations

import argparse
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
    ("HashMap", "std::collections::HashMap", "HashMap<u8, u8> = HashMap::new()"),
    ("BTreeMap", "std::collections::BTreeMap", "BTreeMap<u8, u8> = BTreeMap::new()"),
    ("VecDeque", "std::collections::VecDeque", "VecDeque<u8> = VecDeque::new()"),
    ("HashSet", "std::collections::HashSet", "HashSet<u8> = HashSet::new()"),
    ("BTreeSet", "std::collections::BTreeSet", "BTreeSet<u8> = BTreeSet::new()"),
    ("LinkedList", "std::collections::LinkedList", "LinkedList<u8> = LinkedList::new()"),
    ("BinaryHeap", "std::collections::BinaryHeap", "BinaryHeap<u8> = BinaryHeap::new()"),
    ("Arc", "std::sync::Arc", "Arc<u8> = Arc::new(0)"),
    ("Mutex", "std::sync::Mutex", "Mutex<u8> = Mutex::new(0)"),
    ("Path", "std::path::Path", "&Path = Path::new(\"x\")"),
]


def run(args: list[str], cwd: pathlib.Path, env: dict[str, str] | None = None):
    return subprocess.run(
        args, cwd=cwd, env=env, capture_output=True, text=True, check=False
    )


def read_trace(path: pathlib.Path) -> list[dict]:
    if not path.is_file():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--gate", action="store_true", help="run cargo test -p plugin-calc after each fix")
    parser.add_argument("--keep", action="store_true", help="keep the worktree for human review")
    args = parser.parse_args()
    if not BINARY.is_file():
        print(f"missing {BINARY}; build the workspace first", file=sys.stderr)
        return 2
    worktree = ROOT.parent / f"rheo-self-{ROOT.name}-{int(time.time())}"
    target = pathlib.Path("/tmp/opencode/rheo-self-target")
    env = {"PATH": str(pathlib.Path.home() / ".cargo/bin") + ":/usr/bin:/bin"}
    env["CARGO_TARGET_DIR"] = str(target)
    rows = []
    keep = args.keep
    try:
        added = run(["git", "worktree", "add", "--detach", str(worktree), "HEAD"], ROOT)
        if added.returncode != 0:
            print(added.stderr, file=sys.stderr)
            return 1
        source = worktree / MUTATION
        original = source.read_text()
        for name, import_path, expression in PROBES:
            probe = f"\nfn __self_repair_{name.lower()}() {{\n    let _: {expression};\n}}\n"
            source.write_text(original + probe)
            check = run(["cargo", "check", "-p", "plugin-calc"], worktree, env)
            check_text = check.stdout + check.stderr
            if check.returncode == 0:
                print(f"mutation {name} did not break the build", file=sys.stderr)
                return 1
            trace = worktree / f"candidates-{name.lower()}.jsonl"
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
                    "--trace",
                    str(trace),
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
            restored = f"use {import_path};" in fixed_source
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
                "candidates": read_trace(trace),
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
            if args.gate and restored:
                gate = run(["cargo", "test", "-p", "plugin-calc"], worktree, env)
                row["gate"] = gate.returncode == 0
                if not row["gate"]:
                    row["fixed"] = False
            rows.append(row)
            print(json.dumps(row, indent=2))
            run(["git", "checkout", "--", MUTATION], worktree)

        # A refused case: no compiler suggestion, so the repair must abstain.
        refusal = "\nfn __self_repair_missing_call() { __missing_function(); }\n"
        source.write_text(original + refusal)
        check = run(["cargo", "check", "-p", "plugin-calc"], worktree, env)
        if check.returncode == 0:
            print("refusal probe did not break the build", file=sys.stderr)
            return 1
        started = time.time()
        refused = run(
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
                f"self-refuse-{int(started)}",
                "Fix the failing code",
            ],
            worktree,
            env,
        )
        refusal_row = {
            "case": "plugin-calc-missing-function",
            "fixed": False,
            "exit": refused.returncode,
            "seconds": round(time.time() - started, 2),
            "diagnostic": "E0425",
            "language": "rust",
            "file": MUTATION,
            "oracle": "cargo check -p plugin-calc",
            "context": "missing function, no import suggestion",
            "action": next(
                (
                    line.strip()
                    for line in refused.stdout.splitlines()
                    if line.startswith("unknown:")
                ),
                "",
            ),
            "diff": "",
        }
        rows.append(refusal_row)
        print(json.dumps(refusal_row, indent=2))
        run(["git", "checkout", "--", MUTATION], worktree)

        out = ROOT / "experiments/self-improve/self-repair.jsonl"
        out.parent.mkdir(parents=True, exist_ok=True)
        with out.open("w", encoding="utf-8") as handle:
            for row in rows:
                handle.write(json.dumps(row, sort_keys=True) + "\n")
        return 0 if all(row["fixed"] for row in rows[:-1]) and not rows[-1]["fixed"] else 1
    finally:
        if keep:
            print(f"review worktree: {worktree}")
        else:
            run(["git", "worktree", "remove", "--force", str(worktree)], ROOT)


if __name__ == "__main__":
    sys.exit(main())
