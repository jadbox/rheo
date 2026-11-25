#!/usr/bin/env python3
"""VerbNet frame reader for the action schemas.

Only the effects the frames state are generated:

  walk   run-51.3.2        NP V PP.location          Theme moves
  drive  drive-11.5        NP V NP PP.destination    Agent and Theme move
  take   get-13.5.1        NP V NP                   Theme transfers to Goal

A frame is selected by its published `DESCRIPTION primary`. The member is
verified. If the class, frame, or participant is absent, the harness fails
rather than inventing an effect.

`wash` and `use` are lexical effects (cleanse, employ); their action senses are
cited from OEWN, not generated here.
"""

import re
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_DIR = ROOT / "training/lexicons/verbnet-3.3/verbnet3.3"


def clean(role):
    return role.lstrip("?")


class VerbNet:
    def __init__(self, directory=DEFAULT_DIR):
        self.directory = directory
        self.cache = {}

    def class_root(self, class_id):
        if class_id not in self.cache:
            path = self.directory / f"{class_id}.xml"
            if not path.exists():
                raise SystemExit(f"verbnet: missing class {class_id} at {path}")
            self.cache[class_id] = ET.parse(path).getroot()
        return self.cache[class_id]

    def verify_member(self, class_id, verb):
        root = self.class_root(class_id)
        if not any(
            member.get("name") == verb for member in root.findall(".//MEMBER")
        ):
            raise SystemExit(f"verbnet: `{verb}` is not a member of {class_id}")
        return root

    def frame(self, class_id, primary):
        root = self.class_root(class_id)
        for frame in root.findall(".//FRAME"):
            description = frame.find("DESCRIPTION")
            if description is not None and description.get("primary") == primary:
                return frame
        raise SystemExit(f"verbnet: {class_id} has no frame `{primary}`")

    @staticmethod
    def predicates(frame):
        semantics = frame.find("SEMANTICS")
        if semantics is None:
            return []
        out = []
        for pred in semantics.findall("PRED"):
            args = [arg.get("value") for arg in pred.findall("ARGS/ARG")]
            out.append((pred.get("value"), args))
        return out

    def effects(self, class_id, primary, role_map):
        """Templates for the moving participants and possession transfer."""
        frame = self.frame(class_id, primary)
        predicates = self.predicates(frame)
        moving = {
            clean(args[1])
            for name, args in predicates
            if name in ("motion", "transfer") and len(args) > 1
        }
        starts, ends, possession = {}, {}, False
        for name, args in predicates:
            if name == "path_rel" and len(args) >= 3:
                when, theme, place = clean(args[0]), clean(args[1]), clean(args[2])
                if args[0].startswith("start"):
                    starts[theme] = place
                elif args[0].startswith("end"):
                    ends[theme] = place
                if len(args) > 3 and args[3] == "ch_of_poss":
                    possession = True
        requires, creates, deletes = [], [], []
        for role in sorted(moving):
            param = role_map.get(role)
            if param is None:
                continue
            if role in starts or role in ends:
                requires.append(f"at({{{param}}},{{from}})")
                creates.append(f"at({{{param}}},{{to}})")
                deletes.append(f"at({{{param}}},{{from}})")
        if possession:
            theme = role_map.get("Theme")
            goal = role_map.get("Goal") or role_map.get("Agent")
            if theme and goal:
                creates.append(f"holding({{{goal}}},{{{theme}}})")
        if not requires and not creates:
            raise SystemExit(
                f"verbnet: {class_id} `{primary}` has no usable effects for {role_map}"
            )
        return {
            "requires": sorted(set(requires)),
            "creates": sorted(set(creates)),
            "deletes": sorted(set(deletes)),
        }

    @staticmethod
    def slug(primary):
        return re.sub(r"[^A-Za-z0-9_.]+", "_", primary).strip("_")


def main():
    reader = VerbNet()
    for spec in [
        ("walk", "walk", "run-51.3.2", "NP V PP.location", {"Theme": "agent"}),
        (
            "drive",
            "drive",
            "drive-11.5",
            "NP V NP PP.destination",
            {"Agent": "agent", "Theme": "cargo"},
        ),
        ("take", "take", "get-13.5.1", "NP V NP", {"Agent": "agent", "Theme": "tool", "Goal": "agent"}),
    ]:
        name, verb, class_id, primary, roles = spec
        reader.verify_member(class_id, verb)
        print(name, class_id, primary, reader.effects(class_id, primary, roles))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
