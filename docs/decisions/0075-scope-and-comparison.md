# 0075 — Scope from the question, sections, and comparison

**Status:** Accepted (2026-11-22).
**Context:** `--chapter`/`--pages` made the caller do the parsing a question
already contains: `On page 50 in section 5.5, who …`. And a question can name
two scopes and ask whether something is the same in both.

## Extraction

`rheo-read/src/scope.rs` reads the question, not the flags:

- cues: `page N`, `pages A-B` (or two numbers), `chapter N`, `part N`,
  `section N.M`, and `first`/`last` before a level (`the last chapter`);
- the cue word is required, so `more than 50` stays a threshold and `5.5`
  without `section` is not a scope;
- the scope phrase is removed before the question is classified, so the rest is
  answered normally;
- comparison cues: `same`, `remain(s)`, `still`, `change(d)`, `differ(s)`,
  `consistent`, `match`.

Flags remain the machine override and feed the same resolver. When a flag and a
question cue disagree, the tool refuses; it does not choose. A question that
carries a scope or comparison cue routes to discovery even on a profiled book,
because the profile path has its own declared scopes and no chapter parser.

| cues | comparison | result |
|---|---|---|
| 0 | no | unscoped question |
| 1+ | no | one scope: intersect the cues; empty refuses |
| 2 | yes | comparison |
| ≠2 | yes | refuse: a comparison needs exactly two scopes |

`page 50` and `section 5.5` therefore intersect; `chapter 5` and `chapter 8`
with `remain the same` compare.

## Sections

Detection adds dotted `N.M Title` headings beside `Chapter N`, stored in
`structure.tsv` with the chapters. A section ends at the next heading or at its
chapter's end. `--section 5.2` and `in section 5.2` resolve the same way; a
missing section names the sections that exist.

## Comparison

`do the kill events in chapter 1 remain the same in chapter 3`:

- the same predicate (`kind_of_question` on the remaining question);
- each side filtered to its scope;
- events canonicalised by `kind` plus sorted role bindings — page and quote are
  not part of identity, so the same claim in two chapters is one atom;
- shared count, and the rows that exist on one side only;
- `same` only when both side-only sets are empty; `unknown` when both sides have
  no event of the kind.

It is set difference, not contradiction detection: absence is not evidence of
absence, and the transcript says so.

## Measured

HTML5 Cookbook:

```text
in chapter 5, canvas events        3   (unscoped: 13, including contents pages)
on page 130, canvas events         unknown
in section 5.2                     refused: no section structure detected
do the canvas events in chapter 5 remain the same in chapter 8
  shared 0, only left 3, only right 0, verdict differs
```

Fixture with `CHAPTER 1..3` and one kill each: chapter scope 1 row; chapter 1
vs chapter 3 `shared 0`, differs; chapter 1 vs itself `shared 1`, same.

## Losers

- **Flags only.** They make the caller parse the question; the question already
  has the scope, and scripts keep the flags anyway.
- **A bare number as a scope.** `more than 50` would become page 50 once the
  threshold parser is not looking. The cue word is the boundary.
- **Semantic sameness.** “Same” can only mean “the attested set is the same”;
  a model-free tool cannot judge that two different desires are alike.

## Falsifier

A scoped answer citing outside its range; a comparison that calls different
sets `same`; a threshold read as a page. Pinned by
`chapters_are_detected_and_ranged`, `sections_nest_under_their_chapter`,
`cues_are_extracted_and_removed_from_the_question`,
`more_than_fifty_is_not_a_page`, and
`scope_cues_in_the_question_and_a_comparison`.
