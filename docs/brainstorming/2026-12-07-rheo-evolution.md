# 2026-12-07 — What next makes Rheo a more powerful agent?

## Question

Which single next capability most increases Rheo's agency — its closed loop of
act → verify → learn on real work — and what measurement falsifies it?

## Evidence

Measured this session and in the standing log:

- **Answer latency (warm):** form retrieval 985ms → 11ms after killing a
  quadratic title scan; single-document cached ask 0.55s wall (WordNet load
  ≈250ms of it); CLI 28-book scope ask 21.3s → 9.5s after parallelizing the
  fold (9.0s at 16 threads); serve bare questions still take ~6.7s via a
  single BM25-winner document path, while the library ledger is one 151MB
  JSON parse on CLI library paths.
- **Agent loop now exists in three languages:** add/modify/check with
  compile+test+revert gates (Rust, TypeScript, Python), preview-first
  appends, contract verdicts on every surface (CLI/chat/MCP, L4.1).
- **Dialogue learning is session-local:** clarification chains accumulate
  cited assertions within a conversation (L4.2 first slice, live-verified),
  but when the session ends the learning evaporates — nothing re-enfolds.
- **Pack machinery exists and is hashed:** `DomainPack` (aliases, terms,
  keys, partitions, rules, bindings) with tamper-refusing parse; `factor`
  and `propose_rule` scan candidates against attested facts with
  counterexample rejection (rules 228–229); one natural closed spec already
  factors losslessly (Koragraph, rule 250).
- **Hard measured boundaries:** natural expository prose derives 0/100 under
  the current rule set (rule 322); identity candidates are 0 with 2,239
  unresolved pronouns in the Bohm book; the candidate class is kept, never
  silently admitted (rules 29/312); paired prose↔code projections are 20
  equal / 0 gaps (rule 20's table).

## Constraints

One complex, one ledger; provenance tiers never upgrade; every admission
precision-gated with a named falsifier; no second execution model; a learned
item must be citable and re-derivable or it does not ship.

## Voices

### Carmack

Position: latency and loop closure beat new cognition. The smallest thing
that ships and can be measured is making dialogue learning *persist*:
session assertions already accumulate correctly — export them as a pack
file, import them next session, measure refusal→answer conversion. Identity
resolution across documents is a research project with a precision cliff;
defer it behind a gold gate. Hold every surface to a latency budget
(single-doc warm ask <300ms p95; form/tool calls <100ms) — a companion that
stalls for seconds is not consulted. Falsifier: budget misses or a pack
round-trip that changes any answer.

### Hiley

Position: the missing movement is re-enfoldment. Answers unfold from the
ledger into the explicate order (chat, CLI, code edits); what the user
teaches in dialogue must enfold back into the implicate order — the pack —
or the holomovement is broken into one-way traffic. The user is not outside
the system: a query is a participatory experiment revealing potentialities
(we already say "a query is an observer idempotent"), and a supplied
assertion is the observer's act, tiered `Declared`, never promoted. Active
information is the right scale metaphor: a two-line pack entry (tiny form)
directs the closure over a gigabyte of cache — small cited form, large
directed activity. Falsifier: a pack that cannot say, per entry, who
asserted it, at which turn, from which span — or an answer whose proof
silently depends on an uncited learned premise.

### Data

Position: companionship claims are downstream of evidence. "Learns from the
user" is only true if conversion from refusal to cited answer is measured
per pack entry, and if a wrong learned premise is detectable and removable
without invalidating unrelated answers. Entity joining without a precision
gold is confabulation with extra steps: a wrong merge is worse than an
honest NoWitness. Abstention quality (named disconnect + coverage) is the
product; speed and learning must not buy answers by guessing. Falsifier:
any learned premise appearing in a proof without its citation, or refusal
conversion claimed without a denominator.

## Dialectic

- **Agreement:** the next capability is closing the dialogue loop —
  session assertions and discovered rules re-enfold into persistent,
  hashed, tiered packs; answers unfold from them on every surface.
  Latency budgets are acceptance criteria, not goals. Identity joining is
  deferred behind a precision gold.
- **Disagreement:** Carmack would defer identity work indefinitely; Hiley
  wants it as the holomovement move (one whole, many documents). Settled by
  evidence gate, not preference: no joining ships until candidate precision
  is measured on an entity gold.
- **What both missed:** the ledger itself is now a latency and size liability
  (151MB single-file JSON). The implicate store needs a projection-aware
  layout (metadata separable from embeddings) before packs compound it —
  a Carmack cost item with a Hiley reading: form organizes activity, and a
  monolith form organizes it badly.

## Critique

The brainstorm's own temptation: "super intelligence" language invites
capability claims the measurements refute (natural-prose derivation is 0%).
The honest unit of progress is not intelligence in the abstract; it is
closed loops on named work (a refusal converted, a rewrite certified, a
contradiction receipted) with denominators.

## Decision

**Accept:** persistent dialogue packs (L4.7) as the next capability.
**Defer:** cross-document identity joining (trigger: entity-candidate
precision gold at or above the claim gates' bar). **Defer:** automated
CEGIS harvesting (already L4.5), tsgo LSP (trigger: stable handshake).

## Tasks

- [ ] **L4.7 Persistent dialogue packs.** Session assertions and
  user-confirmed rules export to a hashed pack file (provenance: asserting
  turn/session, tier `Declared`); import merges into CLI/serve/MCP reads
  with digest verification; removal of one entry removes exactly its
  dependents' answers. Acceptance: a two-session fixture — session 1 teaches
  two premises (refusal converts), session 2 (fresh process) answers from
  the pack alone with both spans cited; tampered pack refuses by digest.
  Falsifier: an answer depends on a learned premise without its citation,
  or conversion is claimed without the session-1 refusal denominator.
- [ ] **Ledger layout split (enabler).** Separate record metadata from
  embeddings so library paths stop parsing 151MB to answer scope questions.
  Acceptance: warm `rheo ls` and library-scope resolution drop below 300ms;
  ledger digest semantics unchanged.

## Falsifier

If, after L4.7, a fresh session shows no measured refusal→answer conversion
attributable to pack entries (denominator published), the learning-loop
claim falls: dialogue would be decoration, and effort returns to latency
and the verifier surface only.

## Sources

- *The Undivided Universe* (Bohm & Hiley), local text: active information
  (form with little energy directing much greater energy), participatory
  experiment/measurement, holomovement (explicate forms sustained by
  unfoldment/re-enfoldment).
- [`docs/philosophy.md`](../philosophy.md): process before objects, active
  information as form organizing activity, memory as active condition.
- Measurements: this session's latency profiles; rules 20, 29, 228–229, 250,
  312, 320–322 in [`log.md`](../../log.md); `tasks.md` Priority 4 (L4.1–L4.5).

## Addendum (2026-12-07, same day)

Sequencing amended by the user: cross-document identity joining follows
L4.7 immediately (as L4.6 in `tasks.md`), retaining the precision-gold
gate as its first step. On soft facts: the substrate L4.7 needs already
exists in-session (extraction with turn citations in `rheo-host::soft`,
accumulation across turns, `Declared` tier with conflict receipts) but is
*not* persistent — assertions are recomputed from client-sent history per
request ("the client's own history is the memory"), are never written to
disk, and the one-shot CLI has no equivalent. L4.7 is therefore the
persistence layer (hashed pack export/import under the existing
`DomainPack` digest discipline), not new learning machinery.

Sequencing amended again by the user the same day: identity joining goes
**first** (renumbered L4.6; persistent packs are now L4.7), retaining the
precision-gold gate as its first step. The falsifier above is unchanged.
