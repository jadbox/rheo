#!/usr/bin/env python3
"""Generate the P1 raw-OCR proposals for the death/attainment slice.

The model is a proposer, not a truth source: the Rust gate decides. The output
is frozen so `cargo test` does not need a GPU or a model. Run this script only
to regenerate the evidence.

Usage:
    scripts/propose-dzogchen-death.py [--model GGUF] [--port N] [--output FILE]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OCR = ROOT / "corpora" / "text" / "dzogchen-atiyoga.txt"
OUTPUT = ROOT / "tests" / "gold" / "dzogchen-death-model-proposals.tsv"
MODEL = Path("/mnt/storage/models/llama.cpp/Qwen3VL-8B-Instruct-Q4_K_M.gguf")
SERVER = "llama-server"
PORT = 18085
MAX_TOKENS = 4096
SEED = 42
PROMPT_VERSION = "dzogchen-death-proposer-v1"
PAGES = (53, 54)

PROMPT = """Extract only clauses explicitly stated on this page. Return one JSON object per line, no markdown, no prose.
Each object: {{"pred":"asserts","args":["a","c_name"],"quote":"verbatim text from the page"}}.
Allowed predicates: asserts(argument,claim), holds(scope,claim), scopes(argument,scope), refutes(argument,thesis), thesis_claim(thesis,claim), grounds(argument,ground), paths(argument,path), manifests(argument,fruit).
Allowed claims: {claims}.
Allowed scopes: s_death, s_thregchod, s_thodgal. Allowed thesis: t_basis_result_same. Allowed grounds: g_jigmed_lingpa, g_jigmed_tenpa, g_longchen. Allowed paths: p_death, p_thregchod, p_thodgal. Allowed fruit: f_buddhahood.
Rules: use only allowed constants; the quote must be verbatim on this page; do not infer; do not emit a claim that the page rejects.
PAGE {page}:
{text}
"""


def normalize(text: str) -> str:
    text = text.lower()
    text = re.sub(r"-\s*", "", text)
    return re.sub(r"\s+", " ", text)


def load_pages(path: Path, pages: tuple[int, ...]) -> dict[int, str]:
    text = path.read_text(encoding="utf-8")
    parts = re.split(r"\f?=== page (\d+) ===\n", text)
    all_pages = {int(parts[i]): parts[i + 1] for i in range(1, len(parts), 2)}
    return {page: all_pages[page] for page in pages}


def claims() -> list[str]:
    text = (ROOT / "tests/gold/dzogchen-death.rhl").read_text(encoding="utf-8")
    found = set()
    for match in re.finditer(r"asserts\(a, (c_[a-z0-9_]+)\)", text):
        found.add(match.group(1))
    return sorted(found)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(8 * 1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def start_server(server: str, model: Path, port: int, log: Path) -> subprocess.Popen:
    log.parent.mkdir(parents=True, exist_ok=True)
    handle = log.open("wb")
    proc = subprocess.Popen(
        [
            server,
            "-m",
            str(model),
            "-ngl",
            "99",
            "--port",
            str(port),
            "--no-webui",
            "--log-disable",
        ],
        stdout=handle,
        stderr=subprocess.STDOUT,
    )
    for _ in range(180):
        if proc.poll() is not None:
            raise RuntimeError(f"model server exited; see {log}")
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{port}/health", timeout=1).read()
            return proc
        except Exception:
            time.sleep(1)
    proc.terminate()
    raise RuntimeError(f"model server did not become healthy; see {log}")


def ask(port: int, prompt: str, timeout: float) -> str:
    body = json.dumps(
        {
            "messages": [{"role": "user", "content": prompt}],
            "temperature": 0,
            "max_tokens": MAX_TOKENS,
            "seed": SEED,
        }
    ).encode()
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}/v1/chat/completions",
        data=body,
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=timeout) as response:
        payload = json.load(response)
    return payload["choices"][0]["message"]["content"]


def parse_lines(text: str) -> list[dict]:
    rows = []
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            continue
        pred = obj.get("pred")
        args = obj.get("args")
        quote = obj.get("quote")
        if not isinstance(pred, str) or not isinstance(quote, str):
            continue
        if not isinstance(args, list) or not all(isinstance(arg, str) for arg in args):
            continue
        rows.append({"pred": pred, "args": args, "quote": quote})
    return rows


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", type=Path, default=MODEL)
    parser.add_argument("--server", default=SERVER)
    parser.add_argument("--port", type=int, default=PORT)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    parser.add_argument("--timeout", type=float, default=600.0)
    args = parser.parse_args()
    if not args.model.exists():
        raise SystemExit(f"missing model: {args.model}")

    pages = load_pages(OCR, PAGES)
    prompt_claims = ", ".join(claims())
    log = Path("/tmp/opencode/dzogchen-death-proposer.log")
    proc = start_server(args.server, args.model, args.port, log)
    proposals: list[dict] = []
    try:
        for page in PAGES:
            prompt = PROMPT.format(
                claims=prompt_claims,
                page=page,
                text=pages[page],
            )
            answer = ask(args.port, prompt, args.timeout)
            raw_path = Path(f"/tmp/opencode/dzogchen-death-p{page}.txt")
            raw_path.write_text(answer, encoding="utf-8")
            for row in parse_lines(answer):
                row["page"] = page
                proposals.append(row)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()

    normalized = {page: normalize(text) for page, text in pages.items()}
    lines = [
        "# P1 Qwen3VL-8B proposals on raw pp. 53-54 OCR.",
        f"# model={args.model.name} sha256={sha256(args.model)} temperature=0 "
        f"seed={SEED} max_tokens={MAX_TOKENS} prompt={PROMPT_VERSION} "
        f"source=corpora/text/dzogchen-atiyoga.txt date=2026-11-21",
        "page\tpred\targs\tquote\tattested",
    ]
    seen = set()
    for row in proposals:
        key = (row["page"], row["pred"], tuple(row["args"]), row["quote"])
        if key in seen:
            continue
        seen.add(key)
        quote = normalize(row["quote"])
        attested = any(quote and quote in text for text in normalized.values())
        lines.append(
            "\t".join(
                [
                    str(row["page"]),
                    row["pred"],
                    "|".join(row["args"]),
                    row["quote"].replace("\t", " ").replace("\n", " "),
                    "1" if attested else "0",
                ]
            )
        )
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {args.output} with {len(seen)} proposals")
    print(f"model sha256={sha256(args.model)}")


if __name__ == "__main__":
    main()
