# Creative Writing Shapes — Deferred Proposal

Status: deferred design note (2026-12-16). Not active work. Builds on the
unified finding graph (`tasks.md` §4), shape model, domain packs, and
append-only learning ledger.

## Goal

Make Rheo a grounded program and document generator without hardcoding
document genres or relying on a free-text model in the answer path:

- `generate 4 paragraphs about Clifford math`
- `generate a paper about Clifford math` (where the guide says a paper defaults
  to four paragraphs)

The generator plans from attested findings, binds cardinality from the request
or a guide, renders deterministically, and parses its output back through the
same shape/evidence gates. If the material or shape does not cover a required
slot, it refuses or emits an explicitly hypothetical outline—never invented
facts.

## 1. Blessed Markdown guide of writing shapes

The guide is a blessed pack with a content hash and license, like
`DomainPack`. Human prose explains the shapes; normative content lives in
fenced, machine-readable blocks that a parser reads explicitly. No Rust branch
knows the names `paper` or `paragraph`.

````markdown
# Writing Shapes

Human explanation of the guide...

```rheo-shape paper
slots: title: term, thesis: claim, body: paragraphs, conclusion: claim
requires: body.count >= 1
order: title -> thesis -> body -> conclusion
grounding: every claim slot resolves to a finding span
```

```rheo-shape paragraph
slots: claim: claim, evidence: span*, explanation: claim?
requires: claim.required
order: claim -> evidence -> explanation
```

```rheo-cardinality paper
default: paragraphs = 4
```
````

The guide supplies:

- shape names, slots, slot kinds, optional/required markers
- ordering, cardinality, defaults, and cross-slot constraints
- grounding rules (`claim` maps to a finding; `span` to exact source spans)
- allowed renderers/templates, when any

New genres (`memo`, `lesson`, `RFC`, `theorem-proof-note`) are guide data, not
new code.

## 2. Compile the request into a goal spec

`generate 4 paragraphs about Clifford math`:

```text
Action: generate
Shape: paragraph
Count: 4
Topic: canonical finding key `clifford_algebra`
```

`generate a paper about Clifford math`:

```text
Shape: paper
Slots: body.paragraphs (guide default = 4)
Topic: `clifford_algebra`
```

Counting is a goal binding against the guide's cardinality constraint, not a
hardcoded rule. If the guide declares a paper's default body as four
paragraphs, that default is data; an explicit request can override it when
the guide allows it.

## 3. Plan from findings, not statistical continuation

Resolve the topic in the finding graph:

- canonical term and aliases
- definitions, claims, rules, equations, relations
- conflict status and support
- attached library spans and code findings

Then solve a small deterministic constraint problem:

1. Pick an admitted shape whose slots and cardinality fit the goal.
2. Allocate distinct findings to required slots (claim, evidence,
   explanation, paragraph, section).
3. Verify every required slot has enough support; deduplicate equivalent
   claims.
4. If a required slot cannot be filled, refuse with the missing slot by
   name, or emit an explicitly `Hypothetical` outline—never fabricated filler.

For "4 paragraphs," four supported finding clusters must exist and satisfy the
paragraph shape. With only three, Rheo refuses or returns three with a named
missing-slot receipt.

## 4. Deterministic render and parse-back gate

- Connectives and structural templates come from the guide.
- Factual content comes only from findings.
- Every claim carries span, support, and `Observed`/`Inferred` tier.
- Every sentence traces to a finding or a guide template.

Render deterministically, then run the same reader and shape detector on the
output:

- does the result parse back as the requested shape?
- are required slots present, grounded, and ordered?
- does cardinality match?
- are there ungrounded claims or contradictions?

Failure means refusal or deterministic slot substitution—not an LLM rewrite.

## 5. One law for programs and documents

| Aspect | Program | Document |
|---|---|---|
| Shape guide | architecture/function/guard contracts | paragraph/paper/report shapes |
| Findings | declared contracts, code shapes, tests | terms, claims, laws, spans |
| Slots | inputs, effects, guards, returns | thesis, claim, evidence, explanation |
| Renderer | AST/code emitter | grammar/connective emitter |
| Oracle | compiler + tests + round-trip | parse-back + grounding + guide constraints |

`generate --review` can require both a shape guide and evidence ledger before
emitting. Code generation is stricter because compilation and tests are exact
oracles; document generation needs the guide plus editorial acceptance
criteria.

## 6. Learning better shapes

The guide is the normative target; the corpus teaches variation:

- Read documents through `doc_outline`.
- Extract paragraph/paper units structurally.
- Generalize repeated forms (`claim -> evidence -> explanation`,
  `intro -> body -> conclusion`) via shared LGG.
- Record distinct-source support and held-out utility in the ledger.
- Keep a learned variant only when it passes guide conformance, grounding,
  and answer-quality ablations.
- Bless a variant only by editing the guide; learned patterns remain
  proposals/witnesses until then.

## 7. Hard boundary

Closed-loop synthesis is not statistical fluency. Intent → evidence → shape
unification → deterministic render → verification → ledgered feedback can
produce grounded expository prose and structured programs, but open-ended
style and creativity still need an explicit editorial oracle or human review.
Shape conformance alone is not quality. If the finding graph lacks material or
the guide lacks a shape, refuse by name rather than hallucinate.

## 8. Slices when picked up

1. **Guide pack parser** — explicit `rheo-shape`/`rheo-cardinality` blocks,
   hash, license, blessed provenance, parse errors; tests for shape addition
   without code changes.
2. **Goal compiler** — map generate intent/count/topic to shape key, count
   binding, and finding lookup; tests for `4 paragraphs` and `paper` defaults.
3. **Finding planner** — slot allocation, dedup, cardinality, missing-slot
   named refusals, hypothetical outline; tests for insufficient evidence.
4. **Deterministic render and parse-back gate** — template emission, exact
   citations, shape round-trip, grounding and contradiction rejection.
5. **Shared program/document shapes** — code guide reuses same blocks and
   checker, with compiler/tests as the code oracle.
6. **Learning and curation** — corpus forms generalized via LGG, Pareto-gated
   against guide conformance and held-out grounding, with guide-edit proposals
   in the ledger.

Falsifier: a generated paragraph makes an ungrounded claim; a shape name
requires a code change; a missing slot is filled by invention; render output
does not parse back to its shape; or a learned form is blessed without a
held-out utility gate.
