# 2026-11-21 — Should mathematics be base knowledge?

## Question

Should `rheo-reason` carry arithmetic, algebra, category theory, and time as
*base laws* — ultimately grounded in Clifford algebra — so that any question
involving quantity or logic can be answered?

Test cases named by the requester:

1. `"A triangle has a 90 degree angle, what are the other two angles?"`
2. `"What is 2 * 10?"`
3. `"How fast am I going if I travel 10 miles in an hour?"`

## Evidence

**The fragment is function-free and numeric-free.**
`src/syntax.rs` — `Term` is a constant or a variable. No compound terms, no
numbers, no evaluator. Whitepaper §3: "No equality, no aggregates, no
defaults." `docs/decisions/0050-fizzbuzz.md`: "No arithmetic and no Rust
parser." No `mul`, no `+`, no registers.

**Time is ordinal, not metric.**
`src/syntax.rs:111` — `Interval { start: Span, end: Option<Span> }`;
`contains(as_of)` compares *discourse positions* (`start.order <= as_of`).
There is no second, minute, or hour anywhere. "An hour" is not a span the
ledger can hold. `0044` depends on this: the death process is a half-open
interval of positions, and state change is not contradiction.

**Sorts are labels, not a type lattice.**
`0019` — a sort is a discipline on constants ("a constant is used in exactly
one sort"); there is no product type, no dimension, no unit algebra.

**Clifford geometry was measured and deleted.**
`0004` / whitepaper §9 — parity and associativity passed; the gate failed:

| Measurement | PGA | Numeric |
|---|---:|---:|
| `inside`, 100k points | 341 µs | 158 µs |
| transport, 20k planes | 10.70 ms | 39.96 µs |

The wrapper was not simpler. Standing falsifier: a geometric bridge that is
slower and not simpler is deleted, not kept as decoration.

**Equational reasoning is lab-only.**
`0001` — `egg` (equality saturation) is an experiment, not the runtime.
`Scryer`/Prolog is an oracle. There is no induction, no recursion, no
unification-driven search in the engine.

**Counting exists, arithmetic does not.**
`rheo-read/src/query.rs:48` — `"how many"`, `"most"`/`"least"` count *rows*.
`tasks.md:188` — "No Datalog aggregates in rules; aggregation is a finite
query layer."

**The requester's own source.**
`~/Downloads/books/procress clifford algebra-hiley-paper.pdf`
(arXiv:1211.2107) — Hiley's construction is: primitive **process** → two
groupoids (orthogonal, symplectic) → *by introducing additional structure*,
convert them into Clifford algebras → light-cone structure, Schrödinger/Pauli/
Dirac, the Bohm connection, phase-space shadow manifolds. He does not derive
arithmetic, and he does not claim to. The algebra is entered by a *choice of
added structure*.

## Constraints

- One complex, one ledger, one algebra (`AGENTS.md`, rule 10).
- Every accepted clause has a span; every derived clause has a checkable step.
- `.rheom` `check` verifies the ledger without re-running the closure.
- Soundness before features: a smaller exact fragment beats a larger guessing
  one.
- No abstraction without a consumer; no new role lattice without a query.
- `Observed` never upgrades. A computed value is not an observation.
- No second execution model.

## Voices

### Carmack

Position: the three questions are three different things and only one of them
is worth building.

`2 * 10` is *evaluation*, not reasoning. It is a total function on closed
terms. It needs no rules, no closure, no Clifford: it needs a table of ground
facts and a re-check that recomputes the answer. That is a day of work and it
is exactly the shape the project already has — a producer of facts with a proof
obligation (`0030` translator admission). Build that, nothing else.

`10 miles in an hour` is the *same* function plus a unit. A unit is an
exponent vector over base dimensions (`L¹T⁻¹`); multiplying and dividing
exponents is integer addition. That is a small, closed algebra over ℚ — and it
is *not* Clifford. Compare the cost: a rational type, a dimension vector, one
`rate = distance / time` law, refusal when a unit is missing. Days. A Clifford
base is a dependency, a multivector representation, a canonicalisation problem,
and a second canonical form to hash — and `0004` already measured it losing by
2.2× and 268× on the two predicates it was tried on.

The triangle is the interesting one and it *argues against* the whole plan:
the honest answer is `Unknown`, because the other two angles sum to 90° and
each is unconstrained. Any system that answers "45 and 45" is confabulating.
So the triangle tests refusal quality, not geometric power. If you want a real
geometry gate, ask for `cos(θ) = 3/5` on a 3-4-5 triangle — exact — and refuse
the degree. Degrees are `arccos` of a rational: transcendental. You cannot
make that exact, and pretending otherwise is the confabulation the project
exists to prevent.

Category theory as axioms: no. Composition and associativity are *equations*,
and equality reasoning is the one thing explicitly parked in the lab. The
engine already uses category language as meta-language — functors, projections,
idempotents, a proof DAG, a groupoid for renamings. That is the right use.
Putting it in the data is buying a theorem prover to answer `2 * 10`.

Falsifier for my position: show a quantity question, drawn from a real corpus,
that the rational-plus-dimension stratum answers *wrongly* and a geometric
encoding answers correctly. One instance overturns me.

### Hiley

Position: the ontology, read carefully, supports the *refusal* — and that
should be said plainly, because the requester is reading it as a licence.

My construction begins with process, not with algebra. Before an algebra there
is a groupoid of distinctions; the Clifford algebra appears only when
additional structure is *chosen*. That choice is a representational act, and
every representation is a shadow manifold: it displays some relations at the
expense of others. `0004` is precisely the measurement of what that shadow
costs here. Parity was preserved — the shadow was faithful — and the cost was
still not repaid. A faithful representation that is not simpler has not earned
its place. That is not a defeat of the algebra; it is the algebra being honest
about being a language rather than a ground.

Now the deeper point, and it is the one that settles the question. The
requester proposes: Clifford is the base; algebra, trigonometry, and time are
*derived*. Look at what a derivation would have to be. To obtain the naturals
you need closure under succession — an infinite object from finite premises.
This fragment has no recursion, no induction, no function symbols. It cannot
reach ℕ from any finite set of ground facts, Clifford or otherwise. So the
derivation is not merely expensive; it is *not expressible*. Arithmetic
therefore cannot be a theorem of the base algebra. It must enter as a stratum
with its own decision procedure. That is the honest architecture, and it is
also the one that keeps one law: the base remains distinctions and flux; the
number is a projection of a process onto a measure.

What is *genuinely* Clifford-shaped here, and worth keeping: trigonometry.
The even subalgebra of Cl(2) is ℂ; a rotor is `exp(−Bθ/2)`; sin and cos are
its components; Euler's formula is an identity of the algebra. The requester's
intuition is correct at that level. It is simply the wrong level for a proof
object. Put it in `philosophy.md` as the reason the *distinction* is the
primitive, not the number. Do not put it in the runtime.

Falsifier for my position: an axiom system in *this* fragment — function-free,
no induction — that derives closed arithmetic from a geometric base and yields
proofs short enough to check. I do not believe one exists, and if it does I
will read it with interest.

### Data

Position: the system currently fails the honesty test in **both** directions,
and this is the finding that matters.

Direction one, the triangle: underdetermined, so `Unknown` is correct. The
system passes.

Direction two, `2 * 10`: decidable, exact, and the system refuses. That is not
soundness. That is withholding a truth it could check. Abstention is a result
only when the world is underdetermined; when a closed computation settles the
question, refusal is a *false* abstention and it costs the same trust as a
confabulation. The project's own motto says unknown abstains — it does not say
the decidable abstains.

`10 miles in an hour` is the sharpest test, and it is not an arithmetic test at
all. To answer it I must establish that the ten miles and the hour belong to
the *same* journey. If one sentence says "he drove for an hour" and another
says "the town is ten miles off," the correct answer is `Unknown: no single
journey is attested`, not 10 mph. The arithmetic is trivial; the attribution is
the reasoning. Any evaluator must therefore consume *bound* quantities —
(distance, journey), (duration, journey) — and refuse when the binding is
absent or ambiguous.

Two further requirements, both non-negotiable:

- Units must be attested. "10 miles" and "10" are different claims. A bare
  number with no unit must not silently acquire one.
- The computed value carries a span and a checkable step. `mul(2,10,20)` is
  re-evaluated by `check`; a tampered step fails. Same tamper model as
  `.rheom`.

And one warning about pretraining. A model trained on algebra text will
produce `2 * 10 = 20` with high confidence, and also `7 * 8 = 54` with high
confidence. Confidence is not evidence. If pretraining is used it may only
*propose* the expression — `mul(2,10)` from the surface string — and the
evaluator must decide. That is the existing proposer/gate split, and it must
not be blurred.

Falsifier for my position: a quantity question whose binding is genuinely
ambiguous, where the system answers anyway. One confident wrong attribution
overturns the whole stratum.

## Dialectic

**Agreement (a decision, not a mood).**

All three converge: Clifford algebra is not the base, and cannot be the base.
Hiley because the algebra is entered by a chosen structure and is a shadow;
Carmack because it already lost a measured gate; Data because a derived number
with no citation is a confabulation with extra steps. The strongest form of the
argument is formal, not economic: **the fragment has no induction, so no finite
axiom base — geometric or otherwise — can derive ℕ.** Arithmetic must be a
stratum.

All three also converge that the *triangle* is a refusal test, and the current
behaviour is correct there.

**Disagreement.**

Carmack and Hiley would stop at "keep refusing; it is not the engine's job."
Data refuses that: for `2 * 10` the refusal is a defect, not a virtue. The
missing evidence is a *corpus*: how many real questions in the target corpus are
decidable-but-withheld? If it is one contrived example, Data loses and nothing
is built. If it is a recurring shape, Data wins and the stratum is owed.

**What would settle it.** A 50-item quantity gold drawn from actual documents,
scored three ways: refuse-all (today), evaluator-with-units, and a geometric
encoding. Exactness, false accepts, and latency. That is the same discipline R5
used, and it is cheap because the first two arms are days of work.

## Critique

**What all three nearly missed.** The requester's intuition is not wrong; it is
*level-confused*, and the confusion is productive. Three claims were bundled:

| Claim | Status |
|---|---|
| Trigonometry and rotations are Clifford-algebraic | **True.** Even subalgebra of Cl(2) is ℂ; rotors are `exp(−Bθ/2)`. |
| Arithmetic is rooted in Clifford algebra | **False.** A Clifford algebra is a module over a field; it presupposes ℝ. |
| "Algebraic geometry" | **Conflation.** That is varieties and polynomial ideals. Hiley works in *geometric/Clifford* algebra and non-commutative geometry. Different field. |

The unexamined assumption is that *ontological priority implies engineering
priority*. It does not. The proof object must be minimal, checkable, and cheap;
the ontology may be as rich as it likes. Keeping those two registers apart is
the whole discipline of this project. The engine's *form* is already
Hiley-shaped — distinctions, groupoid renamings, no a priori manifold, evidence
before entity. It pays nothing for that agreement, and it should keep paying
nothing.

**Second unexamined assumption.** "Rules of algebra, category theory, and time
to apply to any question that involves logic." Category theory as *data* is a
request for a theorem prover. Category theory as *meta-language* is already
present and load-bearing: projections, idempotents, the proof DAG as a free
category, groupoids for renamings. The second is the one that works.

## Decision

1. **Falsify:** Clifford algebra as base knowledge. Recorded loser, with the
   formal reason (no induction ⇒ no derivation of ℕ) and the measured reason
   (R5). Not to be revived without a named geometric consumer and a win on
   exactness-parity-plus-cost.
2. **Falsify:** category theory as axioms in the ledger. It stays meta-language.
3. **Accept, with a gate:** a closed **quantity stratum** — exact rationals,
   dimension exponents over base units, `rate = distance / time`, bound-quantity
   attribution, refusal on missing unit or missing binding, `Inferred` tier with
   a basis and a re-evaluable step, `.rheom` check.
4. **Defer:** metric time as a ledger sort. Today time is ordinal and `0044`
   depends on that. A metric duration is a *quantity*, which the stratum above
   supplies; do not touch `Interval`.
5. **Defer:** exact-degree geometry table. Ship cosines first. Degrees only for
   a finite attested table, else `Unknown`.
6. **Reject:** pretraining on algebra text as an engine feature. Permitted only
   as translator/parse gold, measured on held-out parse items, with the
   evaluator as the decider.

Answer to the three questions after this decision:

- `2 * 10` → `20`, exact, `Inferred`, checked.
- `10 miles in an hour` → `10 mph`, exact, **only if** distance and duration are
  attributed to one journey; else `Unknown: no single journey attested`.
- right triangle, other two angles → `Unknown: sum 90°, each unconstrained`.
  If asked for a cosine, `3-4-5` gives `cos = 3/5` exactly.

## Tasks

- [ ] `src/numeric.rs`: exact rational (`i128` pair, canonical), checked
  division by zero, no floats.
- [ ] Dimension vector over base units; unit table admitted with spans; mul/div
  as exponent addition.
- [ ] `rate(distance, duration, speed)` law; refuse on missing/ambiguous
  binding; refuse on missing unit.
- [ ] Emit `Inferred` facts with a `basis` naming the evaluator and a step
  `mul(2,10,20)`; extend `.rheom` check to re-evaluate and fail a tampered step.
- [ ] 50-item quantity gold from a real document; score refuse-all vs evaluator;
  record percentiles and false accepts.
- [ ] Falsifier test: a question with two candidate journeys must refuse.
- [ ] `philosophy.md`: one paragraph — the distinction is primitive; the
  Clifford algebra is the display, not the ground; trig is its even subalgebra.

## Falsifier

The decision dies if any of these hold:

- The evaluator answers a quantity question whose binding is ambiguous (one
  false attribution deletes it).
- On the 50-item gold, refuse-all is within noise of the evaluator, i.e. the
  decidable-but-withheld class is empty. Then Data loses and the stratum is
  deleted as a feature without a consumer.
- A geometric encoding answers a real quantity question exactly, not slower,
  and simpler than the rational stratum. Then Clifford returns — under the
  existing `0004` standing falsifier.

## Sources

- `src/syntax.rs:17` (`Term`), `:111` (`Interval`).
- `docs/whitepaper.md` §3 (fragment), §9 (geometric stratum), §12 (non-goals).
- `docs/decisions/0001` (Datalog choice, `egg` lab-only), `0004` (R5
  falsification, measured table), `0019` (sorts as labels), `0030` (candidate
  admission pattern), `0044` (ordinal death interval), `0050` (no arithmetic).
- `rheo-read/src/query.rs:48` (counting shapes).
- `~/Downloads/books/procress clifford algebra-hiley-paper.pdf`, arXiv:1211.2107
  — process → groupoid → Clifford by added structure; shadow manifolds.
- Proposer/gate split: `0065`.
