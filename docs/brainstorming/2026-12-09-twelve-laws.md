# 2026-12-09 — Which twelve laws should the complex be stated over?

## Question

Should the reasoning complex be restated as **twelve general laws**, each with a
code projection and a prose projection, and each carrying its measured reach —
replacing the growing per-surface rule lists?

## Evidence

From this session's measurements and the standing laws in `AGENTS.md`:

- The contract checker proves **1,331** two-citation contracts over eight pinned
  crates (10 findings, 382 refusals); the condition organ contributes **102**.
- Callee unfolding removed **19** false findings on glam and works on blind
  crates (2 unfolded proofs on aho-corasick).
- The doc-side judge is refused on four corpora (**1/11, 4/22, 0/14, 4/18**);
  fenced conditions are **2.9%** of contract docs and **3/67** proven.
- The law pack measures reach per corpus and named three laws at zero;
  `layout-code` was **retired as a cut cause** (a fence is a boundary), leaving
  `layout-furniture` as the single unmeasured law.
- Four cue widenings were rejected by the precision/survivor gate; a fifth
  would be fitting, not learning.
- Self-perfection: two structural folds (net −16, −10), 27 features, 0 internal
  duplicate bodies, four measured seams, 141 line proposals and **0 certified**.

## Constraints

1. **One complex, one order, one ledger.** A law that needs a manual sync hook
   between two subsystems is two laws.
2. **Observed never upgrades.** No admission path turns an inference into an
   observation; a user answer is `user_attested` forever.
3. **Unknown abstains with a reason and a next step.** A bare `Unknown` is not
   a result.
4. **Form, not magnitude.** Repetition is one atom with many spans.
5. **No content in the pack.** A pack entry is a shape, an obligation, an
   evidence line, and a reach.
6. **Every gate is measured**, with its denominator beside its success.

## Voices

### Carmack

Twelve is already too many if they overlap. The test is the pack: if two laws
never differ in their reach on any corpus, they are one law. Start from the
twelve, then delete any pair whose reach columns are proportional across the
eleven corpora. And every law needs a cheapest falsifying measurement — not a
philosophical statement. A law about "context" that cannot be measured at a
call site is a slogan.

### Hiley

The twelve are not a list of rules; they are **rungs of one relation**. A
distinction (1) is what a span carries; closure (2) is its flux; equivalence
(3) is the same value seen through another shadow; re-reading (4) is the
invariant of the projection; reach (5) is where the shadow falls. The second
six are the same relation in the opposite direction: a cut is a licensed
deletion (6), context is the whole (7), absence is a value (8), a quantifier is
a domain (9), contradiction is polarity under a scope (10), and the tiers (11)
and the typed unknown (12) are the epistemics. If the twelve cannot be projected
onto one another, they are not twelve laws; they are twelve preferences.

### Data

I can check three of them today, and I will not certify the rest.

- (1) a claim without a span: the contract proofs cite two sides, and a refusal
  cites its cause. Checkable.
- (11) tiers: the pack contains no content, and a clarification answer never
  becomes `Observed`. Checkable.
- (12) unknown: every audit surface names a cause and a next step.

The rest are **hypotheses with falsifiers**, not laws. Law (7) has a measured
negative: caller guarantees are **0/325**. Law (3) is exact on 1,206 bodies but
only 39 statement-count reductions. Law (9) is 4/18 on the code-shaped gold.
Do not call them laws until their falsifiers have been run; call them the
**twelve laws we intend to prove**, and publish the ones that fail.

## Dialectic

**Agreement.** A small set of general statements is better than per-surface
lists; each must have a code projection, a prose projection, a reach, and a
falsifier; the pack is the right carrier.

**Disagreement.** Carmack wants recombination by reach before adoption; Hiley
wants the twelve as projections of one relation; Data wants only three called
laws and the rest named hypotheses.

