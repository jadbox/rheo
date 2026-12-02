# 0171 — A header keyword is part of the body

**Status:** landed, all three parts: `async def`, `async with`, `async for`.

## The law

A keyword in a definition's or a control statement's header that changes what
the code does is part of the sentence, and the writer must reproduce it. The
adapter owns the spelling; the sentence carries the fact.

## Part 1 — `async def` (landed)

Measured defect: `function_range` started at `def`, skipping the six bytes of
`async `, so

- the read text and the compared text excluded `async`;
- `py_source` had no input for it and emitted `def`;
- `check` therefore reported an `async` body **byte-exact while the writer
  dropped the keyword** — a coroutine rewritten as a function that returns one;
- `simplify` on an async reducing loop wrote a file that failed
  `python3 -m py_compile` (the write gate caught it, the report did not).

The law fixes four things at once:

1. the range starts at the keyword, so `async` is inside the text the reader
   compares and any loss is visible;
2. `synthesize_spec_with` takes `is_async`, resolved by `rheo_py::is_async`;
3. one head builder: `py_function` duplicated the `def` line and learned no
   keyword; it is deleted, and every body path formats the one `head`;
4. an indented async method now dedents like a sync one (`own_text` base), which
   is why the figure moved far beyond the async bodies themselves.

Measured (8 installed packages, 5765 functions):

```text
exact       5494 -> 5578   (95.3% -> 96.8%)
byte-exact  2473 -> 2689
not-exact    107 -> 23
refused      164 -> 164
packaging    497/502, 0 not-exact, 5 refused (unchanged)
corpus       4300 / 0 / 0 / 0
```

Falsifiers:

```text
check /tmp/opencode/a1.py          1 exact (1 byte-exact)   # async def + await
check /tmp/opencode/a5.py          1 exact (1 byte-exact)
check /tmp/opencode/a8.py          1 exact (1 byte-exact)   # async method in a class
simplify a6.py and save            writes `async def`; py_compile passes
```

## Part 2 — `async with` and `async for` (landed)

60 refusals over 4 packages (31 `async with`, 29 `async for`). The same law
applies at the clause: the keyword is stated, so it cannot be dropped.

Landed for `async with`: `Stmt::With` gains `keyword`, the clause form carries it
(`with` / `async with`), and the frame and the writer pass it through, so a plain
`with` cannot be emitted for an async scope. Measured over 8 packages: exact
**5578 -> 5603 (97.2%)**, refusals **164 -> 139**, not-exact unchanged at 23;
corpus 4300 / 0 / 0 / 0; suite green; clippy 0.

```text
sentence   `async with `lock` [..]`      `async for each `x` in `xs` [..]`
IR         Stmt::With { keyword, bindings, body }
           Stmt::For  { keyword, .. }
writer     emit `{keyword} ` before the header; plain `with`/`for` is keyword ""
```

A spelling row, not a new law: the scope and loop laws are unchanged; only the
keyword is added to the sentence and the statement. The writer must never
silently emit plain `with`/`for`.

`async for` is the same law on `Stmt::Loop` (`keyword: "for"` / `"async for"`). The
eternal loop states `loop`; a writer that cannot spell a keyword refuses it by name
(Python has no eternal loop, Rust and TypeScript accept `loop` only with an empty
header).

Measured over 8 packages: exact **5603 -> 5633 (97.7%)**, refusals **139 -> 109**,
not-exact unchanged at 23; corpus 4300 / 0 / 0 / 0; suite green; clippy 0.

## Falsifiers, all met

```text
check a9.py    async with        1 exact (1 byte-exact)
check a10.py   async for         1 exact (1 byte-exact)
corpus         every gate        4300 / 0 / 0 / 0
```

## Why not a per-phrase table

`async` is a language keyword that changes evaluation (a coroutine, an
asynchronous context, an async iterator). It is not decoration and not a Rust or
Python idiom: any adapter whose language has such a keyword adds a row to its
header vocabulary and carries it through the one statement it belongs to.
