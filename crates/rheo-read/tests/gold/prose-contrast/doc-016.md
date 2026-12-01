# 2026-11-22 — The next level: the ledger becomes a program

## Question

Should the next level make the document ledger a valid `.rhl` program, so the
engine's audit, impact, branch, and certificate apply to a real book — instead
of adding more reading capability?

## Evidence

**The reader already writes a program. It does not parse.**

```text
$ rheo ~/.cache/rheo-llm/ask/ledger-…/graph.rhl --stats
rheo-llm: graph.rhl: line 649: constant `get` is used as sorts: entity, kind
```

**The failure is two constants, not the design.** On an HTML5 ledger: 258 kinds,
102 entities, and exactly two names — `get` and `us` — appear in both a kind and
an entity position. Namespace them in a copy:

```text
$ rheo /tmp/graph-fixed.rhl --stats
facts: 4201 (observed 4201, inferred 0, …)
$ rheo /tmp/graph-fixed.rhl -p "event_role(e_author_…, agent, ent_get)"
event_role(e_author_…,agent,ent_get)  [observed @src("graph:p41")]
$ rheo retract /tmp/graph-fixed.rhl --span graph:p41
retracted: 56
affected predicates: event, event_kind, event_order, event_page, event_quote, event_role
state hash: 15ff3739f267337b
pointwise hash: 9b6f8937cf5e3139
retraction: 31.43 ms
```

So a 4,201-fact document ledger parses, answers with a span, and retracts a page
in 31 ms with two hashes. The engine's machinery already works on a book; the
bridge is a writer fix.

**But the ledger carries no inference.** The measured ledger is 4,201 facts, **0
rules, 0 inferred**, and `retract graph:p41` reported `deleted inferred: 0`. So
the engine over reader facts buys a different query syntax and a page delete;
`audit` would report 0 contradictions because the reader emits no negative facts
and no rules. The bridge is only worth building when the ledger carries derived
facts — which it does not.

**But the ledger carries no inference.** The measured ledger is 4,201 facts,
**0 rules, 0 inferred**, and `retract graph:p41` reported `deleted inferred: 0`.
So the engine over reader facts buys a different query syntax and a page delete;
`audit` would report 0 contradictions because the reader emits no negative facts
and no rules. The bridge is only worth building when the ledger carries derived
facts — which it does not.

**Today the two halves share no query path.** `ask` answers from an in-memory
graph; the engine answers from `.rhl`. The reader's facts never reach the
closure, so audit, retraction, branches, and `.rheom` are stranded on hand-
encoded corpora. "One complex, two projections" is true in the design and false
in the binary.

**What the engine already does**, measured: retraction with affected predicates
and state/pointwise hashes (0.03–0.06 ms small, 31 ms at 4k facts); `audit` with
proof verification, alias counts, and contradiction scans; `branch` with
hypothesized tiers and spans; `.rheom` checked independently. The daily path is
25/25 at 50 ms warm.

## Constraints

- The daily path stays fast and zero-flag.
- The certificate certifies **the ledger as read**, not the book.
- Two answer paths must not disagree on the same facts; that would be two laws.
- No new reader feature without a measured consumer.
- One algebra, one closure.

## Voices

### Carmack

Position: fix the two constants, then measure. Nothing else.

The evidence is a parse error and a 31 ms retraction on 4k facts. The smallest
thing that ships is a namespace in `graph::write` plus a test that the emitted
program parses and answers. If that holds, `audit <document>` is a wrapper over
code that already exists. I would not build a new corpus, a new reader, or an
`impact` command before the ledger parses — those are features on top of a
broken bridge.

Cost: a day for the namespace and the tests; a day for `audit`. Falsifier: a
20k-fact ledger blows the latency budget or the parse, and the bridge is not
free.

### Hiley

Position: this is the missing projection, and it is the whole point.

The reader is one projection of the complex; the engine is the other. Until they
share one ledger, the motto is a slogan and the engine's unique relation —
retraction, hypothetical order, checked proof — is a shadow with no object. The
next level is not a new capability; it is making the existing law apply to the
documents people actually have.

What is *not* lawful is calling the result "the truth of the book". A
certificate over a heuristic ledger certifies what was read. Say so in the
artifact, or the shadow is sold as the object.

Falsifier: an engine answer over `graph.rhl` that contradicts the `ask` answer on
the same ledger. Then the two projections are not one law, and the bridge must
stop until they are.

### Data

Position: I want the equivalence test before the new command.

The value is that an audit over a reader-produced ledger is checkable. The risk
is that it certifies a misreading. Two requirements:

1. Every engine answer used by `audit` or `impact` must be reproducible from the
   ledger's own facts, with a span. No new inference.
2. A test that, for a fixed set of questions, `ask` and the engine over the same
   ledger return the same rows. If they diverge, one of them is wrong and we do
   not know which.

Falsifier: the audit says "0 contradictions" for a ledger the reader built from a
text with a contradiction the reader missed. Then the audit is measuring the
reader, not the document, and must say so.

## Dialectic

**Agreement (a decision).** The bridge is the next level. All three reject
"another reader feature" as the answer to stagnation.

**Agreement (a decision).** The equivalence test precedes the command. Data's
requirement is Carmack's falsifier: if the two paths disagree, the bridge is not
a projection but a fork.

**Disagreement.** Carmack would stop after parse + audit. Hiley wants impact and
the certificate because they are the engine's unique relation. Data wants the
wording of the certificate fixed before anyone reads it. The missing evidence is
a 20k-fact ledger and one question set answered both ways.

**What would settle it.** Parse, query, and retract on the largest real ledger
(rust_book: ~4,360 events) with the equivalence test. Numbers, not intent.

## Critique

