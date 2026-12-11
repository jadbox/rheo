# The discourse master — 2026-12-11

The claim: a book is a question space, not a database. A domain master does
not only extract claims; it keeps the author's relations — definitions,
arguments, contrasts, examples, questions — with the span that carries them,
and assembles an answer from those relations. An answer is a cited assembly or
a named refusal. The text is the authority.

This is the first engine slice: `rheo_read::discourse` and
`rheo-discourse <file> <question>`.

## The law

`read(label, text)` splits the text into sentences (the reader's own
`sentence_spans`: wrapped lines, fences, headings) and classifies each one:

- **Definition**: a copula or a definitional cue (`is defined as`, `refers to`,
  `means`). The term is the subject, stripped of its article.
- **Argument**: a `because`/`since` clause (conclusion before, premise after)
  or a `therefore`/`thus`/`hence`/`consequently`/`so` clause (premise before,
  conclusion after).
- **Contrast**: `but`, `however`, `unlike`, `in contrast`, `on the other hand`,
  `whereas`, `rather than`, and `distinction/difference between A and B`.
- **Example**: `for example`, `for instance`, `such as`, `consider`.
- **Question**: a sentence ending in `?`.
- **Claim**: the rest.

OCR page furniture is not prose: `=== page N ===` and a short running head
ending in a page number are replaced by blank lines, preserving the line
count so the citation stays exact.

The question compiler is a closed set of shapes:

| shape | answer |
|---|---|
| `what is X?` / `define X` | the exact definition; else cited passages; else refusal |
| `how does X differ from Y?` / `compare X and Y` | both definitions and a contrast that names both; else refusal |
| `why ...?` | an argument whose conclusion carries the question's terms; else cited passages or refusal |
| `what example ...?` | an example whose instance carries the terms; else refusal |
| `what does the text say about X?` | up to three cited passages; else refusal |

Every quote in an answer is a substring of the source. The template is the
only new text. A question the text does not answer is a named refusal, not a
guess.

## The hermetic proof

`crates/rheo-read/src/discourse.rs` has six tests over one small passage:

- a definition is quoted with its line;
- a comparison uses both definitions and the text's contrast;
- a why-question reconstructs the argument (`The text argues that ... because ...`);
- an example question quotes the instance;
- an out-of-text question is a named refusal;
- every quoted clause is a substring of the source (no invented quote).

`cargo test -p rheo-read discourse` → **6 passed**. The `rheo-read` lib is
**255 passed, 2 ignored**.

## The live demo

On `docs/philosophy.md`:

```
$ rheo-discourse docs/philosophy.md \
    "How does the implicate order differ from the explicate order?"
The text distinguishes the implicate order and the explicate order. It contrasts
them: "In *Wholeness and the Implicate Order*, David Bohm develops a distinction
between **explicate order**, in which things appear as separately located forms,
and **implicate order**, in which their relationships are enfolded within a wider
organization." [docs/philosophy.md:37]
```

```
$ rheo-discourse docs/philosophy.md "What does the text say about the holomovement?"
The text touches on the holomovement: "His **holomovement** names the undivided
movement within which such orders unfold and enfold." "Implicate/explicate
order, holomovement, and rheomode." [docs/philosophy.md:37, docs/philosophy.md:228]
```

A question the text does not argue is refused:

```
$ rheo-discourse docs/philosophy.md "Why is the engine's answer exact?"
The text does not answer this: no argument or passage names is the engine's answer exact.
```

The `--json` form carries `kind`, `text`, and `cites` for a caller.

## The book boundary

On a 551-line section of *The Undivided Universe*:

```
$ rheo-discourse undivided-section.txt \
    "What does the text say about the quantum potential?"
The text touches on the quantum potential: "The movement of the beables becomes
manifest only at the large scale level under conditions in which the quantum
potential can be neglected." [undivided-section.txt:308]
```

The comparison refuses on this section:

```
$ rheo-discourse undivided-section.txt \
    "How does the implicate order differ from the explicate order?"
The text does not answer this: the text has no definition or contrast for the
implicate order and the explicate order.
```

That is the honest boundary, not a bug to hide: the section's OCR sentences do
not state a clean two-term contrast that the single-sentence reader can cite.
The clean philosophy text answers; the OCR section refuses. A refusal is a
finding about the corpus, not a failure of the law.

## The next laws

1. **The argument spans sentences.** A premise and conclusion usually live in
   two sentences or a paragraph, not one `because` clause. The relation reader
   needs a paragraph window and a premise/conclusion pairing law.
2. **The definition is the text's, not the copula's.** The book defines terms
   through apposition, italics, "we call", and the glossary. The exact-copula
   reader finds only a slice; the definitional cues of the claim reader
   (`cue_definition`, class-inclusion, `we call`) must feed the graph.
3. **The why-matcher is not a keyword score.** A question's intent is a target
   claim; the argument is selected by the claim's identity, not by overlapping
   terms. Until that identity exists, a weak match is a refusal.
4. **The gold set is subgraphs, not strings.** A subtle question's answer is a
   supported subgraph (definition + contrast + argument + caveat) with exact
   cites. Coverage, citation precision, refusal correctness, and zero invented
   quotes are the metrics. The book's question space is the denominator.
5. **Minimality.** The planner chooses the smallest cited assembly that closes
   the question; a bibliography line or a heading is not evidence.

## The ontology is literal: the graph is explicate

Bohm is explicit that enfoldment "is not merely a metaphor, but ... has to be
taken fairly literally" (p. 354). An explicate structure is one whose "basic
parts are separate and distinct and outside of each other" (p. 361); a square
grid is his example. The implicate order is the whole enfolded in each region
(the hologram, the glycerine, the quantum field), with the parts internally
related. The holomovement is the ground; explicate forms are sustained by
recurrent enfoldment and unfoldment (pp. 357-359).

By that definition the discourse graph is an **explicate** structure: nodes
and edges are separate and externally related. It is not the implicate order,
and calling it so was an abstraction of exactly the kind Bohm warns against.
The text is the holomovement; the graph is a partial explication of it; the
cited answer is another explication. The implicate order is the generative
whole the graph approximates, not the graph.

What a literal implicate representation would require: (1) each part enfolds
the whole (the paragraph's argument, not an isolated sentence), (2) internal
relations (a term's identity is its place in the whole), (3) the whole prior
to the parts, (4) order as a process of enfoldment and unfoldment. The current
single-sentence relations fail all four; the paragraph-window argument reader
is the first step toward (1) and (2).

Active information: a form with little energy in-forms a greater energy
(p. 35); the form, not the amplitude, matters. The question is the low-energy
form; the engine's search is the greater energy; the answer is the explicate
unfoldment. A keyword score is magnitude, not form: the `why` matcher must
select by the claim's identity, not by shared words. Potential, active, and
inactive information (pp. 79-82) are the three states of a passage: retrieved,
cited, and closed.
