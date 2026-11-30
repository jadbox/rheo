#!/usr/bin/env python3
"""Dogfood: read a real file, rewrite each function from its own prose, and
run the project's own tests.

The tool already replaces a function body in place, so this harness does not
blank or splice: it copies the project, asks for one function to be written
from the sentence the reader produced, and lets the project's tests decide.
That removes the duplicated body locator that three earlier harness bugs lived
in — the engine is the only thing that decides where a body starts and ends.

Usage:
  scripts/dogfood.py <source-file> [--test "node --test"] [--only name]
"""
import argparse
import pathlib
import shutil
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
rheo = root / "target" / "debug" / "rheo"


def sentences(source: pathlib.Path) -> dict:
    out = subprocess.run(
        [str(rheo), "ask", f"map {source}"], capture_output=True, text=True
    ).stdout
    found = {}
    current = None
    for line in out.splitlines():
        if "\t" in line and line.startswith(str(source)):
            head, prose = line.split("\t", 1)
            if prose.startswith("REFUSED"):
                current = None
                continue
            current = head.split(":")[-1]
            found[current] = prose
            continue
        if current is not None and not line.startswith(str(source)) and " functions:" not in line:
            found[current] += "\n" + line
            continue
        current = None
    return {name: prose.rstrip(".") for name, prose in found.items()}


def project_of(source: pathlib.Path) -> pathlib.Path:
    """The project root: a package for TS, the workspace for a Rust member.

    A crate's own Cargo.toml is not enough: its path dependencies point at
    sibling members, so copying only the crate leaves `../rheo-reason` missing.
    """
    project = source.parent
    cargo = None
    while project != project.parent:
        if (project / "package.json").exists():
            return project
        manifest = project / "Cargo.toml"
        if manifest.exists():
            text = manifest.read_text(errors="ignore")
            if "[workspace]" in text:
                return project
            cargo = cargo or project
        project = project.parent
    return cargo or source.parent


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=pathlib.Path)
    parser.add_argument("--test", default="node --test")
    parser.add_argument("--only")
    options = parser.parse_args()
    source = options.source.resolve()
    project = project_of(source)
    relative = source.relative_to(project)
    prose = sentences(source)
    names = [options.only] if options.only else list(prose)
    won, lost = 0, []
    for name in names:
        if name not in prose:
            continue
        work = pathlib.Path(tempfile.mkdtemp(prefix="rheo-dogfood-"))
        shutil.copytree(
            project,
            work / project.name,
            symlinks=True,
            ignore=shutil.ignore_patterns("node_modules", ".git", "target"),
        )
        modules = project / "node_modules"
        if modules.exists():
            (work / project.name / "node_modules").symlink_to(modules)
        # The workspace has one path dependency outside the repository. Keep it
        # at the same relative path in the copy; do not duplicate the graphics
        # workspace, and never write to it.
        sibling = project.parent / "dzog3d"
        if sibling.exists():
            (work / "dzog3d").symlink_to(sibling)
        target = work / project.name / relative
        wrote = subprocess.run(
            [str(rheo), "ask", f'write {target}:{name} from "{prose[name]}"'],
            capture_output=True,
            text=True,
        )
        if wrote.returncode != 0:
            reason = (wrote.stdout + wrote.stderr).strip().splitlines()[-1]
            lost.append(name)
            print(f"LOST  {name}: {reason[:110]}")
            shutil.rmtree(work, ignore_errors=True)
            continue
        tests = subprocess.run(
            options.test,
            shell=True,
            cwd=work / project.name,
            capture_output=True,
            text=True,
        )
        if tests.returncode == 0:
            won += 1
            print(f"ok    {name}")
        else:
            lost.append(name)
            print(f"LOST  {name}: the tests fail on the regenerated body")
        shutil.rmtree(work, ignore_errors=True)
    print(f"\n{won} of {won + len(lost)} bodies regenerated and passed the tests")
    return 0 if not lost else 1


if __name__ == "__main__":
    sys.exit(main())
