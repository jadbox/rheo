# 0228 — Field views, replayable tableau traces, and learned enfoldments

**Status:** Accepted (2026-12-20).

## Source

Continuation of decision 0227 (the order field) and *The Undivided Universe*:
one carrier, one movement, limited mirrors, and active information as a
counterfactual change in a real projection. No physical claim; the obligations
are exactness, replay, and named refusal.

## Law

1. **Remaining IRs are explicit field views.** `Spec`/`Effect`, `CoreIR`,
   `Complex`, `ProofGraph`, `Outcome`, `OutcomeRecord`, and `LearningLedger`
   lower to content-addressed cells in one `Field`. `Field::absorb` merges
   movements; replay reconstructs the materialization; retraction changes the
   digest. The source IRs remain adapters; no private truth map is added.
2. **A tableau is a strategy over one witness.** The bounded first-order
   tableau emits clause/literal/branch/instance/witness/conflict and
   premise/query/decision steps (capped at 512 with a named truncation marker)
   into field enfoldment cells and the same `Witness`. `Witness::from_field`
   honors retractions; a spliced field fails `Outcome::replay_witness`.
3. **Learned laws are proposals gated by active information.**
   `LearnedRewrite` is portable cell data (law, trigger, replacement, source,
   falsifier). `Field::propose_law` admits it only when a real consumer
   projection digest changes; an unchanged proposal is advisory and leaves the
   field untouched. `Field::retract_law` names falsification and removes all
   cells supported by the law. `evaluate_document_with_field` reads admitted
   rewrites; core contains no benchmark vocabulary or gold lookup.
4. **Conditional disjunction is one general parser law.** `A or, if not, then B`
   lowers to `A ∨ (¬A → B)` (preserving both readings) under
   `RuleId::ConditionalDisjunction`; it is admitted as an enfoldment like any
   other parser law.
5. **Every corpus is a measured mirror.** Full local JustLogic validation is
   reproducible in-process through `rheo-justlogic`; refusals are named. FOLIO
   and ProofWriter gates retain `0 wrong definite` and replay denominators.

## V6 landed slices

- **V6.0:** `rheo-reason::field_views` and `rheo-host::field_view`.
- **V6.1:** tableau trace steps in field `Witness`; `Witness` retraction fix.
- **V6.2:** `LearnedRewrite`, `Field::propose_law`/`retract_law`,
  `LawAdmission`, `evaluate_document_with_field`.
- **V6.3:** `RuleId::ConditionalDisjunction`; FOLIO refusal partition
  26 -> 22, correct 101/204, 0 wrong definite.
- **V6.4:** `rheo-reason::justlogic` + `rheo-justlogic`; full JustLogic
  validation **866/1050 correct, 3 wrong definite, 25 wrong uncertain, 156
  refused**; ProofWriter dev **181/199** open / **199/199** closed; random500
  **457/500** open / **500/500** closed; self-dogfood **6**.

## Falsifiers

- `cargo test -p rheo-reason --lib field_views`
- `cargo test -p rheo-host --lib field_view`
- `cargo test -p rheo-reason --lib first_order` (46 tests, including tableau
  trace, learned rewrite, conditional disjunction)
- `cargo test -p rheo-reason --lib justlogic`
- `cargo test -p rheo-cli --test self_dogfood` (6 tests)
- `cargo run -p rheo-reason --bin rheo-justlogic -- <validate_dataset.csv>`
- FOLIO full validation remains **0 wrong definite**; ProofWriter open/closed
  and random500 replay remain unchanged.
