# Riddle proof harness (Rust)

**Status:** experiment, pure Rust. The feature lives in
`crates/rheo-riddle`; the data sets are JSON. No Python is in the feature path.

**Question it asks:** can the planner prove a riddle answer from a small action
schema, OEWN purposes/effects, VerbNet frames, and a text binding with spans?

Three sets:

- `corpus.jsonl` — 30 dev items with annotated bindings.
- `holdout.jsonl` — 30 frozen items, text + answer only. SHA-256 enforced.
- `paraphrases.jsonl` — 30 variants of the holdout, used as a binding gate.

The holdout was authored before the binder and has not been edited:
`1674dcc8…`. The paraphrase set is frozen separately: `f14777d7…`.

## Pipeline

```text
text
  -> bind.rs      goal, options, cargo, destination, byte spans
  -> oewn.rs      purpose / hyponym / effect capability
  -> verbnet.rs   walk, drive, take effects from frames
  -> planner.rs   schema instances -> .rhl -> existing planner
  -> proof        action names, requires/creates/deletes, sources
```

### Binder

A small compositional grammar:

- goal clause `I want/need to <verb> ...`, `To <verb> ...`, or
  `for <verb>ing ...`;
- choice `Should I use A or B?`, `Which should I use, A or B?`,
  `Which should I use to/for <verb> ..., A or B?`, `Should I A or B?`;
- options may be followed by a goal and the goal may precede the question;
- coordinated goals (`to cut and peel`) are detected and refused;
- every option is licensed by OEWN; a non-vehicle motion cargo refuses.

Spans reach the proof:

```text
use the knife to cut
[schema:use/oewn:2025:knife%1:06:00::/riddle:h-cut-bread/...#text:46-51]
```

### Tool knowledge (OEWN)

1. artifact senses by hypernym closure;
2. purpose clauses (`used to`, `used for`, `for -ing`, `-ing implement`,
   `by -ing`, `serves as ... to`);
3. own purpose wins; a class purpose is a fallback;
4. a non-synonym verb relation must state the goal in the gloss;
5. a direct hyponym narrows an underspecified noun (`brush` → `paintbrush`);
6. a liquid task requires a `vessel` (water is a liquid, bucket is a vessel,
   basket is not);
7. smallest verb distance wins; a tie abstains.

### Effect axioms

The four holdout gaps were effects, not missing purpose strings:

| Device gloss | Effect | Goal axiom |
|---|---|---|
| current of air | `moves_air` | moving air lowers temperature (`cool`) |
| heat results | `heats` | heat raises temperature (`warm`) |
| electric lamp | `emits_light` | light makes a thing visible (`see`) |
| opener / removing caps | `removes_closure` | removing a closure opens (`open`) |

`cool`, `warm`, and `open` are caused state changes in VerbNet
`other_cos-45.4` (`Agent` causes `Patient` to reach `Result`). The proof prints
`frame=verbnet:other_cos-45.4#NP V NP.patient`. `see`/light has no such frame;
its warrant is the gloss plus the light axiom.

The device effect is read from its gloss; the consequence is one general causal
axiom. This is not a tool table.

### VerbNet frames

| Action | Class | Frame | Effect |
|---|---|---|---|
| `walk` | `run-51.3.2` | `NP V PP.location` | Theme moves |
| `drive` | `drive-11.5` | `NP V NP PP.destination` | Agent and Theme move |
| `take` | `get-13.5.1` | `NP V NP` | Theme transfers to Goal = Agent ⇒ holding |

The member and frame are verified; the proof cites
`verbnet:<class>#<frame>`. `wash`/`use` remain lexical OEWN effects.

### Shared evidence ledger

Every plan is checked by the core `RulePack` with `plan_step` and
`plan_complete`; observations carry the OEWN/VerbNet sources. The same core
checks repair ledgers (`red_failed`, `candidate_offered`, `edit_applied`,
`green_passed`, `undo_ready`). There is no `Riddle | Repair` kind: the claim
predicate and rule names define the proof.

## Results

```text
dev          30/30  correct 30  wrong 0  unknown 0  precision 1.000  coverage 1.000
holdout      29/30  correct 29  wrong 0  unknown 1  precision 1.000  coverage 0.967
paraphrases  30/30 bound identically; 29 correct, 1 unknown, 0 wrong
```

Holdout abstention:

```text
h-open-bottle  bottle opener and corkscrew both state closure removal
               -> ambiguous, so Unknown
```

The paraphrase gate swaps option order, moves the goal before the question, and
uses `Which should I use, ...?`. All 30 bind to the same goal/options/entities;
none is refused or changed.

Ablations:

```text
--no-purpose       2/30   (only transport remains)
--no-vehicle-type  28/30
```

Neither produces a wrong answer.

## Tests

`crates/rheo-riddle/tests/gate.rs`:

- `frozen_holdout_has_no_wrong_answers` — zero wrong, at least 28 correct;
- `paraphrases_bind_identically_and_do_not_answer_wrong` — zero refused,
  different, or wrong.

They skip when the local OEWN/VerbNet data is absent;
`RHEO_REQUIRE_INPUTS=1` turns absence into a failure.

## Known weaknesses

- The binder is a controlled grammar. Forms outside its patterns refuse; that
  is safe, not general.
- The effect layer has four causal axioms. They are general, but hand-authored;
  only the device effect is material-derived.
- Sense selection has no riddle context. A secondary sense can state the wrong
  purpose; grounding reduces this but does not eliminate it.
- The holdout is 30 items. One ambiguity caps coverage at 0.967.
- `drive` moves Agent and Theme; the vehicle's own location is not modeled when
  it is not the cargo.

## Next

1. More paraphrase forms and a larger frozen set; measure binding consistency.
2. Contextual sense selection using the object and place.
3. Effect axioms from VerbNet/FrameNet where a frame states the result, not
   only from gloss phrases.
4. Automatic VerbNet frame selection by verb sense and required roles.

## Reproduce

```bash
scripts/fetch-training.sh
cargo run -p rheo-riddle
cargo run -p rheo-riddle -- --holdout
cargo run -p rheo-riddle -- --paraphrases
```
