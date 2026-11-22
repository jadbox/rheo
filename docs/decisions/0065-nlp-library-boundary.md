# 0065 — NLP library boundary: no hand-written English parser

**Status:** Accepted (2026-11-21).
**Context:** The no-roster ledger accumulated hand-written surface rules:
titles, possessives, contractions, common-word lists, pronoun compatibility.
This is the start of an English parser. The engine should consume NLP
candidates, not reimplement English syntax.

## Decision

- Do not extend the hand-written English parser.
- Use **`anno`** (Rust, dual MIT/Apache-2.0) with
  `default-features = false` for NER and coreference candidates:
  `StackedNER` heuristic/pattern fallback and `SimpleCorefResolver`
  (rule-based nine sieves, no weights).
- **No ONNX.** No `ort`, no ONNX Runtime, no native inference dependency in the
  default path. If a model is ever needed, use pure-Rust Candle only after a
  measured recall gap and a separate decision.
- Use **`nlprule`** only for POS/chunking if its LanguageTool data license
  (LGPL-2.1) is acceptable; code is MIT/Apache.
- `candle` (MIT/Apache) is the only model path considered, candidate-only and
  never the default. ONNX/`ort` is rejected.
- Keep the existing pattern grammar for relation frames and definitions. It is
  not a general English parser; it extracts roles and spans.
- Keep the deterministic entity fallback for offline/no-library runs.
- The exact span/identity gate remains the admission authority.

## Evidence

- `anno` 0.14.0: dual MIT/Apache-2.0; with `default-features = false`, heuristic
  NER and rule-based coref work without ONNX, native runtime, or model
  downloads. It emits character spans and entity types.
- The current deterministic no-roster path answers the Dune target
  (`Alia p79`, `Baron Harkonnen p79`, `Stilgar p180`) with 169 admitted
  entities, but its rules are exactly the hand-written parser this decision
  rejects as the long-term path.
- Pronouns are now reported unresolved with candidate IDs; no hand-written
  gender/type resolution remains. `anno::SimpleCorefResolver` is the candidate
  replacement.
- A no-roster target test exists in `rheo-read/tests/query.rs`.

## Boundary

- `anno` candidates → filter (type, repetition, common word, span) → gate.
- No model admission. No network default. No free-form generation.
- If `anno` recall/precision is worse than the deterministic fallback on the
  target, keep the fallback and record the loser.
- If `anno` passes the target, use it as the default no-roster candidate source
  and keep the fallback for reproducible offline runs.

## Falsifier

`anno` misses the target entities, merges a wrong identity, requires ONNX or a
model download for the default path, or its candidate precision is worse than
the deterministic fallback without improving recall.

## Next measurement

Run both candidate sources on the Dune no-roster target:

```text
deterministic: 169 admitted entities, target answers
anno:          entities, mentions, coref clusters, target answers
```

Admit `anno` as default only if the target still answers exactly and the
candidate set is at least as precise on the alias/title fixtures.
