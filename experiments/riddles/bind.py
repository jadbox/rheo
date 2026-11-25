#!/usr/bin/env python3
"""Bind a riddle text to the schema fields, with character spans.

This is a controlled grammar, not a general parser. It accepts the corpus
forms:

  I want/need to <verb> <object>. Should I use <tool A> or <tool B>?
  I need to take <cargo> to <place>. Should I walk or drive?

Every binding is licensed by the OEWN lexicon: the goal is a verb lemma, tool
options are noun entries, and a motion cargo must be a vehicle by hypernym.
Anything else refuses; nothing is guessed.

Usage:
  bind.py experiments/riddles/holdout.jsonl
"""

import json
import re
import sys
from pathlib import Path

from capabilities import Capabilities

TOKEN = re.compile(r"[A-Za-z]+(?:[-'][A-Za-z]+)*|\d+|[.,?!]")
DETERMINERS = {
    "a", "an", "the", "my", "your", "his", "her", "its", "our", "their",
    "some", "this", "that", "these", "those",
}
CHOICE_USE = re.compile(r"should\s+i\s+use\s+(.+?)\s+or\s+(.+?)\s*\?", re.I)
CHOICE_VERB = re.compile(r"should\s+i\s+(.+?)\s+or\s+(.+?)\s*\?", re.I)
TAKE = re.compile(r"\bto\s+take\s+(.+?)\s+to\s+(.+?)[.!?]", re.I)


def tokens(text):
    return [(match.group(0), match.start(), match.end()) for match in TOKEN.finditer(text)]


def normalize(words):
    return "_".join(word.lower() for word in words if word.lower() not in DETERMINERS)


def strip_np(text, start, end):
    """Normalized noun phrase and the span excluding leading determiners."""
    raw = text[start:end]
    local = tokens(raw)
    words = [(word, start + s, start + e) for word, s, e in local]
    index = 0
    while index < len(words) and words[index][0].lower() in DETERMINERS:
        index += 1
    kept = words[index:]
    if not kept:
        return None
    value = normalize(word for word, _, _ in kept)
    return {
        "value": value,
        "span": [kept[0][1], kept[-1][2]],
        "text": " ".join(word for word, _, _ in kept),
    }


def find_goal(text):
    ts = tokens(text)
    for index, (word, start, end) in enumerate(ts):
        if word.lower() != "to" or index + 1 >= len(ts):
            continue
        candidate = ts[index + 1][0]
        if candidate.lower() in DETERMINERS:
            continue
        return candidate, ts[index + 1][1], ts[index + 1][2]
    return None


def find_liquid(text, kind, goal_end, caps):
    if kind not in {"carry", "hold", "contain"}:
        return None
    for word, start, end in tokens(text):
        if start < goal_end:
            continue
        if word in ".?!,":
            break
        if caps.liquid(word.lower()):
            return {"value": True, "span": [start, end], "text": word}
    return None


def bind(text, caps):
    goal = find_goal(text)
    if goal is None:
        return None, "no `to <verb>` goal"
    goal_word, goal_start, goal_end = goal
    kind = caps.lemma_of(goal_word)
    if kind is None:
        return None, f"`{goal_word}` is not an OEWN verb"

    match = CHOICE_USE.search(text)
    family = "tool"
    if match is None:
        match = CHOICE_VERB.search(text)
        family = "motion"
    if match is None:
        return None, "no `Should I ... or ...?` choice"

    options = []
    for group in (1, 2):
        np = strip_np(text, match.start(group), match.end(group))
        if np is None:
            return None, "empty option"
        options.append(np)

    binding = {
        "family": family,
        "kind": {"value": kind, "span": [goal_start, goal_end], "text": goal_word},
        "options": options,
    }

    if family == "tool":
        for option in options:
            key = option["value"]
            if key not in caps.entries and key.replace("_", " ") not in caps.entries:
                return None, f"`{key}` is not an OEWN noun"
        binding["task"] = kind
        binding["place"] = {"value": "here", "span": [0, 0], "text": "default"}
        liquid = find_liquid(text, kind, goal_end, caps)
        if liquid:
            binding["liquid"] = liquid
        return binding, None

    if [option["value"] for option in options] != ["walk", "drive"]:
        return None, "motion options are not walk/drive"

    take = TAKE.search(text)
    if take is None:
        return None, "motion form is not `take <cargo> to <place>`"
    cargo = strip_np(text, take.start(1), take.end(1))
    place = strip_np(text, take.start(2), take.end(2))
    if cargo is None or place is None:
        return None, "empty cargo or place"
    vehicle = caps.is_a(cargo["value"], "vehicle")
    if vehicle is None:
        return None, f"`{cargo['value']}` is not a vehicle by OEWN"
    binding.update(
        {
            "cargo": cargo,
            "to": place,
            "from": {"value": "here", "span": [0, 0], "text": "default"},
            "vehicle": {"value": cargo["value"], "span": cargo["span"], "text": cargo["text"]},
            "goal": f"at__{cargo['value']}__{place['value']}",
        }
    )
    return binding, None


def report(binding):
    def span(item):
        return f"{item['text']}@{item['span'][0]}-{item['span'][1]}"

    parts = [f"{binding['family']}", f"kind={span(binding['kind'])}"]
    parts.extend(f"opt={span(option)}" for option in binding["options"])
    for key in ("cargo", "to", "vehicle", "liquid"):
        if key in binding:
            parts.append(f"{key}={span(binding[key])}")
    return "  ".join(parts)


def main():
    caps = Capabilities()
    for path in sys.argv[1:]:
        for line in Path(path).read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            item = json.loads(line)
            binding, reason = bind(item["text"], caps)
            if binding is None:
                print(f"{item['id']:18} refuse ({reason})")
            else:
                print(f"{item['id']:18} {report(binding)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
