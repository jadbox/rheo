# 0177 — Construction reads slots, not phrase frames

**Status:** proposed. The implementation waits on `crates/rheo-build/src/lib.rs`,
which is another agent's uncommitted tree; this paper records the measurement and
the design so the owner can land it without re-deriving either.

## The measurement

Twenty supported requests and seven boundary requests, run through
`rheo ask` and through `rheo_build::recognizes` directly:

```text
recognized by the grammar   19 / 20
accepted and correct         9
accepted but misread         3
refused at a slot frame      7
fell outside                 1   (write ∉ VERBS)
```

Recognition is **not** the bottleneck. The slot readers are. The misreads are
soundness failures, not misses:

- `a heading titled X` keeps the word `titled` in the text.
- `a page saying X` renders `<h1>Page Saying X</h1>`.
- `an html form with a button` renders `<form>a button</form>`.

And the refusals are all frame spellings: `of a, b` for `with items a, b`,
`columns` for `headers`, `two rows:` for `and rows …`, `that returns hello`
for `that returns a <page> page`.

## The law

1. **A goal is a catalogue row, a slot is a reader.** The noun names the kind
   (`list`, `element`, `table`, `heading`, `function`, `server`, `text`); the
   target word (`html`, `markdown`, `rust`) selects a **projection**. A kind
   with no projection for that target refuses by name; it never falls through.
2. **Slots are read by shape, not by a goal's cue.** One `items` reader accepts
   `a, b` / `of a, b` / `with items a, b` / `containing a and b` / `: a, b`;
   `rows` is `items` one level down, split on `|`; `flag`, `scalar`, `page`,
   and `goal` (a slot whose value is another goal) are the other readers.
3. **A count is a check, never a substitute.** `of three fruits` is
   `Counted(3, fruits)` with no items, so it refuses
   `a count of three names no items`; `: apples, pears, plums` accepts, and a
   mismatch refuses `a count of three does not match two items`.
4. **A verb is a class.** One construction-verb table, and the rewrite frames
   (`turn/save/write/list/put`) normalise into the same builder rather than
   owning a second grammar. `write a rust function …` is a construction.
5. **`recognizes` is derived:** `recognizes == route().goal.is_some()`. The
   source-tail disjunct that admits `make html from pages 1-2` with no goal
   noun goes away.
6. **Refusals name the bound:** `missing`, `count-no-items`, `count-mismatch`,
   `unprojected`, `body-not-a-goal`, `GOAL_BOUNDARY`.

## The two named cases

`build an html list of three fruits` — goal `List`, target `html`, items reader
sees `of` + `Counted(3, fruits)` and no delimiter ⇒ refuse
`a count of three names no items`. With an enumeration
(`…: apples, pears, plums`) it accepts and the count is checked.

`build a markdown table of two rows` — goal `Table`, target `markdown`; headers
missing and `rows` is `Counted(2, rows)` ⇒ refuse
`a count of two rows names no headers`. With `with headers A, B and two rows:
x, y | z, w` it accepts and checks the count.

## Falsifiers

1. A goal-specific cue string survives outside the `NAMES`/`LEADS` tables;
   grep the module for `"and rows"`, `"that returns a string that contains"`.
2. Three phrasings of one goal render different bytes.
3. A count is accepted with absent or mismatched items.
4. A construction request reaches shell, `printf`, or the certified path instead
   of a named construction refusal.
5. A target silently defaults: `build a list with items a, b` must refuse by
   name, not pick html.

## Risks

- **Ambiguous nouns.** `list`, `table`, `title`, `page` name no target alone.
  The design refuses (`a list names no target`) rather than picking one.
- **Delimiter collisions.** `rock and roll, jazz` is three items unless quoted;
  a stated loser, recorded with the measurement.
- **Cardinal phrases.** Words versus digits, `a few`, a count on the wrong slot:
  one table plus a plural-noun rule, or a named refusal.
