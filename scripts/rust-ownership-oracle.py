#!/usr/bin/env python3
"""Run the 13 Rust ownership snippets through rustc and print accept/reject.

This is the external oracle for tests/gold/rust-ownership.tsv. It is not part of
`cargo test`; run it when the manifest or snippets change.
"""

from __future__ import annotations

import subprocess
import tempfile
from pathlib import Path

SNIPPETS = {
    "s1": 'pub fn s1() { let s = String::from("x"); let _t = s; println!("{}", s); }',
    "s2": 'pub fn s2() { let s = String::from("x"); let t = s.clone(); println!("{} {}", s, t); }',
    "s3": 'pub fn s3() { let s = String::from("x"); let r = &s; println!("{}", r); }',
    "s4": 'pub fn s4() { let mut s = String::from("x"); let r = &s; let m = &mut s; println!("{} {}", r, m); }',
    "s5": 'pub fn s5() { let mut s = String::from("x"); let a = &mut s; let b = &mut s; a.push(\'a\'); b.push(\'b\'); }',
    "s6": 'pub fn s6() { let mut s = String::from("x"); { let a = &mut s; a.push(\'a\'); } { let b = &mut s; b.push(\'b\'); } }',
    "s7": 'pub fn s7() -> &\'static String { let s = String::from("x"); &s }',
    "s8": 'pub fn s8() { let r; { let s = String::from("x"); r = &s; } println!("{}", r); }',
    "s9": "pub fn s9(s: &String) -> usize { s.len() }",
    "s10": 'fn consume(_s: String) {} pub fn s10() { let s = String::from("x"); consume(s); println!("{}", s); }',
    "s11": 'fn consume(_s: String) {} pub fn s11() { let s = String::from("x"); consume(s.clone()); println!("{}", s); }',
    "s12": 'pub fn s12() { let mut s = String::from("x"); let r = &s; s.push(\'a\'); println!("{}", r); }',
    "s13": 'pub fn s13() { let mut s = String::from("x"); { let m = &mut s; m.push(\'a\'); } let r = &s; println!("{}", r); }',
}


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="rust-ownership-") as tmp:
        root = Path(tmp)
        accepted = 0
        for name, source in SNIPPETS.items():
            path = root / f"{name}.rs"
            path.write_text(source + "\n", encoding="utf-8")
            result = subprocess.run(
                ["rustc", "--edition", "2021", "--crate-type", "lib", str(path), "-o", str(root / f"{name}.rlib")],
                capture_output=True,
                text=True,
            )
            status = "accept" if result.returncode == 0 else "reject"
            accepted += result.returncode == 0
            first = next(
                (line.strip() for line in result.stderr.splitlines() if line.strip().startswith("error[")),
                "",
            )
            print(f"{name}\t{status}\t{first}")
        print(f"accepted={accepted} rejected={len(SNIPPETS) - accepted}")


if __name__ == "__main__":
    main()
