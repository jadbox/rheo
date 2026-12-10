#!/usr/bin/env python3
"""The history-repair harness: red-on-parent, green-after-the-fix, and the trap.

A candidate is a commit that adds a test and changes a source body. The harness:

  1. a worktree at the commit's parent (or an explicit `--base`)
  2. the commit's test files copied in (the test is the oracle)
  3. the test must FAIL on the parent          -> red
  4. the commit's non-test diff applied
  5. the test must PASS                        -> green
  6. a receipt with the parent, the test, and both outputs

A candidate whose test passes before the fix is refused (`not-a-repair`); one
whose fix does not turn it green is `unknown`. The engine's derived contract is
never the oracle: only the test is.

The workspace needs its sibling `rheo-algebra` where `crates/rheo-reason`'s
`../../../rheo-algebra` resolves (a symlink is enough, as in the main tree).

Usage:
  python3 scripts/repair_bench.py --repo . --commit 6b31b9fc \
      --test "cargo test -p rheo-reason --test identical_pairs a_public_name"
"""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def git(repo: str, *args: str, text: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "-C", repo, *args],
        capture_output=True,
        text=text,
        check=False,
    )


def changed(commit: str, repo: str) -> list[str]:
    out = git(repo, "show", "--name-only", "--format=", commit)
    return [line for line in out.stdout.splitlines() if line.strip()]


def run(command: str, cwd: str, env: dict) -> tuple[bool, str]:
    out = subprocess.run(
        command,
        shell=True,
        cwd=cwd,
        env={**os.environ, **env},
        capture_output=True,
        text=True,
    )
    text = (out.stdout + out.stderr).strip()
    return out.returncode == 0, text


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", default=".")
    parser.add_argument("--commit", required=True)
    parser.add_argument("--base", help="override the pre-fix revision (the trap)")
    parser.add_argument("--test", required=True)
    parser.add_argument("--dir", help="worktree directory (default: a temp dir)")
    parser.add_argument("--target-dir", help="CARGO_TARGET_DIR for the run")
    parser.add_argument("--keep", action="store_true")
    args = parser.parse_args()

    repo = str(Path(args.repo).resolve())
    commit = git(repo, "rev-parse", args.commit).stdout.strip()
    base = (
        git(repo, "rev-parse", args.base).stdout.strip()
        if args.base
        else git(repo, "rev-parse", f"{commit}^").stdout.strip()
    )
    if not commit or not base:
        print("repair: unknown revision", file=sys.stderr)
        return 2

    dir = args.dir or tempfile.mkdtemp(prefix="rheo-repair-")
    # `git worktree add` accepts an empty directory (the one mkdtemp made) but
    # must not adopt a non-empty one.
    if args.dir and Path(dir).exists() and any(Path(dir).iterdir()):
        print(f"repair: {dir} is not empty; refusing to reuse it", file=sys.stderr)
        return 2
    added = git(repo, "worktree", "add", "--detach", dir, base)
    if added.returncode != 0:
        print(added.stderr, file=sys.stderr)
        return 2

    env = {}
    if args.target_dir:
        env["CARGO_TARGET_DIR"] = args.target_dir

    files = changed(commit, repo)
    tests = [path for path in files if "/tests/" in path or path.endswith("_test.rs")]
    source = [
        path
        for path in files
        if path not in tests
        and path.endswith((".rs", ".py", ".ts", ".toml"))
    ]
    if not tests:
        print("repair: not-a-repair (the commit adds no test)", file=sys.stderr)
        return 1

    # 2. the child's test files, at the parent's source.
    for path in tests:
        blob = git(repo, "show", f"{commit}:{path}")
        target = Path(dir) / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(blob.stdout)

    # 3. red on the parent. A compile failure is not a behavioral red: the
    # fix would be a new API, not a repair.
    red, red_text = run(args.test, dir, env)
    if red:
        print("repair: not-a-repair (the test is green before the fix)", file=sys.stderr)
        if not args.keep:
            git(repo, "worktree", "remove", "--force", dir)
        return 1
    if "could not compile" in red_text or "error[E" in red_text:
        print("repair: excluded (the test does not compile on the parent)", file=sys.stderr)
        if not args.keep:
            git(repo, "worktree", "remove", "--force", dir)
        return 1
    if "test result: FAILED" not in red_text:
        print("repair: unknown (the red is not a test failure)", file=sys.stderr)
        if not args.keep:
            git(repo, "worktree", "remove", "--force", dir)
        return 1

    # 4. the fix, without the test files.
    patch = git(repo, "diff", base, commit, "--", *source).stdout
    if not patch.strip():
        print("repair: not-a-repair (the commit changes no source)", file=sys.stderr)
        if not args.keep:
            git(repo, "worktree", "remove", "--force", dir)
        return 1
    applied = subprocess.run(
        ["git", "-C", dir, "apply", "-"],
        input=patch,
        text=True,
        capture_output=True,
    )
    if applied.returncode != 0:
        print(f"repair: the fix does not apply: {applied.stderr}", file=sys.stderr)
        return 2

    # 5. green after the fix.
    green, green_text = run(args.test, dir, env)
    verdict = "repaired" if green else "unknown"
    print(f"candidate {commit[:8]} (parent {base[:8]})")
    print(f"  test    {args.test}")
    print(f"  red     {_tail(red_text)}")
    print(f"  green   {_tail(green_text) if green else 'still failing'}")
    print(f"  files   {len(source)} source, {len(tests)} test")
    print(f"  verdict {verdict}")
    if not args.keep and args.dir is None:
        git(repo, "worktree", "remove", "--force", dir)
    elif args.dir and args.keep:
        print(f"  kept    {dir}")
    return 0 if green else 1


def _tail(text: str, lines: int = 2) -> str:
    kept = [line for line in text.splitlines() if line.strip()][-lines:]
    return " | ".join(kept)


if __name__ == "__main__":
    sys.exit(main())
