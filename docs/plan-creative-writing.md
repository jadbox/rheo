# Creative Writing Shapes — Deferred Proposal

Status: deferred design note (2026-12-16). Not active work. Builds on the
shared `FormSpec` IR, unified model compiler, learned template composition,
form admission gate, form contracts, and append-only learning ledger.

## Goal

Make Rheo a grounded program and document generator without hardcoding
document genres or relying on a free-text model in the answer path:

- `generate 4 paragraphs about Clifford math`
- `generate a paper about Clifford math` (where the guide says a paper defaults
  to four paragraphs)

The generator plans from attested findings, compiles the request and guide into
the same form vocabulary as programs, renders deterministically, and parses its
output back through the same shape/evidence gates. If the material or shape
does not cover a required slot, it refuses or emits an explicitly hypothetical
outline—never invented facts.

## 1. Guide as tracked form data, not a second shape system

The guide is a blessed pack with a content hash and license, like a tracked
`DomainPack`. Human prose explains the shapes; normative content lives in
fenced, machine-readable blocks. A parser compiles those blocks into the same
`rheo_reason::form_spec::FormSpec` records used by concepts, templates, and
learned forms. No Rust branch knows the names `paper` or `paragraph`.

````markdown
# Writing Shapes

Human explanation of the guide...

```rheo-shape paragraph
slots: claim: claim, evidence: span*, explanation: claim?
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: claim -> evidence -> explanation
```

```rheo-shape paper
slots: title: term, thesis: claim, body: paragraph*, conclusion: claim
requires: body.count >= 1
order: title -> thesis -> body -> conclusion
grounding: every claim slot resolves to a finding span
renderer: paper_sections
```

```rheo-cardinality paper
default: body.paragraphs = 4
```

```rheo-renderer paper_sections
atoms: title_block, thesis_block, paragraph_block, conclusion_block
```
````

### Compilation into the shared form IR

| Guide field | Shared representation |
|---|---|
| `rheo-shape` name | `FormSpec.id`, `FormScheme::Composite` |
| `slots` + kinds | `FormSpec.slots` plus guide-side kind validation |
| `requires` | `FormSpec.requires` |
| `order` | `FormSpec.order` phase pairs |
| `grounding` | `FormSpec.obligations` / `guards` |
| `renderer`/atoms | `FormSpec.effects` / `FormBody` atom composition |
| `rheo-cardinality` | guide constraint compiled into plan/time bindings and `FormDemand` |
| guide hash/license | `FormSpec.provenance` / tier (`Observed` for blessed guide entries) |

New genres (`memo`, `lesson`, `RFC`, `theorem-proof-note`) are guide data, not
new code. A guide entry that names an unknown renderer atom, missing template,
or malformed slot kind refuses at compile time by name.

## 2. Compile the request into a form demand

`generate 4 paragraphs about Clifford math`:

```text
Action: generate
Shape: paragraph
Count: 4
Topic: canonical finding key `clifford_algebra`
Demand: slots = {claim, evidence}, effects = {paragraph_block}
```

`generate a paper about Clifford math`:

```text
Shape: paper
Slots: body.paragraphs (guide default = 4)
Topic: `clifford_algebra`
Demand: slots = {title, thesis, body, conclusion}, effects = {paper_sections}
```

Counting is a goal binding against the guide's cardinality constraint, not a
hardcoded rule. The goal compiler constructs a `FormDemand` from shape slots
and renderer effects and binds cardinality from the guide or request. An
explicit count overrides a guide default only when the guide allows it.

The same `FormDemand` matcher that selects concepts/templates for Pac-Man
selects writing shapes: typed slots and effects first; lexical cues are only
fallback ranking.

## 3. Plan from findings, not statistical continuation

Resolve the topic in the finding graph:

- canonical term and aliases
- definitions, claims, rules, equations, relations
- conflict status and support
- attached library spans and code findings

Then solve the same deterministic planning problem as programs:

1. Pick an admitted `FormSpec` whose slots, order, effects, and cardinality fit
   the goal.
2. Allocate distinct findings to required slots (claim, evidence,
   explanation, paragraph, section); deduplicate equivalent claims.
3. Verify every required slot has enough support and every grounding obligation
   is satisfied.
4. If a required slot cannot be filled, refuse with the missing slot by name,
   or emit an explicitly `Hypothetical` outline—never fabricated filler.

For "4 paragraphs," four supported finding clusters must exist and satisfy the
paragraph shape. With only three, Rheo refuses or returns three with a named
missing-slot receipt.

## 4. Deterministic render and parse-back gate

- Connectives and structural templates come from declared renderer atoms
  compiled into `FormSpec` effect bindings.
