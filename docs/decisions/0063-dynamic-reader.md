# 0063 — Dynamic reader baseline: cues, patterns, review

**Status:** Accepted (K2.0/K3/K5 evidence, 2026-11-21).
**Context:** K1 proposed n-gram claims with an exact gate but could not associate
question wording with a relation or bind roles. K2–K5 were planned. The K2.0
measurement came first to avoid building frame mapping without a consumer.

## K2.0 — held-out questions

`tests/gold/dune-dynamic-questions.tsv` — 31 questions over the Dune profile:

- 17 answer, 3 empty, 11 refuse;
- declared paraphrases, role inversions, scope, negation, unknown relations,
  and ownership false friends;
- gold authored from the novel/profile, not by the reader.

```text
dune dynamic: questions=31 passed=31 failed=0
```

Before cue expansion, `who perished?` and `who passed away?` refused. Broad K1
expansion proposed **3358 cues**, including ownership (`own`, `have`, `hold`)
and death false friends (`go`, `pass`, `exit`, `expire`). The admitted lexicon
keeps **43** cues from 13 seeds; review removed the false friends. The profile
names it with `cue_lexicon cues.tsv`.

Query-side role parsing now handles a pre-cue agent: `who does Baron Harkonnen
possess?` → Alia. Negation refuses explicitly. `who owned Alia?`, `who held
Alia?`, and `who had possession of Alia?` refuse.

**Decision:** K2.1–K2.4 (VerbNet frame/role mapping) are deferred. Role binding
was not the measured bottleneck for declared relations. Trigger: a 30+ record
relation/role gold where the surface verb is the event predicate, or a K5
consumer that needs frame proposals.

## K3 — pattern grammar

`rheo-read/src/patterns.rs` emits page/sentence-spanned parses:

- `definition`, `has`, `requires`, `depends_on`;
- `relation_active`, `relation_passive`, with `agent`/`patient` roles;
- `negation`.

Multiple parses are retained. Definition cue verbs are reserved for the
definition pattern; passive verbs are not re-parsed as active.

```text
pattern gold: rows=24 expected=20 actual=20 matched=20 precision=1.0000 recall=1.0000
  definition: expected=3 actual=3 matched=3
  depends_on: expected=2 actual=2 matched=2
  has: expected=1 actual=1 matched=1
  negation: expected=5 actual=5 matched=5
  relation_active: expected=5 actual=5 matched=5
  relation_passive: expected=3 actual=3 matched=3
  requires: expected=1 actual=1 matched=1
```

Real-text parses are candidates, not admissions. The full Dune text with the
default seed verbs produces **2164 parses** (`relation_active` 1394,
`negation` 452, `has` 221, `relation_passive` 63, `definition` 17,
`requires` 13, `depends_on` 4). The review ledger is the gate; candidate count
is not treated as progress.

## K5 — review and profile compiler

`rheo-read --review` reads text, a roster, optional verb extensions, optional
scenes, and a decisions TSV (`accept p1`, `reject p1`). It writes:

- `review.tsv` — accepted/rejected/pending rows with page and quote;
- `coverage.tsv` — accepted/rejected/pending per page;
- `profile.fragment.tsv` — relation lines with cues and roles;
- `events.fragment.tsv` — event attestations;
- `roles.fragment.tsv` — role bindings;
- `narrative.fragment.rhl` — event, kind, page, scene, order, quote, and role
  facts.

The accepted slice is `kill` from “Stilgar had killed Agarves.” Roles are
`patient=agarves`, `agent=stilgar`. Before admission, the base profile refuses
`who killed Agarves?` (`refusal:`, exit 1). Appending the fragments lets `ask`
answer:

```text
$ rheo-llm ask book.txt "who killed Agarves?" --profile profile
  - Stilgar — p1
validation: ok
```

Rejection keeps the ledger row and emits no relation line. Running the same
decisions twice produces the same ledger. Review cost is the proposal/decision
count and pages covered.

## K4 — optional parser/model

Deferred. K2.0 is 31/31 and K3 pattern gold is 1.0/1.0; there is no measured
recall gap that justifies a parser or model. Trigger: a held-out gap that a
local parser/model closes at zero false accepts. No model is in the default
path.

## Gate

- held-out dynamic questions: 31/31, zero false accepts;
- every admitted row has a page; `validation: ok`;
- pattern gold: precision/recall 1.0 per pattern;
- one new relation/event proposed, reviewed, admitted, and answered;
- rejected proposal stays negative evidence;
- full suite: **292 tests**, fmt/clippy clean.

## Falsifier

A dynamic question answers a different entity or page; a false friend is
admitted; a role is inverted; a negation answers positively; a pattern invents a
relation; a rejected proposal reappears; `ask` cannot answer the admitted
relation; the reviewed narrative fails validation.

## Boundary

- Review is per book; no global weights.
- The pattern parser is conservative but candidate-only; real-text precision is
  not a gate until review.
- K2 frame mapping remains deferred; K4 remains conditional.
- No query creates schema or truth.
