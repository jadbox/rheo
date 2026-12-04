# Neon prompt — the prose core (2026-12-03)

Context: `rheo-llm` treats prose as claims `(subject, predicate, object)` with spans. A lossless compaction is sound; a labelled condensation keeps the admitted ledger and reduces the Undivided Universe by 61.7–64.0%. We are trying to compute "the smallest set of distinctions from which the rest is derived" (the core), not the shortest text.

Measured evidence:
- Undivided Universe: 8,318 sentences, 2,546 essential (admitted claim/event/number), 188 claims with `pattern=definition`.
- A spot check: only ~1/3 of those `definition` claims are genuine term definitions; the rest are parse artifacts (`nor`, `important`, `first`, `2.5`) or copular classifications.
- A term-roster + framing filter reduces the core to 36 sentences / 5,359 chars (99.4%), but the kept set is still mixed: "Each phenomenon is an abstraction", "While the atoms are flying apart the wave function is given by (7.20a)", fragment equations.
- The engine has: claims, terms with counts, entities, sparse entailments (identity, definitional subsumption; 1 in 40 docs), no reliable definitional parser on OCR equations.
- The textbook's real laws are equations and term-fixing definitions; OCR breaks both.

Questions (please answer both, concisely):
1. What is the smallest computable object that is honestly a "core" rather than a lexical candidate? Is a term-coverage graph (claims → terms; definitions introduce terms; a core covers the top terms and is closed under definitional support) defensible, or is the only sound answer `Unknown` until a real derivation relation exists?
2. How should we measure it so a 36-sentence candidate sheet is never mistaken for a core? Give a gold-sample design, the metrics, and the falsifier.

Read `docs/whitepaper.md` and `docs/philosophy.md` for the design. Advisory only; we will reproduce any claim in a local gate.
