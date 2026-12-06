#!/usr/bin/env python3
"""Phase 0 read-only arm census: cluster sibling `match` arm bodies by a
normalized skeleton and project the post-folding LOC. This is a conservative
proxy for the true `anti_unify` LGG; it finds the candidates and the false
positives, it does not emit anything."""

import os
import re
import sys

KEYWORDS = {
    "if", "else", "match", "return", "let", "mut", "true", "false", "some",
    "none", "ok", "err", "self", "for", "in", "while", "break", "continue",
    "as", "and", "or", "not", "loop", "use", "fn", "pub", "const", "static",
    "struct", "enum", "impl", "trait", "type", "where", "move", "ref", "dyn",
    "vec", "string", "str", "vec", "box", "option", "result", "i32", "i64",
    "u8", "u32", "u64", "usize", "isize", "f32", "f64", "bool", "char",
}

def skeleton(body):
    s = re.sub(r'"(?:\\.|[^"\\])*"', 'S', body)
    s = re.sub(r"'(?:\\.|[^'\\])'", 'C', s)
    s = re.sub(r'\b\d[\w.]*\b', 'N', s)
    def ident(m):
        w = m.group(0)
        return w if w.lower() in KEYWORDS else 'x'
    s = re.sub(r'\b[A-Za-z_][A-Za-z0-9_]*\b', ident, s)
    return re.sub(r'\s+', ' ', s).strip()

def split_top(text, sep):
    """Split at `sep` outside strings and bracket depth 0."""
    out, start, depth, i, quote, esc = [], 0, 0, 0, None, False
    while i < len(text):
        ch = text[i]
        if quote:
            if esc: esc = False
            elif ch == '\\': esc = True
            elif ch == quote: quote = None
            i += 1; continue
        if ch in '"\'':
            quote = ch
        elif ch in '([{':
            depth += 1
        elif ch in ')]}':
            depth -= 1
        elif depth == 0 and text.startswith(sep, i):
            out.append(text[start:i]); start = i + len(sep); i += len(sep); continue
        i += 1
    out.append(text[start:])
    return out

def match_blocks(text):
    """Yield (start_line, body) for each `match ... { ... }`."""
    for m in re.finditer(r'\bmatch\b', text):
        brace = text.find('{', m.end())
        if brace < 0: continue
        depth, i, quote, esc = 1, brace + 1, None, False
        while i < len(text):
            ch = text[i]
            if quote:
                if esc: esc = False
                elif ch == '\\': esc = True
                elif ch == quote: quote = None
            elif ch in '"\'':
                quote = ch
            elif ch == '{':
                depth += 1
            elif ch == '}':
                depth -= 1
                if depth == 0:
                    break
            i += 1
        if depth != 0: continue
        line = text.count('\n', 0, m.start()) + 1
        yield line, text[brace + 1:i]

def arms(body):
    """Split a match body into arm bodies. A block arm (`p => { … }`) omits
    the comma, so each body is brace-matched; an expression arm ends at the
    next top-level comma."""
    out = []
    i, depth, quote, esc = 0, 0, None, False
    n = len(body)
    while i < n:
        ch = body[i]
        if quote:
            if esc: esc = False
            elif ch == '\\': esc = True
            elif ch == quote: quote = None
            i += 1; continue
        if ch in '"\'':
            quote = ch; i += 1; continue
        if ch in '([{':
            depth += 1; i += 1; continue
        if ch in ')]}':
            depth -= 1; i += 1; continue
        if depth == 0 and body.startswith('=>', i):
            j = i + 2
            while j < n and body[j] in ' \t\r\n':
                j += 1
            if j < n and body[j] == '{':
                d, k, q, e = 1, j + 1, None, False
                while k < n:
                    c = body[k]
                    if q:
                        if e: e = False
                        elif c == '\\': e = True
                        elif c == q: q = None
                    elif c in '"\'':
                        q = c
                    elif c == '{':
                        d += 1
                    elif c == '}':
                        d -= 1
                        if d == 0: break
                    k += 1
                out.append(body[j:k + 1].strip())
                i = k + 1
                continue
            # expression arm: to the next top-level comma
            k, d, q, e = j, 0, None, False
            while k < n:
                c = body[k]
                if q:
                    if e: e = False
                    elif c == '\\': e = True
                    elif c == q: q = None
                elif c in '"\'':
                    q = c
                elif c in '([{':
                    d += 1
                elif c in ')]}':
                    d -= 1
                elif c == ',' and d == 0:
                    break
                k += 1
            if k > j:
                out.append(body[j:k].strip())
            i = k + 1
            continue
        i += 1
    return out

def census(root):
    rows = []
    for dirpath, dirs, files in os.walk(root):
        dirs[:] = [d for d in dirs if d not in {'target', 'tests', 'examples', 'benches', 'generated'} and not d.startswith('.')]
        for f in files:
            if not f.endswith('.rs'): continue
            p = os.path.join(dirpath, f)
            try: text = open(p, encoding='utf-8', errors='ignore').read()
            except OSError: continue
            for line, body in match_blocks(text):
                arm_bodies = arms(body)
                if len(arm_bodies) < 6: continue
                block_lines = len(body.split('\n'))
                if block_lines < 25: continue
                groups = {}
                for a in arm_bodies:
                    k = skeleton(a)
                    groups.setdefault(k, []).append(a)
                gross = 0
                for k, members in groups.items():
                    if len(members) < 2: continue
                    # the template is one copy; each extra copy is duplicated
                    for a in members[1:]:
                        gross += len(a.split('\n'))
                if gross == 0: continue
                # conservative net: gross duplicates minus one template per group
                net = 0
                for k, members in groups.items():
                    if len(members) < 2: continue
                    template = len(members[0].split('\n'))
                    net += sum(len(a.split('\n')) for a in members[1:]) - template
                rows.append((net, gross, block_lines, len(arm_bodies), p, line, len(groups)))
    return rows

root = sys.argv[1] if len(sys.argv) > 1 else 'crates'
rows = census(root)
rows.sort(reverse=True)
print(f"large matches: {len(rows)}")
print(f"{'net':>6} {'gross':>6} {'lines':>6} {'arms':>5} {'groups':>6}  file:line")
for net, gross, block, n, p, line, groups in rows[:15]:
    pct = 100.0 * net / block if block else 0
    print(f"{net:6} {gross:6} {block:6} {n:5} {groups:6}  {p}:{line}  ({pct:.0f}% of block)")
over25 = [r for r in rows if r[2] >= 25 and (100.0 * r[0] / r[2]) >= 25]
print(f"\nblocks with >=25% projected net: {len(over25)}")
for net, gross, block, n, p, line, groups in over25[:20]:
    print(f"  {p}:{line}  net {net}/{block} ({100.0*net/block:.0f}%), {n} arms, {groups} groups")
