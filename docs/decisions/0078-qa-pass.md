# 0078 — QA pass over user questions

**Status:** Accepted (2026-11-22).
**Context:** the four qualification items worked on their fixtures. A user does
not ask the fixture. This pass ran 48 natural questions over a novel, a
technical book, a physics scan, and a philosophy text, and fixed the shapes
that answered wrongly or refused what the document attests.

## Ledger

Symbols: `A` exact answer, `U` unknown with a reason, `R` refused with a reason.
Every row was checked against the page text by hand.

| document | question | result |
|---|---|---|
| Dune | who are the main characters? | A — 8 entities by mentions |
| Dune | did Alia die? | A — p185 |
| Dune | how many people died? | A — 6 |
| Dune | did more than 3 people die? | A — 6 > 3, yes |
| Dune | who died first? | A — p151 |
| Dune | who killed Agarves? | A — Stilgar, p180 |
| Dune | was Alia possessed? | A — p79, patient=Alia |
| Dune | who was possessed? | A — Alia, later activity p185 |
| Dune | how many people possessed? | A — 1 |
| Dune | what does it say about Alia | A — 636 mentions |
| Dune | confirm that Agarves killed Stilgar | U — slots, not names |
| HTML5 | how many use events | A — 11 |
| HTML5 | how many use events in chapter 1 | A — 2 |
| HTML5 | in chapter 5, how many use events | U — no attested use event |
| HTML5 | do the use events in chapter 1 remain the same in the last chapter | A — differs |
| HTML5 | what is a geocoder | A — 8 mentions, not a definition |
| HTML5 | who wrote the HTML5 Cookbook? | U — no attested write event |
| HTML5 | who wrote this | U — the document is the ledger |
| Rust | what is ownership | A — p83, "a set of rules" |
| Rust | how many use events | A — 28 |
| Rust | who wrote this | U — the document is the ledger |
| Bohm | who is Bohr | U — did you mean Bohr Atomic Physics |
| Bohm | what does it say about the implicate order | A — 5 passages |
| Bohm | what is the implicate order | A — 5 passages, not a definition |
| Bohm | how many represent events | A — 2 |
| Dzogchen | who summarized first | A — Mipham, p19 |
| Dzogchen | who summarized most | A — Mipham, 4 |
| Dzogchen | did more than 10 summarize events happen | A — 4 > 10, no |
| Dune | who is Alia? | A — 636 mentions (profile falls back) |
| Dune | what is a kwisatz haderach | A — 9 mentions |
| Dune | how many say events | A — 32 (non-profile kind, discovery) |
| Bohm | who is Everett | A — 87 mentions |
| HTML5 | who are the main characters? | U — the proxy is profile-only; no cast |
| Dune | how many people did Stilgar kill? | A — 1 (kill, not a death of Stilgar) |
| Dune | how many people did Paul kill? | U — the profile has no agent for death |
| Dune | how many people did Alia kill? | U — no attested kill |
| Dune | who is Paul Atreides? | A — 15 mentions |
| Dune | who did Paul Atreides kill? | U — no attested kill |
| Dune | how many people died on page 185? | A — 1 |
| Dune | how many people died on pages 180-185? | A — 3 |
| Dune | how many people died before page 180? | A — 3 |
| Dune | how many people died after page 180? | A — 2 |
| Dune | how many people died between pages 180 and 185? | A — 3 |
| HTML5 | what is a canvas? | A — passages |
| HTML5 | how do I use canvas? | U/A — `I` is a pronoun, not a foreign entity |
| Rust | what is a closure? | A — plural copula, "anonymous functions" |
| Dune | who is possessed most? | A — Alia, 1 event |
| Dune | how many kill events divided by two? | A — 1/2 exact |

No unsatisfied reasonable query remains. The two `U` rows that are not a shape
limit (`chapter 5` has no admitted use event; `who wrote the HTML5 Cookbook`
has no write event) are honest: the document does not attest the claim.

## Fixes

**Copula definition.** `Ownership is a set of rules` is a definition. The
definiendum is at most four words before the copula, has no leading
conjunction/pronoun, no repeated heading, and the definiens starts with an
article. The article bound keeps `the whole is prior to its parts` out. Gate:
`copula_defines_a_short_subject_only`; the pattern gold stays 20/20 exact.

**Passages when there is no definition.** `what is X` / `what does it say about
X` for a phrase the ledger does not admit as an entity returns the first
sentence per page that contains the phrase, labelled `passages, not a
definition`. Exact substring; no stemming, no edit distance. Gate:
`definition_phrases_and_document_self_reference`.

