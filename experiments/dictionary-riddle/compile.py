#!/usr/bin/env python3
"""Compile the car-wash riddle into a plan catalog from dictionary entries.

This is an experiment, not a translator. It does not parse English. It matches
four senses by their published glosses and emits the actions those glosses
state or directly imply:

  carwash (OEWN)    the action of washing a car
  car wash (Wiktionary)  a place at which a car is washed
  drive (OEWN)      travel or be transported in a vehicle
  walk (OEWN)       use one's feet to advance
  wash (OEWN)       cleanse with a cleaning agent, such as soap, and water

The assumptions the glosses do not state are named in the output and in the
README. Removing one of the load-bearing facts makes the planner fail; that is
the falsifier.

Usage:
  compile.py [--out catalog.rhl] [--control none|no-drive|no-vehicle]
"""

import argparse
import html
import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OEWN = Path(__file__).resolve().parents[2] / "training/lexicons/oewn-2025"
WIKTIONARY_CACHE = OEWN / "wiktionary-car_wash.json"
WIKTIONARY_URL = "https://en.wiktionary.org/api/rest_v1/page/definition/car_wash"


def fail(message):
    sys.exit(f"compile: {message}")


def load_entries(lemma):
    path = OEWN / f"entries-{lemma[0].lower()}.json"
    if not path.exists():
        fail(f"missing {path}; run scripts/fetch-training.sh")
    entries = json.loads(path.read_text(encoding="utf-8"))
    if lemma not in entries:
        fail(f"no entry `{lemma}` in {path.name}")
    return entries[lemma]


def synset_index():
    index = {}
    for path in OEWN.glob("*.json"):
        if path.name.startswith(("entries-", "index.")) or "wiktionary" in path.name:
            continue
        data = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(data, dict):
            continue
        for synset, body in data.items():
            if isinstance(body, dict) and "definition" in body:
                index[synset] = body["definition"]
    if not index:
        fail(f"no synsets under {OEWN}")
    return index


def sense_by_gloss(lemma, pos, needle, synsets):
    """The one sense of `lemma` whose first definition contains `needle`."""
    matches = []
    for sense in load_entries(lemma).get(pos, {}).get("sense", []):
        definitions = synsets.get(sense["synset"], [])
        if definitions and needle.lower() in definitions[0].lower():
            matches.append((sense["id"], sense["synset"], definitions[0]))
    if len(matches) != 1:
        fail(f"{lemma}/{pos}: expected one sense with `{needle}`, got {len(matches)}")
    return matches[0]


def strip_markup(text):
    return html.unescape(re.sub(r"<[^>]+>", "", text)).strip()


def wiktionary_place():
    if not WIKTIONARY_CACHE.exists():
        request = urllib.request.Request(
            WIKTIONARY_URL, headers={"User-Agent": "rheo-llm-experiment/0.1"}
        )
        with urllib.request.urlopen(request, timeout=30) as response:
            WIKTIONARY_CACHE.write_bytes(response.read())
    data = json.loads(WIKTIONARY_CACHE.read_text(encoding="utf-8"))
    for section in data.get("en", []):
        if section.get("partOfSpeech") != "Noun":
            continue
        for number, definition in enumerate(section.get("definitions", []), 1):
            text = strip_markup(definition.get("definition", ""))
            if "place at which a car is washed" in text.lower():
                return number, text
    fail("Wiktionary: no noun sense `a place at which a car is washed`")


def quote(text):
    return json.dumps(text)


