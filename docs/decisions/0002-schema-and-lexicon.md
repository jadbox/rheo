# 0002 — Schema predicates, definitions, and the translator lexicon

**Status:** Accepted for the translator stage (2026-11-20).
**Context:** The demo asks *“Can `<a>` contain `<a>`?”* But the source may not use
the word **contain**, or it may define containment differently. The reasoner has
no English semantics; the answer depends on the schema definition.

## Decision

1. **The reasoner is English-blind.** A `.rhl` predicate is a schema symbol with
   declared sorts and a definition. `contains`, `content`, `interactive_element`,
   and `violates` have meaning only through their facts/rules and page spans.
2. **A definition is a rule/fact with a span.** The book's own wording is the
   authority. For the HTML5 `<a>` entry, the relevant sentence is:
   *“There must be no interactive content ... contained in an `a` element.”*
   The demo defines `contains(parent, child)` as **direct content-model
   nesting**, not arbitrary DOM descendant containment. If the book means
   descendant containment, that is a different predicate and rule.
3. **The translator owns a lexicon, not the engine.** A lexicon entry maps a
   surface phrase to a schema predicate, a definition id, and a span. Paraphrases
   that share the defined relation map to the same predicate; a different
   definition maps to a different predicate or a refusal.
4. **Unknown or ambiguous terms refuse.** If the book does not define the term,
   or two definitions conflict, the translator returns `Refusal`/`Ambiguous`.
   The engine returns `Unknown` with the missing predicate; it never falls back
   to string similarity, stemming, or embeddings.
5. **Predicate names are arbitrary.** A book may say “inside”, “permitted
   content”, or “may not include”; the schema can use `content_model_contains`
   or `violates`. The identity is the definition and the citation, not the
   English word.
6. **Definitions can be updated without retraining the engine.** A definition
   edit is a rule/fact edit with a span; `retract`/`branch` rederive. The
   translator's lexicon is a separate, measured artifact.

## Demo mapping

| Source phrase | Schema predicate | Definition | Not |
|---|---|---|---|
| “contained in an `a` element” | `contains(parent, child)` | direct content-model nesting, p. 14 | DOM descendant or runtime layout |
| “Permitted content: Transparent” | `content(element, transparent)` | content-model category, p. 14 | actual child nodes |
| “interactive content (`a`, `button`, ...)” | `interactive_element(e)` | category membership, p. 14 | every clickable element |
| “There must be no interactive content ...” | `violates(parent, child)` | rule over element/interactive/contains, p. 14 | browser enforcement |

If the book says “an `<a>` is transparent but may not contain interactive
elements”, the same `violates` rule applies. If it says “an `<a>` may not contain
another `<a>`” directly, the translator can emit `violates(a, a)` as a **fact**
with the same span; the rule is then redundant but the answer is the same. If it
uses “contain” for a transitive descendant relation, the schema needs
`descendant_contains` and a transitive rule; the direct-containment rule must not
be reused.

## Gates

1. **Paraphrase invariance.** Sentences with the same definition but different
   surface words produce the same `.rhl` predicate/definition; the engine answer
   is unchanged.
2. **Definition sensitivity.** Changing the definition (direct vs. transitive
   containment) changes the schema and the relevant answers; the old answer is
   not silently retained.
3. **Refusal.** A sentence whose relation has no schema predicate/definition
   produces `Refusal`/`Ambiguous`, not a guessed predicate.
4. **Citation.** Every definition and every emitted clause cites a span that
   resolves in the source manifest.

**Falsifier.** An answer that changes when only the surface word changes but the
definition is identical; an answer that stays the same when the definition
changes; any string-similarity or embedding fallback in the translator.

## Consequences

- The demo's `<a>` answer is a **conditional** answer: “No, under the book's
  content-model definition of containment, because `<a>` is interactive content.”
- If the book does not define containment, the correct output is `Unknown` with
  the missing definition, not “No.”
- The schema/lexicon layer is R6 work; the reasoner side is already independent
  of English.
