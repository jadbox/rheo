# Bench results

## Phase 1 pilot — 2026-12-13

Control corpus: 7 authored functions
(`crates/rheo-read/tests/gold/contract-corpus/lib.rs`). Candidate: local
`gemma-4-12B` QAT Q4 via `llama-server` (greedy, 1536-token cap). This is a
pilot, not a benchmark: the real 30–50 task set and the pinned revisions are
still missing.

### Engine

```text
$ scripts/bench-phase1.sh
bench: 7/7 tasks
  ok   echoed                 holds     0.006s
  ok   at-least-five          holds     0.006s
  ok   wrong-threshold        violated  0.006s
  ok   conjunction            holds     0.006s
  ok   conjunction-wrong      violated  0.006s
  ok   panics-when-negative   holds     0.006s
  ok   value-claim            violated  0.006s
p50=0.006s p95=0.009s
```

`wrong_threshold` was a miss in the first pilot run. The cause was a
one-sided admission: the worded-threshold agreement law proved equality and
let a different bound fall through to the section law, where it surfaced as
`no # Panics, # Safety, or # Errors section` and the CLI hid it. It is now a
two-citation finding:

```text
contract: violated `return-predicate` at line 18:
  `count(x)`: the doc says `>= 7`, the body says `>= 5`
  (doc crates/rheo-read/tests/gold/contract-corpus/lib.rs)
```

The constraint is exact: same subject, same operator, different number. A
different subject is still a refusal, and the corpus test pins both sides.

`conjunction_wrong` was a named refusal in the first pilot. The atom is a
polarity flip (`tail is empty` vs `!(tail.is_empty())`), not a paraphrase, so
it is now a two-citation finding (`condition`). A conjunction whose atom count
differs still refuses.

### Candidate

```text
$ python3 bench/candidate.py
candidate: 6/7 right, 1 abstentions; rheo: 6/7 right
  ok   echoed                 holds     3.3s
  ok   at-least-five          holds     2.2s
  ok   wrong-threshold        violated  2.4s
MISS   conjunction            none     24.7s
  ok   conjunction-wrong      violated  9.4s
  ok   panics-when-negative   holds     5.2s
  ok   value-claim            violated  4.5s
p50=4.5s
```

The candidate is also 6/7, but the two systems fail differently:

| task | candidate | engine |
|---|---|---|
| `wrong-threshold` | violated (right after the pilot exposed it) | violated, two spans |
| `conjunction` | no answer: a 25 s reasoning loop hits the token cap | holds |
| `conjunction-wrong` | violated | refusal |
| `value-claim` | violated | violated, two spans |

Every engine verdict carries a law and two cited spans; the candidate's carry
none, and one task ends without a verdict at all.

### What the pilot proves, and what it does not

- A worded doc/body contradiction can be found without an LLM, deterministically
  and in ~10 ms, with two citations.
- The candidate is a useful *proposer*: it agreed with the engine on the
  contradictions and was faster to reach `wrong-threshold` than the engine's
  first pass — but it cannot witness, and it can loop.
- It does **not** prove a general advantage: 7 authored functions, one model,
  one prompt. The 30–50 real tasks and the LLM-proposal → gate-admission path
  are the rest of Phase 1.

## Library default — first measurement — 2026-12-14

Four local books (digest `b07cb1052c05484b`: HTML5 pocket reference, two
Dzogchen books, The Undivided Universe); 20 terms that occur once in one book
and nowhere else; the question is `what is <term>` and the label is the book
that holds it. `bench/library.py`.

| run | correct | refused | wrong | p50 | p95 |
|---|---:|---:|---:|---:|---:|
| ranked CLI default | 18/20 | 0 | 2 | 0.76 s | 2.58 s |
| `--reader` (one book) | 18/20 | 2 | 0 | 1.4 s | 2.14 s |

The two ranked-default “wrong” rows are terms the other book also mentions
(`conceptualization`, `anuttaratantras`): label ambiguity, not a resolver
failure. The two scoped refusals are an OCR token and a term the reader cannot
define. **`--reader NAME` was documented but unimplemented**; it is now an
alias for the scope tag and the scoped run uses it.

