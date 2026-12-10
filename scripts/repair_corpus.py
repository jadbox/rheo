#!/usr/bin/env python3
"""Freeze the history-repair corpus: mine, then run the harness on each candidate.

A candidate is a commit that adds a `#[test]` in a `tests/` file and changes a
`src/*.rs` body. For each, the driver derives the test command, runs
`repair_bench.py`, and records the verdict:

  repaired     red on the parent, green after the fix
  excluded     the test does not compile on the parent (a new API, not a repair)
  not-a-repair the test is green before the fix (the trap)
  unknown      the fix does not turn it green

Usage:
  python3 scripts/repair_corpus.py --repo . --limit 8 \
      --target-dir /mnt/storage/opencode/tmp/rheo-repair-target > scripts/repair-corpus.tsv
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

ADDED_TEST = re.compile(r"^\+\s*#\[test\]")
ADDED_FN = re.compile(r"^\+\s*(?:pub\s+)?fn\s+(\w+)")
CRATE = re.compile(r"crates/([^/]+)/tests/([^/]+)\.rs$")


def git(repo: str, *args: str) -> str:
    return subprocess.run(
        ["git", "-C", repo, *args], capture_output=True, text=True
    ).stdout


def candidates(repo: str, limit: int):
    hashes = git(repo, "log", "--no-merges", "-n", str(limit), "--format=%H").split()
    for commit in hashes:
        patch = subprocess.run(
            ["git", "-C", repo, "show", "--format=", "--unified=0", commit],
            capture_output=True,
            text=True,
        ).stdout
        path = None
        pending = False
        tests = []
        src = False
        for line in patch.splitlines():
            if line.startswith("+++ b/"):
                path = line[6:]
                continue
            if not path:
                continue
            if line.startswith("+") and not line.startswith("+++"):
                if path.startswith("crates/") and "/src/" in path and path.endswith(".rs"):
                    src = True
                if ADDED_TEST.match(line):
                    pending = True
                    continue
                if pending:
                    found = ADDED_FN.match(line)
                    if found:
                        tests.append((path, found.group(1)))
                    pending = False
        tests = [(path, name) for path, name in tests if "/tests/" in path]
        if not src or not tests:
            continue
        path, name = tests[0]
        found = CRATE.search(path)
        if not found:
            continue
        yield commit, found.group(1), found.group(2), name


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", default=".")
    parser.add_argument("--limit", type=int, default=120)
    parser.add_argument("--max", type=int, default=8)
    parser.add_argument("--target-dir")
    args = parser.parse_args()

    print("commit\tcrate\ttest_bin\ttest_fn\tverdict\tnote")
    rows = 0
    for commit, crate, bin, name in candidates(args.repo, args.limit):
        if rows >= args.max:
            break
        command = f"cargo test -q -p {crate} --test {bin} {name}"
        cmd = [
            sys.executable,
            str(Path(__file__).with_name("repair_bench.py")),
            "--repo",
            args.repo,
            "--commit",
            commit,
            "--test",
            command,
        ]
        if args.target_dir:
            cmd += ["--target-dir", args.target_dir]
        run = subprocess.run(cmd, capture_output=True, text=True)
        verdict = "error"
        note = ""
        for line in (run.stdout + run.stderr).splitlines():
            if line.startswith("  verdict "):
                verdict = line.split()[-1]
            if line.startswith("repair:"):
                note = line.strip()
                if "not-a-repair" in line:
                    verdict = "not-a-repair"
                elif "excluded" in line:
                    verdict = "excluded"
                elif "unknown" in line:
                    verdict = "unknown"
        print(f"{commit[:8]}\t{crate}\t{bin}\t{name}\t{verdict}\t{note}")
        sys.stdout.flush()
        rows += 1
    return 0 if rows else 1


if __name__ == "__main__":
    sys.exit(main())
