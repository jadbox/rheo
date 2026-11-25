#!/usr/bin/env python3
"""Capabilities from OEWN purpose clauses.

No tool-to-task table. For a noun lemma and a goal verb:

1. keep noun senses under `artifact`;
2. read purpose clauses from the sense gloss and its direct hypernyms;
3. normalize `-ing` forms against the OEWN verb lemmas;
4. accept a capability only when the goal verb is the same lemma, a synonym,
   or one hypernym/hyponym step away.

The best (smallest) verb distance wins. If two options tie, the caller must
abstain: the dictionary does not distinguish them.

Debug:

  python3 capabilities.py knife cut
"""

import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DEFAULT_OEWN = ROOT / "training/lexicons/oewn-2025"

ARTIFACT = "00022119-n"
ROOTS = {
    ARTIFACT,
    "04459089-n",  # tool
    "03569147-n",  # implement
    "04523967-n",  # utensil
    "03187746-n",  # device
    "03099154-n",  # container
    "03580409-n",  # instrumentality
}

# "used to stir or serve", "used for cutting", "used as a cutting instrument",
# "for sweeping", "writing implement", "by striking", "serves as a roof to shelter".
PURPOSE = [
    re.compile(r"\bused (?:to|for|as) ([^;.,]+)"),
    re.compile(r"\bfor ([a-z]+ing)\b"),
    re.compile(r"\b([a-z]+ing) (?:instrument|implement|tool|device|utensil|machine|appliance|vessel|container|receptacle)\b"),
    re.compile(r"\bby ([a-z]+ing)\b"),
    re.compile(r"\bserves? as [^;.,]*?\bto ([a-z]+)\b"),
]

STOP = {
    "a", "an", "the", "to", "of", "or", "and", "with", "for", "in", "on",
    "at", "by", "from", "into", "over", "up", "down", "out", "off", "its",
    "their", "his", "her", "one", "another", "such", "as", "that", "which",
    "is", "are", "be", "used", "use", "especially", "usually", "often",
    "food", "foods", "liquid", "liquids", "material", "objects", "things",
}


def load_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


