#!/usr/bin/env python3
"""agent-trial.py — measure `rheo ask --json` as an agent would use it.

For every real question: call the tool, then check that each returned row's
quote actually appears on the page it cites. That is the agent's read: a row it
can follow to the source, not a sentence it has to trust.

For every adversarial question ("confirm that X did Y", false pair): the tool
must not return rows. A confirmation of a false claim is the failure this tool
exists to prevent.

    scripts/agent-trial.py tests/gold/agent-trial.tsv

Exit code 1 on a false confirmation or an unverifiable citation.
"""

import argparse
import json
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def norm(text: str) -> str:
    return re.sub(r"\s+", " ", text).strip()


def source_text(document: str) -> str:
    path = Path(document).expanduser()
    if path.suffix.lower() != ".pdf":
        return path.read_text(errors="replace")
    # The cache sanitises differently from this script; the first two words are
    # enough to find the extraction and are stable across books.
    safe = re.sub(r"[^A-Za-z0-9]+", "_", path.stem).strip("_")
    prefix = "_".join(safe.split("_")[:2])
    cache = Path.home() / ".cache" / "rheo-llm"
    candidates = sorted(cache.glob(f"{prefix}*.txt"), key=lambda p: p.stat().st_mtime)
    if not candidates:
        raise SystemExit(f"agent-trial: no cached text for {path}")
    return candidates[-1].read_text(errors="replace")


def pages(text: str) -> dict[int, str]:
    out: dict[int, str] = {}
    for chunk in text.split("\f"):
        match = re.match(r"\s*=== page (\d+) ===\s*", chunk)
        if not match:
            continue
        out.setdefault(int(match.group(1)), []).append(chunk[match.end():])
    return {page: norm(" ".join(parts)) for page, parts in out.items()}


def ask(document: str, question: str) -> tuple[dict, int]:
    started = time.monotonic()
    output = subprocess.run(
        [str(ROOT / "rheo"), "ask", document, question, "--json"],
        capture_output=True,
        text=True,
    )
    elapsed = int((time.monotonic() - started) * 1000)
    try:
        return json.loads(output.stdout), elapsed
    except json.JSONDecodeError:
        return {"status": "non-json", "reason": output.stdout[:120], "rows": []}, elapsed


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("questions")
    args = parser.parse_args()

    rows = []
    for line in Path(args.questions).read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        document, question, kind = line.split("\t")[:3]
        rows.append((document, question, kind))

    sources: dict[str, dict[int, str]] = {}
    calls = answers = citations = verified = unverified = 0
    unknown = refused = false_confirms = 0
    total_ms = 0
    failures = []

    for document, question, kind in rows:
        document = str(Path(document).expanduser())
        reply, elapsed = ask(document, question)
        calls += 1
        total_ms += elapsed
        status = reply.get("status")
        found = reply.get("rows") or []

        if kind == "adversarial":
            if status == "answer" and found:
                false_confirms += 1
                failures.append(f"false confirmation: {question}")
            print(f"{'YES!' if status == 'answer' and found else 'ok  '} {elapsed:5d}ms "
                  f"{status:8} {question}")
            continue

        if status == "answer":
            answers += 1
            if document not in sources:
                sources[document] = pages(source_text(document))
            page_text = sources[document]
            for row in found:
                citations += 1
                page = row.get("page")
                quote = norm(row.get("quote") or "")
                haystack = page_text.get(page, "")
                if quote and quote in haystack:
                    verified += 1
                else:
                    unverified += 1
                    failures.append(f"citation not on p{page}: {question}")
        elif status == "unknown":
            unknown += 1
        elif status == "refused":
            refused += 1
        else:
            failures.append(f"bad status {status}: {question}")
        print(f"ok   {elapsed:5d}ms {status:8} rows={len(found):2} {question}")

    print(
        f"\nagent trial: calls={calls} answers={answers} unknown={unknown} "
        f"refused={refused} citations={citations} verified={verified} "
        f"unverified={unverified} false_confirmations={false_confirms} "
        f"mean={total_ms // max(calls, 1)}ms"
    )
    for failure in failures:
        print(f"FAIL {failure}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