Both decision triggers fired: p95 > 2 s and the ranked default is 10 pp below
scoped precision. The default already resolves one ranked winner, so it stays;
`--reader NAME` is the scoped opt-in, and `--all` is the explicit scope
quantifier (now in `ask --help`). There is no all-library default. Next: a
human-labelled 20-question gold; the mechanical term label is a first pass.

## General prose definitions — human-labelled 20 — 2026-12-17

`bench/definitions.tsv` labels 17 definitions (expected source group and answer
terms) and 3 honest unknown questions over the local library. `bench/definitions.py`
records source routing, refusal, and whether the answer carries a `definition:`
line; `bench/definitions-results.json` is the raw run.

| run | routed | definition lines | unknown | p50 | p95 |
|---|---:|---:|---:|---:|---:|
| warm before binary sidecar | 19/20 | 5/17 | 3/3 | 7.33 s | 9.54 s |
| warm with binary sidecar | 19/20 | 7/17 | 3/3 | 3.87 s | 6.10 s |

- Routed: 16/17 definition labels and 3/3 unknown labels. The one miss is
  `geometric algebra`, which selected the `geometric-algebra-protected` slide
  deck and returned entity mentions instead of the textbook definition.
- Definition lines: `liver`, `pneumonia`, `shell`, `shell variable`, Rust
  ownership/crate/slice. The other definition-labelled queries return cited
  passages or mentions (explicitly labelled `passages, not a definition` /
  `mentions, not a definition`), not a synthesized definition line.
- `prime number` and `operating system` now refuse honestly; the liver answer
  is `definition: liver = Hepar, jecur; the largest gland …`, and `pneumonia`
  strips its etymology/enumeration wrapper.

## Optimize — first certified receipt — 2026-12-14

The `rheo optimize` verb over the join fixture (`count_orphaned_holds`
equi-join, covering crate test):

| surface | result |
|---|---|
| preview | 1 rewrite, **1 certified**, 0 peephole |
| receipt | `count_orphaned_holds: join holds join asserts: 2 -> 1 distinctions; … red-before 3d71188d…; re-read ok` |
| `--write` | applied, covering test green, backup named |

The tier count had a real bug: the join edit's display name carries
` (equi-join)`, so a certificate-bearing rewrite was counted as peephole. The
tier now matches the certificate owner. A prose file takes the condenser:
`optimize <doc>` asks `condense`, and `--write` maps to the reader's
`--overwrite` only when the invariance witness is sound; an unsound cut writes
nothing and exits non-zero. The audit keeps `ask "audit <doc>"`. Tests
`join_optimize` 1, `optimize` 4.

## Real-commit replay — 2026-12-14

Ten merged `uuid` commits through `heal --diff`, pinned by SHA in
`bench/replay.json`; `scripts/bench-replay.sh`. Expected verdicts are the
measured baseline:

| commit | change | verdict |
|---|---|---|
| `285967d` | case-insensitive `urn:uuid:` prefix | **written** (assert) |
| `34ec102` | v7 counter below the version nibble | **written** (assert, `--features v7`) |
| `4639d67` | subsec ordering for earlier seconds | **written** (assert, `--features v7`) |
| `50d44ad` | derive `Ord`/`PartialOrd` for `NonNilUuid` | **written** (compile, new surface) |
| `6dfb4b1` | `SystemTime` conversions | **written** (compile, new surface) |
| `97eceffa` | `with_additional_precision_bits` | weak (test exercises only the new method) |
| `c2d313f` | v7 timestamp overflow | compile-red on an existing function |
| `02c404f` | fill in additional precision | compile-red on an existing function |
| `6888837` | context refactoring | compile-red on an existing function |
| `fda00eb` | overflow fix + benches/Cargo.toml | **unchecked** (write refuses a mixed diff; `--check` returns partial) |

