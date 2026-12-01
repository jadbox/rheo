# 2026-11-30 — The prose half: one grammar, judged

Working tree, 2026-11-30: `./target/debug/rheo ask "audit <doc>"`.

| doc | sections | claims | skipped | findings |
|---|---|---|---|---|
| `README.md` | 37 | 15 | 19 | 0 |
| `docs/philosophy.md` | 21 | 5 | 9 | 0 |
| `docs/whitepaper.md` | 21 | 84 | 68 | 0 |
| `tmpagent/nanoid/README.md` | 18 | 3 | 4 | 0 |
| `tmpagent/adler2/README.md` | 5 | 1 | 0 | 0 |

No "sentences skipped/refused" count or reason exists: `Audit::render` prints "checked N quantities, skipped M"
(`plugin-lp/src/prose.rs:299-305`), so `skipped` counts quantities and a sentence with no quantity is invisible; only
findings print reasons (`:313-376`). Probe: "scores 20/20 (1.00)" = 0 claims, 0 skipped; without `(1.00)` = 2 claims.
README's 15 claims include misparses: `77/200 REFUTES` → ratio 0.385 unit `refute`, `0 false positives` → unit
`positif` 0 (RHEO_DUMP). Read is not correct.

## (a) Today's claim is not an Effect

`plugin_lp::prose::Claim { section, sentence, unit, dimension, value: Exact, role, subject: Option<String>, ratio,
declared }` (`prose.rs:183-198`): no `kind`, `relation`, `object`, or `Span`; `section` is a heading, `sentence` has no
line. Not `Effect { kind, subject, relation, object, declaration, form, span: Span { source, line } }`
(`spec.rs:14-35`), not `Spec { claim, effects }` (`:37-41`).

Produced by `audit` (`:386-405`) → `read` (`:625-1009`) → `push_claim` (`:597-619`). Consumed by `findings` (`:1011`),
`overrun` (`:1046`), `disagreements` (`:1114`), `render` (`:299`), `prose_report` (`code_prompts.rs:308-327`),
`docs::load` (`docs.rs:31-49`), `numeric_questions` (`main.rs:825-852`), compaction (`ops.rs:1690`).

The engine already has the claim effect: `kind: "predicate"` from `predicate_frame` (`spec.rs:1008-1026`,
`:4032-4058`), "a claim, not a mechanism" (`whitepaper.md:948-951`). The document reader never uses it.

## (b) Smallest unification: a Spec built by the prose reader

Not a new kind: `Effect.kind` is `&'static str` (`spec.rs:23`) and `predicate` is declared. Not a projection adapter:
copying one representation into the other is the manual sync hook the values forbid (`AGENTS.md:84-87`).

1. `spec.rs`: split `predicate_frame` (`:4033`) into `claim_frame_with(sentence, is_verb: &dyn Fn(&str)->bool)`; the
verb comes from the caller's lexicon (`consistency.rs:116`), so no English table enters the engine
(`AGENTS.md:138-146`). Return the surface subject/verb/complement, not the last content word (`:4044-4051`).
2. `spec.rs`: `project_claim(label, sentence, line, is_verb) -> Option<Spec>` emits `kind: "predicate"` with `Span {
source, line }`. `Spec.claim` is the raw sentence: `project_prose` stores `lowered` (`:1067`) and `normalize_prose`
deletes `(`/`)` and lowercases (`:1521-1524`).
3. `spec.rs`: `render_prose` (`:3501`) gains a `predicate` arm `"{subject} {relation} {object}."`; the round trip is
exact. Keep `project_prose`; add `project_prose_at(label, text, line)` (line is 1 today, `:155-157`).
4. New `rheo-read/src/query/prose.rs`: `read_document(label, text) -> Document { specs: Vec<Spec>, skipped: Vec<Skip {
span, reason }> }`, line-aware. Do not reuse `sections` (`prose.rs:1195-1245`, loses lines at `:1237-1238`) or
`sentences` (`:1251-1282`, no position).
5. Later: `plugin-lp::prose::read` becomes the numeric fold over `effect.subject/object`; `Claim` gains `span`;
findings cite effect spans. Unit/Exact/role tables stay as the numeric adapter.

Must stay green: `spec_mechanisms.rs:70-71` (`wrong==0`, `exact==rows`); `form_ratchet.rs:1-45`;
`adapter_ratchet.rs:13-28`; `plugin-lp/src/prose.rs:1301-1591` (`:1421,:1482,:1527`); `consistency_claims.rs:59-100` +
holdouts; `rheo-cli/tests/audit.rs:310,346`; `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` (`AGENTS.md:216-219`).

## (c) `20/20 (1.00)` is a slot, not a table

Two erasers. `looks_like_prose` rejects any word with `(`/`)`/`[`/`]`/`{`/`}` (`prose.rs:408-426`, arm `:416-423`), so
`audit` skips the sentence at `:391-393` before tokenizing: `README.md:674` contributes nothing. Even if admitted,
`normalize_prose` rewrites `(`/`)` to spaces (`spec.rs:1521-1524`) before any frame.

