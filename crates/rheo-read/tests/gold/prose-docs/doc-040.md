# 0129 — Document logical consistency

**Status:** Accepted (2026-11-24).
**Context:** A user asks “Is this document logical?”, “Is this doc illogical?”, or
“What logical inconsistencies are in this?”. The reader must answer from
attested claims, not from the prose sounding coherent.

## Law

1. The answer is about the **attested claims**, not the prose. No model, no
   summary, no “sounds logical”.
2. A claim is a **state attribution**: a subject is (or is not) in a state. A
   state is an adjective lemma (`open`, `married`, `dead`, `employed`).
   `X is [not] A` and `X [never] <verb>` both reduce to it; `never` is a
   universal negation.
3. **State change is not contradiction.** `X is open` then `X is closed` are two
   states over time, not a conflict. A subject cannot be in a state and its
   negation at the same time; two *different* states are not a pair.
4. A predicate projects to its **result state** through the state lexicon
   (`state.rs`): its participle when that is a reversible adjective (`married`,
   `closed`), an explicit entry for suppletive or phrasal forms (`die → dead`,
   `work → employed`, `have a job → employed`). The engine never branches on an
   event kind; it knows only states, polarity, antonymy, and time.
5. The **pre-state** of a result is its WordNet antonym (`!`): `married → single`,
   `dead → alive`, `employed → unemployed`. Every event ends its pre-state and
   requires it, and every assertion presupposes one existence state, `alive`.
6. **Contradiction is one law:** a subject required to be in a state that a
   prior event ended (with no restart between), or asserted in a state and its
   negation. `Bob never had a job` then `Bob worked at the coal mine` is the
   same state (`employed`) with opposite polarity. Temporal conflicts cite both
   claims, both years, the ended state, and the required state, labelled
   `inferred`. A yearless claim is not ordered; an event with no declared state
   is not a conflict.
7. No formalizable claims means `Unknown`, not “logical”. The answer names the
   number of claims checked. A `no` lists every pair/conflict with pages and
   quotes; a `yes` says “no explicit contradiction in N attested claims” and
   states that silence is not a proof of global consistency.
8. `logical`, `illogical`, and `list` are three result polarities over the same
   findings; they do not run different checks.
9. **Narrative contrast is a note, not a contradiction.** Same subject,
   different state, and a contrast marker (`but`, `however`, `yet`, `instead`,
   `although`, `though`) produce “narrative contrast (not a contradiction)”. It
   never turns `logical` into `no`, and it is not part of the hard count.
10. “Whole document” checks every page of the text, including a page with no
    admitted graph event; an explicit page scope still limits the check.

## Measurement

| check | result |
|---|---|
| `rheo-read/tests/consistency.rs` (9) | contradictory document: 1 pair cited both ways; consistent: 2 checked, `yes`; state change: not a contradiction; no claims: `Unknown`; death→marriage and double marriage: `no`; no-rule pair: `yes`; Bob status: `no`; Betty contrast: note |
| `rheo-cli/tests/consistency.rs` (3) | the phrasings through `rheo ask`; temporal, contrast, and status cases |
| workspace | 136 suites, strict gate, clippy clean |
| temporal gold | `Mary died in 1995` / `Mary was married in 1999` and two marriages: `no`, `inferred: declared state profile`, ended and required states cited |
| status gold | `Bob never had a job` / `Bob worked at the coal mine`: `no`, one `employed` pair |
| no-rule pair | `started 2020` / `stopped 2019`: `yes`, no conflict |
| contrast gold | `Betty loves Tom … but marries Bob`: `yes`, one narrative-contrast note |

## Boundaries

- Only same-state polarity pairs and declared-state temporal conflicts count.
  Functional-relation conflicts, multiple lexical senses, unformalized prose,
  and events with no declared state are not called contradictions.
- A verb projects its result onto the **undergoer**: the subject of an
  intransitive or passive verb (`died`, `was killed`). A transitive active verb
  (`killed Mary`, `loves Tom`) is not projected onto its agent; the object's
  state is future work.
- Noun/verb ambiguity can inflate the `checked` count (e.g. `coal`, `mine` as
  verbs); it never fabricates a contradiction.
- The state lexicon is data in `rheo-read/src/state.rs`; WordNet antonymy is the
  complement structure. A document-supplied profile is future work.
- The command is document-level; a page scope limits the claims checked.

**Falsifiers:** a state change is reported as a contradiction; a single attested
claim is called inconsistent; a no-claims document is called logical; an
inconsistency has no cited pair; a `yes` claims global consistency; a temporal
conflict has no state basis or no year; a contrast is counted as `no`; a no-rule
event pair is called illogical.
