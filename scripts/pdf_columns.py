#!/usr/bin/env python3
"""Column-aware page reconstruction from `pdftotext -bbox` coordinates.

Usage: pdf_columns.py BBOX.html PLAIN.txt FIRST_PAGE

For pages whose word coordinates support a clean two-column split, the
left column is emitted fully, then the right, with full-width band lines
(running heads, spanning titles) kept at their vertical rank. Pages
without positioned words (or too few of them vs the plain extraction)
fall back to the plain pdftotext page text. Output is page-marked text
(`\f=== page N ===`), the same shape the plain path emits.
"""

import bisect
import html as H
import re
import sys

WORD = re.compile(
    r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">([^<]*)</word>'
)
PAGE = re.compile(r'<page width="([\d.]+)" height="([\d.]+)"')


def median_height(words):
    heights = sorted(w[3] - w[1] for w in words if w[3] > w[1])
    return heights[len(heights) // 2] if heights else 1.0


def cluster_lines(words, tol):
    """Group words into lines by yMin proximity to the line's first (lowest)
    word. Returns (y, [words]) pairs in y order; words sort by x later."""
    if not words:
        return []
    ordered = sorted(words, key=lambda w: (w[1], w[0]))
    lines = []
    cur = [ordered[0]]
    cur_y = ordered[0][1]
    for w in ordered[1:]:
        if w[1] - cur_y <= tol:
            cur.append(w)
        else:
            lines.append((cur_y, cur))
            cur = [w]
            cur_y = w[1]
    lines.append((cur_y, cur))
    return lines


def render(words, tol):
    return [
        (y, " ".join(w[4] for w in sorted(line, key=lambda w: w[0])))
        for y, line in cluster_lines(words, tol)
    ]


def find_boundary(words, width):
    """Return (boundary, gutter_lo, gutter_hi) for a two-column split, or None.

    Among boundaries both sides of which hold a substantial share of the
    page's words, prefer the widest free band (no word edges inside) with
    near-zero crossings. Single-column and table pages keep y order.
    """
    n = len(words)
    if n < 40 or width <= 0:
        return None
    lo_x = int(width * 0.15)
    hi_x = int(width * 0.85)
    if hi_x - lo_x < 10:
        return None
    size = int(width) + 2
    diff = [0] * (size + 1)
    ends = sorted(w[2] for w in words)
    starts = sorted(w[0] for w in words)
    for w in words:
        a = max(int(w[0]) + 1, 0)
        b = min(int(w[2]), size - 1)
        if a <= b:
            diff[a] += 1
            if b + 1 <= size:
                diff[b + 1] -= 1
    max_cross = max(2, 0.01 * n)
    best = None  # (-band_width, crossings, band_lo, band_hi)
    cross = 0
    for x in range(size):
        cross += diff[x]
        if x < lo_x or x > hi_x or cross > max_cross:
            continue
        left = bisect.bisect_right(ends, x)
        right = n - bisect.bisect_left(starts, x) - cross
        if left < 0.2 * n or right < 0.2 * n:
            continue
        band_lo = ends[left - 1] if left else 0.0
        si = bisect.bisect_left(starts, x)
        band_hi = starts[si] if si < n else width
        key = (-(band_hi - band_lo), cross, band_lo, band_hi)
        if best is None or key < best:
            best = key
    if best is None:
        return None
    neg_band, _cross, band_lo, band_hi = best
    # The empty band at a true gutter can be a point or two wide on dense
    # pages (ragged column edges from both sides meet there); zero/near-zero
    # crossings with both sides carrying a fifth of the words is the real
    # evidence, width only has to separate the columns at some x.
    if -neg_band < max(1.5, 0.004 * width):
        return None
    return (band_lo + band_hi) / 2, band_lo, band_hi


def page_lines(words, width):
    med = median_height(words)
    line_tol = 0.6 * med
    found = find_boundary(words, width)
    if found is None:
        return [t for _, t in render(words, line_tol)]
    boundary, band_lo, band_hi = found
    near = 0.06 * width

    def side(w):
        return 0 if (w[0] + w[2]) / 2 < boundary else 1

    # Full-width band clusters: whole-page y-clusters (loose tolerance, so a
    # running head's staggered words still cluster) holding words on both
    # sides with a word actually crossing the boundary (the folio numeral
    # sits in the gutter; a spanning title crosses it somewhere). Paired
    # body lines share a y but no word crosses a gutter boundary placed
    # in the widest empty band, so they stay column lines. (A ragged
    # column-edge word can still cross on dense pages; that merges one
    # paired line, a bounded local garble, not a page interleave.)
    def spans_gutter(cluster):
        return any(w[0] < boundary < w[2] for w in cluster)

    band_ids = set()
    band_lines = []
    for y, cluster in cluster_lines(words, 1.2 * med):
        if len({side(w) for w in cluster}) != 2:
            continue
        if not spans_gutter(cluster):
            continue
        for w in cluster:
            band_ids.add(id(w))
        band_lines.append((y, " ".join(w[4] for w in sorted(cluster, key=lambda w: w[0]))))
    rest = [w for w in words if id(w) not in band_ids]
    left = render([w for w in rest if side(w) == 0], line_tol)
    right = render([w for w in rest if side(w) == 1], line_tol)
    ys = [w[1] for w in rest]
    top = min(ys) if ys else 0.0
    bottom = max(ys) if ys else 0.0
    head = [t for y, t in band_lines if y <= top]
    tail = [t for y, t in band_lines if y >= bottom]
    mid = [(y, t) for y, t in band_lines if top < y < bottom]
    merged = list(left)
    for y, t in mid:
        idx = next((i for i, (ly, _) in enumerate(merged) if ly > y), len(merged))
        merged.insert(idx, (y, t))
    return head + [t for _, t in merged] + [t for _, t in right] + tail


def main():
    bbox_path, plain_path, first = sys.argv[1], sys.argv[2], int(sys.argv[3])
    with open(plain_path, encoding="utf-8", errors="replace") as f:
        plain_pages = f.read().split("\f")
    with open(bbox_path, encoding="utf-8", errors="replace") as f:
        bbox = f.read()
    pages = []
    current = None
    for line in bbox.splitlines():
        m = PAGE.search(line)
        if m:
            if current is not None:
                pages.append(current)
            current = [float(m.group(1)), []]
            continue
        if current is None:
            continue
        for a, b, c, d, t in WORD.findall(line):
            text = H.unescape(t).strip()
            if text:
                current[1].append((float(a), float(b), float(c), float(d), text))
    if current is not None:
        pages.append(current)
    out = []
    for i, (width, words) in enumerate(pages):
        page_no = first + i
        plain = plain_pages[i] if i < len(plain_pages) else ""
        plain_chars = len(re.sub(r"\s", "", plain))
        word_chars = sum(len(w[4]) for w in words)
        prefix = "\f" if i > 0 else ""
        out.append(f"{prefix}=== page {page_no} ===")
        if words and word_chars >= 0.8 * max(plain_chars, 1):
            out.extend(page_lines(words, width))
        else:
            out.append(plain.strip("\n"))
    sys.stdout.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()