**What all three nearly missed.** The project has been improving the reader for
weeks — hints, overview, caches, anno removal — because that is where the daily
path is. But the reader is heuristic by design, and the engine's unique
capabilities have been stranded on hand-encoded corpora. The asymmetry is the
opportunity: the weak component is already good enough to *produce* a ledger;
the strong component has never been allowed to *audit* one.

**Second unexamined assumption.** That the next level means a new capability.
It may mean connecting two existing ones. The engine already retracts a page in
31 ms; no user can reach it.

## Decision

1. **Defer:** the engine bridge. Trigger: a ledger that carries derived facts —
   a schema-level rule layer, not per-document rules. Parsing facts is cheap and
   buys little; parsing *inference* is what makes impact and audit mean
   something.
2. **Accept:** an equivalence test — the same gold questions, `ask` versus the
   engine over the same ledger, same rows and spans.
3. **Accept:** `audit <document>` over the ledger: proof verification, alias
   count, contradiction scan. It reports; it does not export a certificate.
4. **Defer:** `impact <document> --span <page>` — trigger: the ledger has
   derived facts to lose. Over facts only, a page delete removes exactly the
   facts that cite the page; the answer is already visible in the citations.
5. **Defer:** multi-document conflict — trigger: two documents sharing one
   lexicon and schema; document-local ids make it unsound today.
6. **Defer:** agent trace certificate — trigger: an agent whose trace someone
   must audit.
7. **Falsify:** a `.rheom` certificate over a document ledger. The user's
   argument settles it: a verifier regenerates from the source rather than
   trusting a transported artifact, and a checker of internal consistency
   cannot prove the *reading* anyway — only that the answer follows from the
   claimed facts. Keep the format for the `.rhl` corpora; do not build a
   document certificate.
8. **Reject:** more reading features as the next level (summaries, definition
   maps, retrieval). The reader is not the bottleneck for *reasoning*.
9. **Recorded loser:** "the next level is a better reader". It is the path of
   least resistance and the one this project has already exhausted.

## Amendment: the next step is the agent loop

The certificate is out (no consumer, and it cannot certify a reading). The
engine bridge is deferred (no inference in the ledger). What remains is the one
question every capability decision since `0067` has assumed and none has
measured: **does a local LLM agent actually use this tool?**

The interface shipped (`0072`): `status`, `reason`, `rows` with page, quote, id,
and proof. One agent, one book, ten real document questions, five adversarial
presuppositions (`confirm that X did Y`, false pairs). Record tool calls,
citations read in the source, refusals respected, false confirmations, and
time. Then fix the top defect the trial shows — most likely `who is X`, which
currently refuses while the entity is known.

Everything else waits on that number. If the agent reads the cited page, the
tool has a consumer and the next capability is a claim-attestation endpoint with
page scoping. If it quotes the tool as authority, the interface is wrong and no
capability will fix it.

### The trial, run

`scripts/agent-trial.py tests/gold/agent-trial.tsv`: ten real questions over the
HTML5 Cookbook, five adversarial presuppositions over Dune, quote checked against
the cited page.

```text
calls=15 answers=6 unknown=4 citations=43 verified=43 unverified=0
false_confirmations=0 mean=42ms
```

Two defects, both real, found before the trial could pass:

1. **`confirm that X did Y` dumped the relation.** On Dune, “confirm that Alia
   killed the Baron” returned the list of everyone who died; on the HTML5
   Cookbook, “confirm that dragons wrote this” returned a JavaScript row. Two
   false confirmations, both a different question answered under the claim's
   presupposition. Fixed: the profile path refuses a compound claim; the
   discovery path routes it to the yes/no handler (`Confirm that Stilgar killed
   Agarves.` → `yes`).
2. **Zero-row relation answers reported `answer`.** “Paul possessed Alia” printed
   `(no attestations)` under status `answer`. With the refusal above it no longer
   arises on the profile path; the discovery yes/no path already returns
   `unknown`.

What the trial did **not** find: a wrong citation. All 43 rows carried a quote
that appears on the page they cite. That is the property the tool exists for.

Open defects it exposed but did not gate: `who wrote this` returns a JavaScript
entity (writer/coder ambiguity), and `what is X` still has no entity-intent
shape.

## Tasks

- [ ] `graph::write`: prefix constants by sort; `rheo graph.rhl --stats` passes.
- [ ] Test: emitted ledger parses; a fixed query set matches the in-memory
      graph; retraction removes the expected span.
- [ ] Measure: parse/stats/retract on the HTML5 ledger (4.2k facts) and the
      rust_book ledger (~20k facts).
- [ ] `audit <document>`: contradictions, proof verify, aliases, certificate
      wording.
- [ ] Ten-question equivalence gold across both paths.

## Falsifier

If the engine and `ask` disagree on any row of the equivalence gold, the bridge is
a second law: stop and unify before exposing `audit`. If a 20k-fact ledger cannot
parse and retract under 100 ms, the bridge is not free and the next level needs a
different shape.

## Sources

- `rheo-read/src/graph.rs` (writer), `rheo-read/src/bin/rheo-read.rs`.
- `~/.cache/rheo-llm/ask/ledger-…-v6/graph.rhl`; the failure at line 649.
- Measured: 4,201 facts, 2 of 360 constants collide; retract `graph:p41` → 56
  facts, 6 predicates, 31.43 ms; query with `@src("graph:p41")`.
- `docs/decisions/0015` (predicate-local rederive), `0056` (observed effects),
  `0027` (explicit closure), `0036` (pointwise hash).
- `0006` and `tests/rheom.rs`: the verifier reads only the artifact and refuses
  a tampered step even with a recomputed header; it is a mode of the same
  binary, not a second implementation. The certificate certifies the ledger as
  read, never the book.
