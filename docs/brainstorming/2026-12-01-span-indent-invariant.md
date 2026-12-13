# 2026-12-01 - The span-indent invariant

Method: [`docs/brainstorming.md`](../brainstorming.md). Status: design note after
four measured losers. Nothing here is adopted yet.

## The question

A clause's code span can be multi-line (`println!(` with its arguments on their
own lines). When the sentence is projected back, what indentation must the
writer give those lines so that the emitted source re-reads to the same
sentence? Four attempts failed; this note states the invariant they were
missing.

## Evidence (all measured this session)

```
1  bracket a composed arm only            lossy 2
   span keeps absolute indentation; the arm moves one block deeper, +4 spaces
2  bracket + flatten the span             differs 1
   the bytes the patch must keep are reflowed
3  bracket + relative span + reindent     4291 exact, differs 1, lossy 1,
   inconclusive 2, 2 unit tests fail
4  relative span + reindent, no bracket   4293 exact, 0/0/0 on the patch path,
   `the_two_else_spellings_keep_their_form` fails: re-read indents +1 pad
```

Attempt 4 is the important one: it proves the arm bracket was never the cause
for `print_json` (differs) or `run_scope_branch` (lossy) -- their failures were
span layout. It also isolates the remaining defect.

## The invariant

> A span's layout is relative to its **statement**, and the writer's pad is the
> statement's own column. Reader and writer must share the base; neither may
> infer it from the text it happens to hold.

Concretely, with `b` = the statement's column in the emitted body and `s` = the
span's own shift (arguments one pad in, a closing delimiter at the statement's
column):

```
emit     first line at b, continuation at b + s
re-read  dedent every continuation by b   -> s again
```

Attempt 4's writer does the first half and the reader does the second half with
**a different `b`**: it dedents by the first non-empty line of the *body slice*,
which equals the statement's column only for a statement at the block's base.
At depth 2 they differ by one pad, which is exactly the measured 8 -> 12.

## The rule that follows

`dedented(body)` is the wrong place: a body has no single statement column. The
dedent belongs where the statement's column is known -- the clause builder that
already sees the statement's line -- and the writer's `reindent` must take the
same number. One helper, `statement_base(line) -> usize`, read by both sides.

## Falsifier

`the_two_else_spellings_keep_their_form` (already in the repo) plus a synthetic
span at depth 2:

```rust
fn f() {
    let x = 1;
    println!(
        "{}",
        x
    );
}
```

Accept only if `explain(source)` -> `synthesize` -> `explain` is the identity and
the corpus stays `4292-4293 exact / 0 differs / 0 lossy / 0 inconclusive`.

## Why this is not attempted tonight

Four attempts each moved one failure class to another, and the last one was
green on the patch path while wrong on re-emission. A fifth attempt without
moving the dedent to the statement's column would be a guess; the invariant and
the falsifier are now recorded, which is the part that was missing.

## Sources

- `crates/rheo-rust/src/reader_seq.rs` (`dedented`, `statements`)
- `crates/rheo-rust/src/code_prose.rs` (`explain_body_inner`, `bracket_guard_body`)
- `crates/rheo-rust/src/spec_rust.rs` (`rust_sequence` value slots)
- `tasks.md`: losers 1-4, 2026-12-01
- `crates/rheo-rust/tests/chain_tail.rs::the_two_else_spellings_keep_their_form`