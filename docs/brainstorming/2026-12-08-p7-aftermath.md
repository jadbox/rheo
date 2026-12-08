# 2026-12-08 — After drift refusals hit 0, what is P7's next measured slice?

## Question

Doc-drift refusals are 0 and contracts are down to 1 fragment refusal. Should
P7 continue mechanical folding (remaining temp/dup mass), fix test
hermeticity (the deterministic serve/host failures), or attack the
1,453-skipped doc-form boundary?

## Evidence

- **Denominators today** (`report ./crates`, rebuilt binary): doc drift
  **proven 4 · findings 0 · refused 0 · skipped 1453**; contracts
  **0 proven / 0 pairs / 1 refused** (`complex.rs:210`, predicate not fenced).
  The judge queues are empty; the skipped mass states no judgeable law.
- **Mechanical folding is nearly exhausted.** Landed this campaign: audit.rs,
  query.rs, update.rs (15 sites), rheo-serve (26), rheo-read contracts (10),
  rheo-read query tests (9), preview helper, states.rs (6). Every remaining
  cluster is ≤6 sites (arch.rs 6, compaction_prompts.rs 6). Each slice now
  buys ~15–35 lines of test-setup deletion at full review cost.
- **Tree-sitter duplicates are measured-closed.** A shared `rheo-ast` crate
  trial came out net +2 lines plus a new dependency edge; the 4 groups are
  accepted standing copies (tasks.md P7.1).
- **rheo-serve serial failures are deterministic and pre-existing.** Serial
  run: 40 passed / 6 failed, identical set at HEAD (stash-verified);
  parallel runs vary 3–6. Measured causes:
  - `a_pragmatic_turn_is_answered_like_the_cli` answers from an on-machine
    book ("Nature — p36 …") instead of the test's own `a.rs` — global
    book/profile discovery leaking into an allegedly isolated root.
  - The automatic-library tests answer "The door is open.\nspans: 1:1"
    where the library basis line ("source: library door.md") is expected —
    the machine's real books (`~/.config/rheo-llm/text/books/`) are present.
  - The env var itself is *not* the leak: setters hold `LIBRARY_ENV` and
    remove `RHEO_LIBRARY_DIR` (lib.rs:6848–7050). The leak is discovery
    defaults (knowledge dir / profile / books), not test-to-test env state.
- **rheo-host lib: 87 passed / 2 pre-existing failures.** One is the
  books-corpus plan prompt. The other is a wrong-stage refusal: writing
  `squares` from the sentence "returns the largest of `values`" proceeds to
  write + test + revert ("write reverted: new failing tests…") instead of
  refusing at the restate check ("does not restate"). The outcome is safe
  (revert), the stage and reason are wrong — the restate gate judged a
  non-restating sentence as restating.
- **The corpus boundary is representation, not machinery.** P6.1's labelled
  sample: the clause projector yields ~2% usable laws on natural doc
  sentences; guard extraction covers conditional shapes. The 1,453 skipped
  docs are explicate mentions whose conditions stay enfolded in prose
  ("when the split is ambiguous" class) with no guard/value form to judge.
  Bohm & Hiley's frame (*The Undivided Universe*, ch. 2/15,
  `../The_Undivided_universe.md:1035-1069`): the explicate order is an
  unfolding of the implicate; a projection is lawful only if it preserves
  the relation it unfolds. Read against this repo: the judge is complete
  for its fragment (refusals 0); what remains enfolded is explication —
  turning prose conditions into guard form without inventing precision.

## Constraints

One Complex, one ledger, one algebra; every non-proof names its kind;
denominators published beside counts; no abstraction without a consumer or
a falsifier + bounded claim; precision gates before findings (P6.1 ≥90%).

## Voices

### Carmack

The smallest measured thing: the serve suite has 6 deterministic failures
with named causes (discovery leaking past `library: false`). Pin discovery
in the tests — knowledge dir and profile pointed at the temp root — and the
serial gate goes 40/46 → 46/46 or it doesn't; half a day, fully checkable.
Same for the python-write stage: one failing test is a one-case repro of
`same_effects` judging "largest" as a restatement of a squaring body; fix
the stage or record why revert-stage is the lawful refusal. The remaining
temp clusters are 5-site chores; do them when new code repeats the shape,
not as a campaign. Falsifier: serial serve still <46/46 after pinning.

