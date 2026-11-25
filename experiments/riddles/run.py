#!/usr/bin/env python3
"""Run the riddle corpus through the schema pack and planner.

Two inputs:

- `corpus.jsonl`: the dev set, with annotated bindings (proof-layer baseline).
- `holdout.jsonl`: the frozen set, text + answer only. `bind.py` must recover
  the goal, options, cargo, destination, and spans.

Tool knowledge comes from OEWN (`capabilities.py`). Motion and possession
effects come from VerbNet frames (`verbnet.py`). Text is not parsed except in
the frozen holdout, through the controlled grammar in `bind.py`.
"""

import argparse
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from bind import bind, report as binding_report
from capabilities import Capabilities
from verbnet import VerbNet

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DEFAULT_BINARY = ROOT / "target/debug/rheo-llm"
DEFAULT_CORPUS = HERE / "corpus.jsonl"
DEFAULT_HOLDOUT = HERE / "holdout.jsonl"
DEFAULT_HASH = HERE / "holdout.sha256"
DEFAULT_SCHEMA = HERE / "schema.json"

MOTION_SENSES = {
    "walk": "use one's feet to advance",
    "drive": "travel or be transported in a vehicle",
    "wash": "cleanse with a cleaning agent",
}


def sanitize(value):
    return re.sub(r"[^a-z0-9]+", "_", str(value).lower()).strip("_")


def encode(atom):
    atom = atom.strip()
    match = re.match(r"^([A-Za-z0-9_]+)\((.*)\)$", atom)
    if not match:
        return sanitize(atom)
    pred, args = match.groups()
    parts = [sanitize(arg) for arg in args.split(",")] if args else []
    return "__".join([sanitize(pred), *parts])


def action_name(schema_name, schema, binding):
    values = [sanitize(binding[param]) for param in schema["params"]]
    return "__".join([sanitize(schema_name), *values])


def display(value):
    return str(value).replace("_", " ")


def dedupe(values):
    seen = set()
    out = []
    for value in values:
        if value not in seen:
            seen.add(value)
            out.append(value)
    return out


def choose_tool(item, caps, enabled):
    if not enabled:
        return None, "capabilities disabled"
    if item.get("liquid"):
        vessels = {}
        for option in item["options"]:
            sense = caps.vessel(option)
            if sense:
                vessels[option] = {
                    "verb": "contain",
                    "distance": 0,
                    "sense": sense,
                    "gloss": "vessel (holds liquids)",
                }
        if not vessels:
            return None, f"`{item['kind']}` of a liquid requires a vessel"
        if len(vessels) != 1:
            return None, f"ambiguous vessel for a liquid: {', '.join(vessels)}"
        option, capability = next(iter(vessels.items()))
        return option, capability
    distances = {}
    for option in item["options"]:
        capability = caps.best(option, item["kind"])
        if capability:
            distances[option] = capability
    if not distances:
        return None, f"no OEWN purpose for `{item['kind']}`"
    best = min(capability["distance"] for capability in distances.values())
    winners = [
        option for option, capability in distances.items() if capability["distance"] == best
    ]
    if len(winners) != 1:
        return None, f"ambiguous purpose for `{item['kind']}`: {', '.join(winners)}"
    return winners[0], distances[winners[0]]


def effects(schema_name, schema, vn):
    if "frame" in schema:
        frame = schema["frame"]
        vn.verify_member(frame["class"], schema_name)
        generated = vn.effects(frame["class"], frame["primary"], frame["roles"])
        requires = generated["requires"] + schema.get("extra_requires", [])
        source = f"verbnet:{frame['class']}#{VerbNet.slug(frame['primary'])}"
        return (
            dedupe(requires),
            generated["creates"],
            generated["deletes"],
            source,
        )
    return (
        schema.get("requires", []),
        schema.get("creates", []),
        schema.get("deletes", []),
        None,
    )


