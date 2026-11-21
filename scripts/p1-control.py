#!/usr/bin/env python3
"""Deterministic control for the P1 death/attainment slice.

This is the baseline arm, not the model arm. It is deliberately page-specific:
a hand-written trigger table over the raw pp. 53-54 OCR. Its recall is the
ceiling the general proposer must approach without a per-page table.

Usage:
    scripts/p1-control.py [--ocr PATH] [--output PATH]
"""

from __future__ import annotations

import argparse
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OCR = ROOT / "corpora" / "text" / "dzogchen-atiyoga.txt"
DEFAULT_OUTPUT = ROOT / "tests" / "gold" / "dzogchen-death-control.tsv"

PAGES = (53, 54)

# (claim, trigger, page, scope). The trigger is searched after OCR
# normalization: lowercase, de-hyphenated, whitespace-collapsed.
CLAIMS = [
    ("c_signs", "signs of attainments", 53, "s_death"),
    ("c_two_deaths", "two types of", 53, "s_death"),
    ("c_exhaust_body", "exhausts the con", 53, "s_death"),
    ("c_samyaksambuddha", "samyaksambuddha", 53, "s_death"),
    ("c_five_signs", "five signs", 53, "s_death"),
    ("c_manifest_enlightenment", "manifesting enlightenment", 53, "s_death"),
    (
        "c_basis_result_diff",
        "rejected the interpretation that they are the same",
        53,
        "s_death",
    ),
    ("c_basis_delusion", "basis of delusion", 53, "s_death"),
    ("c_result_liberation", "state of liberation", 53, "s_death"),
    ("c_basis_returns", "returns to the delusory", 53, "s_death"),
    ("c_result_no_return", "will not return", 53, "s_death"),
    ("c_exceptional_sign", "most exceptional sign", 53, "s_death"),
    ("c_rainbow_body", "rainbow body", 53, "s_thregchod"),
    ("c_light_body", "light body", 53, "s_thodgal"),
    ("c_four_deaths", "four ways of dying", 54, "s_death"),
    ("c_thregchod_space", "like space", 54, "s_thregchod"),
    ("c_thodgal_fire", "like fire", 54, "s_thodgal"),
    ("c_first_dissolution", "first: having purified", 54, "s_death"),
    ("c_second_dissolution", "second: it is the union", 54, "s_death"),
    ("c_third_light_body", "third: the way of dissolving", 54, "s_death"),
]


def normalize(text: str) -> str:
    text = text.lower()
    text = re.sub(r"-\s*", "", text)
    return re.sub(r"\s+", " ", text)


def load_pages(path: Path) -> dict[int, str]:
    text = path.read_text(encoding="utf-8")
    parts = re.split(r"\f?=== page (\d+) ===\n", text)
    return {int(parts[i]): normalize(parts[i + 1]) for i in range(1, len(parts), 2)}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--ocr", type=Path, default=DEFAULT_OCR)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    args = parser.parse_args()

    pages = load_pages(args.ocr)
    atoms: list[tuple[str, str]] = []

    def add(atom: str, page: int) -> None:
        atoms.append((atom, f"dz:p{page}"))

    for claim, trigger, page, scope in CLAIMS:
        if trigger not in pages[page]:
            continue
        add(f"asserts(a, {claim})", page)
        add(f"holds({scope}, {claim})", page)

    add("scopes(a, s_death)", 53)
    add("scopes(a, s_thregchod)", 54)
    add("scopes(a, s_thodgal)", 54)

    if "rejected the interpretation that they are the same" in pages[53]:
        add("thesis_claim(t_basis_result_same, c_basis_result_same)", 53)
        add("refutes(a, t_basis_result_same)", 53)
        add("obscures(a, c_basis_result_same)", 53)

    for trigger, ground in [
        ("jigmed lingpa", "g_jigmed_lingpa"),
        ("jigmed tenpa", "g_jigmed_tenpa"),
        ("longchen", "g_longchen"),
    ]:
        if trigger in pages[53]:
            add(f"grounds(a, {ground})", 53)

    for trigger, path in [
        ("thregchod", "p_thregchod"),
        ("thodgal", "p_thodgal"),
    ]:
        if trigger in pages[54]:
            add(f"paths(a, {path})", 54)
    if "death" in pages[53]:
        add("paths(a, p_death)", 53)

    if "fully enlightened one" in pages[53]:
        add("manifests(a, f_buddhahood)", 53)

    args.output.write_text(
        "# P1 deterministic control over raw pp. 53-54 OCR.\n"
        "# This arm is page-specific; the model arm may not use this table.\n"
        "# atom\tspan\n"
        + "\n".join(f"{atom}\t{span}" for atom, span in atoms)
        + "\n",
        encoding="utf-8",
    )
    print(f"p1 control: atoms={len(atoms)} output={args.output}")


if __name__ == "__main__":
    main()
