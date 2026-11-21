# 0006 — `.rheom` certificates and the independent checker

**Status:** Accepted (R7, 2026-11-21).
**Context:** R1 promised a checkable certificate; R7 needs a snapshot that can
be written, reloaded byte-identically, and verified without re-running the
source closure. The core is dependency-free, so the format is a deterministic
line protocol rather than a `serde` schema.

## Format

```text
rheom 3
state_hash <16 hex>
pointwise_hash <16 hex>
proof_hash <16 hex>
spans <n>
s <order> "<span source>"
aliases <n>
alias <left> <right> <span order>
closures <n>
closed <predicate>/<arity>
seeds <n>
seed <tier> <span order> <start> <end|-> <ground atom>
rules <n>
rule <raw body count> <span orders> <head atom> <body atom>...
facts <n>
fact <tier> <ground atom> <span orders> <interval>...
nodes <n>
node <tier> <atom> F <span order> <interval>
node <tier> <atom> R <rule id> <premise ids> <span order> <interval>
roots <n>
root <atom> <interval> <node id>
end
```

An interval is `start:end`; `start:-` is open. Fields are whitespace-separated;
span sources are quoted with `\"`, `\\`, `\n`, `\r`, and `\t` escapes. All maps
are emitted in canonical order; rules and proof nodes preserve their semantic
order because proof nodes reference rule indices and premise ids.

## What `check` verifies

1. Format structure, section counts, span order resolution, and no trailing
   lines after `end`.
2. The proof DAG is topological; every premise exists and is earlier; each
   conclusion interval is contained in every premise interval.
3. Every rule step matches its rule head and body under one consistent
   substitution, with a bijection between body literals and premises.
4. Fact nodes match a seed at the same atom/interval; their support span is a
   seed span; their tier is the join of those seeds.
5. Rule-node tiers are the consequence of their premise supports:
   `Hypothetical` if any premise is a hypothesis, else `Predicted` if any is a
   forecast, else `Inferred`.
6. Every complex interval has a proof root; every proof atom is alias-canonical;
   the alias mapping equals its edge list; every negative rule body predicate is
   in the closure set.
7. The declared `state_hash`, `pointwise_hash`, and `proof_hash` equal the
   recomputed values.

It does **not** re-run the closure, prove that an interval is maximal, prove
that no derivable fact is missing, or check the source text. Those are the
engine's and translator's jobs. A valid-but-smaller closed model is a different
certificate, not a proof of closure completeness.

## Tamper model

Changing a proof step, support span, tier, or rule index fails even when the
embedded hashes are recomputed to match the tampered snapshot. Changing a step
and all hashes into a different *valid* certificate is accepted; that is a valid
alternate proof, not a forgery. The hashes detect accidental corruption and
header tampering; the rule/support checks detect semantic tampering.

## Determinism

- Spans sort by order; aliases, seeds, facts, and roots sort by canonical key.
- Rules preserve order because proof nodes cite rule indices.
- Nodes preserve topological order.
- Support spans/intervals are sorted before writing.
- No timing or machine data is in the snapshot, so two evaluations of the same
  source produce the same bytes.
- `write(parse(write(k))) == write(k)`; the round-trip test covers sign, aliases,
  temporal, subsumption, contradiction, branches, retractions, and closures.
- The reader rebuilds predicate/argument indexes in canonical fact order. Answer
  sets are identical; open-query result ordering after a reload is canonical
  rather than the original insertion order.

FNV-1a remains the v0.1 hash. BLAKE3 would harden collision resistance but is not
needed for the current tamper model; it remains a later format decision. mmap
is deferred until load time is measured as a bottleneck.

## CLI

```bash
rheo-llm rheom examples/sign.rhl -o sign.rheom
rheo-llm check sign.rheom
rheo-llm check sign.rheom --json
rheo-llm examples/sign.rhl -p "sign(bob, treaty)" --json --proof
rheo-llm audit examples/temporal.rhl --json
scripts/bench.sh --facts 10000 --samples 1000
```

`check` exits 0 for a valid certificate and 3 for a malformed, tampered, or
mismatched one. `--json` is compact with stable key order; timing fields vary by
run. `--proof` adds rendered proof trees to query results. `rheo-bench` emits machine, command, commit, hashes, and
p50/p95/p99 nanosecond timings as one JSON object.

## Evidence

- `tests/rheom.rs`: byte-identical round-trips, branch/retraction snapshots,
  tampered rule/span/tier/hash failures, malformed counts, and CLI write/check.
- `tests/smoke.rs`: `--json` proven/unknown results, `--proof`, and stats hashes.
- `tests/audit.rs`: clean and contradictory JSON audits.
- `tests/benchmark.rs`: machine/hash/percentile fields and deterministic hashes.

The reference release benchmark at 10k facts reports
**parse 6.1–9.1 ms, closure 100.6–119.0 ms, open p95 359–474 ns, point p95 554–702 ns** with
stable `state_hash`, `pointwise_hash`, and `proof_hash`.

## Consequences

- R7 is implemented; the remaining ladder items are R4.1 (retrieval/lazy SLG),
  R3.2 (persistent branch sharing), R2 unit propagation, and R6.1 (open-domain
  translator).
- `.rheom` files are git-ignored like other local artifacts.
- The snapshot is a truth ledger, not a timing record: `elapsed_ms` and
  `iterations` are not serialized; a loaded snapshot reports zero timing and
  reconstructs compaction counts from its canonical rules.

## R3.1 follow-up

The `proof_hash` field now carries the canonical structural hash
(`0015-predicate-local-rederive.md`). The `.rheom` line layout is unchanged; a
pre-R3.1 snapshot would fail the hash check by construction. No persisted
snapshots exist.

## R1 NAF follow-up

Rule bodies may carry negative atoms (`0018-stratified-negation.md`). A proof
node stores only positive premises; `check` recomputes stratification, expects
one premise per positive body literal, and verifies each negative atom is absent
from the complex.

## R0 quoted-constant follow-up

Quoted constants with escapes are supported (`0020-quoted-constants.md`). The
line tokenizer keeps a quoted atom or alias term in one field; atom and alias
keys use the canonical quoted encoding. Existing bare-constant snapshots are
unchanged.
