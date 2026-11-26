# 2026-11-25 — Which single capability makes Rheo reason across a book and a codebase?

## Question

Given that prose translation is the measured blocker, what one capability should
Rheo build next so that a rule learned from a document can be checked against a
real program, with a proof that cites both?

## Evidence

What this session measured, not what it hoped.

**Prose side.**
- Definition selection: 10/10 answered, clean, supported, from 5/10.
- Numeric consistency: two sentence shapes (accrual, deadline), sound, exact,
  cuts to a section; on two real books it finds 2 claims and no contradiction —
  near-silent, not wrong.
- Paraphrase: the translator does **not** collapse it. 53 sentences produce 86
  distinct claim triples; "pure by nature" and "pure in its essence" stay
  separate.
- Anti-unification: 88 rule pairs, **0** valid compressions. The operator only
  weakens, and a monotone fragment cannot compress by weakening.
- States lexicon + interval law: complementary antonymy weeds correctly; the
  state-change rule holds by declaration.

**Code side.**
- Split (extract function) and rename via rust-analyzer: tested end to end,
  gated by `cargo check`.
- Shape report: 2849 functions, 135 skeletons, 2403 residual (~84%). The
  skeletons are trait-impl boilerplate, not mergeable logic.
- Self-repair: 10/10 import mutants, 4/4 structural, all authored by the agent.

**The join.**
- No shared namespace. A code constant and a prose quantity are different atoms
  that happen to share a number.

**The bias.**
- Every fixture was written by the agent. A gate that passes only on the
  author's own wording is an anti-pattern in this very document.

## Constraints

No embeddings, no string similarity, no LLM in the answer path. One algebra, one
ledger. Every claim carries a span and a checkable proof. A refusal is a valid
result. CPU-only. The gate stays green.

## Voices

### Carmack

The join is not a translator; it is **one table and one rule**. A policy
document states a structural obligation — "every public function is tested",
"no function exceeds N lines", "every public module is documented". The code
already exposes the facts through rust-analyzer: visibility, symbol kind, doc
comment presence, test names. The smallest measurable thing is a single
obligation applied to this repository, with a count of violations.

Cost: one claim shape, one declared predicate map, one code-fact extractor, one
rule. No new engine, no new algebra. If it cannot be measured on this repo in a
day, it is the wrong first policy.

Falsifier: a function that has a test and is reported as missing, or one that
lacks a test and is not reported. One false positive kills the extractor.

### Hiley

The whole here is not the book and not the program; it is the **system of
constraints they jointly express**. A rule learned from prose is the implicate
order; the program's facts are one explicate projection of it. Applying the rule
is lawful only when the predicate is *declared* to denote the code fact.
Otherwise the "check" is two laws wearing one name — the exact anti-pattern this
document warns about.

So the object to build is the canonical namespace: `public`, `tested`,
`documented`, `bounded` — each declared once, each with an extractor on the code
side and a phrase shape on the prose side. Policies are then instances, not
special cases. A policy that cannot be mapped to declared predicates must
refuse, not approximate.

Falsifier: a policy that passes only because a predicate name happens to match a
symbol name. The mapping must be explicit and inspectable.

### Data

Every reported violation must cite the **sentence** that states the obligation
and the **line** that violates it. If the phrase "documented" has no declared
mapping to a code fact, the correct answer is "I do not have that information",
not a plausible interpretation. The report must state coverage: how many
obligations were mapped, how many refused.

Falsifier: a fluent policy report with no sentence and no line, or a refusal
count of zero when the document clearly states obligations the system cannot
express.

## Dialectic

**Agreement.** The gap is the join, not the engine. The join is declaration, not
inference. Refusal is part of the result.

**Disagreement.** Carmack wants one policy, one repo, today. Hiley wants the
namespace first, because policies multiply. Data wants the refusal path and
coverage before any violation is reported.

**What settles it.** One policy, end to end, on an *external* document and real
code, with the mapping table visible and the refusal count reported. If the
mapping table is the hard part, Hiley is right. If the extractor is, Carmack is.

## Critique

Both missed the circularity. If the agent chooses the policy, writes the
mapping, and picks the functions, the measurement is again self-referential. The
first instance must use a document the agent did not write — a real
`CONTRIBUTING.md`, a style guide, or a specification the user supplies.

The second risk: this may be a linter, not reasoning. The value is not the
check; it is that the *same obligation* can also be applied to prose claims and
to a second codebase, with one proof and one citation. If it only ever checks
one repo against one rule, it is a script.

## Decision

**Measure.** Build the policy bridge in the narrowest form:

1. Three claim shapes only — obligation (`X must Y`), universal (`every X is
   Y`), definition (`X is Y`) — each with a span and a refusal.
2. A declared predicate map: `public`, `tested`, `documented`, `bounded`, with
   one code-fact extractor per predicate, built on the LSP symbols.
3. One rule instantiated from the document, applied to the code, reporting
   violations with the sentence and the line, plus the refusal count.

Defer: semantic equivalence between prose and code. That needs the translator
and is not measurable this quarter.

## Tasks

- [ ] Parse the three claim shapes from a real policy document; report mapped
      and refused obligations with spans.
- [ ] Extract `public`, `tested`, `documented`, `bounded` facts from Rust via the
      LSP; one function per predicate.
- [ ] Instantiate one obligation as a rule and report violations with both spans;
      gate on a fixture where the violation is known.
- [ ] Falsifier suite: a false positive, a false negative, and an unmappable
      predicate that must refuse.

## Falsifier

The direction fails if, on a real document and this repository, the mapped
obligations produce a violation the author cannot confirm from the cited line,
or if every obligation refuses because no predicate maps. Either outcome means
the join is not yet a reasoning capability.

## Sources

- `docs/brainstorming.md` (method), `docs/whitepaper.md` (fragment and laws).
- Session measurements: definition 10/10; numeric 2 claims on two books; 86
  paraphrases from 53 sentences; 88 LGG pairs, 0 valid; 2849 functions,
  135 skeletons; gate 842/148.
- LSP capabilities used: `documentSymbol`, `hover`, `rename`, `codeAction`.
