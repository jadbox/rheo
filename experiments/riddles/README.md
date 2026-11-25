# Riddle proof harness

**Status:** experiment. No model, no embeddings, no riddle-specific branches.

**Question it asks:** given an annotated riddle situation, can the existing
planner prove the answer from a small action schema plus dictionary-derived
tool knowledge?

It does **not** read the riddle text. The corpus supplies entities, goal verb,
options, and expected answer. `schema.json` supplies action preconditions and
effects. `capabilities.py` supplies tool purpose from OEWN. Text-to-binding is
a separate, unbuilt stage.

## Corpus

30 items: 2 transport choices, 28 tool choices. Authored for this experiment,
not a public benchmark.

The `kind` field is the annotated goal verb. Several texts use the natural
verb; the annotation may use the dictionary's verb. This is the trigger the
future translator would produce, not a parse of the surface.

## Materials

`training/lexicons/oewn-2025` (git-ignored; `scripts/fetch-training.sh`).

For a tool and a goal verb:

1. keep noun senses whose hypernym closure reaches `artifact`;
2. read purpose clauses from the sense gloss:
   `used to`, `used for`, `for -ing`, `-ing implement/tool/device`,
   `by -ing`, `serves as ... to`;
3. normalize `-ing` forms against the OEWN verb lemmas;
4. **own purpose wins**: a sense that states its own purpose is not widened by
   its class. Only a sense that states none inherits its direct hypernym's
   purpose. This stops `tableware ... for cutting and eating` from making a
   spoon a cutter;
5. accept a goal only if the purpose verb is the same lemma, a synonym, or one
   hypernym/hyponym step away. A non-synonym relation must also **state the
   goal** in the sense or direct-hypernym gloss; a distant graph hop is not
   evidence;
6. the smallest verb distance wins. Two options at the same distance abstain.

Object types come from the same directory: `car` is a `vehicle` by hypernym, so
the `drive` precondition is not hard-coded. Action spans cite the OEWN verb
sense (`drive%2:38:00`, `wash%2:35:00`, `walk%2:38:00`).

The reasoning axioms are small and general:

- `take`: an object at the agent's place can be held;
- `use`: a held object can perform a task it states as its purpose;
- `affords(T, P)`: derived from the dictionary, not a table;
- motion: a vehicle type moves with its cargo; unaffected places persist
  (the frame rule).

No tool-to-task table remains. The old hand table is deleted.

## Result

```text
items 30  answered 28  correct 28  wrong 0  unknown 2
precision 1.000  coverage 0.933
```

The two abstentions are honest dictionary gaps:

| Item | Gap |
|---|---|
| `paint-wall` | `brush` gloss is "an implement that has hairs or bristles..."; no stated purpose |
| `see-dark` | `flashlight` gloss is "a small portable battery-powered electric lamp"; no stated purpose |

Proof examples:

```text
1. drive the car to the carwash
   [oewn:2025:drive%2:38:00::/riddle:carwash/...]
   requires: at__car__home, at__me__home, vehicle__car
   creates: at__car__carwash, at__me__carwash
2. wash the car
   [oewn:2025:wash%2:35:00::/riddle:carwash/...]
   requires: at__car__carwash
```

```text
1. take the knife  [schema:take/...]
2. use the knife to cut
   [schema:use/oewn:2025:knife%1:06:00::/riddle:cut-bread/...]
   requires: affords__knife__cut, holding__me__knife
```

## Ablations

The dictionary facts must be load-bearing:

```bash
python3 run.py --no-purpose
# items 30  answered 2  correct 2  wrong 0  unknown 28
# only the two transport items remain

python3 run.py --no-vehicle-type
# items 30  answered 26  correct 26  wrong 0  unknown 4
# the two transport items and the two existing dictionary gaps abstain
```

Removing capabilities or the vehicle type never produces a wrong answer; it
produces `Unknown`.

## Known weaknesses

- **The 30 items are not an independent test set.** Goal verbs were chosen so
  the dictionary states the purpose; some texts follow the dictionary verb.
  28/30 is a proof-layer result, not a coverage claim about riddles in the wild.
- **Sense selection has no riddle context.** A secondary sense can supply a
  purpose the riddle did not mean. The grounding rule refuses an unstated verb
  relation (`spoon`'s golf sense no longer yields `cut`), but a sense whose own
  gloss states the wrong purpose would still pass. Contextual sense selection
  is the next material step.
- **Purpose extraction is pattern matching on glosses.** It is sourced and
  checkable, but not a parser.
- **Action effects are schema-authored.** The glosses justify the participants;
  the frame rule (an action moves only its named participants) is still an
  assumption.

## Next

1. Freeze an independent 30-50 item set; do not edit texts or goal verbs to fit
   the dictionary. Measure the same precision/coverage.
2. Implement text-to-binding with spans; the corpus annotation is the target.
3. Add sources for the two gaps (purpose is often in a hypernym two levels up,
   or in a frame/example).
4. Then extend to container/quantity types.

## Reproduce

```bash
scripts/fetch-training.sh
cargo build -p rheo-cli
python3 experiments/riddles/run.py
```
