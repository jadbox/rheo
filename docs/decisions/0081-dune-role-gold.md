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
- an intransitive verb takes no patient (`stood`, `remained`, `became`, `turned`);
- a body-part possessive is not a patient (`turned his back`);
- `it to X` and a colon quote are recipients/complements, not patients;
- a reduced passive (`Duncan Idaho, a mentat brought … by the Tleilaxu`) and a
  relative passive (`… the baliset which had been sent … by Gurney`) bind the
  patient/agent from the source, not the nearest entity;
- a title, discourse marker, or fronted PP uses the first/last entity before
  the verb.

Measured after the parser:

```text
rows=48 found=47 agent=46 patient=47 exact=46
agent=0.96 patient=0.98 exact=0.96
```

The 2 residual rows are an embedded gerund (`asking you…`, `p58 ask`) and a
merged quote (`He comes under false --" Jessica …`, `p75 see`). The test prints
both.

## Residual

Two rows remain, both structural: an embedded gerund whose outer speaker is the
subject (`p58 ask`), and a quote-boundary merge (`p75 see`). They are printed by
the test. A model parser remains a future option, not a blocker; trigger is a
real query where one of these roles changes the answer, or a corpus with a
cluster of such rows. The default path stays model-free (`0069`). The
deterministic parser is the K4 answer for everything else.

## Gate

`rheo-read/tests/roles.rs::dune_role_gold_measures_binding` builds the Dune
graph with `index::build_filtered` and measures the gold: `found ≥ 45`,
patient accuracy `≥ 0.90`, exact `≥ 0.90` (0.96 / 0.98 / 0.96 measured). The
test prints the measurement and the two residual rows.

## Falsifiers

- A patient-accuracy regression below 0.90, or a false patient binding.
- A gold row that no admitted event matches (the gold is invalid).
- A parser added without the user's boundary decision.

## Losers

- **Whole-phrase object resolution.** It produced a spurious patient in 44 of
  48 rows.
- **A VerbNet frame list as the fix.** The residual errors are constituency
  (NP heads, clauses, passive inversions), not verb frames.
- **A parser dependency without a decision.** The project is model-free by
  default.
