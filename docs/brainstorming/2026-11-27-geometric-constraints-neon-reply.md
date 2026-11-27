**Plain verdict:** **The symbolic fold (`Q = 0`, function-free Datalog + proof DAG) is the right algebra for logic, and Clifford/PGA geometry belongs strictly to a constraint domain adapter — not to a "geometry of logics."**

| Classification | Verdict | Why |
|---|---|---|
| **(b) New inference law** ("Clifford geometry of logics") | **Impossible (formally rejected)** | Fails on canonical metric $Q$, directed non-invertible entailment, and lattice idempotence. |
| **(c) Domain adapter** (exact geometric constraint solver plugged into `rheo-reason`) | **Sound & strictly stronger than function-free Datalog on spatial/kinematic constraints** | Function-free Datalog cannot construct derived intersections or transport continuous frames; an exact rational solver can, with checkable certificates. |
| **(a) Representation change** (PGA vs. direct exact linear algebra inside (c)) | **Algebraically equivalent; unconfirmed until measured** | Exact $\mathrm{Cl}_\mathbb{Q}(3,0,1)$ proves no theorem that homogeneous linear algebra over $\mathbb{Q}^4$ + $\mathrm{SE}(3)$ cannot. Admissible only if a specialized implementation beats the direct baseline on a measured gate ([0004-geometric-bridge-falsified.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0004-geometric-bridge-falsified.md), [whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L1778)). |

---

## Question 1 — Is there a formally sound Clifford/PGA construction for constraints, with a proof object?

Split the question into the two claims conflated by the thesis: **(1A) general rules/constraints ("geometry of logics")** and **(1B) spatial/kinematic equality constraints over a metric domain**.

### 1A. Why the general "geometry of logics" construction is impossible

To put arbitrary rules or constraints into a Clifford algebra $\mathrm{Cl}(V, Q) = T(V)/\langle v \otimes v - Q(v)\cdot 1 \rangle$ with reflections, rotations, and translations, **four independent steps fail**:

1. **No canonical vector space $V$ or quadratic form $Q$ (impossible step 1 — metric obstruction).**
   - Reflections $x \mapsto -u x u^{-1}$ require invertible vectors ($Q(u) \neq 0$); rotations in $\mathrm{Spin}(V, Q)$ require a non-degenerate sub-metric; PGA translations require a distinguished degenerate direction $e_0$ ($Q(e_0) = 0$) orthogonal to a Euclidean bulk ($Q(e_i) = +1$).
   - Arbitrary rules (HTML5 content models, Rust borrow checks, Dzogchen scope rules) have neither vector addition ($0.5\,R_1 - \sqrt{2}\,R_2$ is undefined) nor a canonical quadratic form $Q$.
   - Setting $Q \equiv 0$ collapses $\mathrm{Cl}(V, 0)$ to the exterior algebra $\bigwedge V$, where $v^2 = 0$ for every vector: **no vector is invertible, so reflections, rotations, and translations cease to exist**.
   - Inventing $Q$ from frequencies, weights, or learned embeddings violates "form, not magnitude" and the standing prohibition on embeddings/similarity in the answer path ([whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L15-L19)).

2. **Group actions are invertible; entailment and constraint tightening are directed (impossible step 2 — irreversibility obstruction).**
   - Reflections, rotors, and PGA motors form a group ($\mathrm{Pin}$ / $\mathrm{Spin}$ / $\mathrm{SE}(3)$): every action $M$ has an inverse $M^{-1} = \tilde{M}/(M\tilde{M})$.
   - Logical entailment $\vdash$ and constraint tightening ($C_1 \cap C_2 \subseteq C_1$) form a directed preorder / proof DAG, not a groupoid: knowing $B$ from $A, (A \to B) \vdash B$ does not invert to $A$.
   - Reflections/rotors can represent **symmetries** of a constraint system (frame changes, renamings, involutive dualities), never **derivations**. Even in Hiley's process framework as recorded in [philosophy.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md#L55-L62) and [brainstorming.md](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/docs/brainstorming.md#L197-L236), algebraic relations precede emergent geometry, a Brandt groupoid is symmetric/classical, and observer projections are non-invertible idempotents ($e^2 = e$), not rotors.

