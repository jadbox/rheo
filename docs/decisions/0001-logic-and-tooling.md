# 0001 — Logic fragment and tooling

**Status:** Accepted for v0.1 (2026-11-20).
**Context:** A recommendation to build on `clifford`/`nalgebra`, `egg`, and
`scryer-prolog`, mapped onto Bohm & Hiley's implicate/explicate order.

## Decision

The core stays a **Datalog-shaped fragment** with a proof DAG:

- function-free, range-restricted rules;
- positive and stratified-negative bodies; negative cycles rejected (`0018`);
- strong negation in facts for explicit contradiction;
- mandatory source spans;
- validity intervals over the discourse span order;
- bottom-up closure (semi-naive in R1) plus tabled queries;
- every derived atom carries a checkable certificate.

It is not full Datalog yet, and it is deliberately not Prolog. The syntax is
`.rhl`, a small Prolog-inspired surface with `?variables`, no cut, no
`assert/retract`, no function symbols, and `@src("...")` on every clause.

## Why Datalog

| Property | Datalog | Prolog | ASP | egg |
|---|---|---|---|---|
| Termination | Guaranteed function-free | Not guaranteed | Guaranteed (finite grounding) | Rewrite system dependent |
| Closure | Least fixpoint | SLD search | Answer sets | Equality saturation |
| Provenance | Easy to carry per derivation | Needs meta-interpretation | Needs meta-programming | Not a truth notion |
| Retraction | Counting/DRed/rederive | `retract` is not logical retraction | Re-solve | Not applicable |
| Determinism | Canonical order | Search order dependent | Solver dependent | Extraction order dependent |
| Translator target | Small grammar, easy to constrain | Large, ambiguous | Larger | Not a logic syntax |

Datalog gives the four things the project needs: exact closure, provenance,
retraction, and a checkable proof. It is also the easiest target for a
grammar-constrained translator, and a refusal is a first-class outcome.

The cost is expressiveness: no nested terms, no defaults, no aggregates, no
equality axioms. That cost is accepted for v0.1. Reify events; refuse the rest.
If the book fragments show that defaults are central, evaluate **ASP** as an
extension (answer sets, choice rules, aggregates) before considering Prolog.

## Evaluation of the recommendation

### 1. `clifford` / `nalgebra` for the implicate order

Partially right, but already covered.

- `rheo-algebra` owns the one GA layer: `Cl4_0`, `Pga3`, `Bivector4`, `Rotor4`,
  `Idempotent`, `FiniteGroupoid`, `Adjacency`, `CsrMatrix`, `ChainComplex`.
  The new project consumes it by path.
- `rheo-algebra` already has optional `clifford` (reference), `nalgebra`
  (small dense), `faer` (dense), and `sprs` (sparse) features. Adding a second
  GA stack here would create two algebras and two notions of a blade.
- `nalgebra` is a matrix library, not a geometric algebra. Representing
  multivectors as dense matrices hides grade structure and costs more.
- `ganja` is primarily a JavaScript library; it is not a Rust dependency.
- The implicate order is not a multivector store. It is the whole complex and
  its closure; the explicate order is a query/observer at a span. The symbolic
  projection is `Q = 0` (incidence/exterior), the geometric projection is
  `Q = g` (PGA/Cl). This is already the whitepaper's two-projection design.

**Decision:** no new GA dependency. Use `rheo-algebra`. If a GA operation is
missing, propose it upstream in `dzog3d`, measure it there, and keep the
graphics gates green.

### 2. `egg` for dynamic rewrite and "enfolded representations"

Interesting, but not the core.

`egg` is an equality-saturation library: it holds many equivalent terms in an
e-graph and extracts a canonical form. That is excellent for algebraic
simplification and for exploring a space of equivalent forms. It is not a
logical inference engine:

- it preserves **equality**, not **truth**;
- it has no negation, intervals, provenance, or proof certificate;
- its rewrite rules are equations, not Horn rules with variables and joins;
- extraction chooses a form by cost; it does not explain why a fact holds.

