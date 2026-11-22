# 0095 — Checked counterfactuals from a row or a prompt

**Status:** Accepted (2026-11-22, measured).
**Context:** `0094` closed the field residual. The next layer is a counterfactual
answer that an LLM cannot copy: a retracted ledger row, the changed answer, and
a checkable branch record.

## Mechanism

- **Explicit:** `ask --what-if <event-or-claim-id>=false`. The id must name a
  row in the ledger; an unknown id refuses, and `=true` refuses.
- **Prompt:** `If Mipham had not summarized X, who would summarize it?`,
  `Suppose Mipham didn't summarize X; who ...`, `Had Mipham not summarized X,
  who ...`, `What if Mipham had not summarized X? Who ...`, and `Without
  Mipham, who ...`.
  - `split_counterfactual` requires a cue, a comma/semicolon/question boundary,
    a negative hypothesis (`not`, `n't`, `never`) except `without`, and a main
    question.
  - `match_events` extracts the assumption entities, maps the surface verb to an
    attested kind through `cues::forms` (not just a lemma), applies the field
    phrase rule (`Dzogpa Chenpo meditation` is one phrase), and keeps events
    whose roles match every entity.
  - `resolve_pronoun` replaces `it`/`them` in the main question with the
    patient of the retracted event. It never resolves a pronoun from the
    document.
- **Branch:** a clone of the graph minus the retracted event/claim rows. The
  question runs on the base and the branch. The certificate is FNV-1a over the
  document hash, the assumption, the retracted ids, and both answer views.
- **Output:** before/after statuses, rows, `changed`, and the certificate.
  JSON carries `what_if.{assumption,main_question,retracted,changed,before,
  after,certificate}`.

## Measurement

`tests/gold/what-if.tsv`: **12 rows, 12 checked, 12 changed, 0 unsupported**.
Six explicit retractions and six prompt-derived forms across Dune and Atiyoga:

| form | example | after |
|---|---|---|
| explicit | `Who saw Alia?` + retract Jessica | 3 rows, p58 first |
| explicit | `Who did Leto see?` + retract p146 | unknown |
| `if` | `If Duncan had not seen Alia, who would see Alia?` | 3 rows, p12 first |
| `suppose` | `Suppose Jessica had not seen Alia, who ...` | 3 rows, p58 first |
| `had` | `Had Mipham not summarized ..., who ...` | unknown |
| `what if` | `What if Mipham had not summarized ...? Who ...` | unknown |
| `without` | `Without Mipham, who summarizes ...` | unknown |

The suite is **378 tests**; held-out 46/46 (1.00), blind Rust 20/20 (1.00), Dune
30/30, daily 25/25, agent 36/36 citations, 0 false confirmations.

## Residual

- The branch retracts a **reader ledger row**, not an arbitrary ground atom. A
  full Datalog `BranchDelta` with a `.rheom` certificate needs the reader →
  reasoner bridge; this is the next layer, not this one.
- The prompt parser is deterministic and limited to the measured forms. A plain
  conditional (`If it rains, who ...`) is not a counterfactual; a hypothesis
  with no attested event returns `unknown`, not an answer.
- Pronoun resolution is only the patient of the retracted event, only
  `it`/`them`, and only when the patient is unambiguous.
- `Without X` retracts every event of the matrix kind with X in a role; that is
  the broad reading, not a single event.

## Falsifiers

- A retracted id is absent from the base ledger, or an answer row survives on
  it.
- A changed answer has no certificate, or the same input changes the
  certificate.
- A plain conditional is treated as a counterfactual.
- A pronoun is resolved from the document rather than the assumption.
- The 12-row gold loses a row, or a false answer appears.

## Losers

- **A free-form model counterfactual.** The assumption is parsed, not generated.
- **A second store for branches.** The branch is a clone, the certificate is a
  hash.
- **Arbitrary atom retraction now.** That is the reasoner bridge; this slice is
  row-level and honest.
- **Pronoun resolution beyond the retracted patient.** No general coreference.

## Sources

- `rheo-read/src/query/whatif.rs` — `what_if_prompt`, `what_if_with_text`,
  `split_counterfactual`, `match_events`, `resolve_pronoun`.
- `rheo-read/src/bin/rheo-read.rs` — `--what-if`, JSON.
- `src/bin/rheo-llm/ask.rs` — forwarding and profile bypass.
- `tests/gold/what-if.tsv`, `rheo-read/tests/what_if.rs`.
- `docs/decisions/0011-lazy-branch-view.md`, `0024-shared-branch-pages.md` —
  the reasoner branch the next layer should use.
