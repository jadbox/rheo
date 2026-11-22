#!/usr/bin/env bash
# daily-trial.sh — first-command success rate over real documents.
#
# Each row is one command a user would type, with no flags. The trial records
# the verdict and the wall time; it never inspects the answer's content.
#
#   scripts/daily-trial.sh [gold.tsv]
#
# A document path may start with `~`. Rows are tab-separated:
#   document<TAB>question<TAB>answer|unknown|refused[<TAB>citation substring]
# The optional substring catches an answer that is cited but wrong.
set -uo pipefail

root=$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
gold=${1:-"$root/tests/gold/daily-trial.tsv"}
[[ -f $gold ]] || { echo "daily-trial: no gold at $gold" >&2; exit 2; }

pass=0
fail=0
total=0
while IFS=$'\t' read -r document question expect cite; do
    [[ -z ${document:-} || $document == \#* ]] && continue
    document=${document/#\~/$HOME}
    total=$((total + 1))
    started=$(date +%s%N)
    answer=$("$root/rheo-llm" ask "$document" "$question" 2>/dev/null)
    status=$?
    elapsed=$((($(date +%s%N) - started) / 1000000))
    case $status in
        0) got=answer ;;
        1) case $answer in refusal:* | refused:*) got=refused ;; *) got=unknown ;; esac ;;
        *) got=error ;;
    esac
    if [[ $got != "$expect" ]]; then
        mark=FAIL
        fail=$((fail + 1))
    elif [[ -n ${cite:-} && $answer != *"$cite"* ]]; then
        mark=WRONG
        fail=$((fail + 1))
    else
        mark=ok
        pass=$((pass + 1))
    fi
    printf '%-4s %6sms %-8s %-26s %s\n' \
        "$mark" "$elapsed" "$got" "$(basename "$document")" "$question"
done <"$gold"
echo "daily trial: total=$total passed=$pass failed=$fail"
((fail == 0))