The metaphor "hold many enfolded representations, extract the explicate form" is
attractive, but it is a metaphor. An e-graph does not model active information,
and equality saturation is not deduction.

**Decision:** evaluate `egg` as a bounded **lab experiment** for term
canonicalization (R2) and geometric identities (R5), behind a feature flag. It
may not enter the default reasoner. Gate: the closure hash is unchanged, and it
beats the hand-written hash-consing/subsumption on node count or time. If it
does not, record the loser and delete the experiment.

### 3. `scryer-prolog` for presheaf/dialectical logic

Not the engine.

- Scryer is a full Prolog system: function symbols, SLD resolution, cut,
  assert/retract. Those are exactly the properties the fragment excludes.
- It does not provide provenance-native retraction, canonical state hashes, or
  machine-checkable proof certificates.
- "Non-commutative symbolic terms" in Prolog are just first-order terms; Prolog
  is not a non-commutative algebra and does not natively do presheaf logic.
- A full Prolog runtime is a second execution model and a large dependency.

**Decision:** use Scryer (or another ISO Prolog) only as a **differential test
oracle** on small function-free programs: same facts/rules, compare the ground
closure. It is not a dependency and does not ship. A mismatch is a bug in our
engine or a documented fragment difference.

### 4. "Presheaf logic (which Hiley uses)"

I do not find a presheaf formalization in Hiley's 2012 paper *Process,
Distinction, Groupoids and Clifford Algebras*. It uses Clifford algebras,
groupoids, and process. Presheaf/sheaf semantics is a separate categorical-logic
tradition (topos theory, categorical logic), and the attribution should be
treated as unsupported until a specific passage is cited.

If the project later needs contextual reasoning, a **sheaf over discourse
spans** is a legitimate design: contexts are intervals, local sections are fact
sets, restriction maps are interval intersections, and gluing is consistency.
That is a future experiment, not a Hiley requirement and not a v0.1 dependency.

### 5. "Active information → egg"

Active information is a form/guidance concept: the form of a field organizes a
larger activity without supplying all its energy. `egg` is term rewriting. The
mapping is a metaphor, not an implementation. In the reasoner, the analogue of
"form organizes activity" is the rule/closure structure, not an e-graph.

## Experiments and gates

| ID | Experiment | Gate | If it fails |
|---|---|---|---|
| E1 | `egg` vs. hand-written hash-consing/subsumption on 10k clauses | Closure hash unchanged; node reduction or time improves | Record the loser; do not add `egg` |
| E2 | Scryer vs. our closure on 20 small function-free programs | Ground closure matches on every program | Fix the engine or document the fragment difference |
| E3 | `rheo-algebra` PGA vs. numeric baseline on blocks world + room | Answer parity; associative transport; ≥2× faster or simpler | Delete the geometric feature |
| E4 | ASP (clingo) vs. our fragment on a defaults fixture | Expresses the case without losing provenance or determinism | Defer defaults; keep `Unknown` |

E1 and E2 are lab experiments, not product dependencies. E3 is the existing R5
gate. E4 is deferred until a real defaults corpus exists.

## Consequences

- The translator targets a small grammar; refusals are expected and measured.
- The engine stays small, deterministic, CPU-only, and dependency-light.
- There is one algebra (`rheo-algebra`) and one execution model (Datalog +
  proof DAG), not two.
- The friend's useful idea — hold multiple equivalent forms before extracting —
  is kept as an **experiment** in canonicalization, not as the ontology.

## References

1. Abiteboul, Hull, Vianu, *Foundations of Databases* (1995).
2. Willsey et al., *egg: Fast and Extensible Equality Saturation* (POPL 2021).
3. Scryer Prolog: <https://github.com/mthom/scryer-prolog>.
4. Gelfond & Lifschitz, *The Stable Model Semantics for Logic Programming*
   (1988); ASP/clingo.
5. Hiley, *Process, Distinction, Groupoids and Clifford Algebras*
   (arXiv:1211.2107); Bohm & Hiley, *The Undivided Universe* (1993).
6. `../dzog3d/crates/rheo-algebra` — the one GA layer.
