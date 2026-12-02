# 0179 — The answer body is one row plus witnesses

**Status:** accepted and landed for the library and profile/ledger answer paths (2026-12-02); the service wrapper passes the reader envelope through. The scope/branch/suggest answer branches remain.

## The question

A4 fixes the envelope's outer shape and says the body is `rows | artifact`. A
question's answer is neither a witness row nor a constructed artifact: it has a
text, a verdict, and typed fields (`count`, `value`, `threshold`, `scope`), and
its witnesses are rows. What is its body?

## Evidence

Two JSON paths exist today for one question:

- the profile/ledger path builds one flat object with `document`, `question`,
  `outcome`, `reason_code`, `count`, `value`, `threshold`, `comparison`, `notes`,
  `rows`, `profile`, `plan`, `entities`, `relations`, `intersection`,
  `candidates`, `retries`, `absence`, `scope`;
- the library/discovery path builds a different flat object with `answer`,
  `count`, `document_hash`, `hint`, `notes`, `outcome`, `reason_code`, `rows`,
  `scope`, `status`.

`check --json` already uses the envelope with **verb-specific rows**: a summary
row per file, then a row per body that differs or refuses. That is the precedent:
the envelope guarantees the outer keys; a row is a labelled object the verb
defines.

## Decision

**An answer is the first row, followed by its witnesses.**

```text
rows[0] = { label: "answer", detail: <text>, outcome, reason_code,
            count?, value?, threshold?, scope?, … }   the verb's schema
rows[1..] = { label: "witness", detail: <quote>, page, proof, support }
```

- No third body variant. The body is still `rows | artifact`; an answer is the
  first row, and a witness is a row. A client reads `rows[0].detail` for the
  answer text and filters `label` for witnesses.
- The envelope's `status` is the verdict (`ok | refused | unknown`); the row's
  `outcome` is the finer word the reader uses. `reason_code` and `reason` stay
  envelope-level (the request's verdict), not per row.
- The verb's scalar fields live on the answer row (`count`, `value`,
  `threshold`, `scope`, `profile`). They are typed by the verb, not by the
  envelope; a second verb's row need not share them.
- Both paths converge on this one row. The flat top-level keys become row
  fields; there is no compatibility layer and no second shape.

## Why not the alternatives

- **A third `Answer(Json)` body** makes the envelope a tagged union of three
  shapes; the client must branch twice (body kind, then verb). The row already
  carries a label and a schema.
- **Keeping the flat object** leaves two outer shapes and defeats A4: the same
  request answers differently on the CLI and the service.
- **Mapping only the witnesses to rows and keeping the scalars at the top**
  puts the answer's typed fields beside the envelope's fixed keys; the outer
  shape then grows per verb, which is what A4 removes.

## Falsifier

- The same question on both paths returns the same outer keys and the answer at
  `rows[0]`.
- A refusal is the same envelope with `status: refused`, an **empty** body,
  and a named `reason_code` plus the refusal text in `reason` — never a flat
  error object. A proof or support failure is the one exception: it carries a
  single `failure` row with the checkable evidence, because naming the failed
  role is the refusal's proof.
- A client that only knows the outer keys can still find the answer text.

## Carrier

The answer starts in the **reader**, which serialized it with `serde_json`,
while the envelope is `plugin_api::Json`. Resolved 2026-12-02: the reader adopts
the envelope (option B), not a CLI-side converter. The reasons are the ones the
decision already names — one writer, no compatibility layer, the service as a
passthrough — and the `check` precedent builds its envelope at the verb. The
reader stays the one writer of an answer; the CLI passes its bytes through; the
service wrapper is the next commit. A boundary converter would leave two shapes
and need a second converter for the service.

## Open

The `plan`, `entities`, `relations`, `intersection`, and `candidates` fields are
diagnostics, not answer fields. `rows[0].detail` is the answer **text** (a
string); the typed fields are siblings on the row. The diagnostics stay there
until a consumer shows which subset must move behind `--explain`.