**Document self-reference.** `this`, `this book`, `this document` name the
ledger, not an entity in it. The answer is `unknown` with the reason, not an
unrelated write event. Gate: the same test.

**Unresolved object.** `who wrote the Rust book?` with no admitted entity and a
trailing object refuses `no entity named \`the rust book\``. Answering every
event of the kind would attribute another agent's action to the asked subject.
Gate: `who killed the zorblax?` in `query_answers_without_a_profile`.

**Profile shapes.** The profile path now answers `first` (earliest page) and a
threshold (`more than`, `fewer than`, `at least`, `at most`, `exactly`), and
falls back to discovery for a compound claim. `who are the main characters?`
carries rows (first mention page and quote) in JSON, not only in text.

**Longest alias.** `HTML5 Cookbook` wins over `HTML5`; ambiguity remains only
when two entities tie at the same length.

**Passive subject.** `was Alia possessed?` fills the patient; `who possessed
Alia?` fills the agent. The subject of a passive clause is not its agent.

**Plural copula.** `closures are anonymous functions` is a definition. A
plural copula may omit the article, but not be an adverb + adjective
(`are typically short`) or an adjective + preposition (`are similar to`), and a
multi-word subject with a verb is a clause, not a definiendum. Gate:
`plural_copula_defines_a_noun_phrase`; the 20-row pattern gold stays exact.

**Single-word passages.** `what is canvas?` / `what is the holomovement?` has
no definition claim but the document discusses the term. Passages are no longer
limited to multi-word phrases; an empty term still refuses. Gate:
`definition_phrases_and_document_self_reference`.

**Pronouns.** `how do I use canvas?` refuses because `I` is not an entity.
Pronouns are skipped in `unknown_entity`; they are not foreign names. Gate: the
same test.

**Profile fallback.** A profile has only entity and relation shapes. `who is
Alia?`, `what is a kwisatz haderach`, and `how many say events` now fall back to
discovery instead of printing the profile's capability list. Arithmetic and a
superlative (`who is possessed most?`, `... divided by two`) are also
discovery's shapes: the profile has no exact numeric or ranking form. Gate: the
profile fixture in `tests/ask.rs` answers `who is Alia?` and a profile
arithmetic or superlative question, and never prints `can answer:`.

**One schema, both paths.** The temporal schema (`event`/`state`/`process`) now
lives in `rheo-reason`; `rheo-read` re-exports it. The profile path derives its
caveat from the answered relation instead of repeating an event sentence, so an
entity-only answer no longer carries an event caveat. Gate: the profile output
for a relation and for `main characters`; the schema tests.

**A page cue is an interval.** A page cue in the question routed a profiled
document to discovery, which does not know the profile's `die` kind: `how many
people died on page 185?` returned `unknown`. The profile now parses a page
interval from the question (`page N`, `pages A-B`, `before`, `after`,
`between A and B`, `from A to B`) and filters events by both bounds; a flag is
the override and the narrative check uses the same interval. Gate:
`profile_page_scope_is_an_interval`.

**Display name is a surface.** The profile roster's `Paul Atreides` was a
display, not an alias; only `Paul` matched, so the full name refused as a
foreign `Atreides`. The display is now a query surface and is counted once per
occurrence. Gate: `who is Paul Atreides?` answers; mention counts are unchanged.

**A misread role falls back.** A death relation has no agent role.
`how many people did Stilgar kill?` was read as "Stilgar died" (count 0), and
`Paul kill` as Paul's own death (count 1). A profile relation now declares its
agent cues (`agent=killed|kill|slain|murdered`); an active subject before one
falls back to discovery, which has the agent. A patient-only reading of a
well-formed role is still the document's answer (`who was possessed by Alia?`
stays empty). Gate: `an_active_kill_is_not_read_as_a_death` and the Dune
dynamic gold.

**Claims are not a profile shape.** `what are the main claims?` names the
claims ledger; a PDF or text document refuses with the `.rhl` and `--lexicon`
requirement instead of answering `no definition for main claims`. A mention
query (`what does it say about X`) is not a claims query.

**Closed-class capitals.** `Which` is no longer admitted as an entity. This
removed junk rows from entity answers and later activity on the physics scan
(8 represent events → 2 admitted).

## Losers

- **A generic `X is Y` rule.** It defines predications. The article bound is the
  smallest filter that kept precision 1.0 on the gold.
- **Edit distance for a near miss.** `Bohr` suggests `Bohr Atomic Physics` by
  exact token containment; a suggestion is not a merge.
- **Answering a `who` question with every event of the kind.** An unresolved
  object refuses.

## Falsifier

A natural question over one of these four documents is answered wrongly, or
refused where the document attests it, without a recorded reason.