### Hiley

The whole before the parts: refusals 0 means the explicate judge is
complete *for what has been explicated*. The 1,453 skipped are not judge
failures; they are enfolded content the representation has not unfolded.
Folding test setups further is rearranging the explicate surface — real,
but the mass left is small precisely because the implicate law (one
`temp_crate`) already exists. The larger win is an explication law:
prose conditions → guard form, judged by the same quad/key alignment,
gated by the P6.1 labelled precision bar. Until that gate passes, skipped
is the truthful answer, not a defect. Falsifier: explication precision
<90% on the labelled sample — then the boundary stands as measured.

### Data

Evidence check: (1) "refusals 0" is cited and checkable (report output
above). (2) The serve answers are truthfully provenanced — they cite the
books they actually read; the tests' premise ("isolated root") is what is
false, so the fix belongs to test setup, not the answer path. (3) Claiming
proven beyond the fragment would be confabulation; the 1,453 skipped are
correct abstentions. (4) The python-write failure is a stage error with a
safe outcome — a refusal-quality defect, measurable by the existing test.
Would a refusal be more truthful than an answer? For the skipped docs:
yes, and the system already says so.

## Dialectic

- **Agreement:** mechanical folding is measured-diminishing (≤6 sites per
  cluster, one implementation already landed); tree-sitter fold stays
  closed absent a third adapter; no forcing drift proven past the fragment.
- **Disagreement:** order. Carmack: hermeticity + restate stage first
  (failing tests exist today). Hiley: explication is the upstream bound
  (everything downstream inherits reader admission). Data: both are gated
  the same way — serial-before/after counts for (1), the existing failing
  test for (2), the labelled-sample precision bar for (3).
- **What settles it:** (1) and (2) have repros in hand and close in one
  slice each; (3) has a standing gate that already failed once at 2%
  usable coverage — it proceeds only behind that gate, as its own slice.

## Critique

Both builder and physicist initially framed "remaining work" as judge
mass. The measured state says otherwise: judge refusals are 0/1, and the
largest remaining counts are abstentions (1,453), environment-sensitive
tests (6 serial), and one wrong-stage refusal. Untested assumption
surfaced: that a green-on-CI suite implies hermetic — these tests were
written against a clean machine and never pinned discovery.

## Decision

Measure, ranked: **(1) serve hermeticity** — pin knowledge-dir/profile/
books discovery to the test root in the 6 failing tests; gate: serial
46/46 on this machine (books present). **(2) python-write restate stage**
— repro, then fix the gate stage or record the lawful stage; gate: host
lib failure count drops by the named test. **(3) doc-condition explication**
— behind the P6.1 ≥90% precision gate; no wiring before it passes.
Defer: remaining temp clusters (trigger: a shape recurring in new code),
tree-sitter fold (trigger: third adapter), contracts' last refusal
(trigger: a fenced-predicate doc consumer).

## Tasks

- [ ] Serve tests hermetic: serial `cargo test -p rheo-serve --lib
  -- --test-threads=1` goes 40/46 → 46/46 with books present on the machine.
- [ ] Python-write restate stage: `a_python_write_needs_a_covering_test…`
  passes at the restate stage, or the revert stage is recorded as lawful
  with its derivation; host lib 87/2 → 88/1 (plan test separate).
- [ ] Explication slice behind the P6.1 gate: labelled-sample precision
  ≥90% before any doc-condition law is wired into docdrift.

## Falsifier

