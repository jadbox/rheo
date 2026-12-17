#!/usr/bin/env python3
"""Reusable smoke/regression probe for the local OpenAI-compatible service.

Usage:
    scripts/openai-probe.py [--base-url URL] [--timeout SECONDS]
                            [--case NAME ...] [--skip-slow] [--list] [--json]

The script talks only to the service's /v1/chat/completions endpoint using the
Python standard library. It is intended for occasional manual regression runs
against a started `rheo serve`; no repository files are required. Cases cover
exact math, JSON directives, probability, linear algebra, soft assertions,
writing (including the kidney/shell regressions), profile, and attachments.
"""

from __future__ import annotations

import argparse
import base64
import json
import sys
import time
import urllib.error
import urllib.request
from dataclasses import dataclass, field


@dataclass
class Case:
    name: str
    prompt: str
    contains: list[str] = field(default_factory=list)
    not_contains: list[str] = field(default_factory=list)
    json_object: bool = False
    json_contains: list[str] = field(default_factory=list)
    attachment: tuple[str, str] | None = None
    timeout: float | None = None
    slow: bool = False


CASES: list[Case] = [
    Case(
        "calculation",
        "What is 2 + 2?",
        contains=["= 4", "2 + 2 = 4"],
    ),
    Case(
        "json_directive",
        "What is 2 + 2? respond in json",
        json_object=True,
        json_contains=["4"],
        not_contains=["respond in json"],
    ),
    Case("percentage", "What is 15% of 240?", contains=["= 36"]),
    Case(
        "linear_algebra",
        "Solve the system: x + y = 5, x - y = 1. What is x?",
        contains=["x = 3", "verified by substitution"],
    ),
    Case(
        "probability",
        "What is the probability of rolling a sum of 7 with two dice?",
        contains=["1/6", "exact enumeration"],
    ),
    Case(
        "soft_assertion_yes",
        "Germany is a fun place. Is Germany a fun place?",
        contains=["answer: yes", "declared by you", "Germany is a fun place"],
    ),
    Case(
        "soft_assertion_no",
        "Germany is not a fun place. Is Germany a fun place?",
        contains=["answer: no", "declared by you", "Germany is not a fun place"],
    ),
    Case(
        "writing_kidney_refusal",
        "What does a kidney do in 3 paragraphs?",
        contains=["unknown topic", "a kidney"],
        not_contains=["what_is_a_shell", "restricted_shell", "doc_claim", "template"],
    ),
    Case(
        "writing_clifford",
        "what is Clifford math in 3 paragraphs?",
        contains=["Clifford algebra"],
        not_contains=["unknown topic", "doc_claim"],
        slow=True,
    ),
    Case(
        "writing_shell",
        "what is a shell in 3 paragraphs",
        contains=["Bash is a shell", "What is a shell"],
        not_contains=["doc_claim", "template structure"],
        slow=True,
    ),
    Case(
        "unknown_author",
        "Who wrote Hamlet?",
        not_contains=["yes:"],
    ),
    Case("profile", "What is your name?", contains=["Rheo"]),
    Case(
        "attachment",
        "What is zephyrion?",
        contains=["zephyrion", "glossary"],
        attachment=(
            "glossary.md",
            "# Glossary\n**zephyrion** is a wind instrument used to measure pressure.\n",
        ),
    ),
]


def chat_body(case: Case) -> dict:
    if case.attachment is None:
        content: object = case.prompt
    else:
        name, text = case.attachment
        data = base64.b64encode(text.encode()).decode()
        content = [
            {"type": "input_file", "filename": name, "file_data": data},
            {"type": "text", "text": case.prompt},
        ]
    return {
        "model": "rheo-llm",
        "messages": [{"role": "user", "content": content}],
        "tools": [],
    }


def call_service(base_url: str, case: Case, timeout: float) -> tuple[int, object, float]:
    request = urllib.request.Request(
        base_url.rstrip("/") + "/v1/chat/completions",
        data=json.dumps(chat_body(case)).encode(),
        headers={"Content-Type": "application/json"},
    )
    started = time.time()
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            status = response.status
            payload = json.load(response)
        content = payload["choices"][0]["message"].get("content")
        return status, content, time.time() - started
    except urllib.error.HTTPError as error:
        body = error.read().decode(errors="replace")
        return error.code, body, time.time() - started


def string_leaves(value: object) -> list[str]:
    if isinstance(value, str):
        return [value]
    if isinstance(value, dict):
        return [leaf for item in value.values() for leaf in string_leaves(item)]
    if isinstance(value, list):
        return [leaf for item in value for leaf in string_leaves(item)]
    return []


def check_case(case: Case, status: int, content: object) -> list[str]:
    failures: list[str] = []
    if status != 200:
        return [f"HTTP {status}: {content!r}"]
    if not isinstance(content, str):
        return [f"non-text content: {content!r}"]
    for needle in case.contains:
        if needle not in content:
            failures.append(f"missing {needle!r}")
    for needle in case.not_contains:
        if needle in content:
            failures.append(f"unexpected {needle!r}")
    if case.json_object:
        try:
            value = json.loads(content)
        except json.JSONDecodeError as error:
            failures.append(f"not JSON: {error}")
            value = None
        if value is not None:
            if not isinstance(value, dict):
                failures.append("JSON answer is not an object")
            else:
                joined = " ".join(string_leaves(value))
                for needle in case.json_contains:
                    if needle not in joined:
                        failures.append(f"JSON answer missing {needle!r}")
    return failures


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", default="http://127.0.0.1:8787")
    parser.add_argument("--timeout", type=float, default=30.0)
    parser.add_argument("--case", action="append", default=[])
    parser.add_argument("--skip-slow", action="store_true")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    selected = [
        case
        for case in CASES
        if (not args.case or case.name in args.case)
        and not (args.skip_slow and case.slow)
    ]
    if args.list:
        for case in selected:
            print(case.name + (" (slow)" if case.slow else ""))
        return 0
    if not selected:
        print("no matching cases", file=sys.stderr)
        return 2

    results = []
    failures = 0
    for case in selected:
        timeout = case.timeout or args.timeout
        status, content, elapsed = call_service(args.base_url, case, timeout)
        problems = check_case(case, status, content)
        ok = not problems
        if not ok:
            failures += 1
        results.append(
            {
                "name": case.name,
                "ok": ok,
                "status": status,
                "elapsed": round(elapsed, 3),
                "problems": problems,
            }
        )
        if not args.json:
            mark = "PASS" if ok else "FAIL"
            print(f"[{mark}] {case.name} status={status} t={elapsed:.2f}s")
            if not ok:
                print(f"       content={content!r}")
                for problem in problems:
                    print(f"       {problem}")

    passed = len(results) - failures
    if args.json:
        print(json.dumps({"passed": passed, "failed": failures, "results": results}, indent=2))
    else:
        print(f"openai probe: {passed} passed, {failures} failed")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
