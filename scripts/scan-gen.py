#!/usr/bin/env python3
"""Generated programs from one sentence: the prose->code corpus.

Each row is `<sentence>\t<built|refused>\t<marker>`. A build is *exact* when it
succeeds, compiles (the build runs the target crate's tests), and one of the `.rs`
files it writes contains the marker. A refusal is a miss only when the row
expected a build; a build where the row expected none is a *wrong* answer, which
is worse than a refusal.

Usage: scripts/scan-gen.py [tsv]
"""
import pathlib
import shutil
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
rheo = str(root / "target/debug/rheo")
corpus = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else root / "scripts/prose2code.tsv"
work = pathlib.Path("/tmp/opencode/gen-scan")

shutil.rmtree(work, ignore_errors=True)
work.mkdir(parents=True)

built = exact = wrong = refused = missed = 0
for index, line in enumerate(corpus.read_text().splitlines()):
    if not line.strip() or line.startswith("#"):
        continue
    sentence, expect, marker = (line.split("\t") + ["", ""])[:3]
    out = work / f"p{index}"
    run = subprocess.run(
        [rheo, "ask", f"build {sentence} into {out}"],
        capture_output=True,
        text=True,
        timeout=600,
    )
    ok = run.returncode == 0
    if ok:
        built += 1
        sources = [p.read_text() for p in out.rglob("*.rs")]
        if marker and any(marker in text for text in sources):
            exact += 1
        elif expect != "built":
            wrong += 1
            print(f"WRONG  {sentence[:60]}")
    elif expect == "built":
        missed += 1
        print(f"MISS   {sentence[:60]}")
    else:
        refused += 1

print(
    f"{built} built · {exact} exact · {wrong} wrong · {missed} missed · {refused} refused"
)