def render(item, schemas, caps, vn, purpose=True, vehicle_type=True):
    lines = [
        f"% riddle: {item['id']}",
        f"% text: {item['text']}",
        "",
        "sort action.",
        "sort condition.",
        "sort goal.",
        "sort command.",
        "",
        "pred action(action).",
        "pred command(action, command).",
        "pred requires(action, condition).",
        "pred creates(action, condition).",
        "pred deletes(action, condition).",
        "pred initial(condition).",
        "pred goal(goal, condition).",
        "",
    ]

    bindings = []
    facts = []
    info = {}
    selected = None
    capability = None

    if item["family"] == "tool":
        selected, detail = choose_tool(item, caps, purpose)
        if selected is None:
            return None, detail
        capability = detail
        info["capability"] = capability
        place = item["place"]
        for option in item["options"]:
            bindings.append(("take", {"agent": "me", "tool": option, "place": place}))
            bindings.append(
                (
                    "use",
                    {
                        "agent": "me",
                        "tool": option,
                        "kind": item["kind"],
                        "task": item["task"],
                    },
                )
            )
            facts.append((f"at(me,{place})", f"riddle:{item['id']}"))
            facts.append((f"at({option},{place})", f"riddle:{item['id']}"))
        facts.append((f"affords({selected},{item['kind']})", capability["sense"]))
    elif item["family"] == "motion":
        area = item["from"]
        bindings.append(("walk", {"agent": "me", "from": area, "to": item["to"]}))
        bindings.append(
            (
                "drive",
                {
                    "agent": "me",
                    "vehicle": item["vehicle"],
                    "cargo": item["cargo"],
                    "from": area,
                    "to": item["to"],
                },
            )
        )
        if "wash" in item:
            bindings.append(
                (
                    "wash",
                    {
                        "agent": "me",
                        "patient": item["wash"]["patient"],
                        "place": item["wash"]["place"],
                    },
                )
            )
        facts.append((f"at(me,{area})", f"riddle:{item['id']}"))
        facts.append((f"at({item['vehicle']},{area})", f"riddle:{item['id']}"))
        facts.append((f"at({item['cargo']},{area})", f"riddle:{item['id']}"))
        sense = caps.is_a(item["vehicle"], "vehicle") if vehicle_type else None
        if sense:
            facts.append((f"vehicle({item['vehicle']})", sense))
            info["vehicle"] = sense
        else:
            info["vehicle"] = None
    else:
        raise SystemExit(f"{item['id']}: unknown family `{item['family']}`")

    goal = item.get("goal") or f"done__{item['task']}"

    for schema_name, binding in bindings:
        schema = schemas[schema_name]
        name = action_name(schema_name, schema, binding)
        requires, creates, deletes, frame_source = effects(schema_name, schema, vn)
        if schema_name == "use" and binding["tool"] == selected and capability:
            source = f"schema:use/{capability['sense']}"
        elif frame_source:
            source = frame_source
        elif schema_name == "wash":
            source = caps.verb_sense("wash", MOTION_SENSES["wash"]) or "schema:wash"
        else:
            source = f"schema:{schema_name}"
        suffix = ""
        spans = item.get("spans")
        if spans:
            if schema_name in ("take", "use"):
                span = spans["options"].get(binding["tool"])
            elif schema_name == "drive" or schema_name == "wash":
                span = spans.get("cargo")
            else:
                span = None
            if span:
                suffix = f"#text:{span[0]}-{span[1]}"
        source = f"{source}/riddle:{item['id']}/{name}{suffix}"
        lines.append(f'fact @src("{source}") action({name}).')
        command = schema["command"].format(
            **{key: display(value) for key, value in binding.items()}
        )
        lines.append(f'fact @src("{source}") command({name}, "{command}").')
        for key, templates in (
            ("requires", requires),
            ("creates", creates),
            ("deletes", deletes),
        ):
            for template in dedupe(templates):
                atom = encode(template.format(**binding))
                lines.append(f'fact @src("{source}") {key}({name}, {atom}).')
        lines.append("")

    for fact, source in dedupe(facts):
        lines.append(f'fact @src("{source}") initial({encode(fact)}).')
    lines.append("")
    goal_source = f"riddle:{item['id']}"
    spans = item.get("spans")
    if spans:
        span = spans.get("cargo") or spans.get("kind")
        if span:
            goal_source += f"#text:{span[0]}-{span[1]}"
    lines.append(f'fact @src("{goal_source}") goal(target, {goal}).')
    lines.append("")
    return "\n".join(lines), info


def from_binding(base, binding):
    spans = {
        "kind": binding["kind"]["span"],
        "options": {option["value"]: option["span"] for option in binding["options"]},
    }
    if binding["family"] == "tool":
        return {
            "id": base["id"],
            "family": "tool",
            "spans": spans,
            "kind": binding["kind"]["value"],
            "task": binding["kind"]["value"],
            "options": [option["value"] for option in binding["options"]],
            "place": "here",
            "liquid": binding.get("liquid", {}).get("value", False),
            "answer": base["answer"],
            "text": base["text"],
        }
    spans["cargo"] = binding["cargo"]["span"]
    spans["to"] = binding["to"]["span"]
    return {
        "id": base["id"],
        "family": "motion",
        "spans": spans,
        "from": binding["from"]["value"],
        "to": binding["to"]["value"],
        "vehicle": binding["vehicle"]["value"],
        "cargo": binding["cargo"]["value"],
        "goal": binding["goal"],
        "options": [option["value"] for option in binding["options"]],
        "answer": base["answer"],
        "text": base["text"],
    }


