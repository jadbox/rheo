# 0059 — A one-command ask surface

**Status:** Accepted (pilot evidence, 2026-11-21).
**Context:** The developer pipeline (`pdf → read → gate → .rhl → query`) was
not an end-user interface. The first ask pilot supports the questions declared by
a document profile and returns cited rows, not a free-form answer. The CLI does
not hard-code "characters", "deaths", or "main".

## Interface

```text
rheo-llm ask <document.pdf|.txt|.rhl> "<question>" [options]
```

- PDF: extract page-marked text through `scripts/pdf-to-text.sh`; cache by
  content key under `$XDG_CACHE_HOME/rheo-llm` (or `~/.cache/rheo-llm`).
- `.txt`: read directly.
- `.rhl`: claims mode; enumerate `asserts` facts and realize them through a
  lexicon.

Questions come from the document profile. The Dune profile declares:

```text
main character / central character / protagonist   -> entities:salience
died / dies / dead / death                        -> events:death
```

A question that matches no profile intent refuses with the profile's supported
phrases. The command does not generate a paragraph.

## Profiles

`corpora/profiles/dune/profile.tsv`:

```text
title       Children of Dune
match       children of dune
entities    characters.tsv
events      deaths.tsv
scopes      scenes.tsv
salience    mentions
limit       8
entity_label        main characters
event_label         explicit deaths
intersection_label  of the main characters
intent      main     main character|central character|protagonist  entities:salience
intent      deaths   died|dies|dead|death                          events:death
event       death    died|dead|killed|kill|slain|murdered|corpse|...
```

The CLI loads `--profile <dir>` or auto-detects a profile whose `match` occurs
in the document title. `--characters`, `--deaths`, `--top`, and `--scenes` do
not exist: those concepts live in the profile.

## Dune narrative pilot

`corpora/profiles/dune/characters.tsv` holds canonical ids, display names, and
aliases. `deaths.tsv` holds event attestations: entity, event type, PDF page,
short quote. The ask command:

1. scans the page-marked text for aliases;
2. ranks characters by mention count — a declared proxy, not an objective
   “main”;
3. verifies every death quote on its cited page;
4. reports attested deaths and their intersection with the main proxy;
5. labels unverified death candidates only under `--explain`/`--json`.

```text
$ ./rheo-llm ask children-of-dune.pdf \
    "who are the main characters and who died by the end?"

main characters (mentions proxy):
  1. Leto II — 759 mentions
  2. Alia — 601
  3. Lady Jessica — 493
  4. Paul Atreides — 426
  5. Ghanima — 403
  6. Farad'n — 329
  7. Duncan Idaho — 282
  8. Stilgar — 282

explicit deaths (source-attested):
  - Namri — p151 — scope s51 (order 51) — "Namri's body hit him"
  - Duncan Idaho — p167 — scope s55 (order 55) — "Idaho sagged onto the blade"
  - Javid — p167 — scope s55 (order 55) — "Javid lay dead behind him"
  - Agarves — p180 — scope s61 (order 61) — "Stilgar had killed Agarves"
  - Paul Atreides — p183 — scope s61 (order 61) — "That was Paul they killed"
  - Alia — p185 — scope s62 (order 62) — "Alia struck the steps far below"

of the main characters: Duncan Idaho, Paul Atreides, Alia

caveats:
  - `main characters` uses a `mentions` proxy; the text does not define importance.
  - `explicit deaths` coverage is the admitted subset; absence is not evidence of absence.
```

The question is answered, but not overclaimed: Leto's metamorphosis is not a
death; Ghanima, Jessica, Stilgar, and Farad'n have no attested death in this
subset. The answer does not say they “survive.”

## Scene order and end scope

`corpora/profiles/dune/scenes.tsv` has 63 ordered scopes with page bounds.
`ask` maps every admitted event to a scope and order, and scopes the question:

```text
$ ./rheo-llm ask children-of-dune.pdf "who died by the end?" --through-page 160
plan: ... scope: through p160 (scope s53)
explicit deaths:
  - Namri — p151 — scope s51 (order 51) — "Namri's body hit him"
```

`--through-scope s55` scopes through page 167 and includes Namri, Duncan, and
Javid. `--through-page` and `--through-scope` are mutually exclusive; an unknown
scope or a page beyond the document refuses.

## Candidate gate

`src/bin/rheo-llm/candidates.rs` defines `Candidate`, `CandidateSource`,
`GateDecision`, `Attestation`, and `gate`:

- a candidate is admitted only when its entity, event type, page, and sentence
  match a source attestation;
- an unattested candidate is refused;
- a candidate after the end page is out of scope.

The Dune run reports `admitted 6; refused 40; out of scope 0`. The admitted rows
are the cited deaths; refused candidates appear only under `--explain`/`--json`.

```text
$ cargo test --test ask
17 passed
$ cargo test --bin rheo-llm
3 passed
$ cargo test --workspace
269 passed
```

## Hiley claims pilot

`tests/gold/hiley-claims.rhl` — 13 claims from PDF pages 1–5, each with
`@src`. `corpora/lexicon/hiley.lex` supplies exact phrases. The `.rhl` ask mode
uses the engine facts and the realizer; no reader guess.

```text
$ ./rheo-llm ask tests/gold/hiley-claims.rhl \
    "what are the main claims?" --lexicon corpora/lexicon/hiley.lex
  - The text asserts that process is the primitive notion.  [@src("hiley:p1")]
  ...
  - The text asserts that the process algebra is a Brandt groupoid.  [@src("hiley:p5")]
```

Term filtering:

```text
$ ./rheo-llm ask tests/gold/hiley-claims.rhl \
    "what does it say about process?" --lexicon corpora/lexicon/hiley.lex
  - process is the primitive notion
  - process is structured into orthogonal and symplectic groupoids
  - process relations constitute the holomovement
  - the process algebra is a Brandt groupoid
```

## Evidence

```text
$ cargo test --test ask
17 passed
$ cargo test --bin rheo-llm
3 passed
$ cargo test --workspace
269 passed
```

The real Dune PDF was extracted through the tesseract/poppler script and queried
end to end. The Hiley claims use the engine's facts, lexicon phrases, and spans.

## Gate

- one command on a real PDF;
- every answer row has a page or source span;
- unsupported questions refuse;
- entity ranking uses the profile's declared proxy;
- events are source-attested explicit rows, not closed-world;
- no free-form model answer;
- no domain concept is a CLI flag: profiles define entities, events, salience,
  scopes, labels, and intents.

## Falsifier

An unsupported question gets a fluent answer; a death row lacks a citation; a
“main” list lacks a method; a complete-sounding list hides missing coverage; a
closed-world narrative answer is produced without a complete roster; the reader
grades its own gold.

## Boundary

- This is a **pilot**, not a general question answerer. It supports profile
  entity/event intents and a `.rhl` claims list/filter.
- Entity ranking uses the profile's `mentions` proxy; it is not an objective
  literary judgment.
- Event coverage is the attested subset; absence is not evidence of absence.
- Scene order and end-scoped deaths are implemented for the Dune pilot; full
  `.rhl` narrative facts and full-roster coverage remain deferred.
- The candidate gate is exact against attestations; the WordNet/VerbNet reader
  (Phase K1+) is not built.
- The Hiley claims corpus is hand-authored gold, not a fuzzy reader.

## Consequences

- The end-user surface exists: point at a document, ask, get cited rows.
- The Dune example is a working acceptance test for the pilot.
- The next work is Phase K1: a candidate reader that can propose facts and
  deaths beyond the current lexical patterns, then the same gate verifies them.
