#!/usr/bin/env python3
"""Apply one reviewed patch in a detached worktree and run a named gate.

Without `--approve` it refuses. A patch that adds no test needs an explicit
`--no-test-reason`. It never commits, pushes, or edits main.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "experiments/self-improve/accept.jsonl"


def run(args: list[str], cwd: pathlib.Path, env: dict[str, str] | None = None):
    return subprocess.run(
        args, cwd=cwd, env=env, capture_output=True, text=True, check=False
    )


def adds_a_test(patch: pathlib.Path) -> bool:
    """A test path, a `#[test]`, or a `#[cfg(test)]` in an added line."""
    for line in patch.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.startswith(("+++", "---")):
            if "/tests/" in line or line.endswith("_test.rs"):
                return True
            continue
        if line.startswith("+") and any(
            marker in line for marker in ("#[test]", "#[cfg(test)]")
        ):
            return True
    return False


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--patch", required=True)
    parser.add_argument("--command", default="cargo test")
    parser.add_argument("--approve", action="store_true")
    parser.add_argument("--keep", action="store_true")
    parser.add_argument(
        "--no-test-reason",
        default="",
        help="why this accepted patch needs no new test",
    )
    args = parser.parse_args()
    if not args.approve:
        print("refused: human approval required; pass --approve", file=sys.stderr)
        return 1
    patch = pathlib.Path(args.patch)
    if not patch.is_file():
        print(f"missing patch: {patch}", file=sys.stderr)
        return 2
    has_test = adds_a_test(patch)
    if not has_test and not args.no_test_reason:
        print(
            "refused: patch adds no test; pass --no-test-reason <why>",
            file=sys.stderr,
        )
        return 1
    digest = hashlib.sha256(patch.read_bytes()).hexdigest()[:16]
    worktree = ROOT.parent / f"rheo-accept-{digest}-{int(time.time())}"
    env = {"PATH": "/usr/bin:/bin", "CARGO_TARGET_DIR": "/tmp/opencode/rheo-self-target"}
    keep = args.keep
    started = time.time()
    try:
        added = run(["git", "worktree", "add", "--detach", str(worktree), "HEAD"], ROOT)
        if added.returncode != 0:
            print(added.stderr, file=sys.stderr)
            return 1
        applied = run(["git", "apply", "--whitespace=nowarn", str(patch.resolve())], worktree)
        if applied.returncode != 0:
            print(applied.stderr, file=sys.stderr)
            return 1
        gate = run(args.command.split(), worktree, env)
        run(["git", "add", "-A"], worktree)
        diffstat = run(["git", "diff", "--cached", "--stat"], worktree).stdout.strip()
        row = {
            "patch": str(patch),
            "digest": digest,
            "command": args.command,
            "gate": gate.returncode == 0,
            "seconds": round(time.time() - started, 2),
            "approved": True,
            "has_test": has_test,
            "no_test_reason": args.no_test_reason,
            "kept": keep,
            "diffstat": diffstat,
            "tail": (gate.stdout + gate.stderr)[-2000:],
        }
        OUT.parent.mkdir(parents=True, exist_ok=True)
        with OUT.open("a", encoding="utf-8") as handle:
            handle.write(json.dumps(row, sort_keys=True) + "\n")
        print(json.dumps(row, indent=2))
        return 0 if row["gate"] else 1
    finally:
        if keep:
            print(f"review worktree: {worktree}")
        else:
            run(["git", "worktree", "remove", "--force", str(worktree)], ROOT)


if __name__ == "__main__":
    sys.exit(main())
