#!/usr/bin/env bash
# Regenerate bench/corpus/proofs.tsv from the current contract census.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
RHEO_CONTRACT_DIR=. cargo test -q -p rheo-read --test contract_corpus -- --ignored --nocapture 2>&1 \
  | grep -E 'proof ' > /tmp/rheo-proofs.$$
python3 - "$root" "/tmp/rheo-proofs.$$" <<'PY'
import re, sys, pathlib
root, src = sys.argv[1], sys.argv[2]
out = ['# name\tlaw\tfile\tdoc_line\tbody_line', '# regenerate: scripts/bench-corpus.sh']
seen = set()
for line in pathlib.Path(src).read_text().splitlines():
    m = re.search(r'proof (\S+) \[(condition|guard)\] (\S+?):(\d+) vs (\S+?):(\d+)', line)
    if not m:
        continue
    name, law, _doc, dline, body, bline = m.groups()
    f = body.replace(root + '/', '', 1)
    if f.startswith('./'):
        f = f[2:]
    key = (name, f, bline)
    if key in seen:
        continue
    seen.add(key)
    out.append(f'{name}\t{law}\t{f}\t{dline}\t{bline}')
pathlib.Path(root, 'bench/corpus/proofs.tsv').write_text('\n'.join(out) + '\n')
PY
rm -f /tmp/rheo-proofs.$$