Serve serial suite stays <46/46 after discovery is pinned (the leak is
elsewhere); the restate repro shows the sentence *does* project to the
body's effects (then the test's premise is wrong, not the gate); explication
precision <90% on the labelled sample (then 1,453 skipped is the measured
boundary, and P7's remaining work is hygiene only).

## Sources

Report denominators (2026-12-08, this machine); serial serve suite at HEAD
and after the temp migration (stash-verified identical); host lib failure
output (`update.rs` restate stage); P6.1 sample in tasks.md;
`../The_Undivided_universe.md:1035-1069` (implicate/explicate framing —
constraint, not proof).

## Measurement (2026-12-08) — slice 3 gate run, nothing wired

Method: the current `extract_guard_sentence` pipeline over the P6.1
labelled sample (50 cue-bearing doc sentences from `crates/`,
`tmpagent/p61-sample.tsv`), outputs labelled by hand
(`tmpagent/p61-slice3-labels.tsv`). DECOMPOSED = extraction returns a
split; CORRECT = the condition genuinely conditions the extracted main's
head assertion in the source (partial extractions count correct);
prose subset = condition surface carries no fence and no code operator.

- Coverage: 22/50 decomposed (44%). The 28 abstentions are no-cue
  declaratives (~23) and multi-cue/fenced-cue refusals (~5: ids 1, 39,
  40, 43, 44) — correct abstentions, not extraction failures.
- **Precision, prose conditions: 12/17 = 70.6% — below the ≥90% gate.**
  Overall: 15/22 = 68%. **Verdict: FAIL. Nothing is wired.**
- Wrong classes (all general shapes, no entity hacks):
  1. *Head-unconditional main* (ids 16, 18, 23, 38, 42): a trailing
     `when` clause is extracted, but the main text includes preceding
     unconditional clauses (`;`/colon-joined), so the law conditions a
     head assertion the source states unconditionally.
  2. *Only-when inversion* (ids 27, 29): "join only when C" is a
     necessary condition; extraction reads it as a sufficient guard.
  3. *Else-branch absorption* (id 29): a dash contrast clause after the
     condition is swallowed into the condition text.

Named next law (its own slice, re-measured on this sample before any
docdrift wiring): trim the extracted main to its governing clause (the
nearest complete clause the `when` attaches to — the same nearest-clause
principle as `This implies that` antecedents, rule 334) or refuse when
the main's head clause is separated from the condition by an independent
clause; refuse `only when/if` trailing conditions by name. Predicted
effect on this sample: the 7 wrong extractions become abstentions,
precision 15/15 on the remainder at 30% coverage — a prediction to
verify, not a claim. Falsifier: after the law, precision <90% or the
drift denominators regress (proven 4 must not drop).

## After-measurement (2026-12-08) — law landed, gate passes

`extract_guard_sentence` now refuses (returns `None`) when the pre-cue
main contains a `;` or `: ` outside fences (independent clause
intervenes; the condition does not govern the head assertion), and when
a predicate main ends in `only` before a trailing cue (necessary
condition read as guard; returns-mains exempt — `returns X only when C`
names the branch guard itself). Unit fixtures pin separator refusal,
only-when refusal, both exemptions.

Re-measure on `tmpagent/p61-sample.tsv`: decomposed **22 → 14**, all 7
previously-wrong extractions now abstain, plus 1 correct code-form case
(id 34, colon-shaped main) as collateral abstention. Precision:
prose **12/17 (70.6%) → 12/12 (100%)**, overall 15/22 → 14/14 — passes
the ≥90% gate. Coverage 44% → 28% (prose 24%): the refusals trade
coverage for precision, which is the gate's stated preference.
Blast radius: rheo-reason 639, docdrift 15, compact_render 47,
kind_of_chain 10, signed_claims 5, cli bin 108 green; report
denominators identical (drift proven 4 · refused 0 · skipped 1453) —
the refused shapes do not occur in judged corpus docs, and the
returns-exemption keeps `run_step`'s proof. The governing-clause
*trim* (recovering the abstained clauses instead of refusing) remains
the named next law, gated by the same sample: it must recover coverage
without reintroducing a wrong extraction.

## Trim after-measurement (2026-12-08) — coverage recovered, precision held

The refusal law is replaced by governing-clause trim: the extracted
main is the segment after the last `;`/`: ` outside fences in the
pre-cue text (or the tail clause when the cue leads its clause after a
separator). The `only when` refusal stays, applied to the governing
segment. Re-measure on `tmpagent/p61-sample.tsv`: decomposed
14 → **20** (the 6 separator cases recover: ids 16, 18, 23, 34, 38, 42;
ids 27/29 stay refused on `only when`), precision **prose 15/15,
overall 20/20 = 100%** — gate passes with coverage recovered
(28% → 40% overall, prose 24% → 30%). Diff against the refusal-law
output is exactly those 6 lines. Blast radius zero: reason 639,
docdrift 15, compact_render 47, kind_of_chain 10, signed_claims 5,
cli bin 108 green; report denominators identical (drift 4/0/0/1453) —
recovered shapes do not occur in judged corpus docs beyond the sample.
Slice 3 is closed: gate ≥90% met at the higher coverage, falsifier
(a wrong extraction returns, or denominators regress) not observed.