def plan_actions(output):
    actions = []
    for line in output.splitlines():
        if not re.match(r"^\s+\d+\.", line):
            continue
        match = re.search(r"\[([^\]]+)\]\s*$", line)
        if not match:
            raise SystemExit(f"plan step without a span: {line}")
        actions.append(match.group(1).rsplit("/", 1)[-1])
    return actions


def option_hits(action, options):
    return [
        option
        for option in options
        if action == option
        or action.startswith(option + "__")
        or f"__{option}__" in action
    ]


def verify_frozen(path, hash_path):
    expected = hash_path.read_text(encoding="utf-8").split()[0]
    actual = hashlib.sha256(path.read_bytes()).hexdigest()
    if actual != expected:
        raise SystemExit(
            f"holdout is frozen: {path.name} hash {actual} != {expected}"
        )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS)
    parser.add_argument("--holdout", action="store_true", help="use the frozen text-only set")
    parser.add_argument("--schema", type=Path, default=DEFAULT_SCHEMA)
    parser.add_argument("--binary", type=Path, default=DEFAULT_BINARY)
    parser.add_argument("--keep", type=Path, help="write catalogs here")
    parser.add_argument("--no-purpose", action="store_true", help="disable OEWN capabilities")
    parser.add_argument(
        "--no-vehicle-type", action="store_true", help="disable the dictionary vehicle fact"
    )
    args = parser.parse_args()

    if not args.binary.exists():
        raise SystemExit(f"missing {args.binary}; run cargo build -p rheo-cli")

    pack = json.loads(args.schema.read_text(encoding="utf-8"))
    caps = Capabilities()
    vn = VerbNet()
    work = args.keep or Path(tempfile.mkdtemp(prefix="riddles-", dir="/tmp/opencode"))
    work.mkdir(parents=True, exist_ok=True)

    if args.holdout:
        verify_frozen(DEFAULT_HOLDOUT, DEFAULT_HASH)
        raw = [
            json.loads(line)
            for line in DEFAULT_HOLDOUT.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
    else:
        raw = [
            json.loads(line)
            for line in args.corpus.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]

    correct = 0
    wrong = 0
    unknown = 0
    for base in raw:
        if args.holdout:
            binding, reason = bind(base["text"], caps)
            if binding is None:
                unknown += 1
                print(f"{base['id']:18} unknown (bind: {reason})")
                continue
            print(f"{base['id']:18} bind {binding_report(binding)}")
            item = from_binding(base, binding)
        else:
            item = base
            text = item["text"].lower()
            for option in item["options"]:
                if display(option) not in text:
                    raise SystemExit(
                        f"{item['id']}: option `{display(option)}` absent from text"
                    )
            if item["answer"] not in item["options"]:
                raise SystemExit(f"{item['id']}: answer is not an option")

        catalog, info = render(
            item,
            pack["schemas"],
            caps,
            vn,
            purpose=not args.no_purpose,
            vehicle_type=not args.no_vehicle_type,
        )
        if catalog is None:
            unknown += 1
            print(f"{item['id']:18} unknown ({info})")
            continue
        path = work / f"{item['id']}.rhl"
        path.write_text(catalog, encoding="utf-8")
        result = subprocess.run(
            [str(args.binary), "plan", str(path), "--goal", "target"],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            unknown += 1
            reason = result.stderr.strip().splitlines()[-1] if result.stderr.strip() else "no plan"
            print(f"{item['id']:18} unknown ({reason})")
            continue
        actions = plan_actions(result.stdout)
        used = sorted({hit for action in actions for hit in option_hits(action, item["options"])})
        if used == [item["answer"]]:
            correct += 1
            detail = ""
            if "capability" in info:
                capability = info["capability"]
                detail = f" [{capability['sense']} {capability['verb']}]"
                if capability.get("via"):
                    detail += f" via={capability['via']}"
            if "vehicle" in info and info["vehicle"]:
                detail += f" [vehicle {info['vehicle']}]"
            print(f"{item['id']:18} {used[0]}{detail}")
        elif len(used) == 1:
            wrong += 1
            print(f"{item['id']:18} {used[0]} (expected {item['answer']})")
        elif not used:
            unknown += 1
            print(f"{item['id']:18} unknown (plan used no option)")
        else:
            wrong += 1
            print(f"{item['id']:18} {'+'.join(used)} (expected {item['answer']})")

    total = len(raw)
    answered = correct + wrong
    precision = correct / answered if answered else 1.0
    coverage = answered / total if total else 0.0
    print()
    print(
        f"items {total}  answered {answered}  correct {correct}  "
        f"wrong {wrong}  unknown {unknown}"
    )
    print(f"precision {precision:.3f}  coverage {coverage:.3f}")
    print(f"catalogs: {work}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