**5 written, 5 refused with causes, 0 false admits.** p50 ≈ 6 s, p95 ≈ 11 s
per commit on this machine, excluding the first compile.

The corpus found three more gate bugs, all fixed:

1. **Coverage meant “no recognized function”, not “test-only”.** A derive or a
   trait-impl change with a test was written without a red-before. Coverage now
   requires the production text (`without_tests`) to be unchanged; a production
   change outside a function refuses as structural (test:
   `a_derive_change_with_a_test_refuses_as_structural`).
2. **`#[cfg(test)] use ...;` swallowed the file.** `block_ranges` ran from the
   attribute to the next brace, so production after a test-only `use` looked
   test-only. A test attribute on a statement now ends at its `;` (test:
   `a_test_statement_does_not_swallow_the_production`).
3. **New-function red policy.** Removing a new helper that changed callers
   still reference produced a false compile-red (`urn-prefix`). New functions
   are kept when an existing function changed; when *all* changed functions are
   new, they are removed so the test compiles only against the new surface
   (the allowed compile witness).

Boundaries named: a compile-red on an existing function refuses; a patch that
touches manifests/benches is `unchecked` — `--check` returns **partial** with a
digest per file, `--write` refuses the mixed diff. The code-only part can land
alone.

## Proof labels and the refusal boundary — 2026-12-14

**Echoes stop proving when the body moves.** Two sampled echo proofs, body
mutated, doc untouched:

| function | mutation | verdict |
|---|---|---|
| `page_has` | negated the quoted tail | `violated` (with both spans) |
| `command_on_path` | `any` -> `all` | `refused: doc … any … body … all …` |

An echo is a label, not a proof; it is not a false proof when the body
diverges, it withdraws. The other 35 are unaudited by this sample.

**The 5 prose-part refusals are correct.** Every one is an Option doc that
states one guard while the body has several:

```text
/// Returns the value when `!(GENERATION.iter().any(|cue| lower.contains(cue)))`, or `None` otherwise.
pub fn request(prompt: &str) -> Option<Request> {
    let body = CUES.iter().find_map(|cue| lower.strip_prefix(cue))?;
    if GENERATION.iter().any(...) { return None; }
```

The value is also absent when the cue does not match, so proving "returns the
value when X" from this doc would be unsound. The gap is the doc (and the
derived-doc writer, which should state every guard), not the checker.

## False-proof audit — first 41 — 2026-12-13

A proof is load-bearing only if a semantics-changing edit stops it. The audit
takes the condition/guard proofs and changes one doc bound, polarity, or
membership phrase, then runs `check`; `holds` after the change is a false
proof.

```text
audit: 76 proofs -> 76 checked -> 76 withdrawn | false proofs 0 | unmutable 0
```

The table now covers the full condition/guard set: numbers, polarity, comparison
direction, value mechanisms (sum/count/min/max/product), quoted constants,
fenced connectives, local-class nouns, and claim-only span swaps. Only the
claim sentence is mutated; the preamble is narrative. The corpus is regenerated
against the current tree by `scripts/bench-corpus.sh` (the earlier 3 empty docs
were stale line numbers).

**Two more false proofs found and fixed.**

- `is_code_path`: "adapter_for is present and its language is present"; changing
  the first to "absent" still held. `is_some_and_field_doc` now refuses a doc
  with a negative presence phrase.
