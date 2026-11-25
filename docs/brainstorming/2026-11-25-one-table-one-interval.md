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

## Built and measured

The mechanism is now in the reader, not just on paper:

- `crates/rheo-read/src/states.rs` loads `states.tsv` (surface → canonical →
  antonym → complementary|contrary), refuses an unknown kind, and is a no-op
  when empty.
- `WordNet::with_states` applies it per invocation, uncached like the roster;
  `rheo-read --states FILE` and `rheo-llm ask --states FILE` reach it.
- The consistency check canonicalizes the copular state and weeds complementary
  antonyms.

All three edges measured:

| case | result |
| `ground is pure` + `ground is impure` | 1 inconsistency (complementary) |
| `door is open` + `door is closed` | state change (contrary), no contradiction |
| `pure`/`pristine`/`unstained` (canonical) | 3 sentences → 1 claim |

The *weed* half of the one-table law is real and sound: lexical negation is
caught by declaration, and rule 7 ("state change is not contradiction") holds
because contrary antonyms never fire.

The *collapse* half is correct but starved. Seeding the Dzogchen cluster and
re-running the Longchen "two levels of truth" section leaves 86 claims at 86:
the section's paraphrase lives in the subject ("basic space of phenomena" vs
"nirvana") and in attributive adjectives ("the completely pure field"), not in
the copular `X is A` position the extractor reads. The bottleneck is state and
subject extraction, not the lexicon. The next lever is the roster reaching the
consistency path (subject canonicalization), which it does not today.
