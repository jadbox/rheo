# 0081 — Dune relation/role gold and the K2/K4 boundary

**Status:** Accepted (2026-11-22).
**Context:** `0079`/`0080` left K2 (VerbNet frame/role mapping) and K4 (parser)
blocked on a 30+ relation/role gold where the surface verb is the event
predicate. The gold is supplied here: `tests/gold/dune-role-gold.tsv`, 48
hand-checked rows from Children of Dune.

## Gold

```text
page	predicate	agent	patient	sentence
8	put	duncan_idaho	-	Duncan Idaho had put his mentat awareness to the question…
11	stand	jessica	-	For a few brief heartbeats, Jessica and the Princess stood…
25	bring	tleilaxu	duncan_idaho	…Duncan Idaho, a mentat brought back… by… the Tleilaxu.
48	meet	leto	ghanima	In the second anteroom, Leto met Ghanima…
61	see	idaho	alia	…saw Alia standing in front of him…
79	possess	vladimir_harkonnen	alia	Alia had been overwhelmed within, possessed by… the Baron…
```

`-` means the role has no entity. A later entity in a prepositional phrase
(`sent a stare at Harah`) is not the patient.

## Measurement

Before the head rule, the reader resolved the object as the whole rest of the
sentence and bound any entity in it:

```text
rows=48 found=48 agent=41 patient=4 exact=3
agent=0.85 patient=0.08 exact=0.06
```

After the head rule:

```text
rows=48 found=47 agent=40 patient=38 exact=33
agent=0.83 patient=0.79 exact=0.69
```

The head rule is in `review::resolve_head`: an object role resolves only when
the phrase head is an alias (after page/chapter markers); a passive patient
comes from the subject head, its agent from the `by` phrase; an event with only
the agent is kept. The one missing row is a passive `send` whose subject begins
with a book-title heading; the event is not admitted.

## Deterministic parser (kept)

A rule-based NP/chunk parser replaces the head-only rule:

- take the region before the first preposition, comma, or conjunction;
- a possessive selects the region tail (`her Bene Gesserit knowledge` → knowledge);
- a pronoun/indefinite is not an entity;
- an object with a following auxiliary or non-`-ing` verb is a clause
  (`said Halleck was loyal`), except after a perception verb
  (`heard Tyekanik retire`);
- a phrase window stops at a sentence comma/colon, so `Beta, the guards…` keeps
  Beta and `Halleck was loyal…` is a clause;
- a fronted PP/`As` subject falls back to a unique entity in the phrase.

Measured after the parser:

```text
rows=48 found=43 agent=41 patient=41 exact=40
agent=0.85 patient=0.85 exact=0.83
```

The 5 misses are title-prefixed or fronted clauses (`p13 send/sit`, `p27 feel`,
`p38 give`, `p75 see`); the 5 role mismatches are a reduced passive
(`brought … by the Tleilaxu`), a lost `it to` (`mentioned it to Ghanima`), a
body-part possessive (`turned his back`), a trimmed quote (`Have you noticed,
Stil`), and an embedded gerund (`asking you…`). The test prints all ten.

## Residual — the K4 decision

The remaining errors are syntactic, not lexical:

- an agent NP whose head is not an entity: `her Bene Gesserit knowledge told
  Alia` (agent = knowledge, not Bene Gesserit); `the cult of Muad'Dib had turned
  sour` (agent = cult, not Muad'Dib);
- a clause object admitted as a patient: `said Halleck was loyal` (Halleck is
  the embedded subject); `heard Tyekanik retire`;
- a passive inversion: `brought back … by the Tleilaxu` (patient = Duncan,
  agent = Tleilaxu; the reader has agent = Duncan).

The deterministic option was chosen and implemented without a new dependency:
the parser above. A model parser (option 2) remains a future option, not a
blocker; the residual is recorded and the test prints it. The default path stays
model-free (`0069`).

## Gate

`rheo-read/tests/roles.rs::dune_role_gold_measures_binding` builds the Dune
graph with `index::build_filtered` and measures the gold: `found ≥ 42`,
patient accuracy `≥ 0.80`, exact `≥ 0.75` (0.85 / 0.83 measured). The test
prints the full measurement and the ten residual rows.

## Falsifiers

- A patient-accuracy regression below 0.70, or a false patient binding.
- A gold row that no admitted event matches (the gold is invalid).
- A parser added without the user's boundary decision.

## Losers

- **Whole-phrase object resolution.** It produced a spurious patient in 44 of
  48 rows.
- **A VerbNet frame list as the fix.** The residual errors are constituency
  (NP heads, clauses, passive inversions), not verb frames.
- **A parser dependency without a decision.** The project is model-free by
  default.
