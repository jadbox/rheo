# 0209 — The membrane is the telos

Status: design note. No code in this note; the first projection is the
denominator fix (every public function is a ledger row, documented or not).

## The organism

A program is read as a living form, not a pile of text:

- **Membrane** — the public boundary of a function/file/program: its signature,
  return kind, error mode, effects, visibility, and entry role. What the
  environment may touch.
- **Interior** — private bodies, private helpers, internal data. Free to change
  as long as the membrane holds and the interior invariants are preserved.
- **Environment** — exact callers and their usage classes, covering tests,
  authored contracts, manifests and guides. The environment is what the
  organism must answer to; it is also the only source of an oracle.

The **telos** is the membrane's morphological behaviour under the environment:
total or partial, pure or effectful, fallible or infallible, preserving its
invariants and refusing what it cannot decide. It is not a sentence about the
interior; it is the shape of the interaction.

## The law

A change is a **morphological adaptation**, not an edit of text. It is admitted
only when:

1. the **membrane's obligations** are unchanged or explicitly re-authored, and
2. the **environment's oracle** certifies the new behaviour at the affected
   scope (a test for examples, an authored contract for a universal, a manifest
   or guide invariant for the program), and
3. no other scope regresses.

An interior change under a stable membrane is free once its tests stay green.
A membrane change is a re-authoring: it needs the human or an authored
contract, never an inference. This is Neon's authority rule in biological
dress — usage is compatibility, tests are examples, a contract is the
universal, a role is a veto.

## The projections

- **Membrane census**: per public item, the declared return kind, error mode,
  effects, visibility, entry role (already partly in `BodyFacts`/`FnFacts`).
- **Environment census**: exact usage classes (condition/value/discard/unwrap),
  covering tests, authored surface rows. Corrected measure (`part-94`): **376**
  exact uses (condition 233, value 121, discard 2, unwrap 0, other 20); the
  earlier 1,614/390 were lexical callers or imports counted as uses.
- **Morphology census** (landed): `telos::morphology` joins the declared return
  kind to the exact uses and classifies each membrane `observed` /
  `unobserved` / `collapsed` / `data` / `absent` / `unknown`. A re-export is not
  a use; a test assertion is an observation; a value passed to an outer call or
  bound is consumed. Measured: **observed 109 · unobserved 0 · collapsed 0 ·
  data 1,039 · absent 856** over 2,004 rows. The law's first two findings were
  its own false positives (`enfold` from a `pub use`, `add_signed_spec` from a
  test-asserted bool), fixed with regression tests.
- **Coherence**: a membrane is coherent when the declared shape, the body's
  shape, and the environment's use agree. A disagreement is a `ReviewItem`, not
  an edit.
- **Completeness**: every public function is a row, documented or not. The
  current graph builds rows from doc blocks, so an undocumented public function
  (`complex::len`) is invisible; that is a denominator gap, and the surface
  proof just exposed it.

## Decisiveness

Health is not maximum inference; it is **decisiveness at the boundary**: act
when an authoritative witness certifies the act, and otherwise refuse with the
missing premise. An organism that guesses its own membrane is sick; one that
refuses correctly is sound.

## What "loving" means here

Preserve the organs: the slow reference a test compares against, a frozen
oracle, a public name, an entry point. Never overwrite a checkable contract with
a derived one; never count code scheduled for deletion; never fold away the
witness. The care is in what the system refuses to damage, not in what it
claims.

## The denominator law (landed)

`located_in_with(path, text, include_undocumented)` is the same locator with
the doc-less public functions included; `operation_graph` runs it over every
crate text and adds each doc-less public function as a **silent** node. No
second parser: the locator already parses every `pub fn` and skipped only the
absent doc. The fixture test now asserts the new denominator (five named rows,
one attested), and `part-90` had already shown the surface can judge an
undocumented row (`complex::len`). The full denominator is the next ledger
line; the row count grows while `judged` does not, which is the honest
direction: the ledger must see every membrane before it can claim coverage.

## Falsifiers

- An interior edit that breaks the membrane without an oracle.
- A membrane change admitted by inference alone (no authored contract, no human
  re-authoring).
- A public function absent from the ledger (the denominator gap).
- A "coherent" row whose declared shape and body shape actually disagree.
