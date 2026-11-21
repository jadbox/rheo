# 2026-11-21 — Which book should the next phase use?

## Question
Should the next phase add the **bash shell** as a quoting/decision domain, or the
**HTML5 Cookbook** as a recipe/planning domain?

Both are text-extractable and user-facing. They test different logical shapes:
bash is context-sensitive rules with an external oracle; HTML5 is procedure
composition with a weaker oracle. The choice determines whether the next layer
is **rule evaluation** or **planning**.

## Evidence

- `Learning the bash Shell, 3rd Edition.pdf`: 823 pages, text layer. Quoting at
  §1.9, variables and quoting at §3.4.1, quoting at §7.3.1. Bash itself is an
  oracle: expansion can be run and compared.
- `HTML5 Cookbook.pdf`: 252 pages, text layer. Recipes for forms, video, canvas,
  storage, etc. Browser support is version- and feature-dependent; the oracle is
  weaker than bash.
- Current engine: **198 tests**, one closure, one proof DAG, one certificate;
  decision-table optimizer with proof; Rust ownership probe at 20 snippets;
  voice coverage 95/95 and 20/20.
- Existing domains: HTML5 Pocket Reference (element facts), Dzogchen (argument),
  Rust (ownership rules). Bash adds context-sensitive expansion; the Cookbook
  adds procedures.
- Other books: *Children of Dune* (narrative events, no oracle),
  *English dictionary* (650-page image scan, lexical ambiguity),
  *The Undivided Universe* / *John Dee* / *Sacred Mushroom* (argument corpora,
  no external oracle), Hiley paper (GA, deferred).

## Constraints

- Every accepted claim has a span and a checkable proof.
- External oracle preferred; if the oracle is weak, the claim is marked as cited,
  not verified.
- No Rust parser, no GA, no training.
- Hand-lower the first slice; a parser/front-end is a later decision.
- Refuse unknown context, shell version, or browser support.
- One complex, one ledger; do not add a second execution model.

## Voices

### Carmack

Pick bash quoting. It is the smallest measurable thing with a real oracle. Take
one chapter, enumerate the contexts and contents, run bash on each, and compare.
If the table cannot predict expansion on a new context, stop. The decision-table
optimizer may reuse the same proof machinery.

The HTML5 Cookbook needs a planning schema, recipe authoring, and a browser
matrix. It is a bigger build with a softer oracle. Do it second, only if the
planning shape is the goal.

### Hiley

Quoting is a relation between the text, the context, and the expansion process.
A table can flatten that relation into labels. Preserve the context: command
argument, assignment, `[[ ]]`, `case` pattern, here-document. If the table loses
the relation, it explains nothing.

The Cookbook’s recipes are wholes of prerequisites, steps, and effects. A plan
is not a bag of steps; it must preserve order and dependency. Both proposals are
lawful projections, but bash is the smaller whole.

### Data

Bash gives me evidence I can check: run the expansion and compare. HTML5 browser
support is versioned and conditional; a claim without a version and a test is a
citation, not a verification.

For bash, refuse if the shell version or context is unstated. For HTML5, refuse
universal-support claims; accept “the recipe says X for browser Y” with a span.

## Dialectic

They agree on user value and on the need for an oracle. They agree the Cookbook
is the larger, weaker-oracle build.

They disagree on whether a table can preserve quoting context. The resolution is
scope: an enumerated context set, a named bash version, and a refusal for
anything outside it.

## Critique

“Useful for people” is not the same as “easy to verify.” A bash quoting
assistant is narrow but immediately testable; an HTML5 recipe planner is broad
but its plans may be plausible rather than correct. The project’s value is the
proof, so the narrower oracle wins first.

The second assumption is that a new book must be a new domain. Bash reuses the
decision-table and realizer layers with a new schema; that is a feature, not a
shortcut.

## Decision

**Recommend bash quoting first; hold the HTML5 Cookbook as the second
proposal.** The user selects. Neither is started by this note.

## Proposal A — bash quoting and expansion

**Book:** *Learning the bash Shell*, 3rd Edition, §1.9, §3.4.1, §7.3.1.

**Domain:** when a variable/expansion must be quoted; what happens without
quotes; how `$@`/`$*` differ; when globbing/word splitting changes the result.

**First slice:** 12 cases across contexts:

- command argument;
- assignment right-hand side;
- `[[ ]]` test;
- `case` pattern;
- here-document;
- `for` list.

Contents: empty, spaces, tab/newline, `*`, `?`, `[`, `$`, backslash, quote.

**Oracle:** run the same expansion in `bash` with a controlled environment; record
the expected output and exit status. Shell version is named.

**User value:** “Do I need quotes around `$var` here?” with a cited rule and a
proof; “why did my loop split on spaces?”

**Gate:** 12/12 expansion agreement; every rule cites `bash:p…`; unknown context
or version refuses; one `--say` explanation; no per-case rule.

**Cost:** low. Text is extractable; no parser; uses the existing table/realizer
machinery.

**Falsifier:** a new context needs a per-case rule; bash versions disagree; the
table cannot predict expansion; the explanation is just “quote it.”

## Proposal B — HTML5 Cookbook recipe planner

**Book:** *HTML5 Cookbook*, 252 pages. Start with one chapter, e.g. forms or
video.

**Domain:** recipes as plans: problem, prerequisites, steps, APIs, browser
support, caveats, output.

**First slice:** six recipes from one chapter, hand-authored as facts:

- `recipe(r)`, `step(r, s)`, `requires(s, p)`, `produces(s, o)`,
  `uses_api(s, a)`, `supports(recipe, browser, version)`, `caveat(r, c)`.

**Queries:** “plan for X”; “does recipe A require B?”; “which recipe produces
Y?”; “is this supported in browser Z?”; “what is missing?”

**Oracle:** a headless browser or HTML parser for snippets where feasible;
browser-support claims stay cited, not universally verified. The plan proof is
the composition of prerequisites and effects.

**User value:** a cited how-to plan for web developers; refuse when the book
lacks a recipe or the support claim is unstated.

**Gate:** 10/10 plan queries; every step cited; missing prerequisite refuses;
browser claim names a version; no speculative step.

**Cost:** medium/high. New planning schema, recipe authoring, weaker oracle.

**Falsifier:** recipes do not compose; the plan is just a list of steps; support
claims cannot be scoped; browser oracle is unstable.

## Tasks

- [ ] User selects Proposal A or B.
- [ ] If A: extract bash §1.9/§3.4.1/§7.3.1; author 12 cases and the bash oracle.
- [ ] If A: define the quoting schema; cite every rule; add one `--say`
      explanation.
- [ ] If B: extract one Cookbook chapter; author six recipes and ten queries.
- [ ] If B: define the plan/effect schema; add the browser/citation boundary.
- [ ] Record the chosen decision and falsifier before implementation.

## Falsifier

The chosen domain cannot produce a checkable claim on its first slice, or the
first slice needs a per-case rule (no compression), or the explanation is only a
restatement of the tool’s output.

## Sources

- Book metadata and text extraction, 2026-11-21:
  `Learning the bash Shell, 3rd Edition.pdf` (823 pp., text layer);
  `HTML5 Cookbook.pdf` (252 pp., text layer).
- `docs/whitepaper.md`; `docs/testing.md`; `tasks.md`.
- Data profile: Perplexity search, 2026-11-21 (fictional character; review voice).
