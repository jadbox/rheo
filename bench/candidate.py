#!/usr/bin/env python3
"""Phase 1 candidate baseline: the same tasks, judged by a local LLM.

The candidate reads the doc and the body and answers `holds` or `violated`.
It is a proposal, not a proof: the run records whether the proposal agrees
with the authored label and with Rheo, and whether it can ever abstain.

Usage: python3 bench/candidate.py [--json]
Env: RHEO_BIN, CANDIDATE_URL (default http://127.0.0.1:8936).
"""

from __future__ import annotations

import json
import os
import re
import statistics
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TASKS = Path(__file__).with_name("tasks.json")
RHEO = Path(os.environ.get("RHEO_BIN", ROOT / "target" / "debug" / "rheo"))
URL = os.environ.get("CANDIDATE_URL", "http://127.0.0.1:8936")
MODEL = os.environ.get("CANDIDATE_MODEL", "local")


def verdict(text: str) -> str:
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("contract:"):
            rest = line[len("contract:") :].strip()
            for word in ("holds", "violated", "refused"):
                if rest.startswith(word):
                    return word
            return "unknown"
    return "none"


def rheo_check(target: str) -> str:
    run = subprocess.run(
        [str(RHEO), "ask", f"check {target}"], cwd=ROOT, text=True, capture_output=True
    )
    return verdict(run.stdout + "\n" + run.stderr)


def source_parts(path: Path, name: str) -> tuple[str, str]:
    """The doc lines above the function and its body, verbatim."""
    lines = path.read_text().splitlines()
    for i, line in enumerate(lines):
        if re.match(rf"\s*(?:pub\s+)?fn\s+{re.escape(name)}\s*\(", line):
            doc: list[str] = []
            j = i - 1
            while j >= 0 and (
                lines[j].strip().startswith("///")
                or lines[j].strip().startswith("#[")
                or not lines[j].strip()
            ):
                if lines[j].strip().startswith("///"):
                    doc.append(lines[j].strip()[3:].strip())
                j -= 1
            depth, body = 0, []
            for body_line in lines[i:]:
                body.append(body_line)
                depth += body_line.count("{") - body_line.count("}")
                if depth == 0 and "{" in "".join(body):
                    break
            return "\n".join(reversed(doc)), "\n".join(body)
    raise KeyError(f"{path}:{name}")


def ask(doc: str, body: str) -> tuple[str, str]:
    prompt = (
        "A Rust function has a doc comment and a body. Decide whether the doc "
        "accurately describes what the body does.\n\n"
        f"Doc comment:\n{doc}\n\nBody:\n{body}\n\n"
        "Answer with exactly one word: holds (the doc is accurate) or "
        "violated (the doc contradicts the body)."
    )
    payload = {
        "model": MODEL,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": 1536,
        "temperature": 0,
    }
    request = urllib.request.Request(
        f"{URL}/v1/chat/completions",
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=300) as response:
        message = json.load(response)["choices"][0]["message"]
    answer = (message.get("content") or "").strip().lower()
    # A truncated reasoning trace is not a verdict; fall back to the
    # reasoning tail only when the answer channel is empty.
    answer = answer or (message.get("reasoning_content") or "").strip().lower()
    for word in ("violated", "holds", "refused"):
        if word in answer:
            return word, answer[-80:]
    return "none", answer[-80:]


def main() -> int:
    tasks = json.loads(TASKS.read_text())["tasks"]
    rows, times = [], []
    for task in tasks:
        doc, body = source_parts(ROOT / task["file"], task["function"])
        start = time.perf_counter()
        try:
            got, raw = ask(doc, body)
        except (urllib.error.URLError, TimeoutError) as error:
            print(f"candidate unreachable at {URL}: {error}", file=sys.stderr)
            return 2
        elapsed = time.perf_counter() - start
        times.append(elapsed)
        expected = task["expect"]
        checked = rheo_check(f"{task['file']}:{task['function']}")
        rows.append(
            {
                "id": task["id"],
                "expected": expected,
                "candidate": got,
                "rheo": checked,
                "candidate_ok": got == expected,
                "rheo_ok": checked == expected,
                "raw": raw[:80],
                "seconds": round(elapsed, 2),
            }
        )

    candidate_ok = sum(row["candidate_ok"] for row in rows)
    rheo_ok = sum(row["rheo_ok"] for row in rows)
    summary = {
        "tasks": len(rows),
        "candidate_right": candidate_ok,
        "rheo_right": rheo_ok,
        "abstentions": sum(row["candidate"] in ("none", "refused") for row in rows),
        "p50_seconds": round(statistics.median(times), 2) if times else None,
        "rows": rows,
    }
    if "--json" in sys.argv:
        print(json.dumps(summary, indent=2))
    else:
        print(
            f"candidate: {candidate_ok}/{len(rows)} right, "
            f"{summary['abstentions']} abstentions; "
            f"rheo: {rheo_ok}/{len(rows)} right"
        )
        for row in rows:
            mark = "ok  " if row["candidate_ok"] else "MISS"
            print(
                f"  {mark} {row['id']:<22} expected={row['expected']:<8} "
                f"candidate={row['candidate']:<8} rheo={row['rheo']:<8} "
                f"{row['seconds']:.1f}s"
            )
        print(f"  p50={summary['p50_seconds']}s")
    return 0 if candidate_ok == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
