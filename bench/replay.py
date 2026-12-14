#!/usr/bin/env python3
"""Replay pinned merged commits through the write gate.

Each row is a real commit in a real repository: the patch is `git show <sha>`,
the parent is the worktree base, and the gate runs its own suite. The expected
verdict is the one measured on this machine; a mismatch is a regression, and a
`coverage` write on an expected `written` row is a false admit.

The corpus is pinned by SHA. The clone lives under `bench/.cache/` (ignored) and
is created on demand; the rows are reproducible but require network for a cold
cache.

Usage: python3 bench/replay.py [--json] [--limit N]
Env: RHEO_BIN.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROWS = Path(__file__).with_name("replay.json")
CACHE = ROOT / "bench" / ".cache"
RHEO = Path(os.environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))


def sh(*args: str, cwd: Path | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True)


def repo_dir(url: str) -> Path:
    CACHE.mkdir(parents=True, exist_ok=True)
    name = url.rstrip("/").rsplit("/", 1)[-1]
    path = CACHE / name
    if not (path / ".git").is_dir():
        shutil.rmtree(path, ignore_errors=True)
        got = sh("git", "clone", "-q", url, str(path))
        if got.returncode != 0:
            raise SystemExit(f"clone {url}: {got.stderr[-300:]}")
    if sh("git", "fetch", "-q", "origin", cwd=path).returncode != 0:
        pass  # offline: the pinned clone may already hold the commits
    return path


def verdict(status: str, red: str, reason: str) -> str:
    if status == "written":
        # `assert` is behavioral; `compile` is a new surface's witness.
        return "written" if red in ("assert", "compile") else "coverage"
    if "UnknownWeakOracle" in reason:
        return "weak"
    if "did not compile" in reason:
        return "compile"
    if "diff write handles" in reason or "unchecked files" in reason:
        return "unchecked"
    if "is not inside a function" in reason:
        return "structural"
    return "refused"


def main() -> int:
    if not RHEO.is_file():
        print(f"missing {RHEO}; run cargo build -p rheo-cli", file=sys.stderr)
        return 2
    limit = 10**9
    if "--limit" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--limit") + 1])
    spec = json.loads(ROWS.read_text())
    results = []
    for row in spec["rows"][:limit]:
        repo = repo_dir(row["repo"])
        sha = row["sha"]
        if sh("git", "cat-file", "-e", sha, cwd=repo).returncode != 0:
            results.append({"id": row["id"], "got": "missing", "ok": False})
            continue
        worktree = Path(tempfile.mkdtemp(prefix="rheo-replay-"))
        patch = Path(tempfile.mkstemp(prefix="rheo-patch-", suffix=".patch")[1])
        start = time.perf_counter()
        try:
            if sh("git", "worktree", "add", "-q", "--detach", str(worktree), f"{sha}^", cwd=repo).returncode != 0:
                results.append({"id": row["id"], "got": "worktree", "ok": False})
                continue
            patch.write_text(sh("git", "show", sha, "--format=", cwd=repo).stdout)
            args = [
                str(RHEO),
                "heal",
                "--diff",
                str(patch),
                "--root",
                str(worktree),
                "--write",
                "--json",
            ]
            if row.get("suite"):
                args += ["--test", row["suite"]]
            run = subprocess.run(args, capture_output=True, text=True, timeout=300)
            elapsed = time.perf_counter() - start
            try:
                out = json.loads(run.stdout)
            except json.JSONDecodeError:
                out = {}
            got = verdict(out.get("status", ""), out.get("red", ""), out.get("reason", ""))
            ok = got == row["expect"]
            results.append(
                {
                    "id": row["id"],
                    "sha": sha,
                    "expect": row["expect"],
                    "got": got,
                    "ok": ok,
                    "seconds": round(elapsed, 1),
                    "reason": (out.get("reason") or "")[:120],
                }
            )
        except subprocess.TimeoutExpired:
            results.append({"id": row["id"], "got": "timeout", "ok": False})
        finally:
            sh("git", "worktree", "remove", "--force", str(worktree), cwd=repo)
            shutil.rmtree(worktree, ignore_errors=True)
            patch.unlink(missing_ok=True)

    passed = sum(row["ok"] for row in results)
    false = [row for row in results if row.get("got") == "coverage" and row.get("expect") == "written"]
    summary = {"rows": len(results), "passed": passed, "false_admit": len(false), "results": results}
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(f"replay: {passed}/{len(results)} expected | false admits {len(false)}")
        for row in results:
            mark = "ok  " if row["ok"] else "FAIL"
            print(
                f"  {mark} {row['id']:<26} expect={row.get('expect'):<8} "
                f"got={row['got']:<8} {row.get('seconds', 0):>5}s "
                f"{row.get('reason', '')}"
            )
    return 0 if passed == len(results) and not false else 1


if __name__ == "__main__":
    raise SystemExit(main())
