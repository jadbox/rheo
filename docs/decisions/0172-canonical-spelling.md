# 0172 — A rewrite whose sentence round-trips is canonical

**Status:** landed.

## The problem

Eight Python bodies re-emit differently after every reader and writer fix. Five
were the writer spelling a guard chain `elif` where the source wrote `if` or
`else: if`, and one lost a blank line. The body is correct; the text differs.

The grammar cannot keep the source's arm spelling: `elif c:` and `else:` +
`if c:` produce the same sentence (`otherwise [when c [...]]`), so the writer
must choose one. A writer that refused every such body would refuse most real
code; one that picked silently needed a reason for the reader to trust it.

## The law

A rewrite is **canonical** when the written body states the same sentence as the
source. The sentence is the contract; the adapter owns the spelling. Concretely,
`check` re-reads the emitted function and compares its sentence with the
source's, ignoring the leading name (a method re-read under its bare name states
the same body).

Measured, 8 installed packages:

```text
not-exact    8 -> 3
exact     5652 -> 5657   (98.1%)
byte-exact 2698 (unchanged — canonical bodies are not byte-exact)
refused     105 (unchanged)
corpus     4301 / 0 / 0 / 0
```

## Why it is not a licence to hide loss

The comparison is a *closure* check, not a similarity: the emitted text is fed
back through the reader. If the writer emitted something unreadable (a body
truncated at `return Annotated[` by a comment, as four bodies were before the
triple-quote fix) the re-read refuses and the body stays not-exact. If the
sentence changed, it stays not-exact.

## The three that remain

`CancelScope.__exit__` (anyio), one `_typing_extra` body, and
`BaseModel.__getattr__` (pydantic) have *different* sentences after the round
trip: the source's sibling `if` was read as a chain and the writer's `elif`
re-reads as an else arm. They are not spelling: closing them needs either the
source's arm spelling in the IR, or a proof that the preceding arm always exits
(which makes the merge sound). The measured rule for the next attempt: a merge
of a sibling guard into a chain is sound only when every preceding arm exits, and
that is a property of the arm, not of the text.

## Falsifiers

```text
click/testing.py            38/39 + 1 not-exact -> 39/39, 0 not-exact
pydantic/main.py            BaseModel.__getattr__ still not-exact
pydantic/_typing_extra.py   one body canonical, one still not-exact
```
