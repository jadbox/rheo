#!/usr/bin/env python3
"""Expand crate names to themselves plus every workspace crate that depends on
one of them, transitively. Used by the `changed` gate so a one-crate edit does
not rebuild and run the whole workspace."""
import json
import subprocess
import sys

meta = json.loads(
    subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        stdout=subprocess.PIPE,
        check=True,
    ).stdout
)
names = {package["name"] for package in meta["packages"]}
deps = {
    package["name"]: {
        dep["name"] for dep in package["dependencies"] if dep["name"] in names
    }
    for package in meta["packages"]
}
needed = set(sys.argv[1:]) & names
while True:
    grew = {name for name, uses in deps.items() if uses & needed} - needed
    if not grew:
        break
    needed |= grew
print(" ".join(sorted(needed)))