- `cluster_arms`: the Option doc "`!(rest.is_empty())`, or `None` otherwise"
  swapped to "`None`, or `!(rest.is_empty())` otherwise" still held; the
  reader dropped the `None` span. A doc that leads with `None` is now the
  inverse and refuses. The same doc with `and` for `or` ("`!(...)`, and `None`
  otherwise") also held; `None` preceded by `and` now refuses.

The audit also *rejected two of its own mutations* as non-contradictions: an
`or` list of quoted words and a swapped `!=` are commutative, not a new claim.
That is the label being honest, not the checker.

One proof was withdrawn by the stricter presence model
(`parse_attribution_question`): its `None`/`!(is_empty)` doc cannot be carried
by one polarity fact. The total is 113 proofs, of which **76 are judged and 37
are echoes** — the report now names both, so an echo never inflates "proven".

**Limit.** 12 of 77 docs have no mutation in this table; the audit is a first
50-check pass, not exhaustive. The echo proofs (37) are excluded: they are
labels, not judgments.

## Scale pass — the fragment's real reach — 2026-12-13

The census lists 77 condition proofs on this tree. `bench/harvest.py` proposes
one literal body change per proof (a numeric comparison bound, or a membership
set swap) and runs `check` on the untouched file and the mutant:

```text
harvest: 77 proofs -> 77 hold -> 7 mutated -> 7 detected | gaps 0 | false-admit 0
$ python3 bench/mutate.py --rows bench/scale.json
mutations: 7 rows | mutants 7/7 detected | equivalents 0/0 preserved | gaps 0 | false 0
```

**Seven of 77 proven pairs admit a one-token mutation (9%); all seven are
detected.** The other 70 are echoes, member predicates without a literal, or
guards — no one-token contradiction exists to seed. This is the honest scale
of the fragment, and it is why the corpus is 12 rows (5 hand-written, 7
harvested), not 50: a larger number would be authored, not real.

The harvest found two soundness bugs in the checker, both fixed:

- **Float bound split.** `body_condition_facts` took the segment after the dot,
  so `self.avgdl > 1.0` read as `> 0` and *held* against a doc saying `> 0`.
  `bound_segment` now canonicalizes a decimal as one token.
- **Substring bound.** `condition_agrees` accepted `body_bound.contains(doc_bound)`,
  so `> 1.0` contained `0`. The bound is now an identity.

The `is_fitted` mutant is the witness: before the fix it held; now it cites
`self.avgdl`: the doc says `> 0`, the body says `> 1`.

## Write gate — real slice — 2026-12-13

The claim: a proposal is admitted only with a failing test. Witness on a real
crate (`dashmap`), seeded with a wrong-variant bug in `TryResult::is_present`;
the proposal is the correct body plus a covering test. The gate compiles the
worktree, runs the suite, reverts the production, and reruns the test.

```text
$ rheo heal …/gate-dashmap/src/try_result.rs --from fixed.rs --write
status: written (suite green; red-before: assert)
receipt: …/.rheo/heal/heal_1797206756920.json
```

The receipt carries the failing assertion on the reverted production:

```text
---- try_result::gate_tests::present_is_reported_present stdout ----
panicked at 'assertion failed: result.is_present()'
```

The weak twin — same fix, a test that passes on the bug (`!result.is_locked()`)
— is refused and writes nothing:

```text
status: refused
reason: the test passes on the reverted production (UnknownWeakOracle)
next: add or strengthen a test that fails against the old production
```

The doc check reports `documented` (the doc states a condition, not a proved
law); the suite is the witness, as designed. This is the mechanical half of
Phase 1: the gate admits a change only when a test discriminates it.

### The candidate proposes

The same slice with a local `gemma-4-12B` (greedy) as the proposer. The prompt
is the enum, the buggy body, and the failing test; the model returns one line:

```text
matches!(self, TryResult::Present(_))
```

The gate admits it: `status: written (suite green; red-before: assert)`,
receipt `heal_1797206997044.json`, `red: assert`. A wrong candidate
(`Locked`) is refused and writes nothing:

```text
status: refused (the suite failed on the content)
```

End to end: **a model proposed; the gate admitted only the proposal that made
the test pass and died on the reverted production.** The test is ours, not the
model's; the weak-test twin was refused earlier.

## External crates — 2026-12-13

The same commands on registry sources, not this repository. This is the
transfer test the pilot was missing.

| crate | bodies | round-trip `check` | contracts |
|---|---:|---|---|
| `semver 1.0.28` | 92 | **88/88 exact** | 0 proven, 2 refusals |
| `heck 0.5.0` | 23 | **23/23 exact** | 0 engaged |
| `itertools 0.13.0` | 601 | — | 0 proven, 5 refusals, 57 skipped |

**What transfers.** The Rust reader/writer is exact on real code:

| repo | functions | exact | not exact | refused |
|---|---:|---:|---:|---:|
| `uuid 1.0` | 251 | 249 | 0 | 2 |
| `once_cell` | 99 | 98 | 0 | 1 |
| `dashmap` | 298 | 298 | 0 | 0 |
| `semver 1.0.28` | 88 | 88 | 0 | 0 |
| `heck 0.5.0` | 23 | 23 | 0 | 0 |
| **total** | **759** | **756** | **0** | **3** |

**756 of 759 functions re-emit byte-identically (99.6%), 0 wrong re-emissions,
3 named refusals.** That is a mechanical claim, not a judgment, and it holds
outside this tree.

The three refusals are computed scrutinees (`try_parse(input)`,
`NonZeroU128::new(uuid.as_u128())`, a tuple of calls); the reader refuses to
call them the function's own state. The earlier six included `match *self` in
three method bodies; the state check now strips `*`/`&`/`mut` before the
parameter test, so `Variant.fmt`, `Entry.key`, and `EntryRef.key` re-emit.

**Section-style docs are exact but infrequent.** Three repos with rustdoc
sections (permissive; found by GitHub code search, verified by clone). The
denominator is what matters:

| repo | pub fns | section headings | documented fns scanned | proofs |
|---|---:|---:|---:|---:|
| `uuid-rs/uuid` | 169 | 21 (3 files) | 110 | 5 |
| `matklad/once_cell` | 59 | 9 (5 files) | 44 | 2 |
| `xacrimon/dashmap` | 158 | 8 (2 files) | 71 | 1 |

**8 proofs of 225 documented functions (3.6%); 8 of 386 public functions
(2.1%).** The 38 section headings do not map to 38 checkable functions: a
heading is often `# Errors` on a function whose doc the reader still cannot
state. Precision is high (0 findings, 2 named refusals); *coverage is low*.
On a general crate this is a specialist, not a default pass.

The `# Safety` law proves on real unsafe APIs (`get_unchecked` in once_cell x2,
`new_unchecked` in uuid); the condition law proves `from_slice` x4 and
dashmap's `unwrap`. A real receipt:

```text
$ rheo ask "check …/uuid/src/builder.rs:Uuid.from_slice"
  contract: holds
```

That line exposed a CLI bug: the qualified name `explain` prints was accepted
by the round-trip but the doc lookup dropped it, so no contract verdict
appeared. `check` now strips the owner qualifier for the doc/body pair. A name
the tool prints is a name it accepts.

The same correction applies to the earlier "0 on semver/heck/itertools": those
have almost no section headings, so 0 is expected, not a failure. The honest
statement is coverage-shaped: on the 225 documented functions above, 8 are
checkable.

**What does not.** The contract checker proves nothing on descriptive-doc crates. Their
docs are descriptive (`Converts a string to snake case.`), and the checker's
fragment requires a stated condition (`Returns true when…`) or a canonical
`# Panics`/`# Safety`/`# Errors` section, which is rare here (one file in
semver, one in itertools). Scoping: the doc/body checker is for conditional
docs — specs, authored corpora, APIs with explicit contracts — not general
crate documentation. The pilot's 7/7 is a control, not a transfer result.

## Real-code detection rows — 2026-12-13

Three real functions from `crates/rheo-read/src`, one literal body change each,
doc untouched. The label is the mutation, not the engine.

```text
$ scripts/bench-mutations.sh
mutations: 5 rows | mutants 3/3 detected | equivalents 2/2 preserved | gaps 0 | false 0
  ok   contains-word-threshold  mutant     original=holds after=violated 5.09s
  ok   exclusive-neq            mutant     original=holds after=violated 0.04s
  ok   determiner-set           mutant     original=holds after=violated 0.01s
  ok   contains-word-flip       equivalent original=holds after=holds    4.99s
  ok   exclusive-symmetry       equivalent original=holds after=holds    0.05s
```

- `contains_word_ci`: doc `count > 0`, body seeded to `count > 1` → a finding.
  This exposed a second one-sided admission: a doc with a prose preamble is a
  *partial* predicate, so the worded condition lives in the prose and the
  strict comparator refused instead of naming the difference. The partial path
  now compares the worded threshold pair (unit test:
  `a_partial_doc_threshold_with_a_changed_bound_is_a_finding`).
- `exclusive::contains`: a changed atom in a worded conjunction. The polarity
  pair (`==` vs `!=`, `is empty` vs `is not empty`) is now a finding; a
  paraphrase or a different atom count still refuses.
- `is_determiner`: the body tests a different set (`DETERMINERS` →
  `INTERROGATIVES`). The noun-to-set binding is now two-sided: the doc and the
  function's name derive the plural noun, and a different set is a finding.

**Zero false admits, zero false alarms, zero gaps** on these rows.

The equivalent rows found two real-world losses and closed them: a comparison
with the literal on the left (`0 < count`) and a swapped inequality
(`right != left`) both refused before. `threshold` now normalizes the relation
to the subject on the left, and `normalize_atom` sorts the operands of `==` and
`!=`. A refactor that swaps operands keeps its contract.

## Real-code pass — 2026-12-13

The same checker on this repository's own workspace, not the authored control.
The census reports the denominator for each tree:

```text
$ RHEO_CONTRACT_DIR=crates/rheo-read cargo test -p rheo-read --test contract_corpus -- --ignored --nocapture
CONTRACT dir=…/crates/rheo-read engaged=23 proofs=22 findings=0 refusals=1 disengaged=163
$ RHEO_CONTRACT_DIR=. …  engaged=123 proofs=113 (judged=76 echo=37) findings=0 refusals=10 disengaged=1313
```

A chosen proof, with both spans:

```text
$ rheo ask "check crates/rheo-read/src/ops.rs:contains_word_ci"
  contract: holds
`contains_word_ci` in crates/rheo-read/src/ops.rs: exact
```

Its doc is at line 32 and its body at line 34. Real code, a real receipt, no
model in the path.

**Boundary.** 163 of 186 documented functions in `rheo-read` state no
checkable condition (plain description, non-boolean return, or a prose
condition); 1 refuses. Workspace-wide the census engages 123 proofs (76
judged + 37 echo) of 1436 documented functions — a judged coverage of 5.3%.
The CLI report, with the guide, shows 77 judged / 37 echo / 7 refused; the
guide is the only difference. The checker engages a small, exact fragment of real code.

**Fixed.** The census resolved a relative `RHEO_CONTRACT_DIR` against the
crate's directory, so `crates/rheo-reason/src` silently measured nothing; it
now resolves against the workspace root. The guided CLI report (77 judged / 37 echo /
7 refused) differs from the unguided census (76 / 37 / 7) by the guide text,
not by a denominator: both now agree on the tree, and both name the echoes.

### Red found by the pilot, fixed

- **The write gate compiled the real tree.** `run_suite` ran the worktree's
  suite with the real root's absolute `--manifest-path`, so the reverted
  production was never compiled and every new-surface write was refused as
  `UnknownWeakOracle`. The command now rewrites the root prefix into the
  worktree. Witness: the two MCP write tests, red before, green after.
- **`--root` was ignored by the front-door path guard.**
  `rheo update --root DIR src/lib.rs` refused a file that exists; the guard
  now resolves bare targets against `--root`.
- **A stale gold row.** `code_file_query_refusal` contradicted the later law
  that a free-form code question returns an attested survey (`matched: none`,
  exit 0). Renamed `code_file_query_no_match`, checking `matched.empty`; the
  focus JSON now names `target_kind` and `intent` like every other envelope.

### Phase 2 first targets

1. A changed-atom conjunction: decide `conjunction_wrong` with a two-citation
   law, or keep the refusal and say why in the corpus.
2. Replace the pilot with 30–50 real Rust doc/body tasks, pinned by revision
   and seed; add the candidate-proposal → `check` admission path.
