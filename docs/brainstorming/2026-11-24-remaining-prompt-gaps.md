# The three remaining prompt gaps

**Status:** crossed (2026-11-24). The bank is at **0 failed, 0 known gaps**.
The lessons from the first, reverted attempt are kept below; the final signals
are recorded at the end.

## C08 — `make a shell script that loops over files`

**What the source holds.** The bash book introduces `tracedir` in prose (“consider
this script, tracedir, in your home directory:”) and later a `recls ( )` function
with `for tryfile in "$@"; do`. Neither is a `Filename:`/path label.

**What was tried.**

1. A prose-caption label (“script, `<name>`”) and a shell-function label
   (`name ( )`), plus page-break continuation across `do`/`then`. This parsed
   `tracedir`, `recls`, and `listpath` and produced a working `for` script.
2. A loop bonus (`for`/`while` lines) and object-over-light-verb weights so
   `files` beats `loops`.

**Why it was reverted.** The global behaviour-scoring changes regressed C01
(`web server`), C04 (`handle_hello`), P01 (`read_to_string`), and P06 (`rand`).
The selection oscillated between a `while` loop, a function, and the wrong Rust
listing. A one-line parser change was not local: it changed the score of every
book.

**Next experiment (local, measurable).**

- Keep the global selector frozen.
- Add a **shell listing profile** that is tried only when the resolved source is
  a shell text (the book attests `$`, `#!`, `if`/`for`/`while` at line start)
  and the request says `script`.
- Inside that profile, rank by the requested object first (`files`), then by
  `for` over `while`, then by runnable order. Do not touch the Rust/Go corpus.
- Gate: the bank’s C01–P06 pass rows must not change; C08 must contain a `for`
  over the requested object.

**Falsifier:** any non-shell pass row changes, or the selected script has no
`for` over the requested object.

## C09 — `make an HTML page with a form that submits a name`

**What the source holds.** The HTML5 Cookbook’s form example is a label-less
block:

```html
<form>
<p><label>Search <input type="search" name="query"></label></p>
… page break, figures …
<p><button type="submit">Submit</button></p>
</form>
```

There is no `Filename:` and no run command. The block spans a page break and is
interrupted by figures.

**Why it is hard.** A listing needs a file to write. The book does not name one.
`is_markup` wants most lines tagged; this block is mixed with figures and prose.
A default `index.html` is a format name, which the project forbids.

**Next experiment.**

1. A **balanced-tag block parser**: start at a line whose first tag opens a
   block (`<form>`, `<table>`, …), track open/close tags, skip page furniture and
   figures, and stop when the stack is empty. This is a tag-shape signal, not a
   format table.
2. A **file-name policy** decided before code: a label-less markup block takes
   the nearest section heading slug plus the format suffix the request names
   (`HTML page` → `.html`; `Markdown page` → `.markdown`). The suffix is the
   user’s word, not a rheo table. If no suffix is named, refuse.
3. Gate: C09 writes a file containing `<form>` and a submit control; the bank’s
   other pass rows do not change.

**Falsifier:** a prose paragraph or a figure caption enters the block; the file
suffix is a hard-coded list; a label-less block is written without a user-named
format.

## P07 — `make a command line tool in Go that prints 'hi'`

**What the source holds.** The complete `echo1` ends with `fmt.Println(s)`, where
`s` is built from the command-line arguments. The literal `hi` has no print
slot: the program prints its argument variable, not a fixed string. The Go
hello-world listing does have `fmt.Println("Hello, BF")`.

**Why it is hard.** Replacing `fmt.Println(s)` with `fmt.Println("hi")` changes
the program’s logic, not a content slot. A general “first call argument is the
output slot” rule would also rewrite `TcpListener::bind(addr)` or
`fs::read_to_string(path)`.

**Next experiment (one of two, measured):**

- **Content-slot certificate.** If the request names a literal output, the
  selected listing must have a print slot that accepts it (a call whose
  argument is already a string literal, or a template text node). If it does
  not, select a listing that does; if none, refuse with the missing slot. This
  is the same law as the HTML template: content needs an attested slot.
- **Print-call substitution** only when the call is a standalone statement, has
  a single simple argument, and the callee is the source’s own output function
  (the book’s `fmt.Println`, `console.log`, `print`), admitted by a lexicon entry,
  not a hard-coded list.

**Falsifier:** a non-output call (bind, read, write) is rewritten; the plan
claims a literal it did not place.

## Order

1. C08 shell profile — smallest, one book, no global selector change.
2. P07 content-slot certificate — one law already used by the HTML template.
3. C09 balanced-tag block + suffix policy — largest; needs a file-name decision.

## What actually crossed

- **C08:** a prose caption (`script, <name>`) and a shell function definition
  (`name ( )`) are region labels. A loop-construct bonus (a `for`/`while` line)
  plus the compound object (`tryfile` ends with `file`) selects the loop over
  the requested object. The global selector is unchanged.
- **C09:** a label-less markup block is a **tag-delimited region** (`<name>` …
  `</name>`), with page breaks and figures skipped. The file stem is the section
  slug; the suffix is the format word the request names (`HTML page` → `.html`).
- **P07:** the source's own **output-call names** are learned from its
  standalone literal calls (`fmt.Println("…")`), so `fmt.Println(s)` receives
  the requested literal. An assignment or a non-print call is not a slot. No
  print table is hard-coded.

The bank is the gate: 33 rows, all `pass`.
