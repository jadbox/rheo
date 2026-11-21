#!/usr/bin/env python3
"""Generate the R6.2 local-model proposal fixture.

The model is a proposer, not a truth source: the Rust definitional gate decides.
The fixture is committed so `cargo test` does not need a GPU or a model. Run this
script only to regenerate the evidence.

Usage:
    scripts/propose-html5-model.py [--model GGUF] [--port N] [--output FILE]

Defaults:
    --model  /mnt/storage/models/llama.cpp/Qwen3VL-8B-Instruct-Q4_K_M.gguf
    --server llama-server
    --port   18083
    --output tests/gold/html5-model-proposals.tsv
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
GOLD = ROOT / "tests" / "gold" / "html5-heldout.gold"
OUTPUT = ROOT / "tests" / "gold" / "html5-model-proposals.tsv"
MODEL = Path("/mnt/storage/models/llama.cpp/Qwen3VL-8B-Instruct-Q4_K_M.gguf")
SERVER = "llama-server"
PORT = 18083
MAX_TOKENS = 32
SEED = 42
PROMPT_VERSION = "html5-proposer-v2"


def constant(value: str) -> str:
    value = value.lower().strip()
    if value.startswith("where ") and value.endswith(" is expected"):
        value = value[len("where ") : -len(" is expected")] + " expected"
    value = value.replace(" or ", "_or_")
    return re.sub(r"[^a-z0-9]+", "_", value).strip("_")


def load_gold(path: Path) -> list[list[str]]:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("#") or line.startswith("id\t"):
            continue
        fields = line.split("\t")
        if len(fields) != 9:
            raise ValueError(f"bad gold row: {line}")
        rows.append(fields)
    return rows


def dev_values(rows: list[list[str]]) -> set[tuple[str, str]]:
    values = set()
    for fields in rows:
        if fields[2] != "dev" or fields[6] == "REFUSE":
            continue
        for atom in fields[6].split(";"):
            match = re.match(r"(.+)\((.*)\)$", atom)
            if match:
                values.add((match.group(1), match.group(2).split(",")[1]))
    return values


def surface_values(fields: list[str], pred: str) -> list[str]:
    rest = fields[5].split(":", 1)[1].strip() if ":" in fields[5] else fields[5]
    if pred in ("context", "content"):
        return [rest]
    return [part.strip() for part in rest.split(",")]


def prompts(rows: list[list[str]]) -> list[dict[str, str]]:
    values = dev_values(rows)
    out = []
    for fields in rows:
        if fields[7] != "uncovered":
            continue
        for atom in fields[6].split(";"):
            match = re.match(r"(.+)\((.*)\)$", atom)
            pred, expected = match.group(1), match.group(2).split(",")[1]
            if (pred, expected) in values:
                continue
            known_values = {value for p, value in values if p == pred}
            unknown = [
                surface
                for surface in surface_values(fields, pred)
                if constant(surface) not in known_values
            ]
            if not unknown:
                raise ValueError(f"{fields[0]}: no unknown surface for {pred}")
            phrase = unknown[0]
            prompt = (
                "Convert the Phrase to exactly one lowercase snake_case "
                "identifier and nothing else.\n"
                "Use the Phrase only; do not include the element name.\n"
                "Examples:\n"
                '"flow content" -> flow_content\n'
                '"embedded content" -> embedded_content\n'
                '"where phrasing content is expected" -> phrasing_content_expected\n'
                f"Predicate: {pred}\n"
                f"Element: {fields[4]}\n"
                f"Definitional field: {fields[5]}\n"
                f"Phrase: {phrase}\n"
                "Identifier:"
            )
            out.append(
                {
                    "id": fields[0],
                    "pred": pred,
                    "element": fields[4],
                    "field": fields[5],
                    "phrase": phrase,
                    "expected": expected,
                    "prompt": prompt,
                }
            )
    return out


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
    for _ in range(120):
        if proc.poll() is not None:
            raise RuntimeError(f"model server exited; see {log}")
        try:
            urllib.request.urlopen(
                f"http://127.0.0.1:{port}/health", timeout=1
            ).read()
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
    text = payload["choices"][0]["message"]["content"]
    for line in text.splitlines():
        candidate = line.strip()
        if re.fullmatch(r"[a-z][a-z0-9_]*", candidate):
            return candidate
    return ""


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", type=Path, default=MODEL)
    parser.add_argument("--server", default=SERVER)
    parser.add_argument("--port", type=int, default=PORT)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    parser.add_argument("--gold", type=Path, default=GOLD)
    parser.add_argument("--timeout", type=float, default=120.0)
    args = parser.parse_args()
    if not args.model.exists():
        raise SystemExit(f"missing model: {args.model}")

    items = prompts(load_gold(args.gold))
    if len(items) != 12:
        raise SystemExit(f"expected 12 prompts, got {len(items)}")
    log = Path("/tmp/opencode/html5-model-proposer.log")
    proc = start_server(args.server, args.model, args.port, log)
    try:
        for item in items:
            item["candidate"] = ask(args.port, item["prompt"], args.timeout)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()

    digest = sha256(args.model)
    lines = [
        "# R6.2 local-model proposals, generated by scripts/propose-html5-model.py.",
        f"# model={args.model.name} sha256={digest} temperature=0 seed={SEED} "
        f"max_tokens={MAX_TOKENS} prompt={PROMPT_VERSION} "
        f"source={args.gold.relative_to(ROOT)} date=2026-11-21",
        "id\tpred\telement\tfield\tphrase\tcandidate",
    ]
    for item in items:
        row = [
            item["id"],
            item["pred"],
            item["element"],
            item["field"],
            item["phrase"],
            item["candidate"],
        ]
        if any("\t" in field for field in row):
            raise ValueError(f"{item['id']}: tab in proposal row")
        lines.append("\t".join(row))
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text("\n".join(lines) + "\n", encoding="utf-8")
    matched = sum(item["candidate"] == item["expected"] for item in items)
    print(f"wrote {args.output} with {len(items)} proposals; matched {matched}")
    for item in items:
        mark = "OK" if item["candidate"] == item["expected"] else "MISS"
        print(f"{item['id']} {mark} {item['phrase']!r} -> {item['candidate']!r}")


if __name__ == "__main__":
    main()
