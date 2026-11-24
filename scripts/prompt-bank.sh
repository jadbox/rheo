#!/usr/bin/env bash
# Run the hard prompt bank against a live rheo service.
#
#   rheo-llm serve start
#   scripts/prompt-bank.sh
#   RHEO_URL=http://127.0.0.1:8787 scripts/prompt-bank.sh
#
# `pass` rows are commitments: a mismatch fails the run. `probe` rows are the
# harder cases the bank exists to expose; they report GAP or FIXED and never
# fail the run. The bank is data: docs/prompt-bank.tsv.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
bank="${1:-$root/docs/prompt-bank.tsv}"
exec python3 - "$bank" "${RHEO_URL:-http://127.0.0.1:8787}" <<'PY'
import json, sys, urllib.request

path, base = sys.argv[1], sys.argv[2].rstrip("/")
rows = []
for line in open(path, encoding="utf-8"):
    line = line.rstrip("\n")
    if not line or line.startswith("id\t"):
        continue
    ident, area, prompt, expect, status = line.split("\t")
    rows.append((ident, area, prompt, expect, status))

def ask(prompt):
    body = json.dumps({
        "model": "rheo-llm",
        "messages": [{"role": "user", "content": prompt}],
        "stream": False,
    }).encode()
    req = urllib.request.Request(
        base + "/v1/chat/completions", data=body,
        headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=90) as reply:
        value = json.load(reply)
    return value["choices"][0]["message"]["content"]

def matches(content, expect):
    text = content.strip()
    kind, _, arg = expect.partition(":")
    if kind == "plan":
        return text.startswith("**Plan") and arg in content
    if kind == "plan_files":
        return text.startswith("**Plan") and all(f in content for f in arg.split("|"))
    if kind == "plan_any":
        return text.startswith("**Plan")
    if kind == "refuse":
        return text.lower().startswith(("refused", "unknown")) and arg in content
    if kind == "quote":
        return text.startswith(arg)
    if kind == "contains":
        return arg in content
    if kind == "json":
        if not text.startswith("{"):
            return False
        try:
            value = json.loads(text)
        except json.JSONDecodeError:
            return False
        return arg in value
    raise SystemExit(f"unknown expectation {expect!r}")

failed = 0
gaps = 0
fixed = 0
print(f"prompt bank: {len(rows)} cases against {base}\n")
for ident, area, prompt, expect, status in rows:
    try:
        content = ask(prompt)
        ok = matches(content, expect)
        first = next((line for line in content.strip().splitlines() if line.strip()), "")
    except Exception as error:  # noqa: BLE001 - a probe should report the failure
        ok, first, content = False, f"ERROR {error}", ""
    if status == "pass":
        if ok:
            print(f"PASS  {ident} {area:10} {prompt}")
        else:
            failed += 1
            print(f"FAIL  {ident} {area:10} {prompt}\n      expected {expect}\n      got      {first[:120]}")
    else:
        if ok:
            fixed += 1
            print(f"FIXED {ident} {area:10} {prompt}")
        else:
            gaps += 1
            print(f"GAP   {ident} {area:10} {prompt}\n      want {expect}\n      got  {first[:120]}")
print(f"\n{failed} failed, {gaps} known gaps, {fixed} gaps now fixed")
sys.exit(1 if failed else 0)
PY