**What settles it.** A decomposition test: for every pair, do their reach
columns differ across the eleven corpora? If a pair is proportional everywhere,
merge. That is measurable and it is the only honest way to keep the number
small.

## The twelve (draft)

| # | Law | Code projection | Prose projection |
|---|---|---|---|
| 1 | **A claim is a distinction with a span** | every proof cites doc + body | every clause carries its sentence span |
| 2 | **Closure is the only inference** | one Horn fixed-point over facts; proofs are DAGs | the same closure over clauses; no second model |
| 3 | **Equivalence is value, not spelling** | a rewrite keeps the value and improves the measure; the key is canonical | a paraphrase keeps the claim; a spelling loss is declared |
| 4 | **A projection must re-read** | explain → project → explain returns the key | a rendered sentence projects back to the same clause |
| 5 | **Reach is measured, not assumed** | the pack's per-law reach | the same reach table for cut laws |
| 6 | **A cut needs a licence** | a rewrite needs its covering test/oracle | a deletion needs an unchanged ledger or an entailed claim |
| 7 | **A condition is judged in context** | own guards ∧ callers' guarantees ∧ callees' contracts | a claim is judged against the operation's whole inquiry |
| 8 | **Absence is a state** | `None`/`missing` is explicit, never a default | "no X" is a claim about presence, not silence |
| 9 | **A quantifier binds a domain** | any/all over a collection | any/all over the elements a sentence names |
| 10 | **Contradiction is scoped polarity** | same subject+predicate, opposite sign, same scope | state change is an interval, not a contradiction |
| 11 | **Tiers never upgrade** | Observed/Inferred/Candidate/UserAttested | the same tiers on every clause |
| 12 | **Unknown is a typed step** | a refusal names the missing link and Lookup/Probe/Question | the same refusal in prose |

## Critique

What all three missed: **twelve laws are not yet a system unless their
composition is stated.** Laws 1–5 are the forward projection (observe, close,
equate, re-read, measure); laws 6–12 are the reverse (cut, contextualise,
represent absence, quantify, contradict, label, abstain). The composition is the
motto: one complex, two projections. Without a stated composition, the twelve
are a table; with it, they are one law with twelve faces — which is what Hiley
asks and what Carmack can measure.

Unexamined assumption: that reach is comparable across laws. A contract proof
and a cut sentence are not the same unit. The pack should carry the **unit** with
the reach (`proofs`, `sentences`, `bodies`), or the columns are incommensurable
and the merge test is meaningless.

## Decision

**Accept as a draft with three certifications and nine hypotheses.** Laws 1, 11,
and 12 are certified by current gates. The other nine are the intended laws,
each with a falsifier; none is called a law until its falsifier has been run.

Add to the pack: a `unit` field beside `reach`, so the merge test compares like
with like.

## Tasks

- [ ] Add `unit` to `LawEntry` (`proofs`/`sentences`/`bodies`) and re-render the
      pack; the merge test refuses mismatched units.
- [ ] Run the pairing test over the eleven corpora: any two laws whose reach is
      proportional everywhere merge into one.
- [ ] Certify or falsify law 7 (context): the caller-guarantee corpus at 0/325
      is the standing falsifier.
- [ ] Certify or falsify law 9 (quantifier): the code-shaped 4/18 is the
      standing falsifier.
- [ ] Record the loser: the four cue widenings rejected by the gate are the
      evidence that law 9 cannot be reached by fitting.

## Falsifier

The draft is wrong if a thirteenth law is needed to compose the twelve, or if
two of the twelve have proportional reach on every corpus (they are one law), or
if a law called certified here fails its gate.

## Sources

- `docs/whitepaper.md` (the standing laws), `AGENTS.md` (the measured rules).
- This session's runs: contract corpus 1,331; organ 102; fenced 67/2,344,
  3/67; ablations 1/11, 4/22, 0/14, 4/18; pack digest `69e7bba438551d2e`;
  self-simplify 141/0/101/40/17.
