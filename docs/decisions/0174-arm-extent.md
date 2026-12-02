# 0174 — Should the reader mark a guard's arm extent?

**Status:** **dropped**. The trigger was run: the arm that moves is a composed
binding arm, so a text-guarded marker cannot exclude it. See "Trigger result" at
the end. `add` needs the IR tail-marker alternative.

## The question

Should the reader spell a composed guard arm as `when c, [<run>]` so the clause
grammar can read the arm's extent, when 0173's grammar rule could not?

## Evidence

0173 step 1 (grammar reads the run from the following clauses) was measured:

```text
wide rule      add 11/11 byte-exact · corpus 4303 -> 4287 · lossy 16 · inc. 18
narrow rule    first clause must be `binds` · corpus 4291 · lossy 12 · inc. 14
```

Loser 13 (the reader brackets a composed arm) was also measured, on an earlier
tree:

```text
composed arm   add 11/11 byte-exact · corpus 4302 -> 4298 · lossy 2
               bodies: print_json (rheo-cli/src/ask.rs), run_scope_branch
                       (rheo-read/src/bin/rheo-read.rs)
```

This turn measured the two bodies' sentences, clause by clause:

```text
print_json
  `print_json` then `print_why(answer)`
  when `!answer.proof.ok()`, then `println!( … )`          ← flat, but a `then` arm
  then `return`
  when `let Some(reason) = …` [binds `status` to …; then `println!( … )`]   ← bracketed
  …
run_scope_branch
  … when `let Some(path) = cert` [binds `certificate` to …; then `std::fs::write( … )`]
```

**Neither body has a flat composed arm.** A marker gated on `then_composed && the
first clause is `binds`` cannot touch either of them: their composed arms are
already bracketed, and their flat guard is a single `then` clause.

## The contradiction

A rule that should not fire on those bodies moved them (loser 13, and the
`binds`-narrowed run rule in 0173). Either

- the bracket fired on a different arm than the sentence groups suggest (a `then`
  arm whose text `steps()` rejected, so `then_composed` is true and the arm is
  bracketed even though its sentence reads flat), or
- the loss is not the bracket at all but a downstream arm/tail interaction in the
  writer.

Until one is named, the trigger is not understood, and a rule whose measured cost
is unexplained cannot be adopted. The project has paid for this twice already:
two comparators and a header scanner each hid a real cause behind a plausible
story.

## Decision

**Defer.** Do not add `when c, [<run>]` on this evidence. `add` stays refused with
a named reason (a flat composed arm the grammar cannot read), and the next attempt
starts with an instrument, not a rule.

Trigger to reopen: an instrument on `bracket_guard_body` that prints, for
`print_json` and `run_scope_branch`, **which arm** it brackets (the arm's text
before and after) and **which body line** consumes it. Loser 10 is the precedent:
a trace that names the wrong row wasted two attempts.

## The falsifier for adopting the marker

Adopt only if all of these hold in one measurement:

1. the two bodies' bracketed arm is **not** a composed binding arm (so the marker
   is text-guarded and does not fire on them), named in the instrument's output;
2. `add` is 11/11 byte-exact;
3. the tree corpus is `4303 / 0 / 0 / 0`;
4. the clean gate is `4165 / 0`.

If (1) fails — the arm that moves is composed — the marker cannot be exact for
those bodies and the option is dropped, not deferred: `add` then needs a different
relation (a per-arm tail marker in the IR), which 0173's own sources already name
as the expensive path.

## Tasks

- [ ] instrument `composed_run` in `code_prose.rs` to name the arm it brackets
      (text + line) for the two bodies
- [ ] re-run loser 13's narrow rule with that trace, and read the named arm
- [ ] if non-composed: propose the text-guarded marker here (this paper, amended)
- [ ] if composed: record the drop and the IR alternative

## Trigger result (measured)

The instrument (`RHEO_DEBUG_BRACKET`) printed the arm `bracket_guard_body`
brackets, before and after, for both bodies under loser 13's narrow rule:

```text
print_json (crates/rheo-cli/src/ask.rs)
  composed=true
  was=binds `status` to `if reason == "support failed" { "refused" } else { "unknown" }`;
      then `println!( … )`
  now=[binds `status` to …; then `println!( … )`]

run_scope_branch (crates/rheo-read/src/bin/rheo-read.rs)
  composed=true
  was=binds `certificate` to `reply.certificate(&label)`; then `std::fs::write( … )`
  now=[binds `certificate` to …; then `std::fs::write( … )`]
```

Both are **composed binding arms** — the same shape as `add`'s. Condition (1) of
the falsifier fails: a marker gated on "a composed binding arm" cannot exclude
them, so it cannot be exact for those bodies.

**Dropped.** `add` now has one remaining path, and it is not a spelling: the
sentence must carry the arm's *extent* independently of the arm's text — a
per-arm tail marker in the IR (a block's statements versus its value), which is
the relation 0173's sources already named as the expensive path.

## Sources

`crates/rheo-rust/src/code_prose.rs` (`bracket_guard_body`, `composed_run`);
`crates/rheo-reason/src/sequence.rs` (`run_guard`, reverted);
`docs/decisions/0173-guard-run.md`; `log.md` losers 13 and 15;
`rheo ask "explain crates/rheo-cli/src/ask.rs:print_json"` (this turn).
