#!/usr/bin/env bash
# End-to-end counterfactual compliance audit of <a>.
# Base queries, branch, retraction, audit, certificate, and citation checks.
set -euo pipefail
cd "$(dirname "$0")/.."

fixture=tests/gold/html5-a.rhl
if [[ -n ${RHEO_LLM_BIN:-} ]]; then
    bin=$RHEO_LLM_BIN
else
    cargo build --quiet -p rheo-cli --bin rheo-llm
    bin=target/debug/rheo-llm
fi
tmp=$(mktemp -d "${TMPDIR:-/tmp}/rheo-demo.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

contains() {
    local text=$1 needle=$2
    if ! grep -qF -- "$needle" <<<"$text"; then
        echo "missing: $needle" >&2
        printf '%s\n' "$text" >&2
        exit 1
    fi
}

unknown() {
    local code
    set +e
    local output
    output=$("$bin" "$@" 2>&1)
    code=$?
    set -e
    printf '%s\n' "$output"
    if ((code != 1)); then
        echo "expected exit 1, got $code" >&2
        exit 1
    fi
    contains "$output" "[unknown]"
}

echo "base: link_element(a)"
link=$("$bin" "$fixture" -p "link_element(a)")
contains "$link" "inferred"
contains "$link" "html5:p15"
printf '%s\n' "$link"

echo
echo "base: interactive_element(a)"
interactive=$("$bin" "$fixture" -p "interactive_element(a)")
contains "$interactive" "inferred"
contains "$interactive" "html5:p15"
printf '%s\n' "$interactive"

echo
echo "base: violates(a, a) is not asserted"
unknown "$fixture" -p "violates(a, a)"

echo
echo "branch: assume contains(a, a)"
branch=$("$bin" branch "$fixture" \
    --assume "contains(a, a)" --span branch -p "violates(a, a)")
contains "$branch" "predicted"
contains "$branch" 'contains(a,a)  [predicted @src("branch")]'
contains "$branch" 'html5:p15'
printf '%s\n' "$branch"
branch_interactive=$("$bin" branch "$fixture" \
    --assume "contains(a, a)" --span branch -p "interactive_element(a)")
contains "$branch_interactive" "inferred"

echo
echo "base after branch: still Unknown"
unknown "$fixture" -p "violates(a, a)"

echo
echo "retract: html5:p15, audit the rederived proof"
set +e
retract=$("$bin" retract "$fixture" --span html5:p15 --audit -p "link_element(a)" 2>&1)
code=$?
set -e
printf '%s\n' "$retract"
if ((code != 1)); then
    echo "expected exit 1 after retraction, got $code" >&2
    exit 1
fi
contains "$retract" "retracted: 7"
contains "$retract" "proof verify: ok"
contains "$retract" "contradictions: 0"
contains "$retract" "[unknown]"

echo
echo "audit: base proof and contradictions"
audit=$("$bin" audit "$fixture")
contains "$audit" "proof verify: ok"
contains "$audit" "contradictions: 0"
printf '%s\n' "$audit"

echo
echo "certificate: save and check"
cert="$tmp/html5-a.rheom"
"$bin" rheom "$fixture" -o "$cert" >/dev/null
check=$("$bin" check "$cert")
contains "$check" "certificate: ok"
printf '%s\n' "$check"

echo
echo "tamper: a changed state hash fails"
sed -i 's/^state_hash .*/state_hash 0000000000000000/' "$cert"
set +e
bad=$("$bin" check "$cert" 2>&1)
code=$?
set -e
printf '%s\n' "$bad"
if ((code != 3)); then
    echo "expected exit 3 for a tampered certificate, got $code" >&2
    exit 1
fi
contains "$bad" "state hash mismatch"

echo
echo "demo: ok"
