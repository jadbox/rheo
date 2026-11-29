# 2026-11-28 — Metric fidelity or the user loop?

## Question

Is the scoped round-trip exactness metric the right next target, or should the
next stretch be a real dogfood loop on code rheo did not write?

## Evidence

```text
scoped round trip (fast):  exact 3264 · explain 67 · spec 58 · synth 159
                           probe-skipped 92 (not 'remaining failures')
accounted bodies           3264 + 67 + 58 + 159 + 92 = 3640
the same accounting before the guarded-body law was 3643: the denominator
moves by three when the reader changes shape, which is itself evidence.

this stretch's gains:
  +292  comments are not compared            (ruler correction, 0145)
  + 79  compound update spelling             (one law, both emitters)
  + 10  unit tail carries its semicolon      (type-level fact)
  +  3  literal dispatch emits the match     (canonical form)
  +  8  one guarded if body is one clause    (type-level fact)

out-of-sample evidence:
  tmpagent/real-ts/syntaxHighlighter.ts   3 exact / 1 not / 2 refused
  the two refusals are reading failures, not writer failures

the verbs as a user (edit, optimize, write, check) were not exercised outside
tests and fixtures this session. The loop was cargo test.
```

## Constraints

- the workspace round trip stays as a regression gate (it caught four
  data-corruption defects);
- no new abstraction without a consumer;
- no per-language branch in the engine law;
- every number states its denominator and skipped population.

## Voices

### Carmack

Stop growing the ruler. Three of this stretch's five gains are corrections to
the measurement, not to the capability: comments, the harness brace mask, the
slice origin. They are right to make, and they are not progress on the day a
user types a sentence. The smallest thing that ships is one loop on a project
we did not write: `check` a real TS file, `edit` one clause, run its test,
`optimize` one function, and count time-to-green and refusals per step.

Falsifier: if that loop produces the same refusal histogram as the workspace,
the metric was representative and should continue to lead.

### Hiley

The whole is the user's loop: read, decide, edit, verify. The corpus projects
one face of it - writer idempotence - and the last +300 came from making that
face honest, not from widening the whole. A projection that flatters the
object is still a projection. Measure the whole: a task, a refusal, a repair,
a green test.

Falsifier: if the out-of-sample loop is dominated by writer refusals rather
than reader refusals, the corpus was measuring the right face.

### Data

The phrase "remaining 84" was wrong and should be withdrawn: it is the
probe-skipped bucket under RHEO_FAST, not a residual failure count. The
denominator is 3624 accounted bodies, not ~5000 `fn` occurrences; the rest are
skipped by shape (tests, declarations, unsliceable bodies) and must be stated.
A percentage without its denominator and skipped population is a confabulation.

Falsifier: if the per-bucket counts do not sum to the accounted total, the
histogram is lying and the harness is wrong again.

## Dialectic

They agree the ruler is now accurate enough and the remaining work is
out-of-sample. They disagree on whether to keep optimizing balanced buckets:
Carmack says only if the out-of-sample loop names them; Hiley says the loop is
the metric; Data says report both, with denominators.

## Critique

All three missed one thing: the corpus is edited by the same session that
measures it. Every law adds bodies to the numerator and can remove them from
the denominator. A corpus of our own code cannot be a stable ruler unless its
membership is frozen; it should be a regression gate over a snapshot, or the
measurement should use held-out projects.

## Decision

Measure: the next stretch targets the out-of-sample loop, not the workspace
histogram.

1. `check` a real TS file and a real Rust crate under tmpagent/ (not our
   workspace): count functions, exact, refused, and the top refusal reason.
2. `optimize` one real file that has tests; count rewrites and test outcomes.
3. `edit` one clause in that project; time to green, and whether undo restores.
4. Pick the next reader law from *that* histogram.

The workspace round trip remains the regression gate at exact >= 3256,
wrong 0.

## Loser

"Drive the workspace histogram to zero" as the primary objective. It is a
measured ruler, not a user capability; it stays as a gate.

## Falsifier

If the out-of-sample refusal histogram has the same shape and the same top
reason as the workspace one, the corpus was representative; return to it and
continue by bucket, with denominators stated.

## Sources

- `crates/rheo-reason/tests/round_trip.rs` summary line (fast and full runs).
- `docs/decisions/0144-conditional-form.md`, `0145-comment-free-corpus-measure.md`.
- `tmpagent/real-ts/syntaxHighlighter.ts` check output.

## First out-of-sample measurement (same day)

```text
tmpagent/rust-tools/src/lib.rs       5 functions, 4 exact, 1 not exact, 0 refused
tmpagent/lsp-client-350281-.../lib.rs 1 function, 1 exact
tmpagent/real-ts/syntaxHighlighter.ts 6 functions, 3 exact, 1 not, 2 refused

the one Rust miss:
  source   if kind == 0 { return "file"; } if kind == 1 { return "directory"; } "other"
  emitted  match kind { 0 => "file", 1 => "directory", _ => "other" }
```

The dispatch law (+3 on the workspace) costs this out-of-sample body: the
prose `returns a file when kind is 0; ... otherwise other` carries no form, so
either spelling is a lawful projection and textual identity is the wrong
demand. The same argument as comments and compound assignment.

Consequence: the next measurement decision is not another emitter law but
whether the corpus scores *equivalent forms* (compile + evaluate) as exact.
That is a metric change and needs its own decision paper.
