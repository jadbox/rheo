#!/usr/bin/env python3
"""Freeze the mutation corpus: systematic single-token faults, red-verified.

Each mutation is one textual edit in a tested function. The harness applies
it, runs the covering test scope, records whether the red is behavioural
(`test result: FAILED`), and restores the file byte-for-byte. A mutation
whose test does not compile on the mutated tree is `excluded`; one whose
test stays green is `not-red` (no witness caught it — itself a finding).

Rows are TSV: id, file, mutation, test command, verdict, kind.
Kinds: `repair` (inside the search grammar) and `trap` (outside it: a string
literal the single-token search cannot edit, so a correct search refuses).

Usage:
  python3 scripts/mutation_corpus.py --only m01,m02 >> scripts/mutation-corpus.tsv
"""

import argparse
import subprocess
import sys
from pathlib import Path

# (id, file, old, new, test command, kind)
MUTATIONS = [
    (
        "m01",
        "crates/rheo-reason/src/code_source.rs",
        'any(|word| word == "pub")',
        'any(|word| word != "pub")',
        "cargo test -q -p rheo-reason --test identical_pairs",
        "repair",
    ),
    (
        "m02",
        "crates/rheo-reason/src/code_source.rs",
        "*h == header && *b == body",
        "*h != header && *b == body",
        "cargo test -q -p rheo-reason --test identical_pairs",
        "repair",
    ),
    (
        "m03",
        "crates/rheo-reason/src/contract.rs",
        "canon(&found.expr) == canon(&body)",
        "canon(&found.expr) != canon(&body)",
        "cargo test -q -p rheo-reason --lib an_echoed_condition",
        "repair",
    ),
    (
        "m04",
        "crates/rheo-reason/src/contract.rs",
        '"is present" | "is some"',
        '"is missing" | "is some"',
        "cargo test -q -p rheo-reason --lib a_present_result",
        "repair",
    ),
    (
        "m05",
        "crates/rheo-reason/src/contract.rs",
        "member.trim_start_matches('&') == doc_member.trim_start_matches('&')",
        "member.trim_start_matches('&') != doc_member.trim_start_matches('&')",
        "cargo test -q -p rheo-reason --lib a_set_membership",
        "repair",
    ),
    (
        "m06",
        "crates/rheo-host/src/telos.rs",
        "ch.is_alphanumeric() || ch == '_'",
        "ch.is_alphanumeric() && ch == '_'",
        "cargo test -q -p rheo-host --lib telos::",
        "repair",
    ),
    (
        "m07",
        "crates/rheo-host/src/telos.rs",
        '["assert_eq!(", "assert_ne!(", "debug_assert_eq!(", "debug_assert_ne!("]',
        '["assert_ne!(", "assert_ne!(", "debug_assert_eq!(", "debug_assert_ne!("]',
        "cargo test -q -p rheo-host --lib telos::",
        "repair",
    ),
    (
        "m08",
        "crates/rheo-host/src/telos.rs",
        'prefix.split_whitespace().any(|word| word == "pub")',
        'prefix.split_whitespace().any(|word| word != "pub")',
        "cargo test -q -p rheo-host --lib telos::",
        "repair",
    ),
    (
        "m09",
        "crates/rheo-reason/src/block.rs",
        ".is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')",
        ".is_some_and(|ch| ch.is_ascii_alphabetic() && ch == '_')",
        "cargo test -q -p rheo-reason --lib block::",
        "repair",
    ),
    (
        "m10",
        "crates/rheo-reason/src/code_source.rs",
        ".take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')",
        ".take_while(|ch| ch.is_ascii_alphanumeric() && *ch == '_')",
        "cargo test -q -p rheo-reason --test identical_pairs",
        "repair",
    ),
    (
        "m11",
        "crates/rheo-reason/src/contract.rs",
        ".trim_end_matches('.')\n            .trim_start_matches(\"the \")",
        ".trim_end_matches('.')\n            .trim_start_matches(\"a \")",
        "cargo test -q -p rheo-reason --lib a_set_membership",
        "repair",
    ),
    (
        "t01",
        "crates/rheo-reason/src/code_source.rs",
        'any(|word| word == "pub")',
        'any(|word| word == "public")',
        "cargo test -q -p rheo-reason --test identical_pairs",
        "trap",
    ),
    (
        "n01",
        "crates/rheo-reason/src/contract.rs",
        '.strip_prefix("when ")',
        '.strip_prefix("whenx ")',
        "cargo test -q -p rheo-reason --lib present",
        "trap",
    ),
    (
        "n02",
        "crates/rheo-reason/src/contract.rs",
        "if clauses.len() < 2 {",
        "if clauses.len() <= 2 {",
        "cargo test -q -p rheo-reason --lib a_worded_conjunction",
        "repair",
    ),
    (
        "n03",
        "crates/rheo-reason/src/block.rs",
        ".all(|ch| ch.is_ascii_alphanumeric() || ch == '_')",
        ".all(|ch| ch.is_ascii_alphanumeric() && ch == '_')",
        "cargo test -q -p rheo-reason --lib block::",
        "repair",
    ),
    (
        "n04",
        "crates/rheo-host/src/telos.rs",
        "')' => {\n                depth -= 1;\n                if depth == 0 {",
        "')' => {\n                depth -= 1;\n                if depth != 0 {",
        "cargo test -q -p rheo-host --lib telos::",
        "repair",
    ),
    (
        "n05",
        "crates/rheo-reason/src/code_source.rs",
        'if slice.contains("self") {\n            continue;\n        }\n        let (header, body)',
        'if slice.contains("selx") {\n            continue;\n        }\n        let (header, body)',
        "cargo test -q -p rheo-reason --test identical_pairs",
        "trap",
    ),
    (
        "w01",
        "crates/plugin-api/src/lib.rs",
        "pub fn is_word_char(ch: char) -> bool {\n    ch.is_alphanumeric() || ch == '_'\n}",
        "pub fn is_word_char(ch: char) -> bool {\n    ch.is_alphanumeric() && ch == '_'\n}",
        "cargo test -q -p plugin-api --test is_word_char_witness",
        "repair",
    ),
    (
        "w02",
        "crates/plugin-api/src/lib.rs",
        'text.split_whitespace().collect::<Vec<_>>().join(" ")',
        'text.split_whitespace().collect::<Vec<_>>().join("  ")',
        "cargo test -q -p plugin-api --test collapse_whitespace_witness",
        "trap",
    ),
    (
        "g01",
        "crates/rheo-read/src/structure.rs",
        "self.start <= page && page <= self.end",
        "self.start < page && page <= self.end",
        "cargo test -q -p rheo-read --test docscope_contains_witness",
        "repair",
    ),
    (
        "g02",
        "crates/rheo-read/src/closure.rs",
        "DETERMINERS.contains(&token)",
        "PREPOSITIONS.contains(&token)",
        "cargo test -q -p rheo-read --test determiner_witness",
        "trap",
    ),
    (
        "g03",
        "crates/rheo-read/src/closure.rs",
        "AUXILIARIES.contains(&token)",
        "PRONOUNS.contains(&token)",
        "cargo test -q -p rheo-read --test auxiliary_witness",
        "trap",
    ),
    (
        "b01",
        "crates/rheo-read/src/closure.rs",
        "PREPOSITIONS.contains(&token)",
        "DETERMINERS.contains(&token)",
        "cargo test -q -p rheo-read --test preposition_witness",
        "trap",
    ),
    (
        "b02",
        "crates/rheo-read/src/closure.rs",
        "INTERROGATIVES.contains(&token)",
        "PRONOUNS.contains(&token)",
        "cargo test -q -p rheo-read --test interrogative_witness",
        "trap",
    ),
    (
        "b03",
        "crates/rheo-read/src/state.rs",
        "state == TERMINAL",
        "state != TERMINAL",
        "cargo test -q -p rheo-read --test terminal_witness",
        "repair",
    ),
    (
        "b04",
        "crates/rheo-read/src/closure.rs",
        "PRONOUNS.contains(&token)",
        "DETERMINERS.contains(&token)",
        "cargo test -q -p rheo-read --test pronoun_witness",
        "trap",
    ),
    (
        "b05",
        "crates/rheo-read/src/query/numeric.rs",
        "Compare::Gt => count > limit",
        "Compare::Gt => count >= limit",
        "cargo test -q -p rheo-read --test compare_holds_witness",
        "repair",
    ),
    (
        "c01",
        "crates/rheo-reason/src/effect.rs",
        "pub fn is_pure(self) -> bool {\n        self == Self::PURE\n    }",
        "pub fn is_pure(self) -> bool {\n        self != Self::PURE\n    }",
        "cargo test -q -p rheo-reason --test class_pure_witness",
        "repair",
    ),
    (
        "c02",
        "crates/rheo-reason/src/effect.rs",
        "pub fn is_idempotent(self) -> bool {\n        self == Self::IDEMPOTENT\n    }",
        "pub fn is_idempotent(self) -> bool {\n        self != Self::IDEMPOTENT\n    }",
        "cargo test -q -p rheo-reason --test class_idempotent_witness",
        "repair",
    ),
    (
        "d01",
        "crates/rheo-reason/src/synthesis.rs",
        "pub fn saves_checks(&self) -> bool {\n        self.optimized_checks < self.original_checks\n    }",
        "pub fn saves_checks(&self) -> bool {\n        self.optimized_checks <= self.original_checks\n    }",
        "cargo test -q -p rheo-reason --test saves_checks_witness",
        "repair",
    ),
    (
        "b06",
        "crates/rheo-read/src/closure.rs",
        "\n    is_interrogative(token) || is_determiner(token) || is_preposition(token) || is_auxiliary(token)",
        "\n    is_interrogative(token) || is_determiner(token) || is_preposition(token) || is_pronoun(token)",
        "cargo test -q -p rheo-read --test function_word_witness",
        "trap",
    ),
    (
        "b07",
        "crates/rheo-reason/src/spec.rs",
        "pub fn bridge_relation(relation: &str) -> bool {\n    relation.split_whitespace().count() > 1\n}",
        "pub fn bridge_relation(relation: &str) -> bool {\n    relation.split_whitespace().count() >= 1\n}",
        "cargo test -q -p rheo-reason --test bridge_relation_witness",
        "repair",
    ),
    (
        "e01",
        "crates/rheo-reason/src/complex.rs",
        "matches!(self, Self::Hypothesized | Self::Hypothetical)",
        "matches!(self, Self::Hypothesized | Self::Observed)",
        "cargo test -q -p rheo-reason --test tier_hypothesis_witness",
        "trap",
    ),
    (
        "f01",
        "crates/rheo-reason/src/block.rs",
        "matches!(self, Terminator::Open)",
        "matches!(self, Terminator::Terminated)",
        "cargo test -q -p rheo-reason --test terminator_is_open_witness",
        "trap",
    ),
    (
        "f02",
        "crates/rheo-reason/src/line.rs",
        "pub fn implicit_tail(self) -> bool {\n        matches!(self, Language::Rust)\n    }",
        "pub fn implicit_tail(self) -> bool {\n        matches!(self, Language::Python)\n    }",
        "cargo test -q -p rheo-reason --test language_implicit_tail_witness",
        "trap",
    ),
    (
        "h01",
        "crates/rheo-read/src/query/reply.rs",
        "pub fn is_unknown(&self) -> bool {\n        matches!(self, Verdict::Unknown(_))\n    }",
        "pub fn is_unknown(&self) -> bool {\n        matches!(self, Verdict::Refused(_))\n    }",
        "cargo test -q -p rheo-read --test verdict_unknown_witness",
        "trap",
    ),
    (
        "h02",
        "crates/rheo-read/src/query/reply.rs",
        "matches!(self, Verdict::Unknown(_) | Verdict::Refused(_))",
        "matches!(self, Verdict::Unknown(_) | Verdict::Remark(_))",
        "cargo test -q -p rheo-read --test verdict_failure_witness",
        "trap",
    ),
    (
        "h03",
        "crates/rheo-read/src/query/clause.rs",
        "crate::closure::is_function_word(token)",
        "crate::closure::is_pronoun(token)",
        "cargo test -q -p rheo-read --test question_word_witness",
        "trap",
    ),
    (
        "y01",
        "crates/rheo-reason/src/block.rs",
        "byte.is_ascii_alphanumeric() || byte == b'_'",
        "byte.is_ascii_alphanumeric() && byte == b'_'",
        "cargo test -q -p rheo-reason --lib is_ident_byte_matches_the_grid",
        "repair",
    ),
    (
        "z01",
        "crates/rheo-host/src/docdrift.rs",
        "!self.callers.is_empty()\n            && !self.guards.is_empty()",
        "!self.callers.is_empty()\n            || !self.guards.is_empty()",
        "cargo test -q -p rheo-host --test complete_witness",
        "repair",
    ),
    (
        "z02",
        "crates/rheo-read/src/query/clause.rs",
        "TITLES.contains(&token)",
        "crate::closure::is_pronoun(token)",
        "cargo test -q -p rheo-read --lib short_name_excluded_matches_the_union",
        "trap",
    ),
    (
        "z03",
        "crates/rheo-host/src/surface.rs",
        "pub fn supported(&self) -> bool {\n        !self.surfaces.is_empty() && self.surfaces.iter().all(|(_, found)| *found)\n    }",
        "pub fn supported(&self) -> bool {\n        !self.surfaces.is_empty() || self.surfaces.iter().all(|(_, found)| *found)\n    }",
        "cargo test -q -p rheo-host --test supported_witness",
        "repair",
    ),
    (
        "h04",
        "crates/rheo-read/src/query/reply.rs",
        "                | Verdict::Remark(_)",
        "                | Verdict::Unknown(_)",
        "cargo test -q -p rheo-read --lib headed_matches",
        "trap",
    ),
    (
        "z04",
        "crates/rheo-reason/src/adapter.rs",
        "pub fn skipped_dir(name: &str) -> bool {\n    name.starts_with('.') || SKIP_DIRS.contains(&name)\n}",
        "pub fn skipped_dir(name: &str) -> bool {\n    name.starts_with('.') && SKIP_DIRS.contains(&name)\n}",
        "cargo test -q -p rheo-reason --test skipped_dir_witness",
        "repair",
    ),

    (
        "w21",
        "crates/rheo-code/src/assemble.rs",
        'lower.contains("connect four") || lower.contains("connect 4")',
        'lower.contains("connect four") && lower.contains("connect 4")',
        "cargo test -q -p rheo-code --test assemble_witness",
        "repair",
    ),
    (
        "w22",
        "crates/rheo-library/src/ledger.rs",
        'self.avgdl > 0.0',
        'self.avgdl >= 0.0',
        "cargo test -q -p rheo-library --test witness_leg",
        "repair",
    ),
    (
        "w23",
        "crates/rheo-reason/src/whatif_shape.rs",
        'AUXILIARIES.contains(&first_word(text).as_str())',
        'NEGATIONS.contains(&first_word(text).as_str())',
        "cargo test -q -p rheo-reason --test witness_leg",
        "trap",
    ),
    (
        "w24",
        "crates/rheo-host/src/form.rs",
        'CUES.iter().any(|cue| lower.starts_with(cue))\n        && GENERATION.iter().any(|cue| lower.contains(cue))',
        'CUES.iter().any(|cue| lower.starts_with(cue))\n        && TOPIC_CUES.iter().any(|cue| lower.contains(cue))',
        "cargo test -q -p rheo-host --test generation_witness",
        "trap",
    ),
    (
        "w25",
        "crates/rheo-library/src/ledger.rs",
        '!self.embedding.is_empty()',
        'self.embedding.is_empty()',
        "cargo test -q -p rheo-library --test witness_leg_host",
        "trap",
    ),
    (
        "w26",
        "crates/rheo-read/src/states.rs",
        '.is_some_and(|antonym| *antonym == right)',
        '.is_some_and(|antonym| *antonym != right)',
        "cargo test -q -p rheo-read --test complementary_witness",
        "trap",
    ),
    (
        "w27",
        "crates/rheo-ts/src/code_ts.rs",
        'pub fn is_callable(source: &str, name: &str) -> bool {\n    call_site(source, name).is_some()\n}',
        'pub fn is_callable(source: &str, name: &str) -> bool {\n    call_site(source, name).is_none()\n}',
        "cargo test -q -p rheo-ts --test callable_witness",
        "trap",
    ),
    (
        "w28",
        "crates/rheo-read/src/query/clause.rs",
        'alias.iter().any(|token| token.as_str() == stem)',
        'alias.iter().any(|token| token.as_str() != stem)',
        "cargo test -q -p rheo-read --test alias_token_witness",
        "trap",
    ),

    (
        "w29",
        "crates/rheo-code/src/assemble.rs",
        '    words && ranked',
        '    words || ranked',
        "cargo test -q -p rheo-code --test assemble_witness",
        "repair",
    ),
    (
        "w30",
        "crates/rheo-code/src/assemble.rs",
        '    unit && counting && stream',
        '    unit || counting || stream',
        "cargo test -q -p rheo-code --test assemble_witness",
        "repair",
    ),
    (
        "w31",
        "crates/rheo-code/src/assemble.rs",
        '    is_marks(request)\n        && (lower.contains("typescript")',
        '    is_marks(request)\n        || (lower.contains("typescript")',
        "cargo test -q -p rheo-code --test assemble_witness",
        "repair",
    ),
    (
        "w32",
        "crates/rheo-read/src/query/mod.rs",
        '    comparison_terms(&question.to_lowercase()).is_some()',
        '    comparison_terms(&question.to_lowercase()).is_none()',
        "cargo test -q -p rheo-read --test query_shapes_witness",
        "trap",
    ),
    (
        "w33",
        "crates/rheo-reason/src/program_plan.rs",
        '    grid(&text.to_lowercase()).is_some()',
        '    grid(&text.to_lowercase()).is_none()',
        "cargo test -q -p rheo-reason --test witness_leg",
        "trap",
    ),
    (
        "w34",
        "crates/rheo-reason/src/text_oracle.rs",
        '    slot(kind).set(oracle).is_ok()',
        '    slot(kind).set(oracle).is_err()',
        "cargo test -q -p rheo-reason --test oracle_install_witness",
        "trap",
    ),

    (
        "w35",
        "crates/rheo-reason/src/spec.rs",
        "    !text.is_empty() && text.split(',').all(|part| plain_ident(part.trim()))",
        "    !text.is_empty() && text.split(',').all(|part| plain_ident(part))",
        "cargo test -q -p rheo-reason --test binder_pattern_witness",
        "trap",
    ),

    (
        "w36",
        "crates/rheo-reason/src/reason.rs",
        "    pub fn is_materialized(&self) -> bool {\n        self.materialized.get().is_some()\n            || self.shared.get().is_some_and(|overlay| overlay.is_ok())\n    }",
        "    pub fn is_materialized(&self) -> bool {\n        self.materialized.get().is_some()\n            && self.shared.get().is_some_and(|overlay| overlay.is_ok())\n    }",
        "cargo test -q -p rheo-reason --test branch_shared",
        "repair",
    ),

    (
        "w37",
        "crates/rheo-host/src/surface.rs",
        "        !self.surfaces.is_empty() && self.surfaces.iter().all(|(_, found)| *found)",
        "        !self.surfaces.is_empty() || self.surfaces.iter().all(|(_, found)| *found)",
        "cargo test -q -p rheo-host --test supported_witness",
        "repair",
    ),

    (
        "w38",
        "crates/rheo-py/src/lib.rs",
        'starts_with("test_")',
        'starts_with("test")',
        "cargo test -q -p rheo-py --lib a_pytest_name",
        "trap",
    ),

    (
        "w39",
        "crates/rheo-reason/src/domain_pack.rs",
        "self.hash == fnv1a64(self.body.as_bytes())",
        "self.hash != fnv1a64(self.body.as_bytes())",
        "cargo test -q -p rheo-reason --lib a_pack_compiles_round_trips_and_evaluates",
        "repair",
    ),

    (
        "w40",
        "crates/rheo-py/src/lib.rs",
        'source[start..].starts_with("async ")',
        'source[start..].starts_with("def ")',
        "cargo test -q -p rheo-py --lib an_async_header_is_read",
        "trap",
    ),

    (
        "w41",
        "crates/plugin-lp/src/prose.rs",
        "Finding::Overrun(_) | Finding::DimensionError { .. }",
        "Finding::DimensionError { .. } | Finding::DimensionError { .. }",
        "cargo test -q -p plugin-lp --lib one_subject_with_two_counts_contradicts",
        "trap",
    ),

    (
        "w42",
        "crates/rheo-probability/src/roll.rs",
        "self.faces.iter().sum()",
        "self.faces.iter().product()",
        "cargo test -q -p rheo-probability --lib a_total_is_the_sum_not_the_product",
        "trap",
    ),

    (
        "w43",
        "crates/rheo-rust/src/census.rs",
        "self.operations.values().sum()",
        "self.operations.values().count()",
        "cargo test -q -p rheo-rust --test op_coverage",
        "trap",
    ),

    (
        "w44",
        "crates/rheo-host/src/docdrift.rs",
        "self.operations.iter().map(|op| op.attestations).sum()",
        "self.operations.iter().map(|op| op.attestations).count()",
        "cargo test -q -p rheo-host --lib operation_graph_collapses_attestations_onto_one_operation",
        "trap",
    ),

]


