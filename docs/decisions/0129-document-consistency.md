# 0129 — Document logical consistency

**Status:** Accepted (2026-11-24).
**Context:** A user asks “Is this document logical?”, “Is this doc illogical?”, or
“What logical inconsistencies are in this?”. The reader must answer from
attested claims, not from the prose sounding coherent.

## Law

1. The answer is about the **attested claims**, not the prose. No model, no
   summary, no “sounds logical”.
2. An inconsistency is an **explicit positive/negative pair** with the same
   normalized subject, verb lemma, and object: `X is Y` vs `X is not Y`, or
   `X <verb> Y` vs `X did not <verb> Y`. Copulas (`is/are/was/were`) normalize
   to `be`.
3. **State change is not contradiction.** Different objects, verbs, or pages are
   not a pair; `X is open` and `X is closed` are two states, not a conflict.
4. No formalizable claims means `Unknown`, not “logical”. The answer names the
   number of claims checked.
5. A `no` lists every pair with both pages and quotes. A `yes` says “no explicit
   contradiction in N attested claims” and states that silence is not a proof of
   global consistency.
6. `logical`, `illogical`, and `list` are three result polarities over the same
   pairs; they do not run different checks.
7. **Temporal conflicts are inferred from a declared profile.** The profile is
   data (`TemporalRule`): an event lemma and role declare the states it starts,
   ends, and requires. An explicit year orders the events; a later event that
   requires a state ended earlier, with no restart in between, is a conflict.
   It cites both events, both years, the state, and the rule basis, and is
   labelled `inferred`. A yearless claim is not ordered. An event with no rule
   is not a conflict.
8. **Narrative contrast is a note, not a contradiction.** Same subject,
   different object, and a contrast marker (`but`, `however`, `yet`, `instead`,
   `although`, `though`) produce “narrative contrast (not a contradiction)”. It
   never turns `logical` into `no`, and it is not part of the hard count.
9. “Whole document” checks every page of the text, including a page with no
   admitted graph event; an explicit page scope still limits the check.

## Measurement

| check | result |
|---|---|
| `rheo-read/tests/consistency.rs` | contradictory document: 1 pair cited both ways; consistent document: 2 checked, `yes`; state change: not a contradiction; no claims: `Unknown` |
| `rheo-cli/tests/consistency.rs` | the three phrasings through `rheo ask`; both quotes; consistent and no-claim documents |
| workspace | 136 suites, strict gate, clippy clean |
| temporal gold | `Mary died in 1995` / `Mary was married in 1999` and two marriages in 1995/1999: `no`, cited both ways, `inferred: declared temporal profile` |
| no-rule pair | `started 2020` / `stopped 2019`: `yes`, no temporal conflict |
| contrast gold | `Betty loves Tom … but marries Bob`: `yes`, one narrative-contrast note, no hard count |

## Boundaries

- Only explicit positive/negative pairs and declared-profile temporal conflicts
  count. Functional-relation conflicts, multiple lexical senses, unformalized
  prose, and events with no rule are not called contradictions.
- The answer is a check of the claims the pattern layer can formalize; it names
  the checked count and does not claim global consistency.
- Intervals and state changes remain separate; they are not contradictions
  unless a declared rule and explicit years order them.
- The temporal profile is a const in `rheo-read/src/temporal.rs`; a
  document-supplied profile is future work.
- The command is document-level; a page scope limits the claims checked.

**Falsifiers:** a state change is reported as a contradiction; a single attested
claim is called inconsistent; a no-claims document is called logical; an
inconsistency has no cited pair; a `yes` claims global consistency; a temporal
conflict has no rule basis or no year; a contrast is counted as `no`; a no-rule
event pair is called illogical.
