# Riddle proof harness

**Status:** experiment. No model, no embeddings, no riddle-specific branches.

**Question it asks:** can the planner prove a riddle answer from a small action
schema, dictionary-derived tool purpose, and VerbNet action frames — and can a
controlled grammar bind the text with spans?

Two sets:

- `corpus.jsonl` — 30 dev items with annotated bindings. Proof-layer baseline.
- `holdout.jsonl` — 30 frozen items with **text and answer only**. `bind.py`
  must recover the goal, options, cargo, destination, and spans. The sha256 is
  enforced; editing the file fails the run.

The holdout was authored before the binder was written and has not been edited
since (`1674dcc8…`). It is the honest measure.

## Materials

`training/lexicons/oewn-2025` and `training/lexicons/verbnet-3.3`
(git-ignored; `scripts/fetch-training.sh`).

### Tool purpose (OEWN)

For a tool and a goal verb:

1. keep noun senses whose hypernym closure reaches `artifact`;
2. read purpose clauses from the gloss:
   `used to`, `used for`, `for -ing`, `-ing implement/tool/device`,
   `by -ing`, `serves as ... to`;
3. normalize `-ing` forms against the OEWN verb lemmas;
4. **own purpose wins**; a sense that states none inherits its direct
   hypernym's purpose. This stops `tableware ... for cutting and eating` from
   making a spoon a cutter;
5. a non-synonym verb relation must **state the goal** in the gloss; a distant
   graph hop is not evidence;
6. if the noun's own senses state no purpose, a **direct hyponym** whose gloss
   states the goal narrows the sense (`brush` → `paintbrush` for painting). The
   proof records the hyponym (`via=paintbrush`);
7. the smallest verb distance wins. A tie abstains.

A liquid task adds one general axiom: water is a `liquid`, a bucket is a
`vessel`, a basket is not. A liquid task requires a vessel. This fixed a real
wrong answer (`carry water` chose a basket) without naming a bucket.

### Action frames (VerbNet)

`verbnet.py` reads the frame and generated effects; nothing is guessed:

| Action | Class | Frame | Effect |
|---|---|---|---|
| `walk` | `run-51.3.2` | `NP V PP.location` | Theme moves to destination |
| `drive` | `drive-11.5` | `NP V NP PP.destination` | Agent and Theme move |
| `take` | `get-13.5.1` | `NP V NP` | Theme transfers to Goal = Agent ⇒ holding |

The member is verified, the frame is selected by its published
`DESCRIPTION primary`, and the plan cites `verbnet:<class>#<frame>`. `wash` and
`use` remain lexical effects: OEWN states cleansing and employment; the frames
do not state the goal state.

## Text-to-binding

`bind.py` is a controlled grammar, not a general parser. It accepts:

```text
I want/need to <verb> <object>. Should I use <tool A> or <tool B>?
I need to take <cargo> to <place>. Should I walk or drive?
```

Every binding is licensed:

- the goal is an OEWN verb lemma;
- tool options are OEWN noun entries;
- motion cargo is a `vehicle` by hypernym;
- motion is exactly `walk`/`drive`;
- a liquid object is recognized only for `carry`/`hold`/`contain`.

It refuses otherwise. Spans are character offsets; the plan source carries the
tool span, for example:

```text
use the knife to cut
[schema:use/oewn:2025:knife%1:06:00::/riddle:h-cut-bread/...#text:46-51]
```

Bind report:

```text
h-cut-bread  tool  kind=cut@10-13  opt=knife@46-51  opt=paintbrush@57-67
h-carwash    motion kind=take@10-14 opt=walk@48-52 opt=drive@56-61
             cargo=car@18-21 to=car wash@29-37 vehicle=car@18-21
```

## Results

Dev (annotated bindings, proof layer):

```text
items 30  answered 29  correct 29  wrong 0  unknown 1
precision 1.000  coverage 0.967
```

Frozen holdout (text parsed, spans, dictionary and frames):

```text
items 30  answered 26  correct 26  wrong 0  unknown 4
precision 1.000  coverage 0.867
```

All 30 holdout texts bind. The four abstentions are material gaps:

| Item | Gap |
|---|---|
| `h-open-bottle` | `bottle opener` gloss says "opener for removing caps"; `corkscrew` is also a bottle opener; `open` is not stated directly |
| `h-cool-room` | `fan` gloss says "creating a current of air"; cooling is an effect, not a stated purpose |
| `h-warm-soup` | `microwave` gloss says "cooks food by passing..."; warming is not stated |
| `h-see-dark` | `flashlight` gloss is "a small portable ... electric lamp"; no seeing purpose |

No wrong answers. The basket case is now a bucket: water is a liquid, basket is
not a vessel.

## Ablations

Dev set:

```bash
python3 run.py --no-purpose
# answered 2/30 (only transport)

python3 run.py --no-vehicle-type
# answered 27/30
```

Removing a dictionary fact produces `Unknown`, never a wrong answer.

## Known weaknesses

- The holdout is 30 items; four gaps cap coverage at 0.867. That is a property
  of the materials, not a tuned score.
- The binder is a controlled grammar. A new surface form outside its patterns
  refuses.
- Sense selection still has no riddle context; a secondary sense can supply a
  purpose the riddle did not mean.
- `wash` and `use` effects are lexical, not VerbNet-generated. The frames give
  participants, not the goal state.
- `drive` moves Agent and Theme. The vehicle's own location is not modeled;
  when cargo is the vehicle this is exact, when it is not, the car's motion is
  implicit.

## Next

1. Add general sources for the four gaps: derivational purpose (`opener`), or
   effect axioms for `fan`/`microwave`, or a light/illumination frame.
2. Contextual sense selection using the riddle's object and place.
3. Container/quantity types with capacity and units.

## Reproduce

```bash
scripts/fetch-training.sh
cargo build -p rheo-cli
python3 experiments/riddles/run.py            # dev
python3 experiments/riddles/run.py --holdout  # frozen
```