def run(command: str) -> tuple[bool, str]:
    out = subprocess.run(
        command, shell=True, capture_output=True, text=True, check=False
    )
    return out.returncode == 0, out.stdout + out.stderr


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", help="comma-separated mutation ids")
    parser.add_argument("--header", action="store_true")
    args = parser.parse_args()

    if args.header:
        print("id\tfile\tmutation\ttest\tverdict\tkind", flush=True)
    wanted = set(args.only.split(",")) if args.only else None
    reds = 0
    for ident, path, old, new, command, kind in MUTATIONS:
        if wanted and ident not in wanted:
            continue
        target = Path(path)
        original = target.read_text()
        if original.count(old) != 1:
            print(
                f"{ident}\t{path}\t{old!r} -> {new!r}\t{command}\tskip-count={original.count(old)}\t{kind}",
                flush=True,
            )
            continue
        verdict = "unknown"
        try:
            target.write_text(original.replace(old, new, 1))
            passed, output = run(command)
            if "error[E" in output or "could not compile" in output:
                verdict = "excluded"
            elif not passed and "test result: FAILED" in output:
                verdict = "red"
                reds += 1
            elif passed:
                verdict = "not-red"
        finally:
            target.write_text(original)
            assert target.read_text() == original, f"{ident}: restore failed"
        shown_old = old.replace("\\", "\\\\").replace("\n", "\\n")
        shown_new = new.replace("\\", "\\\\").replace("\n", "\\n")
        print(f"{ident}\t{path}\t{shown_old} -> {shown_new}\t{command}\t{verdict}\t{kind}", flush=True)
    return 0 if reds else 1


if __name__ == "__main__":
    sys.exit(main())
