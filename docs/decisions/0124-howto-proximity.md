# 0124 — How-to passages require local proximity

**Status:** Accepted (2026-11-23, bug fix).
**Context:** `How do I make a bullet list in html?` returned a 70-word HTML
attribute block from the input-password entry because its bag-of-words fallback
found `list="..."` and a later `bullets` on the same unpunctuated page. The
`ul` entry was also returned, but the false passage came first.

## Rule

The how-to content fallback requires every non-stopword query term to occur in
one **12-token window** of a prose sentence. Exact quoted matching and
article-flexible phrase matching are unchanged.

Trailing context after `in`, `on`, `under`, `using`, or `with` is removed as a
fallback core phrase. If the core rather than the full phrase matches, the reply
says so: `using attested core ...; the requested context is not in the
document`. The user's values are substitutions, not attested facts.

A how-to hit is also a **section**, not one sentence. The matched sentence is
expanded by a bounded line window. When the next page continues the entry
(`Attributes`, `Usage`, `Example`, …), its `Example` block becomes a separate
cited row. The example's own page is the proof; it is not attributed to the
definition page.

- A scattered attribute list is not a procedural passage.
- A matching element definition (`unordered list with bullets`) remains.
- The result is still labelled `passages, not a procedure`; the reader does not
  invent steps.

## Evidence

| check | result |
|---|---|
| `tests/query.rs::how_to_rejects_scattered_attribute_noise` | p1 attribute block rejected; p2 definition and p3 `Example` retained; trailing `cat, dog, fish` context noted |
| existing how-to gold | create/redirect/quoted/scope cases unchanged |
| `cargo test --workspace` | 126 suites, 0 failures |
| strict gate | exit 0 |
| clippy | clean |

The real HTML5 check now returns only the `ul` page:

```text
passages: make a bullet list
  - make a bullet list — p152 — "ul
<ul> . . . </ul>
Defines an unordered list ..."
  - make a bullet list — p153 — "Example
      <ul>
        <li>About</li>
        ...
      </ul>"
note: passages, not a procedure
note: using attested core `make a bullet list`; the requested context is not in the document
```

**Falsifier:** a scattered attribute block or an unrelated page is returned as a
how-to passage while the local definition exists.