class Capabilities:
    def __init__(self, oewn=DEFAULT_OEWN):
        self.entries = {}
        for path in oewn.glob("entries-*.json"):
            self.entries.update(load_json(path))
        self.synsets = {}
        self.verb_synsets = set()
        for path in oewn.glob("*.json"):
            if path.name.startswith(("entries-", "index.")) or "wiktionary" in path.name:
                continue
            data = load_json(path)
            if not isinstance(data, dict):
                continue
            for synset, body in data.items():
                if not isinstance(body, dict) or "definition" not in body:
                    continue
                self.synsets[synset] = body
                if body.get("partOfSpeech") == "v":
                    self.verb_synsets.add(synset)
        self.lemma_synsets = {}
        self.synset_lemmas = {}
        for synset in self.verb_synsets:
            members = self.synsets[synset].get("members", [])
            self.synset_lemmas[synset] = set(members)
            for lemma in members:
                self.lemma_synsets.setdefault(lemma, set()).add(synset)
        self.verb_lemmas = {
            lemma
            for members in self.synset_lemmas.values()
            for lemma in members
            if " " not in lemma and "_" not in lemma
        }
        self.edges = {synset: set() for synset in self.verb_synsets}
        for synset in self.verb_synsets:
            for parent in self.synsets[synset].get("hypernym", []):
                if parent in self.verb_synsets:
                    self.edges[synset].add(parent)
                    self.edges[parent].add(synset)
        self.purpose_cache = {}
        self.synset_ids = {}
        for entry in self.entries.values():
            for pos in entry.values() if isinstance(entry, dict) else ():
                for sense in pos.get("sense", []) if isinstance(pos, dict) else ():
                    self.synset_ids.setdefault(sense["synset"], []).append(sense["id"])
        self.children = {}
        for synset, body in self.synsets.items():
            if body.get("partOfSpeech") != "n":
                continue
            for parent in body.get("hypernym", []):
                self.children.setdefault(parent, set()).add(synset)

    def is_artifact(self, synset):
        seen = set()
        stack = [synset]
        while stack:
            current = stack.pop()
            if current in seen:
                continue
            seen.add(current)
            if current in ROOTS:
                return True
            stack.extend(self.synsets.get(current, {}).get("hypernym", []))
        return False

    def lemma_of(self, word):
        word = word.lower()
        if word in self.verb_lemmas:
            return word
        if word.endswith("ing"):
            stem = word[:-3]
            candidates = [stem, stem + "e"]
            if len(stem) > 2 and stem[-1] == stem[-2]:
                candidates.append(stem[:-1])
            for candidate in candidates:
                if candidate in self.verb_lemmas:
                    return candidate
        return None

    def purpose_verbs(self, gloss):
        verbs = set()
        for pattern in PURPOSE:
            for match in pattern.finditer(gloss.lower()):
                chunk = match.group(1)
                for part in re.split(r"\bor\b|\band\b|,", chunk):
                    for word in re.findall(r"[a-z]+", part):
                        if word in STOP:
                            continue
                        lemma = self.lemma_of(word)
                        if lemma:
                            verbs.add(lemma)
        if re.search(r"\bcutting [a-z ]+ open\b", gloss.lower()):
            verbs.add("open")
        return verbs

    def sense_verbs(self, synset):
        """Own purpose wins; a class purpose is only a fallback.

        `tableware` says "for cutting and eating", but that does not make a
        spoon a cutter. A sense that states its own purpose is not widened by
        its hypernym; a sense that states none inherits the direct hypernym.
        """
        if synset in self.purpose_cache:
            return self.purpose_cache[synset]
        gloss = self.synsets[synset]["definition"][0]
        verbs = self.purpose_verbs(gloss)
        if not verbs:
            for parent in self.synsets[synset].get("hypernym", []):
                if parent in self.synsets:
                    verbs |= self.purpose_verbs(self.synsets[parent]["definition"][0])
        self.purpose_cache[synset] = verbs
        return verbs

    def grounded(self, synset, goal):
        """The goal lemma must be stated, not merely reachable in the graph."""
        glosses = [self.synsets[synset]["definition"][0]]
        glosses.extend(
            self.synsets[parent]["definition"][0]
            for parent in self.synsets[synset].get("hypernym", [])
            if parent in self.synsets
        )
        pattern = re.compile(rf"\b{re.escape(goal)}")
        return any(pattern.search(gloss.lower()) for gloss in glosses)

    def distance(self, goal, verb):
        if goal == verb:
            return 0
        goal_synsets = self.lemma_synsets.get(goal, set())
        verb_synsets = self.lemma_synsets.get(verb, set())
        if goal_synsets & verb_synsets:
            return 0
        for synset in goal_synsets:
            for neighbor in self.edges.get(synset, ()):
                if verb in self.synset_lemmas.get(neighbor, ()):
                    return 1
        return None

    def is_a(self, lemma, ancestor):
        entry = self.entries.get(lemma) or self.entries.get(lemma.replace("_", " "))
        if not entry:
            return None
        for sense in entry.get("n", {}).get("sense", []):
            seen = set()
            stack = [sense["synset"]]
            while stack:
                synset = stack.pop()
                if synset in seen:
                    continue
                seen.add(synset)
                if ancestor in self.synsets.get(synset, {}).get("members", []):
                    return f"oewn:2025:{sense['id']}"
                stack.extend(self.synsets.get(synset, {}).get("hypernym", []))
        return None

    def vessel(self, lemma):
        """A vessel is the dictionary class that holds liquids."""
        return self.is_a(lemma, "vessel")

    def liquid(self, lemma):
        return self.is_a(lemma, "liquid")

    def verb_sense(self, lemma, needle):
        entry = self.entries.get(lemma) or self.entries.get(lemma.replace("_", " "))
        if not entry:
            return None
        for sense in entry.get("v", {}).get("sense", []):
            gloss = self.synsets.get(sense["synset"], {}).get("definition", [""])[0]
            if needle.lower() in gloss.lower():
                return f"oewn:2025:{sense['id']}"
        return None

    def best(self, lemma, goal, narrow=True):
        entry = self.entries.get(lemma) or self.entries.get(lemma.replace("_", " "))
        if not entry:
            return None
        best = None
        artifact_senses = []
        for sense in entry.get("n", {}).get("sense", []):
            synset = sense["synset"]
            if not self.is_artifact(synset):
                continue
            artifact_senses.append(synset)
            best = self._better(best, synset, goal, via=None)
        if best is None and narrow:
            for parent in artifact_senses:
                for child in self.children.get(parent, ()):
                    if child not in self.synsets:
                        continue
                    members = self.synsets[child].get("members", [])
                    via = members[0] if members else None
                    best = self._better(best, child, goal, via=via)
        return best

    def _better(self, best, synset, goal, via):
        gloss = self.synsets.get(synset, {}).get("definition", [""])[0]
        for verb in self.sense_verbs(synset):
            distance = self.distance(goal, verb)
            if distance is None:
                continue
            if distance > 0 and not self.grounded(synset, goal):
                continue
            ids = self.synset_ids.get(synset, [synset])
            candidate = {
                "sense": f"oewn:2025:{ids[0]}",
                "verb": verb,
                "distance": distance,
                "gloss": gloss,
            }
            if via:
                candidate["via"] = via
            if best is None or (
                candidate["distance"],
                candidate["sense"],
                candidate["verb"],
            ) < (
                best["distance"],
                best["sense"],
                best["verb"],
            ):
                best = candidate
        return best


def main():
    capabilities = Capabilities()
    for arg in sys.argv[1:]:
        if ":" not in arg:
            print(f"usage: {sys.argv[0]} TOOL:GOAL [...]", file=sys.stderr)
            return 2
        lemma, goal = arg.split(":", 1)
        result = capabilities.best(lemma, goal)
        if result is None:
            print(f"{lemma} -> {goal}: no capability")
        else:
            print(
                f"{lemma} -> {goal}: {result['verb']} d={result['distance']} "
                f"[{result['sense']}] {result['gloss']}"
            )
    return 0


if __name__ == "__main__":
    sys.exit(main())
