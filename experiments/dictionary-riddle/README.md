# Dictionary-to-plan riddle experiment

**Question:** "I want to wash my car. The car wash is 50 meters away. Should I
walk or drive?"

**Expected answer:** drive, because the car must be at the car wash.

**Status:** experiment. This is not wired into `ask`, the translator, or the
default reasoner. It compiles dictionary senses into a plan catalog and runs the
existing bounded planner (`rheo-llm plan`). It does not parse English.

## Result

```text
plan: washed_goal
  1. drive to the car wash  [oewn:2025:drive%2:38:00::]
     requires: at_agent_home, at_car_home
     creates: at_agent_carwash, at_car_carwash
     deletes: at_agent_home, at_car_home
  2. wash the car  [oewn:2025:carwash%1:04:00::]
     requires: at_car_carwash
     creates: washed_car
```

The planner proves `drive`, not `walk`. `walk` reaches the place but leaves the
car at home, so it cannot satisfy `wash_car`.

## Dictionary entries actually used

Measured against the downloaded resources, not assumed:

| Term | Source | Gloss | What it supplies |
|---|---|---|---|
| `carwash` | OEWN 2025 `carwash%1:04:00::` | the action of washing a car | the action and its patient |
| `car wash` | Wiktionary `car_wash` noun sense 2 | A place at which a car is washed, usually for a fee and often mechanically by driving the car through a tunnel. | the place sense and the `at(car, place)` precondition |
| `drive` | OEWN 2025 `drive%2:38:00::` | travel or be transported in a vehicle | agent and vehicle move together |
| `walk` | OEWN 2025 `walk%2:38:00::` | use one's feet to advance; advance by steps | only the agent moves |
| `wash` | OEWN 2025 `wash%2:35:00::` | cleanse with a cleaning agent, such as soap, and water | the washing schema |

Important negative result: **OEWN 2025 has `carwash` only as an action, not as a
place.** WordNet 3.1 has no `carwash` entry at all. The place sense comes from
Wiktionary. A WordNet-only pipeline cannot state the load-bearing precondition.

## What is dictionary, what is assumption

From the glosses:

- walking moves the walker, and names no other participant;
- driving transports the agent in a vehicle, so the vehicle moves too;
- a car wash is a place where a car is washed, so the car must be there;
- washing cleans a patient, here the car.

Assumptions the glosses do not state:

1. the agent's car is the vehicle in "drive";
2. the car wash is the destination;
3. an action moves only the participants its gloss names (closed world over
   participants).

Assumption 3 is the frame rule. It is what keeps the car at home when the agent
walks. No dictionary entry says that.

## Controls

The script can remove one dictionary fact at a time:

```bash
python3 compile.py --control no-drive   --out /tmp/no-drive.rhl
python3 compile.py --control no-vehicle --out /tmp/no-vehicle.rhl
python3 compile.py --control no-place   --out /tmp/no-place.rhl
```

Measured:

| Control | Removed | Result |
|---|---|---|
| none | — | `drive`, `wash_car` |
| `no-drive` | the driving action | no plan |
| `no-vehicle` | the car moves with the driver | no plan |
| `no-place` | `at(car, car wash)` precondition | plan is `wash_car` alone: the car is washed anywhere |

So the vehicle effect and the place precondition are load-bearing. The place
control is the sharpest: without the Wiktionary sense, the question disappears
because the car need not be anywhere.

## Reproduce

```bash
scripts/fetch-training.sh          # WordNet 3.1, VerbNet 3.3, OEWN 2025 JSON
python3 experiments/dictionary-riddle/compile.py
./target/debug/rheo-llm plan experiments/dictionary-riddle/catalog.rhl --goal washed_goal
bash experiments/dictionary-riddle/run.sh
```

`compile.py` fetches the Wiktionary definition once and caches it beside the
OEWN data (git-ignored). It fails loudly if a gloss changes and the expected
sense is no longer found; it never falls back to a near match.

## Boundary

This shows a dictionary can supply the action roles and the place relation. It
does not show a general gloss-to-axiom compiler. The four senses and five
actions were selected by template matching on their published glosses. A general
version needs:

- sense disambiguation over all senses (drive has 28 in OEWN 2025);
- a gloss parser with spans, not substring matching;
- a spatial-action ontology (`at`, `in`, `move`, `bring`) and a frame rule;
- an external-axiom provenance tier: the dictionary sense is the warrant, and a
  proof should resolve it.

Until then this is a measured demonstration, not a reasoning feature.

## Uncertainty

**Medium.** The plan and controls are exact for this catalog. The compile step
is a hand-written template match; it is not evidence that arbitrary riddle text
can be translated. Wiktionary is a live source; the cache and the strict gloss
check bound the drift.
