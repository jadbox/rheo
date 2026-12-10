#!/usr/bin/env python3
"""Score the test-driven search over the frozen mutation corpus.

For each corpus row: inject the fault, run `repair_search` (the engine's
witness-guided edit search) against the row's covering test command, then
classify the outcome against the pre-fault source:

  repaired-exact   search green and the file is byte-identical to the original
  false-repair     search green but the file differs (a degenerate green)
  refused          search found no green candidate (the file is restored)

The original file is always restored afterwards. Rows are TSV:
id, verdict, detail, exact.

Usage:
  python3 scripts/repair_score.py --only m01,m06,m08,t01 >> scripts/repair-score.tsv
"""

import argparse
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from mutation_corpus import MUTATIONS  # noqa: E402

FUNCTIONS = {
    "m01": "external_public",
    "m02": "identical_pairs",
    "m03": "is_echo",
    "m04": "presence_cue",
    "m05": "condition_agrees",
    "m06": "calls",
    "m07": "is_comparison",
    "m08": "is_external_public",
    "m09": "identifier",
    "m10": "function_entries",
    "m11": "doc_condition_facts",
    "t01": "external_public",
    "n01": "presence_cue",
    "n02": "conjunctive_agrees",
    "n03": "identifier",
    "n04": "signature_key",
    "n05": "identical_pairs",
    "w01": "is_word_char",
    "w02": "collapse_whitespace",
    "g01": "contains",
    "g02": "is_determiner",
    "g03": "is_auxiliary",
    "b01": "is_preposition",
    "b02": "is_interrogative",
    "b03": "is_terminal",
    "b04": "is_pronoun",
    "b05": "holds",
    "c01": "is_pure",
    "c02": "is_idempotent",
    "d01": "saves_checks",
    "b06": "is_function_word",
    "b07": "bridge_relation",
    "e01": "is_hypothesis",
    "f01": "is_open",
    "f02": "implicit_tail",
    "h01": "is_unknown",
    "h02": "is_failure",
    "h03": "is_question_word",
    "y01": "is_ident_byte",
    "z01": "complete",
    "z02": "short_name_excluded",
    "z03": "supported",
    "h04": "headed",
    "z04": "skipped_dir",
    "w21": "is_connect",
    "w22": "is_fitted",
    "w23": "auxiliary_initial",
    "w24": "is_generation",
    "w25": "is_searchable",
    "w26": "complementary",
    "w27": "is_callable",
    "w28": "alias_token",
    "w29": "is_counting",
    "w30": "is_word_count",
    "w31": "is_marks_ts",
    "w32": "is_term_comparison",
    "w33": "has_grid",
    "w34": "install",
    "w35": "is_binder_pattern",
    "w36": "is_materialized",
    "w37": "supported",
    "w38": "entry_point",
    "w39": "check",
    "w40": "is_async",
    "w41": "contradicts",
    "w42": "total",
    "w43": "operation_count",
    "w44": "attestation_rows",
}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", help="comma-separated corpus ids")
    parser.add_argument("--bin", default="target/debug/repair_search")
    parser.add_argument("--header", action="store_true")
    args = parser.parse_args()

    if args.header:
        print("id\tverdict\tdetail\texact", flush=True)
    wanted = set(args.only.split(",")) if args.only else None
    by_id = {row[0]: row for row in MUTATIONS}
    for ident in wanted or sorted(FUNCTIONS):
        _, path, old, new, command, _kind = by_id[ident]
        target = Path(path)
        original = target.read_text()
        if original.count(old) != 1:
            print(f"{ident}\tskip-count={original.count(old)}\t-\t-", flush=True)
            continue
        mutated = original.replace(old, new, 1)
        target.write_text(mutated)
        verdict = "unknown"
        detail = "-"
        exact = "-"
        try:
            run = subprocess.run(
                [
                    args.bin,
                    "--file",
                    path,
                    "--fn",
                    FUNCTIONS[ident],
                    "--dir",
                    ".",
                    "--test",
                    command,
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            output = (run.stdout + run.stderr).strip()
            lines = [line for line in output.splitlines() if line.strip()]
            detail = next(
                (
                    line
                    for line in lines
                    if line.startswith(("repaired:", "refused:"))
                ),
                lines[-1] if lines else "-",
            )
            after = target.read_text()
            exact = "true" if after == original else "false"
            if run.returncode == 0 and after == original:
                verdict = "repaired-exact"
            elif run.returncode == 0:
                verdict = "false-repair"
            elif run.returncode == 1 and after == mutated:
                verdict = "refused"
            else:
                verdict = f"error-{run.returncode}"
        finally:
            target.write_text(original)
            assert target.read_text() == original, f"{ident}: restore failed"
        print(f"{ident}\t{verdict}\t{detail}\t{exact}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
