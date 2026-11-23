#!/usr/bin/env bash
# A guided tour of the rheo-reason engine.
#
# The engine has no weights. Every answer comes from a small, cited .rhl
# program. The script asks questions in plain English, then shows the proof,
# the refusal, or the counterfactual.

set -euo pipefail
cd "$(dirname "$0")"

BIN=(cargo run --quiet -p rheo-cli --bin rheo-llm --)
WORK="$(mktemp -d "${TMPDIR:-/tmp}/rheo-demo.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

section() {
    printf '\n\033[1m%s\033[0m\n' "$1"
}

ask() {
    local question="$1"
    shift
    printf '\n\033[36mQ:\033[0m %s\n' "$question"
    set +e
    "${BIN[@]}" "$@"
    local code=$?
    set -e
    printf '   \033[2m[exit %s: 0 proven, 1 unknown, 2 contradiction, 3 error]\033[0m\n' "$code"
}

run() {
    local title="$1"
    shift
    printf '\n\033[36m%s\033[0m\n' "$title"
    set +e
    "${BIN[@]}" "$@"
    local code=$?
    set -e
    printf '   \033[2m[exit %s]\033[0m\n' "$code"
}

cat <<'EOF'
This is not a chatbot and it has no learned weights.

It is an exact reasoner: facts and rules carry page citations, a query either
proves with a checkable proof, returns Unknown, or reports a contradiction.
Every answer below is derived from the committed fixtures in tests/gold/.
EOF

section "1. HTML: what does the book say about the <a> element?"
ask "Is <a> interactive content?" \
    tests/gold/html5-a.rhl -p "interactive_element(a)" --proof
ask "Can an <a> contain another <a>?" \
    tests/gold/html5-a.rhl -p "violates(a, a)"

section "2. Counterfactual: what if the book had said <a> contains itself?"
run "Assume contains(a, a), then ask the same question." \
    branch tests/gold/html5-a.rhl \
    --assume "contains(a, a)" --span branch \
    -p "violates(a, a)"

section "3. Retraction: remove the content-model page and rederive"
run "Remove every fact/rule at html5:p15, then ask for link_element(a)." \
    retract tests/gold/html5-a.rhl --span html5:p15 \
    -p "link_element(a)" --audit

section "4. Dzogchen: the sutra/tantra argument"
ask "Do sutra and tantra share the goal?" \
    tests/gold/dzogchen-introduction.rhl \
    -p "holds(s_sutra_tantra, c_same_goal)" --proof
ask "Does the text assert that their goals differ?" \
    tests/gold/dzogchen-introduction.rhl \
    -p "asserts(a, c_goal_differs)"
ask "Does the text refute the different-goals thesis?" \
    tests/gold/dzogchen-introduction.rhl \
    -p "refuted_claim(a, c_goal_differs)" --proof

section "5. Dzogchen: outer and inner tantras"
ask "Do outer tantras meditate the two stages separately?" \
    tests/gold/dzogchen-outer-inner.rhl \
    -p "holds(s_outer, c_outer_stages_separate)"
ask "Do inner tantras inherit that claim?" \
    tests/gold/dzogchen-outer-inner.rhl \
    -p "holds(s_inner, c_outer_stages_separate)"
ask "Does the text refute outer tantras having the union?" \
    tests/gold/dzogchen-outer-inner.rhl \
    -p "refuted_claim(a, c_outer_has_union)" --proof
ask "Is the outer-stages claim also projected into the inner scope?" \
    tests/gold/dzogchen-outer-inner.rhl \
    -p "scoped_claim(a, c_outer_stages_separate, s_inner)"
printf '\n   \033[2mNo: scope is held, not ranged over. The projection joins\n'
printf '   asserts, scopes, and holds; the union test removed 109 false projections.\033[0m\n'

section "6. Dzogchen: the five paths and the refutation of anti-virtue"
ask "Are the five paths completed in the instant realization?" \
    tests/gold/dzogchen-paths.rhl \
    -p "scoped_claim(a, c_five_paths, s_dzogchen)" --proof
ask "Does the text assert that Dzogpa Chenpo despises virtuous activity?" \
    tests/gold/dzogchen-paths.rhl \
    -p "asserts(a, c_despises_virtue)"
ask "Does it refute the slander that the doctrine is impure?" \
    tests/gold/dzogchen-paths.rhl \
    -p "refuted_claim(a, c_not_pure)" --proof
run "Say the same answer from its proof." \
    tests/gold/dzogchen-paths.rhl --say \
    --lexicon corpora/lexicon/dzogchen-paths.lex \
    -p "scoped_claim(a, c_five_paths, s_dzogchen)"

section "7. Dzogchen: death is a boundary, not a contradiction"
ask "Is the yogi alive before the death boundary?" \
    tests/gold/dzogchen-death-temporal.rhl \
    -p "alive(yogi)" --as-of dz:p53
ask "Alive at the boundary?" \
    tests/gold/dzogchen-death-temporal.rhl \
    -p "alive(yogi)" --as-of dz:p54
ask "Is liberation inferred at the boundary?" \
    tests/gold/dzogchen-death-temporal.rhl \
    -p "freed(yogi)" --as-of dz:p54

section "8. Certificate: write the closed model and check it independently"
"${BIN[@]}" rheom tests/gold/html5-a.rhl -o "$WORK/html5.rheom"
"${BIN[@]}" check "$WORK/html5.rheom"
printf '\nThe .rheom file is a deterministic certificate; check verifies its\n'
printf 'proof steps and hashes without re-running the closure.\n'

printf '\n\033[1mDone.\033[0m The point is not the prose; it is the proof, the\n'
printf 'citation, and the honest Unknown.\n'
