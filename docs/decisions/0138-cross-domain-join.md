# 0138 — Cross-domain join: one quantity, two artifacts

**Status:** Accepted (2026-11-26).
**Context:** A prose quantity and a code constant are different atoms even when
they share a number. `rheo ask` could read a book or a crate, but not compare
them. This is the first capability that learns a value from a document and
checks it against a program.

## Decision

1. **One declared namespace.** The join is licensed by an explicit map,
   `term<TAB>SYMBOL`, one entry per line. A term with no entry refuses. There is
   no name similarity, stemming, or embedding, and a duplicate term with a
   different symbol refuses.
2. **Two exact extractors, one value shape.**
   - Prose: [`rheo-read::quantities`](../../crates/rheo-read/src/quantities.rs)
     extracts `[the|a|an] <term> is|are|equals|= <number>` with page and
     sentence. Hedges (`about`), bounds (`at least`), ranges (`3 to 5`),
     negation, pronouns, and non-numeric values refuse.
   - Code: [`plugin-lsp::constants`](../../crates/plugin-lsp/src/constants.rs)
     reads `const`/`static` items lexically, skipping comments, strings, and
     `const fn`; canonicalizes radix and type suffixes; marks an expression
     value `opaque`.
   Both produce canonical decimal/float/string text, so equality is textual and
   exact.
3. **The join is a report, not a score.** For every mapped term it reports
   `agree`, `contradict`, `missing` (symbol declared but absent), `unmapped`
   (term with no declaration), `opaque`, or `ambiguous` (two constants with the
   same name). Every row cites the document page and sentence and the code file
   and line. Exit: `0` agree, `1` missing/unmapped/opaque/ambiguous, `2`
   contradiction.
4. **One law, two surfaces.** `rheo_simplify::join` is the implementation.
   `rheo-llm join` is the CLI wrapper; the `rheo_join` MCP tool is the service
   wrapper. The service resolves workspace-relative paths and refuses a path
   that escapes the root.
5. **No semantic join.** The map is the authority. A prose sentence that
   "means" a constant but is not declared is `unmapped`; the translator, not the
   join, is where that boundary would move.

## Why

This is Commander Data's first genuine cross-artifact move: read a value from a
book, read the constant from the program, and say whether they agree, with both
citations. It is narrow — quantities and constants — and exact. The falsifier is
the compiler and the quote, not an opinion.

## Non-goals

- No comparison of arbitrary prose to code semantics; that needs the translator.
- No evaluation of constant expressions; `1 + 2` is `opaque`.
- No guessing a symbol from a term; the map is explicit.

## Measurements

- `crates/rheo-cli/tests/join.rs`: 4/4 (agree + contradiction with both
  citations, clean join, unmapped + opaque refusal, conflicting map refusal).
- `crates/rheo-simplify/src/join.rs`: 2/2 (partition, conflicting map).
- `crates/rheo-serve/src/lib.rs`: `rheo_join` tool test, 1/1.
- Constants extractor: 4/4; prose quantities: 3/3.

**Falsifier:** a constant that differs from the prose and is not reported, or a
term mapped by similarity instead of a declaration.

## Sources

[`docs/whitepaper.md`](../whitepaper.md) §9/§11,
[`experiments/compaction/2026-11-26-experiment.md`](../../experiments/compaction/2026-11-26-experiment.md),
[`0132`](./0132-corpus-driven-code-development.md) (the book as lexicon).