3. **Clifford products are not constraint conjunctions (impossible step 3 — idempotence & nilpotence obstruction).**
   - Constraint conjunction must be a commutative, associative, **idempotent** meet ($C \cap C = C$): repeating a constraint changes nothing.
   - The **geometric product** $ab$ is neither commutative ($e_1 e_2 = -e_2 e_1$) nor idempotent ($v^2 = Q(v)$).
   - The **outer / PGA meet product** $A \wedge B$ is **nilpotent** ($P \wedge P = 0$), not idempotent. This creates a fatal semantic inversion if treated naively as logical conjunction:
     - **Redundant identical planes** ($P_1 = P_2 = e_1 + d e_0$): $P_1 \wedge P_2 = 0$, even though the constraint is **consistent** (feasible set = the plane).
     - **Contradictory parallel planes** ($P_1 = e_1 + d_1 e_0$, $P_2 = e_1 + d_2 e_0$, $d_1 \neq d_2$): $P_1 \wedge P_2 = (d_1 - d_2)e_{01} \neq 0$, a nonzero ideal blade even though the Euclidean feasible set is **empty**.
     - **Non-transverse consistent planes** ($x=0$, $y=0$, $x+y=0$): $P_1 \wedge P_2 \wedge P_3 = 0$, even though the feasible set is the $z$-axis.
   - *Adversarial check on Clifford idempotent subalgebras:* One *can* embed a $k$-atom Boolean algebra inside $\mathrm{Cl}(k, k)$ via mutually commuting idempotents $p_i = \frac{1}{2}(1 + e_i \bar{e}_i)$ ($p_i^2 = p_i$, $p_i p_j = p_j p_i$). This proves nothing for the thesis: it lives in a commutative subalgebra (rotors between atoms are not derivations), costs $2^{2k}$ real coordinates for $k$ atoms, and is strictly isomorphic to a bitset (representation change (a), zero new inference power).
   - *Caveat on [whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L146-L155):* Calling the `Q = 0` engine an "exterior algebra" is itself only an analogy; the actual engine is an incidence/chain complex $C = (T, F, R, \partial)$ with hash-consed idempotent facts, not an alternating Grassmann product.

4. **Inequalities and relational joins are not blades (impossible step 4 — expressiveness obstruction).**
   - A PGA blade represents a single **flat affine subspace** (linear equalities). Convex half-space constraints ($a \cdot x + d \le 0$, boxes, frusta, budgets) are polyhedra, not blades; they require LP / Farkas certificates (already in `rheo-math::lp`).
   - Horn-clause variable joins (`p(?x,?y) :- q(?x,?z), r(?z,?y)`) are pullbacks over arbitrary finite relations, not multilinear products in a fixed-dimensional vector space.

---

### 1B. The one formally sound construction — and its exact boundary (Domain Adapter (c))

If **constraints** are restricted to **3D affine flat equality constraints plus rigid-body frame relations** over a domain that supplies a Euclidean metric, there *is* a formally sound PGA construction with exact, independently checkable proof objects that **function-free Datalog alone cannot compute** (because function-free Datalog has a finite Herbrand universe, no coordinate constructors, and no arithmetic — it cannot derive a new intersection line/point or decide algebraic incidence after frame transport unless pre-grounded externally).

**Exact mathematical specification:**

