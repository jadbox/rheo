Second opinion, please. Read these first:
- docs/whitepaper.md (the law source)
- docs/philosophy.md (the ontology)
- docs/testing.md (the gate)
- docs/brainstorming/2026-12-03-line-syntax.md (the current design and measurements)

Context: rheo is a language-neutral reasoner over prose and code. Adapters are
meant to own syntax only; one law should project into Rust, TypeScript, and
Python. We just made `inline_returns` one law with a `LineSyntax` row
(bare binding, return terminator, tail-is-return, comment prefix, and a
`mask: fn(&str) -> Vec<bool>` for code-vs-quoted-data). The Python mask treats
an f-string `{…}` as code and a plain string as data. It rewrote double/area/
greet, and Rust/TS round-trip stays green. `fold_return_locals` and
`inline_call_argument` are next.

Please answer three questions, in order, with a concrete falsifier for each:

1. Is `LineSyntax` the right seam, or should the line laws read a token stream
   with adapter-supplied token kinds? Which is more general for a fourth
   language? Give the smallest test that distinguishes the two designs.
2. Is a shared `mask: fn(&str) -> Vec<bool>` the right place for interpolation
   (Python f-string, TS template), or should interpolation be a token kind?
   What real failure would force the change?
3. Is a run of pure locals folded into the return one law across Rust, TS, and
   Python, or is the proof inherently language-specific? Name the falsifier.

Be critical. Do not propose a second engine or a per-language law. Prefer the
smallest general rule; name a loser if the current seam is wrong.