def emit(out, control):
    synsets = synset_index()
    carwash = sense_by_gloss("carwash", "n", "the action of washing a car", synsets)
    wash = sense_by_gloss(
        "wash", "v", "cleanse with a cleaning agent, such as soap, and water", synsets
    )
    walk = sense_by_gloss("walk", "v", "use one's feet to advance", synsets)
    drive = sense_by_gloss("drive", "v", "travel or be transported in a vehicle", synsets)
    place_number, place_gloss = wiktionary_place()

    def src(sense):
        return f'oewn:2025:{sense[0]}'

    place_src = f"wiktionary:en:car_wash#noun:{place_number}"
    action = {}
    action["walk"] = {
        "src": src(walk),
        "gloss": walk[2],
        "command": "walk to the car wash",
        "requires": ["at_agent_home"],
        "creates": ["at_agent_carwash"],
        "deletes": ["at_agent_home"],
    }
    action["drive"] = {
        "src": src(drive),
        "gloss": drive[2],
        "command": "drive to the car wash",
        "requires": ["at_agent_home"],
        "creates": ["at_agent_carwash"],
        "deletes": ["at_agent_home"],
    }
    if control != "no-vehicle":
        action["drive"]["requires"].append("at_car_home")
        action["drive"]["creates"].append("at_car_carwash")
        action["drive"]["deletes"].append("at_car_home")
    action["wash_car"] = {
        "src": src(carwash),
        "gloss": carwash[2],
        "command": "wash the car",
        "requires": [] if control == "no-place" else ["at_car_carwash"],
        "creates": ["washed_car"],
        "deletes": [],
    }
    if control == "no-drive":
        del action["drive"]

    lines = [
        "% Generated by experiments/dictionary-riddle/compile.py. Do not edit.",
        f"% control: {control}",
        "% Dictionary axioms:",
        f"%   carwash      {src(carwash)}  {carwash[2]}",
        f"%   car wash     {place_src}  {place_gloss}",
        f"%   drive        {src(drive)}  {drive[2]}",
        f"%   walk         {src(walk)}  {walk[2]}",
        f"%   wash         {src(wash)}  {wash[2]}",
        "% Assumptions not in the glosses:",
        "%   the car is the vehicle; the car wash is the destination;",
        "%   an action moves only the participants its gloss names.",
        "",
        "sort action.",
        "sort condition.",
        "sort goal.",
        "sort command.",
        "sort kind.",
        "sort value.",
        "",
        "pred action(action).",
        "pred command(action, command).",
        "pred requires(action, condition).",
        "pred creates(action, condition).",
        "pred deletes(action, condition).",
        "pred initial(condition).",
        "pred goal(goal, condition).",
        "pred observe(condition, kind, value).",
        "pred probe(condition, kind, value).",
        "",
    ]
    for name, body in action.items():
        lines.append(f'fact @src({quote(body["src"])}) action({name}).')
        lines.append(
            f'fact @src({quote(body["src"])}) command({name}, {quote(body["command"])}).'
        )
        for condition in body["requires"]:
            source = place_src if name == "wash_car" else body["src"]
            lines.append(
                f"fact @src({quote(source)}) requires({name}, {condition})."
            )
        for condition in body["creates"]:
            lines.append(
                f'fact @src({quote(body["src"])}) creates({name}, {condition}).'
            )
        for condition in body["deletes"]:
            lines.append(
                f'fact @src({quote(body["src"])}) deletes({name}, {condition}).'
            )
        lines.append("")

    lines += [
        'fact @src("user:riddle") initial(at_agent_home).',
        'fact @src("user:riddle") initial(at_car_home).',
        "",
        'fact @src("user:riddle") goal(washed_goal, washed_car).',
        "",
        'fact @src("user:riddle") observe(at_agent_carwash, place, "car wash").',
        'fact @src("user:riddle") observe(at_car_carwash, place, "car wash").',
        'fact @src("user:riddle") observe(washed_car, state, "washed").',
        'fact @src("user:riddle") observe(at_agent_home, place, "home").',
        'fact @src("user:riddle") observe(at_car_home, place, "home").',
        "",
        'fact @src("user:riddle") probe(at_agent_carwash, place, "car wash").',
        'fact @src("user:riddle") probe(at_car_carwash, place, "car wash").',
        'fact @src("user:riddle") probe(washed_car, state, "washed").',
        'fact @src("user:riddle") probe(at_agent_home, place, "home").',
        'fact @src("user:riddle") probe(at_car_home, place, "home").',
        "",
    ]
    out.write_text("\n".join(lines), encoding="utf-8")
    print(f"catalog: {out} ({control})", file=sys.stderr)
    for name, body in action.items():
        print(f"  {name:9} {body['src']}  {body['gloss']}", file=sys.stderr)
    print(f"  place     {place_src}  {place_gloss}", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=Path(__file__).with_name("catalog.rhl"))
    parser.add_argument(
        "--control", choices=["none", "no-drive", "no-vehicle", "no-place"], default="none"
    )
    args = parser.parse_args()
    emit(args.out, args.control)


if __name__ == "__main__":
    main()