- **Field:** $\mathbb{Q}$ (exact rationals via `rheo-math::Exact`), **not** `f32`. (`rheo-algebra::Pga3` in [pga.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-algebra/src/pga.rs#L53) uses `f32` with `PLUCKER_EPS = 1e-5` and `Plane3` uses `1e-8`/`1e-10`; floating-point epsilons break exactness and tamper-evident proofs on near-degenerate flats.)
- **Vector space $V$:** Dual projective 3-space $V = (\mathbb{Q}^4)^* \cong \mathbb{Q}^4$ with basis $\{e_0, e_1, e_2, e_3\}$. A nonzero 1-vector $P = a e_1 + b e_2 + c e_3 + d e_0$ denotes the oriented affine equality $a x + b y + c z + d = 0$.
- **Quadratic form $Q$ and source of metric:** $Q(d e_0 + a e_1 + b e_2 + c e_3) = a^2 + b^2 + c^2$, signature $(3, 0, 1)$ ($e_1^2 = e_2^2 = e_3^2 = +1$, $e_0^2 = 0$, $e_i e_j = -e_j e_i$ for $i \neq j$). **The metric comes solely from the domain's 3D Euclidean geometry**, projectivized by adjoining the null plane at infinity $e_0$.
- **Elements & products:**
  - Grade-1 blade $P$: plane equality.
  - Grade-2 decomposable blade $L = P_1 \wedge P_2$: line (Plücker bivector; finite iff bulk $\neq 0$, ideal/parallel iff bulk $= 0, L \neq 0$).
  - Grade-3 blade $Q = e_{123} - x e_{023} + y e_{013} - z e_{012}$: finite point $(x, y, z)$. Direct check: $P \wedge Q = (a x + b y + c z + d) e_{0123}$, so $P \wedge Q = 0 \iff (x, y, z) \in P$.
  - **Rigid-frame transport (geometric sandwich product):** $X \mapsto M X \tilde{M}$ for rational motors $M$ generated by:
    - rational translations $T = 1 - \frac{1}{2} e_0 (t_x e_1 + t_y e_2 + t_z e_3)$ ($T \tilde{T} = 1$; direct check: $T(n + d e_0)\tilde{T} = n + (d - t \cdot n)e_0$);
    - rational Cayley rotors $R = 1 + b_x e_{23} + b_y e_{31} + b_z e_{12}$ ($R \tilde{R} = 1 + b_x^2 + b_y^2 + b_z^2 \in \mathbb{Q}_{>0}$; no square root needed because homogeneous blades are invariant under positive scalar scaling);
    - rational plane reflections $X \mapsto (-1)^{\operatorname{grade}(X)} P_r X P_r$ for $Q(P_r) > 0$.
    - Sandwiching is an algebra automorphism preserving the ideal $e_0 \mathrm{Cl}_\mathbb{Q}(3,0,1)$ and commutes with $\wedge$: $M(P_1 \wedge P_2)\tilde{M} = (M P_1 \tilde{M}) \wedge (M P_2 \tilde{M})$.
  - **Rank-aware constraint closure (not naive $\wedge$):** Because $P \wedge P = 0$, combining constraints $\{P_1, \dots, P_m\}$ corresponds to computing a basis of $U = \operatorname{span}_\mathbb{Q}(P_1, \dots, P_m) \subseteq V$ (and its basis blade $B = P_{i_1} \wedge \dots \wedge P_{i_r} \neq 0$ of grade $r = \dim U \le 4$).
- **What derivations correspond to, and their checkable proof objects:**
  1. **Contradiction (inconsistent system of equalities):**
     - *Exact theorem:* $a_i x + b_i y + c_i z + d_i = 0$ ($i = 1 \dots m$) has no solution in $\mathbb{Q}^3$ (or $\mathbb{R}^3$) **iff** $e_0 \in \operatorname{span}_\mathbb{Q}(P_1, \dots, P_m)$, equivalently iff some minimal linearly independent subset $\{P_{i_1}, \dots, P_{i_r}\}$ ($1 \le r \le 4$) has nonzero purely-ideal outer product $B = P_{i_1} \wedge \dots \wedge P_{i_r} \neq 0$ with $e_0 \wedge B = 0$.
     - *Proof object:* the $r \le 4$ source-spanned premises, any rational motor chains bringing them to a common frame, and exact multipliers $(\lambda_1, \dots, \lambda_r) \in \mathbb{Q}^r$ satisfying $\sum_{j=1}^r \lambda_j P'_{i_j} = e_0$. Verified in $O(1)$ exact rational arithmetic without re-solving.
  2. **Entailment ($P_1, \dots, P_m \models P_{\text{goal}}$ for consistent premises):**
     - *Exact theorem:* $P_{\text{goal}}$ holds on every solution iff $P_{\text{goal}} \in \operatorname{span}_\mathbb{Q}(P_1, \dots, P_m)$ (equivalently $P_{\text{goal}} \wedge B = 0$).
     - *Proof object:* exact multipliers $(\lambda_1, \dots, \lambda_m)$ satisfying $\sum_i \lambda_i P'_i = P'_{\text{goal}}$ (or, for non-entailment, an explicit rational witness point $x^* \in \mathbb{Q}^3$ with $P'_i \wedge Q(x^*) = 0$ for all $i$ and $P'_{\text{goal}} \wedge Q(x^*) \neq 0$).
  3. **Derived incidence across frames (`meets_at`, `coplanar`):**
     - *Proof object:* the rational motor chain $(M_1, \dots, M_k)$ with source spans, composed motor $M$, transported blades $P'_i = M P_i \tilde{M}$, and exact blade identity ($L'_1 \wedge L'_2 = 0$ for coplanarity; $q = P'_1 \wedge P'_2 \wedge P'_3$ checked by $P'_i \wedge q = 0$ and $e_0 \wedge q \neq 0$ for a finite point).

**Adversarial conclusion on 1B:**
Look at the proof objects above ($\sum \lambda_j P'_{i_j} = e_0$, $\sum \lambda_i P'_i = P'_{\text{goal}}$, homogeneous $4 \times 4$ rank/determinant checks). **Every theorem provable in $\mathrm{Cl}_\mathbb{Q}(3,0,1)$ is identically provable in exact homogeneous linear algebra over $\mathbb{Q}^4$ and $\mathrm{SE}(3)$.** Thus:
- Against **pure function-free Datalog**: (1B) is a sound **domain adapter (c)** that genuinely extends what can be proved with certificates (just as `rheo-math::lp` extends Datalog for linear inequalities).
- Against **direct exact linear algebra**: PGA is purely a **representation change (a)** inside (c), not a new inference law (b). Its only possible justification over direct linear algebra is a **measured** win on latency, memory, or branch simplicity for mixed-grade incidence + chained rigid-motion transport.

---

## Question 2 — Smallest measured corpus and adapter to confirm or falsify (1B)

Per R5 ([0004-geometric-bridge-falsified.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0004-geometric-bridge-falsified.md)), the prior bridge failed because it ran a generic 16×16 `f32` loop on single-step plane transport and point-plane dot products. To test (1B) **without a strawman** and without touching `../dzog3d`, build a small domain-layer adapter (zero LLMs, zero embeddings) and run a **three-way comparison**:
1. **Pure symbolic Datalog (`rheo-reason`)** — confirms the adapter answers queries Datalog cannot.
2. **Direct-exact baseline** — homogeneous $4 \times 4$ rational rigid matrices (`BigRational` via `rheo-math::Exact`, or exact `i128` homogeneous coordinates) + Plücker/Gaussian elimination.
3. **PGA-exact** — grade-specialized sparse rational $\mathrm{Cl}_\mathbb{Q}(3,0,1)$ (8-component even motors, grade-specialized $\wedge$ and $M X \tilde{M}$, no 16×16 dense loops), plus a **PGA-`f32`** control (`rheo-algebra::Pga3`) to measure floating-point failure on near-degenerate cases.

*(Note: `[UNVERIFIED — requires local benchmark]` Whether sparse grade-specialized PGA-exact beats $4 \times 4$ rational matrices on chained transport + mixed-grade meet is an empirical question; do not assume either winner before running the gate.)*

### Concrete Predicates (8 total: 4 observed, 4 derived)

Every observed clause carries `@src("...")` and optional discourse `valid ... .. ...` intervals; every derived answer carries `Inferred` or `Contradiction` plus a `GeomCert`.

```prolog
% Observed domain inputs (exact rational numerators/denominators, e.g. "3/2")
pred plane(geom, frame, rat, rat, rat, rat).          % a*x + b*y + c*z + d = 0
pred point(geom, frame, rat, rat, rat).               % finite point (x, y, z)
pred line_planes(geom, geom, geom).                   % L = P1 ^ P2
pred frame_link(child_frame, parent_frame, kind, p1, p2, p3, p4).
  % kind in {translate, cayley_rotor, reflect_plane}

% Derived / queried adapter outputs (with GeomCert)
pred consistent_system(sys).                          % Proven(witness_point) | Contradiction(r<=4 subset, multipliers)
pred entails_plane(sys, geom).                        % Proven(multipliers) | Unknown/NotEntailed(counterexample_point)
pred meets_at(geom, geom, geom).                      % finite point | ideal_parallel | skew | coincident
pred coplanar(geom, geom).                            % L1 ^ L2 == 0 with exact proof
```

### Concrete Fixtures

#### Tier 1 — Exactness, Adversarial Degeneracy, & Proof-Check Gold (40 cases, 0 wrong)
1. **Rank & degeneracy traps (12 cases):**
   - Duplicate plane $P_1 = P_2$ → **consistent** (catches naive $P_1 \wedge P_2 = 0$ bug).
   - Parallel distinct planes $x=0, x=1$ → **Contradiction**, $r=2$, cert $P_2 - P_1 = e_0$.
   - Triangular prism $x=0, y=0, x+y+1=0$ → **Contradiction**, $r=3$, $B = e_{012} \neq 0, e_0 \wedge B = 0$.
   - Coaxial pencil $x=0, y=0, x+y=0$ → **consistent** (line $z$-axis; $P_1 \wedge P_2 \wedge P_3 = 0$ must NOT trigger contradiction).
   - 4 general-position planes $x=0, y=0, z=0, x+y+z=1$ → **Contradiction**, $r=4$, $B = e_{0123}$.
   - 4 concurrent planes $x=1, y=2, z=3, x+y+z=6$ → **consistent** + `entails_plane` proves 4th with $(\lambda_1,\lambda_2,\lambda_3)=(1,1,1)$.
   - Near-parallel / near-coplanar adversarial pairs at $\delta = 10^{-7}$ and $\delta = 10^{-12}$ (exposes `f32` `EPS = 1e-5` wrong answers; exact solvers must score 100%).
   - Refusal boundary (3 cases): zero plane `(0,0,0,0)` → `Refused`; disconnected frame link → `Unknown` naming missing link; half-space inequality `x + y <= 1` → `Refused` (route to `rheo-math::lp`).
2. **Chained kinematic frames (12 cases):**
   - Frame chains of length $k \in \{1, 4, 8, 16\}$ mixing `translate`, `cayley_rotor`, and `reflect_plane`.
   - Planes/lines attached at distinct links; query `consistent_system`, `meets_at`, `coplanar`, `entails_plane` in root frame.
   - Global-motor invariance: conjugate every fixture by a random rational motor $M$ and assert identical verdicts and minimal inconsistent subsets.
3. **Intervals, retraction, & certificate tamper gate (10 cases):**
   - Two parallel planes on disjoint intervals $[s_1, s_2)$ and $[s_2, \infty)$ → state change, 0 contradictions; overlapping intervals → Contradiction.
   - Retracting one plane span from the prism restores consistency with hashes equal to a from-scratch rebuild.
   - 6 tamper tests on `GeomCert`: altered multiplier $\lambda_j$, altered motor entry, swapped source span, forged ideal blade, non-minimal contradiction subset, upgraded tier (`Inferred` → `Observed`). `verify_geom_cert` must reject **6/6** without re-solving.
4. **Datalog-boundary control (6 cases):**
   - Run 6 chained-frame / incidence queries against pure `rheo-reason` (no adapter) vs. `rheo-reason` + adapter; verify pure Datalog abstains/refuses while the adapter proves with verified `GeomCert`.

#### Tier 2 — Measured Performance & Footprint Gate (3 workloads, release mode, separate process per implementation)
- **W1 (R5 regression control):** 20,000 planes × 1 motor transport + 100,000 point-plane incidence checks.
- **W2 (PGA best-case workload — chained motors + mixed grades):** 10,000 chains of length $k = 8$ (compose $M = M_8 \cdots M_1$ once, transport 1 plane + 1 line + 1 point, evaluate $P_1 \wedge P_2 \wedge P_3$ and $L_1 \wedge L_2$).
- **W3 (Constraint solving + certificate verification):** 5,000 systems of $m \in \{4, 8, 16\}$ planes across kinematic frames; report solve time and independent `verify_geom_cert` time separately.

### Metrics to Report (per [testing.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/testing.md#L268-L282))

For each implementation (`Direct-exact`, `PGA-exact`, `PGA-f32`, and `Datalog-only` on Tier 1):
- **Environment:** CPU, RAM, OS, git commit, exact command.
- **Exactness:** Tier 1 exact match (`/40`), **0 wrong**, **0 false contradictions**, **0 false proofs**, near-degenerate $\delta \in \{10^{-7}, 10^{-12}\}$ accuracy, tamper rejections (`6/6`).
- **Latency:** build/compose, solve/query, and independent `verify_geom_cert` **p50 / p95 / p99** (1,000 samples).
- **Memory:** **peak RSS** (`VmHWM` from `/proc/self/status`, separate process per mode).
- **Simplicity:** LOC and branch count for mixed-grade incidence + transport (excluding shared rational arithmetic and certificate I/O).
- **Determinism:** identical `state_hash`, `pointwise_hash`, and `proof_hash` across repeated runs and under global rigid-motor conjugation.

### Explicit Falsifiers

1. **Falsifier for the Domain Adapter (c) itself:**
   - Reject if Tier 1 has $> 0$ wrong answers, $< 6/6$ tamper rejections, any retraction/rebuild hash mismatch, or any silent guess on inequalities/disconnected frames/zero planes.
2. **Falsifier for PGA inside the Domain Adapter (a vs. Direct-exact — the R5 gate):**
   - **Delete PGA and keep Direct-exact** if:
     - `PGA-exact` has any exactness or certificate-check failure; **OR**
     - Even on **W2** (its best-case chained mixed-grade workload), `PGA-exact` is **both** slower than `Direct-exact` (higher p95 latency or $> 1.2\times$ peak RSS) **and** not materially simpler (no meaningful branch/LOC reduction once rank-degeneracy $P_1 \wedge P_2 = 0$ is handled properly); **OR**
     - `PGA-f32` fails any $\delta \le 10^{-7}$ gold case (falsifying `f32` `rheo-algebra::Pga3` as a proof-bearing answer path).
   - **Confirm PGA** (strictly as an opt-in domain adapter (c), never on the default symbolic engine path) **only if** `PGA-exact` scores **40/40 (0 wrong, 6/6 tamper rejected)** *and* achieves a measured Pareto win (faster p95 or lower peak RSS on W2 without losing W1/W3 by an order of magnitude) or performance parity with a verified branch/complexity reduction over `Direct-exact`.
