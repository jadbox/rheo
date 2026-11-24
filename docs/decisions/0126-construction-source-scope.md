# 0126 — Construction source scope

**Status:** Accepted (2026-11-24).
**Context:** A construction can name a source (`from pages 14–26 of book.pdf`) or
omit the document (`turn the section titles into an html list`). The latter is
not a parse failure; it is a missing input. Reading an ambient “current
document” at solve time would make the same sentence produce different artifacts
without a trace.

## Law

1. An explicit source in the sentence wins. `from pages A–B of <doc>` and
   `from the section titles of <doc>` bind at parse time.
2. Otherwise the request carries an unnamed source (`Pages { path: None }` or
   `Sections { path: None }`) with `SourceBasis::Scope`.
3. Exactly one document may be in scope: `--document <file>` on the CLI, a
   `document` argument on `rheo_build`. It is bound into the `Request`; the
   solver never reads ambient state.
4. Zero documents refuses: `... needs a source document`. More than one refuses:
   `... more than one document is in scope; name one`. No ranking, no recency.
5. The plan and report name the document and the basis (`explicit` or `scope`).
6. The artifact remains `constructed, not observed`. The document is an input,
   not a claim.

## Measurement

| check | result |
|---|---|
| `rheo_build` unit tests | unnamed pages/sections parse; one binds; zero and two refuse; explicit wins |
| CLI | scoped title list writes; unscoped refuses; explicit source overrides `--document` |
| service `rheo_build` | `document` binds; missing refuses; explicit wins; response carries `source` and `basis` |
| phrasing diagnostic | 24/30 resolved, 3/30 scope, 3/30 refused |
| gold | 56 exact cases |
| workspace | 130 suites, strict gate, clippy clean |

## Boundaries

- The remaining refusals are honest: an ambiguous noun (`put the chapter titles
  in a bulleted list`), an unsupported target (`html page`), and an ambiguous
  target (`into html`). They need a clearer sentence, not a scope.
- The constructor surface is frozen after this law. A new frame lands only with
  an exact gold case and an adversarial refusal.
- A model proposer is out of scope until the refusal cost is measured and a
  proposal gate proves zero false accepts.

**Falsifiers:** an unnamed source reads a document not passed to the request; two
documents resolve without a refusal; the report omits the source or basis; an
explicit source is overridden by the scope.
