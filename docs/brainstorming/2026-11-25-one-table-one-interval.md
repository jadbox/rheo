# One table, one interval: essential and contingent from the lexicon

**Status:** brainstorming. The two open gates — paraphrase not collapsing, and
the weed missing lexical negation — are one gap, and the project already owns
the mechanism for both. The fix is a declaration, not an algorithm.

## The two mechanisms already exist

1. **Canonical identity by declaration.** The roster (`roster.tsv`: surface →
   canonical → aliases) collapses two aliases into one entity by law, not by
   string similarity. `Stilgar` and `Baron` become one subject. That is
   exactly how paraphrase should collapse, and it is already tested
   (`graph_binds_roster_roles`).
2. **Validity intervals.** §7: facts carry intervals over the discourse span
   order, and `--as-of` decides the state. "State change is not contradiction"
   is the law that two intervals which do not overlap do not conflict.

## The one thing missing

Both gates need the same declaration for *states* — adjectives — which today
have neither a canonical map nor an interval bound. One table supplies both:

```text
states.tsv : surface → canonical → antonym → antonym_kind
pure        pure        impure    complementary
pristine    pure        -         -
unstained   pure        -         -
open        open        closed    contrary
closed      closed      open      contrary
```

- **complementary** antonyms cannot both hold at once (`alive`/`dead`,
  `pure`/`impure`) — essential.
- **contrary** antonyms can succeed each other (`open`/`closed`, `hot`/`cold`)
  — contingent.

## Two laws, one mechanism

1. **Collapse (compression).** Two clauses are one atom iff the lexicon maps
   their head words to one canonical term: `pure/pristine/unstained → pure`,
   `ground/basis → ground`. The same law as the entity roster. No similarity.
2. **Contradiction (weed).** Two facts conflict iff their canonical states are
   complementary antonyms or an explicit negation, and their intervals overlap.
   Contrary antonyms are a state change, not a contradiction.

"Essential" is not a new type; it is a full-span interval plus a complementary
antonym. "Contingent" is a bounded interval plus a contrary antonym. One law,
one table, and both the compressor and the weed fall out of it.

## Why this is sound

- It is declaration, not similarity: rule 2 is intact.
- It is the existing interval law: no new execution model, no new algebra.
- Every contradiction still carries two spans and a checkable pair, so a false
  weed is attributable and retractable.

## What is unmeasured

The *content* of `states.tsv` — which adjectives are complementary versus
contrary, and which surface forms share a canonical term — is the hard part,
and it is book-specific and doctrinal. The mechanism is not the blocker; the
lexicon is. The next measurement: seed the table with the Dzogchen cluster
(`pure/pristine/unstained`, `ground/basis`) and re-run the Longchen "two levels
of truth" section, expecting 86 triples to collapse toward the count of
distinct canonical states.