Slot law: a matched parenthesis group is one sub-phrase of the claim's object — punctuation plus an arithmetic
identity, no word table. `project_claim` reads the raw sentence, so `(1.00)` stays in `object`; `tokens` already strips
brackets (`prose.rs:1292-1294`). Remove `(`/`)` from `:416-423` and the heading test `:1219-1225` (both still reject
`=`/`[`; equation tests `:1421,:1431` stay green). A fraction followed by a bracketed number is the same value in
decimal: store the notation in `Effect.form` (`"bracketed"`), let `Exact` check `20/20 == 1.00`. Unequal or
non-numeric: the claim still reads, the slot is `Skip { span, "bracketed slot disagrees with the value" }` — a named
refusal.

## (d) The 30-doc gold

Pool: 211 `docs/**/*.md` currently read ≥1 claim. Take the first 30 by `sha256(path)`, split 15/15 by hash parity, copy
verbatim to `crates/rheo-reason/tests/gold/prose-docs/`.

Seed (measured, `/tmp/opencode/proseprobe/seed.md`): append one sentence to the section holding a claim with a stated
subject, e.g. "The suite is 807 tests across 146 test binaries" (`README.md:662`): append "The suite is 805 tests
across 146 test binaries." Same section, subject, kind; different value. The law needs the section
(`prose.rs:1137-1143`) and a subject (`:1127-1129`); a seed elsewhere, or with no subject, does not fire. It emits one
finding citing both sentences, exit 2. Prefer real claim + one authored sentence; mark `seeded: authored-pair` in
`manifest.tsv` (`id, path, verdict, line_a, line_b, seed_line`).

Definitional seeds are not gold v1: `X is_a Y` vs `X is_a Z` contradict only under a declared exclusive predicate, none
is read today, so such a seed is unsound, not a recall target. Add 5+5 after exclusivity is declared.

"Wrong 0" operationally: every finding's spans must exist in the file; the reader must re-read each span to the printed
subject/relation and value; a disagreement's values must differ (`:1161-1169`), an overrun's parts must sum past the
bound (`:1061-1069`). A finding failing a replay is `wrong`; any finding on the 15 consistent docs is `wrong`; a seeded
doc with no correct finding is a recall miss. Report `recall = found/15 ≥ 0.9` and `wrong = 0`.

Split `Finding::Overrun` from disagreement: today a disagreement renders "807 test exceeds 805 test" (`:348-354`, built
`:1171-1180`), the wrong proof shape. `Disagreement { subject, unit, low: Span, high: Span }` is the pair proof
`compare` already states (`spec.rs:3827-3845`); `Overrun` stays the sum proof. Test:
`crates/rheo-read/tests/prose_docs.rs`; gold beside `consistency-claims-*.jsonl` (`consistency_claims.rs:69-71`). Gate:
`RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read --test prose_docs`.

## (e) Second surface: refused by the wrong name, or read as English

Python: `is_prose_doc` admits only `md`/`markdown`/`txt` (`code_prompts.rs:301-306`, `docs.rs:24-29`), so `audit f.py`
goes to the code reader (`code_prompts.rs:484-493`) and prints "a Python body is outside the declared shapes"
(`code_py.rs:230`). The docstring is never attempted; the Python contract adapter exists (`contract_py.rs:1-15`,
`:20-60`, `:297-301`) but is reachable only from its own test (`tests/contract_py_auto.rs:8`). Refused, but as a body
shape, not as an unread surface.

Non-English: no language branch. `is_doc` is extension-only (`docs.rs:24-29`); the tables are English
(`ACCRUAL`/`DEADLINE` `prose.rs:41-47`, `STATE` `:109`, `NUMBERS` `:145-173`). French probe: 2 claims and a false
"150 EUR exceeds 100 EUR for `le`" contradiction, exit 2; `subject_of` takes the last four clause words
(`:586-594`), so the article becomes the subject. Silent English-only branch producing a false contradiction. Fix in
`read_document`: if no sentence yields a claim under the declared verb lexicon, return
`Refused("no claim in the declared lexicon; first skip at <file:line>")`, never "consistent".

## Smallest first commit

Add `project_claim` + the `predicate` render arm (`spec.rs`) and `read_document` (`rheo-read/src/query/prose.rs`). No
plugin-lp or CLI numeric change; mechanism laws untouched.

Acceptance `crates/rheo-read/tests/prose_half.rs`, 40 docs from (d): every claim satisfies
`render_prose(project_claim(sentence)) == sentence`; `README.md:674` yields a claim whose object keeps `20/20 (1.00)`;
a table row yields `Skip { span, reason }`; each `span.line` sliced from the file contains the claim's subject. Run
`RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read --test prose_half`, then the workspace gate. Falsifier: a differing
render, a span whose line does not hold it, a bracket erased, a skip without a reason.