- Factual content comes only from findings.
- Every claim carries span, support, and `Observed`/`Inferred` tier.
- Every sentence traces to a finding or a declared guide/renderer template.

Render deterministically, then run the same reader and shape detector on the
output:

- does the result parse back as the requested form?
- are required slots present, grounded, and ordered?
- does cardinality match?
- are there ungrounded claims or contradictions?

Failure means refusal or deterministic slot substitution—not an LLM rewrite.
`rheo-code::form_contract` can explain the generated document from the same
matched form obligations used for code; explanations are projected from form
data, not source comments.

## 5. One law for programs and documents

| Aspect | Program | Document |
|---|---|---|
| Guide / forms | architecture, function, guard contracts | paragraph/paper/report `FormSpec`s |
| Findings | declared contracts, code shapes, tests | terms, claims, laws, spans |
| Slots | inputs, effects, guards, returns | thesis, claim, evidence, explanation |
| Renderer | declared code atoms/templates | declared document renderer atoms |
| Oracle | compiler + tests + round-trip + mutants | parse-back + grounding + guide constraints + mutants |
| Contract | `form_contract::explain_program` | same form obligations, document projection |
| Update | `form_heal::heal_form` | same form-level update gate |

A document renderer atom is a declared template like
`timed_window + window_mode_rule`: no raw source in a learned form.
`generate --review` can require both a form guide and evidence ledger before
emitting. Code generation remains stricter because compilation and tests are
exact oracles; document generation pairs the guide with parse-back and
editorial acceptance criteria.

## 6. Learning writing shapes and renderer templates

The guide is the normative target; the model and corpus teach variation through
the same learned-form pipeline as programs:

- **Shape/domain model** — `rheo-host::form_model` compiles shape, domain, and
  structural forms into one `FormCatalog`; writing patterns extracted from
  books arrive as `FormTier::Inferred` forms with source spans/digests.
- **Structural induction** — paragraph/paper sequences induce order forms
  (`claim -> evidence -> explanation`, `intro -> body -> conclusion`) through
  the shared order/transition inducers, not a document-specific learner.
- **Atomic templates** — renderer blocks are declared atoms. A learned writing
  template (`LearnedTemplate`) may compose existing renderer atoms with port
  forwarding or validated constants; raw book prose/source is refused.
- **Admission gate** — every candidate form/template passes the same ordered
  stages: plan match, assemble/render, oracle check (parse-back/grounding for
  documents; compile/tests for code), runtime law replay, and a planted mutant
  (missing slot, reversed order, or ungrounded claim must be killed). Receipts
  record source/generated digests, diff, report digest, mutant counts, and
  refusals.
- **Blessing** — a learned variant is promoted to a blessed guide entry only
  by editing the guide after admission and held-out utility/grounding
  ablations. Learned patterns remain proposals/witnesses until then.

## 7. Hard boundary

Closed-loop synthesis is not statistical fluency. Intent → evidence → form
unification → deterministic render → verification → ledgered feedback can
produce grounded expository prose and structured programs, but open-ended
style and creativity still need an explicit editorial oracle or human review.
Shape conformance alone is not quality. If the finding graph lacks material or
the guide lacks a shape, refuse by name rather than hallucinate.

## 8. Slices when picked up

1. **Guide pack compiler** — parse `rheo-shape` / `rheo-cardinality` /
   `rheo-renderer` blocks, hash and license, and compile into `FormSpec`s in
   `FormCatalog`; tests for shape addition without code changes and named
   parse/refusal errors.
2. **Goal compiler** — compile generate intent/count/topic into a `FormDemand`
   plus cardinality bindings and finding lookup; tests for `4 paragraphs` and
   `paper` defaults.
3. **Finding planner** — slot allocation over typed form slots, dedup,
   cardinality, grounding obligations, missing-slot named refusals, and
   hypothetical outline; tests for insufficient evidence.
4. **Deterministic render and parse-back gate** — renderer atom templates,
   exact citations, shape round-trip, grounding and contradiction rejection;
   reuse `form_contract` for explanation.
5. **Shared program/document catalog** — code and document guides both compile
   to `FormSpec`/`FormCatalog`; code uses compiler/tests/mutants, documents use
   parse-back/grounding/mutants.
6. **Learning and curation** — books induce candidate writing forms/templates
   through `form_model`, `LearnedTemplate`, and `form_admission`; receipts and
   held-out ablation results become guide-edit proposals in the ledger.

Falsifier: a generated paragraph makes an ungrounded claim; a shape name
requires a code change; a missing slot is filled by invention; render output
does not parse back to its shape; a learned writing template contains raw
source; a candidate is blessed without an admission receipt or held-out
utility gate.
