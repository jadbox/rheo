# 0013 — Local-model proposer (R6.2)

**Status:** Accepted (R6.2 model slice, 2026-11-21).
**Context:** The deterministic proposer covers the 12 definitional held-out
records by spelling normalization. A model is only useful if it proposes under
the same evidence gate, and if its proposals are measured separately from the
gate's decisions.

## Model and prompt

- **Model:** `Qwen3VL-8B-Instruct-Q4_K_M.gguf`, llama.cpp build 12110.
- **Hardware:** RTX 4090 Laptop, 16 GB; 4.7 GB model, full GPU offload.
- **Decoding:** temperature 0, seed 42, max 32 tokens.
- **Prompt:** `html5-proposer-v2` — convert the phrase to one lowercase
  snake_case identifier; use the phrase only, not the element name; three
  examples from **dev** values (`flow content`, `embedded content`,
  `where phrasing content is expected`). No held-out target is shown to the
  model.
- **Fixture:** `tests/gold/html5-model-proposals.tsv` — 12 proposals plus the
  model name, SHA-256, prompt version, seed, and date. `cargo test` reads the
  fixture and does not load the model.

Generator: `scripts/propose-html5-model.py`. The model server is started for
the run and stopped afterward; the committed fixture is the evidence.

## Measured result

Command: `cargo test --test model_proposer -- --nocapture`.

```text
R6.2 model: Qwen3VL-8B-Instruct-Q4_K_M.gguf (html5-proposer-v2) proposals=12
            unknown_atoms=12 correct=12 recall=1.0000
R6.2 model gate: accepts=12 correct=12 false=0 precision=1.0000 recall=1.0000
R6.2 model uncovered: records=12 exact=12/12 precision=1.0000 recall=1.0000 f1=1.0000
R6.2 model heldout: positives=68 exact=68/68 refusals=45/45
                    false_accepts=0 spans=106/106
```

- Proposal recall: **12/12**.
- Gate accepts: **12/12** correct, **0** false; precision and recall **1.0000**.
- The 12 previously uncovered records are exact; the 5 undefined terms and the
  40 complex book fields still refuse.
- The full held-out split is **68/68** positives and **45/45** refusals with
  **106/106** spans.
- The 300-record closed translator regression remains green.

## Boundary

The model is a **proposer**, not a truth source. Every candidate passes the
definitional gate; a rejected candidate refuses. The fixture freezes one run so
the test is reproducible without a GPU or a model server. The deterministic
proposer remains the control: on this split both reach 12/12. The model adds no
coverage here; its value is the measured interface for a corpus where spelling
normalization is insufficient.

The next model experiment must show a **proposal-recall gain over the
deterministic control on a harder split**, with gate precision unchanged. A
model that merely matches normalization does not justify a runtime dependency.

## Falsifiers

- A false accept on an undefined term.
- A candidate accepted without a `(predicate, constant)` row in the gate.
- A prompt that leaks a held-out target or the expected clauses.
- A fixture that cannot be regenerated from the recorded model/prompt/seed.
- A model gain that disappears when the gate is removed; the gate, not the
  model, is the authority.

## Consequences

- R6.2 model slice is met; R6.2 is closed for this corpus.
- The deterministic proposer remains the default; the model path is available
  through `translate_with_proposer`.
- R3.2b full branch page sharing remains conditional on an affected-branch
  benchmark.

- R3.2b follow-up: `0014-affected-branch-benchmark.md`.
