# 0043 — Proof-to-text is a projection, not generation

**Status:** Accepted (interface evidence, 2026-11-21).
**Context:** `rheo-llm` needs a voice, but a free-form generator would break the
proof boundary. P2 adds a deterministic sentence surface over proven atoms.

## Law

A sentence is emitted only when all three are present:

1. a proven atom with a proof root (`Answer::Proven`);
2. a lexicon phrase for every non-argument constant in the atom;
3. a source span on the proof node.

Missing phrase, missing span, unknown predicate, or `Unknown` answer produces no
sentence. There is no template fallback, no model call, and no free text.

```text
realize(lexicon, knowledge, atom, root) -> Sentence | RealizeError
realize_answer(lexicon, knowledge, query, as_of) -> Some(Sentence) | None
```

`Sentence` carries the text, the span, the tier, and the proof root. The root is
the query's proof node; the span is that node's fact or rule span.

## Templates

Each predicate has one schema-level template:

- `asserts`: “The text asserts that …”
- `holds`: “In {scope}, …”
- `scoped_claim`: “In {scope}, the text asserts that …”
- `supported_claim`: “The text supports the claim that …”
- `refuted_claim`: “The text refutes the claim that …”
- `grounds`, `paths`, `manifests`, `supports`, `entails`, `refutes`,
  `thesis_claim`, `scopes`, `obscures`: one fixed frame each.

The claim phrase is the exact `asserts` surface, falling back to `holds`,
`supports`, `entails`, `thesis_claim`, or `obscures`. The scope phrase is the
`scopes` surface. The translation lexicon is the phrase lexicon; no second
word list.

## CLI

```text
rheo-llm <file.rhl> --say --lexicon <path> -p "<query>"
```

Proven:

```text
In dzogpa chenpo, the text asserts that the five paths are completed in the
instant realization of intrinsic awareness.  [@src("dz:p50"), inferred]
```

Unknown:

```text
asserts(a,c_despises_virtue)  [unknown]
  missing: asserts(a,c_despises_virtue)
```

Missing phrase:

```text
rheo-llm: no lexicon phrase for `s_dzogchen`
```

The exit code remains 0 proven, 1 unknown, 2 contradiction, 3 error.

## Evidence

`tests/realize.rs` has two gates:

- eight proven queries produce the exact sentence, each sentence's root equals
  the query proof node, and every span is `dz:p50` or `dz:p51`;
- removing `c_five_paths` from the lexicon refuses with `MissingPhrase`; an
  `Unknown` query returns `None`.

The full suite count is in [`tasks.md`](../../tasks.md). The CLI examples above are
the measured output.

## Boundary

- This is a projection over evidence already admitted. It does not test
  grounding; P1 did that and rejected the model.
- The templates are fixed English frames. Paraphrase generation, stylistic
  variation, and multi-sentence answers are out of scope.
- A missing phrase is a refusal, not a reason to improvise.
- `--say` is text output; `--json` remains the atom/proof surface for now.

## Falsifiers

- A sentence with no proof root.
- A sentence with no source span.
- A sentence for an `Unknown` or contradictory answer.
- A sentence that invents a phrase absent from the lexicon.
- A model call inside the realizer.

## Consequences

- P2 is met: the interface can speak, and every sentence is traceable to an atom
  and a page span.
- The model remains a proposer; the proof remains the authority.
