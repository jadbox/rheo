# Compaction experiment — 2026-11-26

One law, three artifacts. This note records the first end-to-end pass of the
unified `rheo ask` compaction router against real code and real prose, the
defects it exposed, and the polish applied.

Binary: `target/debug/rheo-llm` at `9da89ef` plus the polish in this work.
WordNet: `training/lexicons/wordnet-3.1/dict`.

## Scenarios and observed results

### 1. Prose compaction (book, page slice)

```bash
rheo ask corpora/text/dzogchen-introduction.txt --pages 14-15 "summarize"
```

```text
compact: corpora/text/dzogchen-introduction.txt (pages 14-15)
  sentences: 54 total (essential=18, duplicate=0, scaffolding=0, unparsed=36)
  weed: 0 findings
  invariance: claims 20->20, events 0->0, numbers 0->0 (sound)
```

The compacted text is reflowed into paragraphs; PDF hyphen wraps heal; page
markers become clean headings. `unparsed=36` is reported, not called dead.

### 2. Prose numeric weed (dimensional type error)

```bash
printf '=== page 1 ===\nPhase one takes 5 weeks + 3 dollars.\nA task is a unit of work.\n' > weed.txt
rheo ask weed.txt "compact this prose and weed illogical parts"
```

```text
  weed: 1 finding(s)
    - [dimension_error] (preamble): `Phase one takes 5 weeks + 3 dollars` (weeks [Time] vs USD [Currency("USD")])
  invariance: claims 1->1, events 0->0, numbers 1->1 (sound)
```

Exit is now `2` (contradiction) instead of `0`: a severe weed outranks a sound
compaction, matching `rheo-llm numbers`.

### 3. Code workspace

```bash
rheo ask --root crates/plugin-calc "compact dead code and simplify"
```

```text
Code compaction (workspace): crates/plugin-calc
  dead_code: 0 | compile_errors: 0 | pub_items: 2 (lsp=true) | functions: 9 (0 skeletons, 9 residual)
Public item reachability:
  - src/calculation.rs:10 `pub struct Calc` -> reachable (refs=8, 8 non-test reference(s))
  - src/calculation.rs:22 `pub function parse` -> reachable (refs=15, 3 non-test reference(s))
Handler-shaped dispatch functions:
  - src/calculation.rs:parse — 4 branches, 3 handler-shaped
  - src/calculation.rs:parse_unit_sum — 4 branches, 1 handler-shaped
  - src/calculation.rs:normalize — 2 branches, 1 handler-shaped
```

No library fallback, no prose extraction.

### 4. Code file

```bash
rheo ask crates/rheo-simplify/src/save.rs "what complexity can be reduced?"
```

```text
Code compaction (file): crates/rheo-simplify/src/save.rs
  dead_code: 0 | compile_errors: 0 | pub_items: 0 (lsp=false) | functions: 4 (0 skeletons, 4 residual)
Handler-shaped dispatch functions:
  - save.rs:offer_or_save_condensed — 6 branches, 4 handler-shaped
```

### 5. `.rhl` compaction and minimal core

```bash
rheo ask tests/gold/html5-paraphrase.rhl "compact redundant rules"
rheo simplify tests/gold/html5-paraphrase.rhl -p "link_element(a)" --json
```

```text
4 duplicate, 1 redundant, 3 unwitnessed, 0 load-bearing
{"query":"link_element(a)","supports_before":10,"supports_after":3,
 "kept_rules":1,"total_rules":8,"check":true,"irreducible":true}
```

### 6. Save flow

```bash
rheo ask weed-save.txt "compact this prose" --save-condensed
```

```text
saved: /tmp/opencode/compaction/weed-save.condensed.txt
```

The file is written only when the 0-diff ledger invariance gate passes.

### 7. False-positive guard

```text
rheo ask html5-book "describe the summary element"   -> query, not compaction
rheo ask html5-book "explain compact disc"           -> query, not compaction
```

### 8. Code apply: preview, then save a copy

```bash
rheo ask --root /tmp/scratch "compact dead code"
rheo ask --root /tmp/scratch "compact dead code and save"
```

```text
Compiler-attested dead code:
  - src/lib.rs:1 [unused_imports] unused import: `std::collections::HashMap` [machine-applicable fix]

--- proposed changes ---
--- /tmp/scratch/src/lib.rs:1 [unused_imports]
- use std::collections::HashMap;
+ (removed)

save options: copy /tmp/scratch/src/lib.condensed.rs (re-run with "and save")
saved copy: /tmp/scratch/src/lib.condensed.rs
```

The original stays byte-identical; the copy is `<stem>.condensed.rs`. A TTY is
asked `[c]opy / [n]o`; a pipe gets the options.

In-place apply is now reversible:

```bash
rheo ask --root /tmp/scratch "compact dead code and overwrite"
# applied: /tmp/scratch/src/lib.rs
rheo undo --root /tmp/scratch
# restored
```

The CLI captures an `undo::Backup` before writing, applies
`plugin_lsp::apply_edits_in_place`, and finishes the manifest. `cargo test`
stays green and the original is restored byte-for-byte.

### 9. One prose audit

```bash
rheo ask weed.txt "is this document logical?"
```

```text
no: 1 inconsistency(ies) in 1 attested claims
  - [dimension_error] (preamble): cannot add weeks (Time) and USD (Currency("USD"))
    "Phase one takes 5 weeks + 3 dollars"
```

`rheo-llm numbers` and `ask "compact..."` now agree: `plugin_lp::prose::sections`
strips page markers before reading, so the same sentence is audited by every
path.

### 10. Markdown fidelity by redaction

```bash
rheo ask docs/smartplan.md "condense this to its essential claims"
```

```text
  invariance: claims 15->15, events 1->1, numbers 0->0 (sound)
--- compacted ---
# SmartPlan: Evolving `rheo ask` into a Logical Compaction Engine for Code and Prose
> **One complex, one order, one ledger — now projected onto compaction.**
| Probe | Command | Observed Result | Root Cause |
|---|---|---|---|
```

A Markdown page is emitted as its original bytes minus the proven
`scaffolding`/`duplicate` spans; headings, blockquotes, tables, and fences
survive. A prose page keeps the reflow emitter. The earlier atomic-block
attempt was refused by the gate (`claims 15->13`) and is recorded in the
design history.

### 11. Claim recall: the relation layer is not the lever

First, seven gold rows were corrected from page 48 to page 47 (they sit before
the page marker). The corrected baseline is:

```text
claim  P=25/29 (86%), R=37/66 (56%), F1=68%
```

8/66 gold claims (12%) are outside `{definition, depends_on, has, requires,
rule}`.

**Conditional rule (kept).** `patterns::conditional_rule` emits one `rule` for
`If <condition>, <consequence>` and `<main> if <condition>`:

```text
claim  P=26/31 (84%), R=38/66 (58%), F1=68%
```

**Relation-layer experiments (refused):**

| Experiment | Precision | Recall | Verdict |
|---|---|---|---|
| passive-only promotion | 86% → 78% | 56% → 56% | refused |
| active ≤ 4 words | 43% | 91% | refused |
| active, one parse per sentence | 64% | 61% | refused |

The claim gate stays conservative. **Existential rule (kept):**
`There is/are [no] <NP>`, including a short discourse prefix, adds the decisive
claims:

```text
claim  P=33/34 (97%), R=43/66 (65%), F1=78%
```

The C gate is met on `go-ch2.tsv`. Scorer semantics were corrected too: one
sentence can state several claims, so a candidate supports every gold claim
whose quote it contains; it is not consumed one-to-one.

**Second book.** 34 claims from *The Rust Programming Language*, "Variables and
Mutability" (pp. 46–50). After folding PDF ligatures:

```text
claim  P=17/27 (63%), R=23/34 (68%), F1=65%
grammar gap 3/34 (9%)
```

The raw precision is a lower bound. Adjudication of the 10 extras: **8 are
legitimate claims the gold policy omitted** (e.g. "If one part of our code
operates on the assumption ...", "This property makes constants useful ..."),
**2 are instruction** ("See the Rust Reference ...", "As you saw ... you can
declare ..."). Adjudicated precision is **25/27 (93%)**.

Recall was the real gap: main-clause active, gerund, and adjective-copula rules
were not admitted. The **adjective rule** (`<NP> is/are [adv] <adjective>
<preposition> ...`) closes part of it:

```text
Go:   P=34/35 (97%), R=45/66 (68%), F1=80%   (was 65% recall)
Rust: P=20/32 (62%), R=26/34 (76%), F1=69%   (was 68% recall)
```

Go precision rose; Rust raw precision is a lower bound because the gold policy
omits legitimate explanatory claims. The Go reference and tutorial prose now
agree on the shape: a precise cue, not a looser gate. The gold still needs an
`instruction` class so the measurement separates a missed claim from an
out-of-scope instruction.

The next lever remains a precise **main-clause** shape (short active subjects),
never a looser gate.

### 12. Cross-domain join: the code side

`plugin_lsp::constants::extract_constants` reads `const`/`static` items
lexically:

```rust
const RETRY_BUDGET: u32 = 3;      -> retry_budget = 3  (line 1)
static TIMEOUT_SECS: u64 = 30;    -> timeout_secs = 30 (line 2)
const A: u32 = 1 + 2;             -> opaque            (no guess)
```

Comments, string bodies, and `const fn` are skipped; hex/octal/binary and type
suffixes are canonicalized. This is the code half of the join.

The prose half is `rheo_read::quantities::quantity_claims`, and the map is a
declared TSV. The first full join:

```bash
rheo-llm join doc.txt --constants consts.rs --map map.tsv
```

```text
join: doc.txt ↔ consts.rs
  agree: retry budget = 3  [p1 "The retry budget is three."] ↔ consts.rs:1 RETRY_BUDGET = 3
  contradict: request timeout = 30 vs 60  [p1 "The request timeout is 30 seconds."] ↔ consts.rs:2 TIMEOUT_SECS
  unmapped: `port` = 8080 [p1 "The port is 8080."]
coverage: 2/2 mapped terms used; 3 constants
```

Exit 2 on the contradiction. An unmapped term, an opaque constant, or a
conflicting map refuses. This is the first "learn from a book, check a program"
capability: both citations are exact, and neither side guesses.

The same law answers a natural question:

```bash
rheo ask doc.txt "does the document match the code?" \
    --constants consts.rs --map map.tsv
```

The `--constants`/`--map` flags are the gate; a non-join question carrying them
refuses instead of silently answering something else.

### 13. Translator: the paraphrase boundary

`heldout_translator` (287 records, 113 held out) reports:

```text
precision=1.0000 recall=1.0000 f1=1.0000
paraphrase invariance: 55 atoms, 15 groups with paraphrases
refusals: 57/113 correct, 0 spurious, 0 false accepts
span=70/70 (1.0000)
```

A second test asserts the boundary: four **unseen** surfaces
(`A div holds flow content`, `Flow content is allowed inside a div`, ...) all
refuse. The translator applies a declared paraphrase exactly and refuses an
undeclared one. The remaining research is **discovering** the definition from
the text, not accepting a similar surface.

## Defects found and polished

| Defect | Fix |
|---|---|
| `describe the summary element` and `explain compact disc` routed to compaction | Intent now requires a command verb after polite prefixes or a strong phrase (`dead code`, `essential claims`, `to its essence`, `summary of this`, `condensed overview`). Bare `compact` / `summary` no longer match. |
| `what is redundant or illogical here?` produced a compacted dump instead of an audit | Audit cues (`illogical`, `inconsistent`, `contradiction`, `weed`) with an interrogative route to `AuditLogic`. Prose `AuditLogic` still defers to the reader's tested consistency handler; `Compact` on prose reports the weed and exits `2` on a severe finding. |
| Autocorrect rewrote the first word (`describe -> describes`, `explain -> explains`) | The first word of a question is never autocorrected. |
| Markdown headings, blockquotes, and table rows were joined into one paragraph | `format_compacted_display` preserves structural lines and code fences; only prose lines reflow. |
| `.rhl` audit printed the condensed program | `AuditLogic` on `.rhl` prints the partition report only; `Compact` prints and offers to save the core. |
| `rheo ask --help` did not mention compaction | Added the compaction examples and the refusal rule. |

## Remaining gaps

1. **One prose audit.** `is this document logical?` uses `consistency::check`;
   `compact` uses `consistency::check + plugin_lp::prose`. A single audit that
   returns symbolic contradictions *and* dimensional errors is the next
   holistic step.
2. **Code apply.** Code compaction is read-only. `--apply` for
   compiler-attested, machine-applicable removals, gated by `cargo test` and
   reversible with `rheo undo`, is not built.
3. **Markdown fidelity.** Table rows split by the sentence reader are re-emitted
   as fragments. Carrying original structural lines verbatim is a stronger
   projection than reflowing sentence by sentence.
4. **Claim recall.** Prose compaction is honest but thin: 53% recall / 79%
   precision on `experiments/extractor-gold/go-ch2.tsv`. Rule and modal claim
   shapes are the measured gap.
5. **Cross-domain join.** A code constant and a prose quantity are still
   different atoms. One declared namespace plus one extractor would let
   "does the paper match the code?" cite both.

## Gate

`RHEO_REQUIRE_INPUTS=1 cargo test --workspace`: 877 tests / 157 binaries, 0
failed. `cargo clippy --workspace --all-targets`: clean.

### 14. Document-declared definition discovery

The translator's gate can be built from a real definition sentence, not only a
field table:

```rust
let definition = discover_definition(
    "A Numeric Character Reference refers to a character by its Unicode code point ...",
    "refers_to",
    "html5:p163",
)?;
let gate = DefinitionalGate::from_discovered([definition])?;
```

A held-out subject (`ncr`, `numeric_char_ref`) with the same value maps to
`refers_to`; an unlisted value refuses.

```text
definition discovery: 3/3 positive, 3/3 refusals,
precision=1.0000 recall=1.0000 refusal_rate=1.0000 evidence=html5:p163
```

The predicate is declared by the caller and the value is the exact right-hand
side. This is the first document-declared definition; scaling to automatic
predicate discovery across a document remains research.

### 15. Multi-predicate definition discovery

A declared cue table selects the predicate; one gate holds several definitions:

```text
cue             predicate
names           names
store           stores
is followed by  followed_by
```

Eight real Go sentences (pp. 46–47) produce eight predicates and one gate. A
held-out family of eight subjects maps to the eight predicates; eight unlisted
values refuse.

```text
multi-predicate discovery: definitions=8 predicates=8 positives=8/8
refusals=8/8 precision=1.0000 recall=1.0000 refusal_rate=1.0000
```

`DefinitionalGate::from_labeled_text` also derives category/context constants
from a labeled document plus the lexicon. On the full HTML5 book it heals PDF
line wraps and skips quoted/prose fields, reproducing **exactly the committed
16 pairs**; measured with the derived gate:

```text
derived gate: constants=16 uncovered=12/12 undefined_refused=5/5
```

The committed TSV is now a gold fixture, not the runtime authority. The relation
labels (the cue table) are still declared by the lexicon; deriving them from the
document is the open step.

### 16. Active-rule v2: shared filters, accepted

The claim layer now shares `is_page_furniture` and `is_meta_discourse` with
compaction. An active relation becomes a claim only when it is the sentence's
single active parse, the subject is ≤4 words and non-discourse, the sentence
has no admitted shape, and it is not furniture/meta. Contracted copulas and
`just`/`merely`/`simply` extend the adjective rule.

```text
Go:   P=37/46 (80%), R=48/66 (73%)   (was P=97/R=68)
Rust: P=21/34 (62%), R=27/34 (79%)   (was P=62/R=76)
```

Go precision stays above 79% and Rust recall rises without a raw-precision
drop. The relation layer alone (no filters) still collapses precision; the
filters are the law, not the raw parse.

### 17. Second real book: Rust definitions, unseen subjects

Five definitions from *The Rust Programming Language*, ch. 3, build one gate
across five predicates (`is_state`, `is_a`, `shadowed_by`, `differs_from`,
`overshadows`). A held-out sentence with a new subject and the definition's
value maps to each predicate; a new value refuses.

```text
second-book discovery: definitions=5 predicates=5 positives=5/5
refusals=5/5 precision=1.0000 recall=1.0000 refusal_rate=1.0000
```

The definition licenses the **value**. It does not license a synonym of the
value; that is a lexicon mapping, not a gate row. The cue table is still
declared.

### 18. Structural predicate join: AGENTS.md ↔ Cargo.toml

The cross-domain join now covers a non-numeric predicate. `rheo-llm
policy-check --structural` joins two declared obligations:

- `core_cpu_only` (AGENTS.md:38): no `wgpu`, `bevy`, or `rheo-dzog`
  dependency in any workspace manifest.
- `default_members` (AGENTS.md:134): every workspace member is a default
  member.

On this repository:

```text
structural policy: AGENTS.md ↔ .
  ok: core_cpu_only — no forbidden dependency in 17 manifests (Cargo.toml) [AGENTS.md:38]
  ok: default_members — all 16 members are default members (Cargo.toml) [AGENTS.md:134]
2/2 predicates mapped; 0 refused; 17 manifests
```

The falsifier test creates a workspace with `bevy` in a member and a member
missing from `default-members`; both violations are reported with the code
`Cargo.toml:line`, and a missing policy sentence is refused. The proof contract
is the same as the numeric join: a prose citation and a code citation.

### 19. Public-function coverage: the first function-level code fact

`plugin-lsp::tested` extracts public `fn` items and `#[test]` functions and
builds a call graph. A public function is tested only when a test reaches it;
a bare cross-file name with several definitions is ambiguous and refused.

Hand-checked gold on `crates/rheo-simplify/src/intent.rs`:

```text
public-tested gold: public=11 tested=8/8 untested=3/3 precision=1.0000 recall=1.0000
checked 17 functions: 11 public, 8 tested, 3 untested, 0 ambiguous calls
```

Falsifier workspace: `tested` and `via_helper` are tested; `untested` is
reported at `src/lib.rs:5`. The policy run on this repository:

```text
structural policy: tests/gold/public-tested-policy.md ↔ .
  ok: core_cpu_only ...
  ok: default_members ...
  violation: public_tested — public function `is_protected_intent_word` ... (crates/rheo-simplify/src/intent.rs:184)
  ...
3/3 predicates mapped; 0 refused; 17 manifests
```

284 public functions are untested: the repository does not satisfy the policy.
The result is a real violation, not a silent pass. The scanner also had to be
fixed for a multi-byte UTF-8 fallback: it now advances by a character, not a
byte.

### 20. Definition-licensed value synonym: a lexicon surface, not a gate row

The real sentence at `dzogchen-introduction.txt:276`:

> “Tantra means continuum.”

`discover_value_synonym("Tantra means continuum.", "is_a", "dzogchen:line276")`
returns surface `continuum`, value `tantra`. `Lexicon::add_constant_synonym`
adds `constant is_a "continuum" tantra`. The held-out family:

```text
value-synonym: definition="Tantra means continuum." surface=continuum value=tantra
positives=3/3 refusals=3/3 precision=1.0000 recall=1.0000 refusal_rate=1.0000
```

Before the definition, `path is a continuum` refuses; after it, the same
sentence maps to `is_a(path, tantra)`. Three unlisted values (`river`, `moment`,
`vehicle`) still refuse. The synonym is a lexicon surface; the gate is not
widened. The predicate (`is_a`) is caller-declared; deriving it from the
document remains research.

### 21. Automatic synonym predicate and a larger family

`discover_value_synonym_auto` infers the predicate from the lexicon: the
canonical value must be a constant under exactly one predicate. On “Tantra
means continuum.”, `is_a` is derived from `constant is_a "tantra" tantra`; no
value, several predicates, or no cue refuses.

```text
value-synonym-auto: predicate=is_a positives=6/6 refusals=6/6
precision=1.0000 recall=1.0000 refusal_rate=1.0000
```

The family scales from three to six subjects; six unlisted values refuse. The
local corpora contain only one clean `X means Y` definition, so a
multi-predicate synonym family is blocked by the corpus, not the mechanism.

The public-tested policy now reports **281** untested public functions (down
from 284): tests for `wants_apply`, `wants_overwrite`, and
`is_protected_intent_word` make the `intent.rs` gold **11/11 tested, 0/0
untested**. The blanket policy still fails; the remaining functions are mostly
getters and methods, and a scoped policy is the next design decision.

### 22. A declared API surface makes the coverage policy satisfiable

The unscoped obligation “every public function must have a test” reports
**233** untested functions on this repository; it is a real violation, not a
silent pass. Backticked crate names in the obligation now declare the surface:

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: core_cpu_only — no forbidden dependency in 17 manifests
  ok: default_members — all 16 members are default members
  ok: public_tested — all public functions in crates/plugin-lp, crates/rheo-build,
      crates/rheo-math, crates/rheo-serve are reachable from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

The ten functions in that surface now have tests: `answer`,
`looks_like_optimization`, `remaining_text`, `render` (plugin-lp);
`recognizes`, `source_path` (rheo-build); `exact`, `canonical_base`
(rheo-math); `command`, `cli_command` (rheo-serve).

Two honest corrections:

1. The unscoped count fell 272 → 233 because the scanner did not count a
   newline inside a backslash-continued string. Every `#[test]` after such a
   string was invisible; the line number drifted by 16 in `rheo-serve/lib.rs`.
   The fix is guarded by `a_continued_string_does_not_shift_line_numbers`.
2. An unresolvable scope names a member that does not exist and must refuse
   (`scope `nowhere` is not a workspace member`), never widen to everything.

### 23. Two real definitions, two predicates, one family

The second real definition is from Bohm, *The Undivided Universe*, p. 354
(`implicate.txt:674`):

> the basic root of the word implicit means ‘enfolded’.

The frame and the quote are part of the surface text, not the fact. The
extractor strips the article frame (`the basic root of the word `), strips the
quotes, and cuts the surface at the first sentence break. The predicate is
still derived from the lexicon (`constant names "implicit" implicit`), never
guessed.

```text
$ RHEO_REQUIRE_INPUTS=1 cargo test --test definition_synonym -- --nocapture
value-synonym: definition="Tantra means continuum." surface=continuum value=tantra
  positives=3/3 refusals=3/3 precision=1.0000 recall=1.0000 refusal_rate=1.0000
value-synonym-auto: predicate=is_a positives=6/6 refusals=6/6 precision=1.0000 recall=1.0000
multi-synonym: definition1="Tantra means continuum." predicate=is_a surface=continuum |
  definition2="basic root of the word implicit means ‘enfolded’. So in some sense, the"
  predicate=names surface=enfolded
  positives=6/6 refusals=6/6 predicates=2 precision=1.0000 recall=1.0000 refusal_rate=1.0000
```

The family: three subjects under `is_a` (`path`, `teaching`, `practice`),
three under `names` (`order`, `holomovement`, `hologram`); three unlisted
values under each predicate refuse. A cupless frame refuses, and a value
declared under two predicates refuses (`SynonymRefusal::Ambiguous`). The
corpus, not the mechanism, is the limit: each book contributes one clean
definition.

### 24. Widening the declared surface: rheo-library

The declared surface gains one crate at a time. `rheo-library` had five
untested public functions; one isolated test closes all five:

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-lp, crates/rheo-build,
      crates/rheo-library, crates/rheo-math, crates/rheo-serve are reachable
      from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

| function | behaviour asserted |
|---|---|
| `is_text_path` | `.md`/`.markdown`/`.rhl` admitted; `.pdf` and no extension refused |
| `forget_entry` | a folder name removes its subtree; an unrelated record survives |
| `note_source` | provenance persists; an unknown key is a no-op |
| `forget_text` | the mirror directory is deleted; `bad/name` is a no-op |
| `reindex` | `full_reindex` is true and a record whose file is gone is dropped |

Unscoped violation count: **233 → 228** (five functions covered; the remaining
228 are outside the declared surface).

One resolver lesson: `is_text_path` also exists in `crates/rheo-read/src/bin/`.
The test first called it from `ops.rs`; the cross-file name had two
definitions, so the edge was ambiguous and refused. Moving the assertions into
`entry.rs`, the defining file, makes the edge same-file and exact. The
conservative refusal is correct: a coincidence is not coverage.

### 25. Widening the declared surface: rheo-repair

`rheo-repair` had five untested public functions; five tests close them without
a real compiler run:

| function | behaviour asserted |
|---|---|
| `span` | the cited span is `file:line+1` |
| `suggestions` | one canned `compiler-message` line yields one action with the same file, range and replacement; a non-JSON line is ignored |
| `pack` | semantics mismatch is refused; an empty ledger cannot prove |
| `search` | a reproduction that is already green returns “reproduction is already green” |
| `LspProvider::new` | a missing server binary returns `Err`, with no silent fallback |

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-lp, crates/rheo-build,
      crates/rheo-library, crates/rheo-math, crates/rheo-repair,
      crates/rheo-serve are reachable from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

`suggestions` is tested by feeding a canned compiler JSON through
`SandboxPolicy::None` (`bash -c printf ...`); the parser, not rustc, is under
test. Unscoped violation count: **228 → 223**.

### 26. Widening the declared surface: plugin-bash

`plugin-bash` had nine untested public functions; seven tests close them:

| function | behaviour asserted |
|---|---|
| `clause` | the public planner compiles one clause to `printf ... > notes.txt` |
| `execute` | an empty step list is a green empty run |
| `run_step` | a file check passes; a nonzero exit clears `verified` |
| `into_execution` | the observed state is returned unchanged |
| `compact_quote` | whitespace collapses; 78 characters plus `…` for a long quote |
| `recognizes` | list/run clauses detected, a song is not; `command_on_path` finds `sh` |
| `starts_action` | first word decides; `banana` is not an action |
| `require_sandbox` | `None` always ok; `Bwrap` follows binary presence |

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-bash, crates/plugin-lp,
      crates/rheo-build, crates/rheo-library, crates/rheo-math, crates/rheo-repair,
      crates/rheo-serve are reachable from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

Unscoped violation count: **223 → 214**.

### Third definition: blocked by the corpus, not the mechanism

The instruction asked for a third real `X means Y` definition. A search of every
local text for a clean form finds exactly two:

```text
$ grep -inE " means [a-z][a-z-]*[.,]" corpora/text/*.txt \
    /mnt/storage/opencode/rheo-llm/{undivided,go,rust}/*.txt
corpora/text/dzogchen-introduction.txt:276:“Tantra means continuum.

$ grep -inE "(word [a-z-]+ means|means ‘|means \"|means ')" ... 
/mnt/storage/opencode/rheo-llm/undivided/implicate.txt:674:basic root of the word implicit means ‘enfolded’. ...
```

The other `means` hits are explanatory clauses (`means that ...`, `which
means ...`), not term definitions. A third definition requires another book or
a user-supplied sentence; inventing one would fake the evidence.

### 27. Widening the declared surface: plugin-api

`plugin-api` had fifteen untested public functions; seven tests close them:

| function | behaviour asserted |
|---|---|
| `split_clauses` | splits at `and` only when the next fragment starts a clause; `and` inside quotes is kept |
| `edit_plan` | wraps one edit step into a one-step plan |
| `PlanFailure::message` | both variants return their message |
| `Json::{object,string,number,float,array,bool}` | each constructor builds the neutral tree; non-finite float is `Null` |
| `SandboxPolicy::label` | `bwrap` / `none` |
| `compact_quote` | whitespace collapses; overlong quotes end in `…` |
| `Source::{name,text}` | the source keeps its label and exact text |
| `StepOutcome::ok` | verified, zero exit, empty checks/edits |
| `Diagnostic::summary` | `error[E0425]: ... (src/main.rs:4:7)`, bare `(compiler)` |

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-api, crates/plugin-bash,
      crates/plugin-lp, crates/rheo-build, crates/rheo-library, crates/rheo-math,
      crates/rheo-repair, crates/rheo-serve are reachable from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

Unscoped violation count: **214 → 199**.

### A real extractor bug, found by the measurement

`StepOutcome::ok` stayed untested after its test passed. The call graph skipped
the tokens `ok`, `err`, `some`, and `vec` as if they were `Ok`/`Err`/`Some`
constructors — but the token text is case-sensitive, so the blacklist never
matched the capitalized forms; it only hid real functions named `ok`, `err`,
`some`, or `vec`. The blacklist is removed. Macros are still skipped by the
`!` rule. Regression: `a_function_named_ok_is_not_skipped_as_a_constructor`.

### 28. Widening the declared surface: rheo-cli

`rheo-cli` had two untested public functions in the repair bridge:

| function | behaviour asserted |
|---|---|
| `cargo_check` | a temp crate with `let x: u32 = "x"` returns `ok = false` with at least one diagnostic |
| `repair` | a `MachineApplicable` suggestion becomes one `EditStep` titled `fix 1 compiler error`, basis `rustc`, replacement text preserved |

`cargo_check` runs the real `cargo check --message-format=json` through
`SandboxPolicy::None`; the test takes about four seconds. `repair` is fed a
synthetic `CheckResult`, so the edit builder is tested without depending on the
rustc version's suggestion shape.

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-api, crates/plugin-bash,
      crates/plugin-lp, crates/rheo-build, crates/rheo-cli, crates/rheo-library,
      crates/rheo-math, crates/rheo-repair, and crates/rheo-serve are reachable
      from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

Unscoped violation count: **199 → 197**.

Next: `plugin-lsp` (17). Fourteen are pure (JSON accessors, compact
labels/JSON, `TestedReport` projections, `kind_name`, `ApiSummary::summary`);
three (`Session::diagnostics`, `Session::resolve`, `open_with_buffer`) need a
live rust-analyzer session and belong in the gated live suite.

### 29. Widening the declared surface: plugin-lsp

`plugin-lsp` had seventeen untested public functions. Fourteen are pure and
covered by same-file tests; three need a live server.

| function(s) | behaviour asserted |
|---|---|
| `kind_name` (free, method) | numeric kinds map to names; unknown → `symbol` |
| `ApiCandidate::summary` | import path first, then name; `callable` default |
| `DeadCodeItem::location` | `file:line` |
| `ReachabilityStatus::label`, `ImplDiffKind::label` | every variant's label |
| `CodeCompactReport::{to_json,format_text}` | empty report serializes and prints its header |
| `apply_edits_in_place` | the cited range is replaced and the file written |
| `Value::{as_str,as_f64,as_i64}` | typed accessors; wrong type → `None` |
| `TestedReport::{format_text,to_json}` | untested lines, counts, JSON keys |
| `diagnostics`, `resolve`, `open_with_buffer` | live rust-analyzer: diagnostics round-trip, completion resolve, unsaved overlay |

The live test skips when `rust-analyzer` is absent; on this machine it runs in
about eight seconds.

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-api, crates/plugin-bash,
      crates/plugin-lp, crates/plugin-lsp, crates/rheo-build, crates/rheo-cli,
      crates/rheo-library, crates/rheo-math, crates/rheo-repair,
      crates/rheo-serve are reachable from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

Unscoped violation count: **197 → 180**.

The pure/impure split matters: fourteen functions are tested with no server;
the three session methods are tested against the real oracle, not a mock.

### 30. Widening the declared surface: rheo-riddle

`rheo-riddle` had fifteen untested public functions; eleven tests close them.

| function(s) | behaviour asserted |
|---|---|
| `Binding::report` | family, kind, options and cargo cite their spans |
| `Effect::name` | all four effects keep stable names |
| `Metrics::{precision,coverage,report}` | zero-answer precision is 1.0, zero-total coverage 0.0; ratios and text |
| `default_corpus` | path under `experiments/riddles/corpus.jsonl` |
| `load_corpus` | a real JSONL line becomes an `Item`; malformed JSON refuses |
| `run_dev` | an empty corpus is a zero-metric run |
| `ledger::{build,check,pack}` | one plan step verifies `reaches(goal)`; root/premise shape |
| `Oewn::verb_sense` | an empty lexicon refuses an unknown lemma |
| `render`, `plan` | unknown capability and a malformed catalog refuse |
| `VerbNet::slug` | word characters kept, others flattened and trimmed |

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-api, crates/plugin-bash,
      crates/plugin-lp, crates/plugin-lsp, crates/rheo-build, crates/rheo-cli,
      crates/rheo-library, crates/rheo-math, crates/rheo-repair,
      crates/rheo-riddle, crates/rheo-serve are reachable from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

Unscoped violation count: **180 → 165**.

The refusals are real assertions, not smoke tests: an empty lexicon must not
invent a verb sense, and a malformed catalog must not produce a plan.

### 31. Held-out non-numeric illogicality

The reader's contradiction law now has a multi-valued declaration: a
`states.tsv` fifth column names an exclusive group. Two positive facts whose
states share a declared group conflict over overlapping intervals; the same
pair without the declaration is a state change, not a contradiction. This is
the non-numeric weed in its structural form.

Held-out set (`tests/gold/consistency-gold.jsonl`, 13 documents fixed before
the run):

| category | cases |
|---|---|
| contradiction | explicit negation, complementary antonym, cross-page negation, colour negation, declared `red`/`green` group |
| non-contradiction | different predicates, contrary state change, repeated claim, different subject, undeclared exclusivity, modal hedge, narrative contrast |
| unprovable | undeclared exclusivity, modal hedge, no formalizable claims |

```text
$ RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read --test consistency_gold -- --nocapture
illogicality-gold: contradictions=5 consistent=8 unprovable=3
  precision=1.0000 recall=1.0000 refusal_rate=1.0000
test result: ok. 1 passed
```

Both sentences are cited (`p1 "..." contradicts p2 "..."`). The refusal
direction is explicit: an undeclared exclusive pair is answered “no explicit
contradiction”, and a claim-less document is `Unknown`. A state declared in
two groups fails at load rather than picking one.

The limit remains the declaration: the reader learns `red`/`green` are
exclusive only from the profile. It does not derive that from the document.

### 32. Widening the declared surface: rheo-host

`rheo-host` had twenty-one untested public functions; seven tests close them.

| function(s) | behaviour asserted |
|---|---|
| `load_document` | a text file loads verbatim; a missing path refuses |
| `fetch_sub`, `lookup_command_flags` | a declared probe command yields its subcommand and `--release`; an absent command is `None` |
| `Host::new`, `Host::root` | the root and library flag are kept |
| `PlanCertificate::new`, `check` | hash and page/quote citations verify; a tampered hash or absent quote fails |
| `QuerySession::{program,knowledge,queries,span_order,answer}` | a `.rhl` program loads; `parent(a)` is proven, `parent(b)` unknown, `span_order` resolves and refuses |
| `load`, `query`, `answer`, `Host::load`, `Host::query` | the one-shot and session paths agree; an unknown span and a variable query refuse |
| `resources`, `read_resource`, `document`, `check` | a workspace is listed, read, and a malformed `.rheom` refuses |

The command-help test writes its own executable probe under a temp directory
and prepends it to `PATH`, restoring the original afterwards; no real tool's
help text is trusted.

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in crates/plugin-api, crates/plugin-bash,
      crates/plugin-lp, crates/plugin-lsp, crates/rheo-build, crates/rheo-cli,
      crates/rheo-host, crates/rheo-library, crates/rheo-math,
      crates/rheo-repair, crates/rheo-riddle, crates/rheo-serve are reachable
      from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

Unscoped violation count: **166 → 145** (the count rose by one when
`States::same_group` landed; that function is covered).

### 33. Natural-prose illogicality and the first measured gaps

The consistency engine ran over the HTML5 reference, a natural technical book.
The book is consistent, so positives are *derived* by negating a verbatim
sentence; every case records its source line. Six non-contradictions and one
claim-less list test the refusal direction.

```text
$ RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read --test consistency_natural -- --nocapture
illogicality-natural: positives=3 non-negatives=6 unprovable=1
  precision=1.0000 recall=1.0000 refusal_rate=1.0000
illogicality-natural-book: claims=1199 contradictions=0
test result: ok. 2 passed
```

The whole 7,000-line book yields **1,199 attested claims and 0 contradictions**:
no false positive at scale. Both spans are cited for each derived positive.

Three gaps the natural sentences exposed, all fixed:

1. **Version scope.** `This input type is not valid in HTML 4.01.` and
   `This input type is valid.` were paired. They are not a contradiction: the
   first is scoped. `Fact` now carries the qualifier after the state, and a
   scoped claim is compared only with the same scope.
2. **Conditional.** `The end tag is optional if the body is not followed by a
   comment.` and `The end tag is not optional.` were paired. A conditional
   contributes no fact; a rule is not an assertion.
3. **Plural subject.** `video or audio elements are not permitted` did not
   meet `Video elements are permitted`. A one-word left conjunct plus a
   head-noun right side distributes (`video elements`, `audio elements`);
   `cats and dogs` stays whole.

Residual limit: the corpus has no natural contradiction, so recall is measured
on derived positives. A natural contradictory source is still needed.

### 34. Cross-source natural positives: the corpus is the blocker

A natural positive must be a genuine disagreement between two independent
sources, not a negation we wrote. The local sources were scanned for the same
`(subject, state)` asserted with both polarities.

```text
same-source opposite-polarity candidates: 3
  html5: 'it' 'required' pos=1 neg=2
  html5: 'when the audio element' 'supported' pos=3 neg=1
  html5: 'where the update' 'announced' pos=2 neg=1
cross-source opposite-polarity candidates: 0
```

The three same-source hits are not contradictions: a pronoun, a conditional
(`when the audio element is supported`), and a relative clause
(`where the update is announced`). The two HTML books, the two Dzogchen texts,
and Bohm do not disagree on any shared copular claim at this surface.

Therefore a true natural-recall measurement is blocked: the local corpus has
no positives. The next step needs one of:

1. a contradictory source (two editions, errata, two authors who disagree);
2. a decision to treat derived positives as the recall set (already measured:
   3/3, precision and refusal 1.0);
3. a different task where the corpus supplies the ground truth.

Fabricating a contradiction and calling it natural would corrupt the evidence.

### 35. `rheo-read` coverage sweep, part 1: 145 → 101

The reader's report projections are pure and testable without a corpus.

| module | covered |
|---|---|
| `query/reply.rs` | `Outcome::{label,exit_code,reason_code}`, `Reply::{at,with_support_profile,outcome,reason_code,unknown,rows,value,measured,calculated,optimized,comparison,threshold}`, `Verdict::{status,is_unknown,outcome,reason_code,measured,calculated,optimized}` |
| `ops.rs` | `StructuralReport::{predicates,to_json,format_text}`, `default_modality_map`, `load_modality_map`, `SentenceClass::label` |
| `index.rs` | `build`, `Roster::{load,canonical}`, `IndexReport::{load,write,admitted,summary}` |

```text
$ cargo test -p rheo-read --lib query::reply
test result: ok. 9 passed
$ cargo test -p rheo-read --lib ops::tests
test result: ok. 6 passed
$ cargo test -p rheo-read --lib index::tests::a_roster
test result: ok. 1 passed
```

Unscoped violation count: **145 → 101**. `rheo-read` still has 49
(`multidoc` projections, reader entry points, and the remaining report
`to_json`/`format_text` families), so the declared surface is unchanged at
twelve crates.

### 36. `rheo-read` reaches zero: 101 → 52

The rest of the reader is covered in its own modules, so a bare name resolves
same-file instead of being refused as cross-file ambiguous.

| module | covered |
|---|---|
| `query/numeric.rs` | `Fraction::{num,den}`, `Compare::holds`, `render` |
| `structure.rs`, `scope.rs` | `DocScope::contains`, `intersect` |
| `state.rs` | `project`, `pre_state` against WordNet |
| `query/{measurement,suggest,clause}.rs` | `Measurement::display`, `queries`, `Unparsed::unknown`, `entity_mentions` |
| `graph.rs`, `cues.rs` | `GraphReport::summary`; `cues::expand`, `cues::write` |
| `wordnet.rs`, `verbnet.rs` | `antonym_of`, `is_antonym`, `states`; `VerbNet::{load,classes_for,expand}` |
| `reader.rs` | `Reader::{read,wordnet,verbnet}`, `load_gold`, `evaluate` |
| `plugin.rs` | `register_fallback`, `register_refine`, `resolve_fallback` |
| `review.rs` | `roster`, `propose`, `apply`, `counts` |
| `query/consistency.rs` | `check` on a small document |
| `ops.rs` | `compact_prose` |
| `query/mod.rs` | `ask`, `reply`, `reply_scoped` agree |
| `query/multidoc.rs` | `ScopeReply::{coverage,status,outcome,reason_code,witnesses,json,certificate}`, `verify_certificate`, `Quantifier::label`, `Tier::label` |

```text
$ rheo-llm policy-check --structural --public-tested \
    --policy tests/gold/public-tested-scope.md --root .
  ok: public_tested — all public functions in ... crates/rheo-read ... are
      reachable from a #[test]
3/3 predicates mapped; 0 refused; 17 manifests
exit 0
```

Unscoped violation count: **101 → 52**. `rheo-read` is zero and joins the
declared surface: thirteen crates, exit 0. Only the root `src/` engine remains.

### 37. Exclusivity derived from the document

The exclusive-group law was declared (`red`/`green` in `color`). It now also
reads the document's own partition sentence:

```text
$ RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read --test exclusive_natural -- --nocapture
exclusive-natural: groups=10
  ["concept", "project"] <- "two kinds of chapters in this book: concept chapters and project chapters."
  ["booleans", "characters", "integers", "floating-point"] <- "four primary scalar types: ..."
  ["for", "loop", "while"] <- "three kinds of loops: loop, while, and for."
  ["binary", "library"] <- "A crate can come in one of two forms: ..."
  ["recoverable", "unrecoverable"] <- "Rust groups errors into two major categories: ..."
  ["integration", "unit"] <- "two main categories: unit tests and integration tests."
exclusive-go: groups=5
  ["const", "func", "type", "var"] <- "four major kinds of declarations: ..."
  ["aggregate", "basic", "interface", "reference"] <- "types fall into four categories: ..."
  ["benchmarks", "examples", "tests"] <- "three kinds of functions are treated specially : ..."
test result: ok. 2 passed
```

15 groups across two books, all hand-checked partitions (chapters, scalar
types, loops, error kinds, tests, capture modes, declarations, type
categories, token kinds). The derivation strips shared and asymmetric head
nouns (`binary crate`/`library crate` -> `binary`/`library`;
`unit tests`/`integration tests` -> `unit`/`integration`) and refuses code
blocks, long values, clause breaks, and a colon without a kind word.

Wired into the reader, no `states.tsv` participates:

```text
A crate can come in one of two forms: a binary crate or a library crate.
The crate is binary.
The crate is library.
-> no: 1 inconsistency

The crate is binary.
The crate is library.
-> yes: no explicit contradiction
```

The control is the falsifier: the same two facts without the definition are a
caution, not a contradiction. The limit is the sentence shape: a partition
implied by a table, a category list, or a negated claim is still not derived.

### 38. Genuine natural contradiction from two sources

The local books are consistent. Two web sources disagree on one copular claim:

- Claim: “The Great Wall of China is visible from space.”
  (triviacafe.com/myths/myth/the-great-wall-of-china-is-visible-from-space-6)
- Correction: “The Great Wall of China is not visible to the naked eye from
  space, even in low-earth orbit, according to NASA.”
  (wtamu.edu/~cbaird/sq/2012/12/11/what-makes-the-great-wall-of-china-the-only-man-made-object-visible-from-space/)

```text
$ RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read --test consistency_claims -- --nocapture
illogicality-claims: positives=20 non-negatives=16 unprovable=4 known_gaps=0
  precision=1.0000 recall=1.0000 refusal_rate=1.0000
test result: ok. 1 passed
```

The gold has six supported pairs (Great Wall, bats, dogs, MSG, capital of
Australia with an explicit negation, Eiffel Tower 330 vs 300 metres), a
relational scoped near-miss (“Coffee is good for you in moderation” vs the
unscoped negation), three measurement near-misses (different unit, different
property, equal value), a lone-claim control, three claim-less disputes, and
one **known gap** asserted to be missed: two values of a definite relation
(Sydney/Canberra). A known gap that starts being detected fails the test and
must be promoted.

The measurement law is deliberately narrow: same subject, same unit, same
property, different value. `1082 feet` and `300 metres wide` are not conflicts,
and `330` twice is a repetition, not a contradiction. Values are exact
(`rheo_math::Exact`), so `330.0` equals `330`.

The functional-relation law closes the last known gap. Its nouns are derived
from the document's uniqueness statements (`Each country has one capital.`,
`Each function has one return type.`), not declared. A derived noun in
`the <noun> of <entity>` has one value, so `Sydney`/`Canberra` conflict and
`the friend of Alice` does not.

The code-prose pair: “Each function has one return type.” plus
“The return type of strlen is size_t.” (cppreference) and “is int.” (Weber
State C textbook) is flagged with both sentences; the same type twice is a
near-miss. This is the first contradiction gold that reasons over a code fact
rather than a myth.

The positive cites both sentences. The near-miss is the qualified Wikipedia
sentence (“visible from the lower part of low Earth orbit, but only under very
favorable conditions”) against the same negation: a qualifier blocks the fact.
The control is the claim alone; the unprovable case is “Visibility of the Great
Wall from space remains disputed.” -> `Unknown`.

Two gaps the natural pair exposed:

1. **Qualifier.** `visible … but only under very favorable conditions` was
   paired with `not visible`. A qualifier now refuses the fact.
2. **Scope.** `in low-earth orbit` was treated as a version scope, so the
   positive (`from space`) and the negative did not pair. Scope comparison is
   now version/edition-only (`HTML 4.01`, `XHTML`, `version N`); locative
   adjuncts are part of the claim.

The positive set is one. It is genuine, but small; the cross-source search over
the local books remains 0.

### 39. Scaled two-source gold: 20 positives across domains

The gold now holds 40 cases: 20 supported two-source contradictions across
science, food, geography, and code documentation; 16 non-contradictions
(qualified/scoped near-misses, controls, measurement guards); and 4 unprovable
claim-less sentences.

```text
illogicality-claims: positives=20 non-negatives=16 unprovable=4 known_gaps=0
  precision=1.0000 recall=1.0000 refusal_rate=1.0000
```

The new positives include the earth’s shape, the moon’s composition, diamond
rarity, antibiotics against viruses, vitamin C and the cold, Rust memory
safety, Python speed, PHP’s decline, vaccine safety, GMO safety, nuclear power
safety, and the Great Wall from the Moon. Every positive cites both sentences.

Two scoped near-misses forced qualifier coverage: `Rust is memory-safe in safe
code` and `Diamonds are rare in nature` must not pair with the unscoped
negation; `in safe code` and `in nature` are now qualifiers.

Caveat: the set contains myth/correction pairs as well as genuine
author-vs-author disagreements. For the strongest independent pairs (Great
Wall, Rust, Python, PHP) the two sources are different authors; for the
myth pairs the “claim” source is a page that documents the myth. The gold is
hand-labelled, not sampled from a corpus.

### 40. Held-out prose↔code signatures

The Rust book's `first_word` changes its return type across listings: the prose
says “returns the first word”, the early listing is `-> usize`, the later is
`-> &str`. `signature::compare` derives `(name, arity, return kind)` from each
side and cites a mismatch.

```text
$ cargo test -p rheo-reason --test signature_gold -- --nocapture
signature-gold: mismatches=4 matches=12 refusals=4 precision=1.0000 recall=1.0000 refusal_rate=1.0000
```

The set now has 20 cases across `takes`/`accepts`, methods with `&self`, unit
returns, and the string/number/bool kinds, drawn from the Rust book and real
repository declarations. Four mismatches, twelve matches, four refusals.

Two structural gaps were fixed: “A function that returns a string.” was read as
a function named `that` (stopwords are now refused), and a unit return
(`fn main()`) was classified as bool (`ReturnKind::Unit` now covers
`returns nothing` / `()`).

The kind table is declared (`string`, `number`, `bool`, `unit`); `Result`,
`Option`, and `Widget` refuse rather than guess. Only Rust declarations are
parsed.

### 41. Automatic signatures from the repository's doc comments

No hand-written doc sentences: `signature_auto` walks every `pub fn` with an
adjacent `///` block, supplies the name from the declaration, and asks the
prose only for the fields it states.

```text
signature-auto: repo=391 std=2251 pairs=2642 stated=326 heldout=164
  heldout_stated=164 matches=256 heldout_matches=131 mismatches=10
  heldout_mismatches=5 refusals=60 heldout_refusals=28 unstated=2316
  precision=0.9624 recall=0.7853 refusal_rate=0.8993
```

The corpus now includes the toolchain's Rust source. Most doc comments still
describe behaviour, not a return kind: 2,316 state nothing comparable. Of the
326 that do, 256 agree and 60 refuse (tuples, unfamiliar wrappers, unit vs
`Result`). The 10 mismatches are doc imprecision (a tuple described by its
members, “formatted result” read as a `Result`).

Fixes, in order of the measurement:
- a lowercase “returns” in a behaviour clause or example was read as the return
  kind; only a capitalized `Returns`/`Return` sentence counts, cut at the
  sentence break;
- kind cues were substrings, so “strong” matched `str`; they are tokens now;
- `Option<T>`/`Result<T, E>` sources agree with a prose summary that names the
  payload `T`;
- a tuple is its own kind, not a member kind;
- a source declaration without a closing `)` refuses instead of panicking.

Precision moved 0.245 → 0.962 on the larger corpus. The gate is a precision
floor (0.85), not zero mismatches.

### 42. Documented contracts: # Panics and # Safety

The next rung beyond function shape is the documented contract. Two laws:

- `# Safety` (exact heading, with an obligation: `must`, UB, a valid pointer,
  the caller) requires `unsafe fn`.
- `# Panics` requires a panic-capable site in the body: a macro, `unwrap`/
  `expect`, or an index. If the body has no site but calls another function,
  the check refuses (`the panic may be in a callee`).

```text
$ cargo test -p rheo-reason --test contract_auto -- --nocapture
contract-auto: pairs=335 heldout=170 satisfied=240 heldout_satisfied=127
  violated=0 heldout_violated=0 refused=95 heldout_refused=43
  precision=1.0000 recall=0.7164 refusal_rate=0.2836
```

The corpus is the repository and the toolchain's Rust source; the held-out half
is chosen by a stable hash.

Gaps the real docs exposed, in order:

1. `unsafety:` matched the `safety:` cue; the cue is now a heading or a spaced
   word.
2. `# Safety Note` and “this method by itself is safe” are informational, not
   caller contracts; only an exact `# Safety` heading with an obligation
   (`must`, UB, valid pointer, caller) enforces `unsafe fn`.
3. An index (`self.bytes[position]`) is a panic site; the scan now counts a
   bracket after an identifier, `]`, or `)`.
4. Strings, comments, and raw strings broke the brace scan; the body scanner
   skips them.

Violations fell 6 → 0. Recall is 0.60 because a panic in a callee refuses
rather than guessing; that is the sound direction, and a call-graph pass is the
next rung.

The same-file graph raised recall 0.603 → 0.636 and cut refusals 133 → 121 at
precision 0.995. Resolution is receiver-aware: `self.`/`Self::` and free calls
resolve; a method through a field (`self.data.reserve`) or a type-qualified
path may leave the file and refuses. Declaration-only functions refuse. The
one residual violation is `sort` calling `stable_sort` through a cross-file
path, which is the next rung.

The workspace graph resolves a call whose name is unique across the repository
and toolchain source (`stable_sort`) and accepts a same-file `#[should_panic]`
witness. Satisfied rose 213 → 219, refusals 121 → 116, recall 0.636 → 0.654.

The residual violation (`sort` → `stable_sort` → `T::lt`) was not a graph gap
but a **callback panic**: the comparator is supplied by the caller, so no body
site exists. The check now refuses when the body passes a path value
(`T::lt`) to a callee; the violation became a refusal and precision returned
to 1.0.

Qualified calls (a method through a field or a type-qualified path) now resolve
by a unique workspace name, and `self.`/`Self::` still prefer the same file;
witnesses resolve across files when the name is unique. Satisfied rose
219 → 230, refusals 116 → 105, recall 0.654 → 0.687. The first attempt counted
7 fewer because it treated `self.foo` as qualified; the receiver-aware rule
restored them.

The typed receiver map parses `struct` fields and `impl` headers: a call on
`self.data` finds `data: Vec<T>` in the owning struct and resolves
`Vec::reserve` by `(type, name)`. `self.`/`Self::` prefer the type's impl and
fall back to the same-file name; a type-qualified call falls back to a unique
name. Satisfied 230 → 240, refusals 105 → 95, recall 0.687 → 0.716.

The first typed build dropped to 198 because it removed the name-based
fallback; restoring it (typed first, name second) produced the gain.

Classifying the refusals showed that a name is often defined more than once (a
same-file overload, an `impl` for two types, a cfg-gated pair). Picking the
first definition was arbitrary. The law is now logical rather than lexical in
its choice: a call is evidence only when *every* possible target reaches a
panic, and reachability is a least fixpoint over the definition graph, so
cycles terminate. `type Alias = Target;` resolves a field type before the impl
lookup. Satisfied 241 → 255, refused 94 → 80, recall 0.7194 → 0.7612,
precision 1.0; held-out 170/130/0/40.

The first fixpoint pass exceeded 30 minutes because reachability cloned the
visited set per candidate; the worklist fixpoint is 6 s over the whole corpus
(repository + toolchain source, one graph per workspace, not per pair).

The contract check now selects the documented definition by its span instead of
by name, so a same-named overload in the same file is not the subject (19
refusals became satisfiable). A method call can only target an `impl`
function; `self.` never resolves to a free one; method syntax prefers an
inherent method over a trait method. Satisfied 255 → 257, refused 80 → 78,
recall 0.7612 → 0.7672, precision 1.0; held-out 170/134/0/36.

Module-path field types were tried and rejected: `base::HashMap` is
hashbrown's type, not std's, and collapsing the last segment produced two false
violations (`HashMap::reserve`, `HashSet::reserve`). A path type refuses.

The body projection (`kind_from_body`) measured the corpus ceiling for a
prose→body benchmark: 326 docs state a kind, 10 bodies construct a definite
kind, 10/10 agree. The limiting factor is the prose, not the scanner; a 100+
essential-function set is a labelling problem, not an extraction one.

A trace of the 45 ambiguous refusals settled the next lever. The receiver census:
23 field receivers, 15 free calls, 5 type receivers; zero generic parameters.
The fields are locals or parameters (`Vec.other`, `String.string`, `slice`),
tuple indices (`.0`), or module paths (`sys::RwLock`, hashbrown's
`base::HashMap`). The free calls are closures (`f`, `compare`). Trait-bound
resolution therefore had no target, and module resolution would land on
cfg-selected platform code (`sys::RwLock` is a re-export of a pal type).

The actual defect was scope: a local named `f` or `other` was treated as a
workspace function or struct field, so a closure call could be "satisfied" by an
unrelated free function. Parameters and `let` bindings now carry a declared
base type when one is written and otherwise never resolve by name; a
destructuring binds each name; a lowercase `Type::` receiver is a module call.
Satisfied 257 → 259, refused 78 → 76, recall 0.7672 → 0.7731, precision 1.0;
held-out 170/135/0/35. The remaining refusals are correct: a callback panic, a
cfg-selected platform type, or a local whose type the syntax does not state.

Local type inference closed the classes the census named. `let x = &self.field`
copies the owning struct's field type; a tuple-struct body defines fields
`0`, `1`, …; `[T]` and `&[T]` resolve to the `slice` owner, so `other.iter()`
is a real slice method instead of a workspace-wide name. Parameters and typed
locals were already in place from the scope fix.

The first run dropped recall to 0.7522 (252/83) because the new struct parser
chose the body delimiter by the first `{`, `(`, or `;` after the name: a
generic bound like `Fn(..)` was read as a tuple field and the named body was
lost. Skipping the generic list first restored and improved the result:
satisfied 259 → 263, refused 76 → 72, recall 0.7731 → 0.7851, precision 1.0,
held-out 170/136/0/34. The four new satisfactions are slice-receiver calls
(`extend_from_slice` → `other.iter()`, then `spec_extend`'s reserve panics).

The remaining 72 refusals are `sys::`/external paths, `#[cfg]`-selected
duplicates, and callback values; cfg-aware module identity is the next lever.

Scope had two defects. The classifier checked the *method* name against the
local table (so `string.as_bytes()` was read as a "field" whose type was
unknown, then fanned out to every `as_bytes` in the workspace), and it stored
the *call* name in `Local` (so the local key was the method). Four
satisfactions rested on the first bug. With both fixed the number is
**259/0/76**, precision 1.0, recall 0.7731, held-out 170/132/0/38 — lower than
263, but the four lost pairs were false.

The module-identity question is settled by the blockers. All nine
field-`<unknown>` refusals are `base::HashMap` (hashbrown; not in the indexed
corpus), `sys::RwLock`/`sys::Once` (a `cfg_if!` re-export over platform
impls), or `poison::Guard` (no `clone`). A module map without vendored sources
and cfg evaluation changes nothing, and the platform impls do not uniformly
panic, so the every-candidate law would still refuse. Return-type inference
through calls is the lever that remains.

Cleanup slice: the same-file recursive engine (`FileFacts::panics`, `Reach`)
duplicated the workspace fixpoint. `check_in_file` now builds a one-file
`WorkspaceFacts`, and the dead engine and three unused refusal variants are
deleted (1,996 → 1,912 lines). The corpus counts are identical (259/0/76), so
the two engines had not diverged on this corpus — but they had diverged in the
classifier, which is where the last two bugs lived. A table test now fixes the
mapping: field `self.inner` → `Inner::reserve`, parameter `value` →
`Inner::reserve`, `value.missing` → no candidate despite `Decoy::missing`, and
a free `helper` → one free node. The decoy assertion is the regression that
both earlier bugs would have failed.

The scanners were line-based substring searches over raw text: a doc example
`/// fn main() {}` became a phantom definition, and `panic!` inside prose or a
string became a panic site. `mask_noncode` now copies the source and blanks
only comment and literal spans (nested block comments, raw strings, char
literals versus lifetimes), preserving byte length and newlines so every
offset and slice stays valid. Functions, impls, structs, calls, locals, and
panic sites read the masked text; the original bytes are still sliced for
names and types.

Two implementation defects were caught by the new invariants: the first mask
started from a blank buffer and never copied code (every function vanished),
and the name slice used the trimmed offset on the untrimmed line. With both
fixed, contract counts are unchanged (259/0/76) and the corpus run is slightly
faster (2.27 s -> 2.06 s). The change removes false evidence rather than moving
the measure, which is the point of the cleanup.

The type-term question was tested before building. A wrapper payload projection
(`Signature.payload`: the kind of `T` in `Option<T>` / `Result<T, E>`) was wired
into `compare_partial` and measured: it turned exactly **one** match into a
mismatch, `confstr`, whose doc phrase `confstr(key, ...)` was read as a tuple.
That is a doc-cue artifact, not a payload disagreement. So the measured prose
gain is zero: the term layer is a structural unification (one object, three
projections), not a numeric improvement, and it was reverted.

The test did expose the real defect. The tuple cue used the first `(` and the
last `)` across the whole clause, so it matched example calls by accident, and
it had no word cue for a stated triple. The cue is now a word (`tuple`, `pair`,
`triple`, `quadruple`) or a matched group with a top-level comma, and a call is
excluded. Precision 0.9624 → 0.9740, recall 0.7853 → 0.8012, mismatches 10 → 7;
held-out 160 stated, 131 match, 3 mismatch, 26 refuse. The remaining seven are
doc imprecision (`try_update` says `None` for a `Result`, `decode` names a sign
and a value, `advance_while` says “returns true” for a count).

One token-aware pass replaced the fn/impl/struct line scans. Items carry byte
ranges; a function belongs to the innermost enclosing impl or trait by
containment. The first version treated `-> impl Iterator` as an item and was
guarded by a type-position check. The scanner alone moved satisfied 259 -> 262
(refused 76 -> 73), because owner assignment no longer depends on line overlap.

Types became terms `(name, args)`, and a receiver expression is a term: `self`,
`self.field`, a typed local, or a call whose unique target declares a return
term, with the impl's parameters substituted. The chain law is unit-tested:
`impl<T> Wrap<T> { fn get(&self) -> T }` with `Wrap<Guard>` makes
`w.get().reserve()` resolve on `Guard`.

The first term pass lost 12 pairs: named struct fields were split on every
comma, so `buf: RawVec<T, A>` became `RawVec<T` and the field vanished. The old
base-name parser hid this by truncating at `<`. Splitting at top level restored
them. Paths are rejected in terms (the `base::HashMap` trap).

On the corpus the chain law gains **zero**: a trace of the misses is dominated
by derefs (`**self`, `&*self`), ranges (`(start..end)`), associated calls
(`new()`, `from(self)`), and platform paths. The measured result is therefore
262/0/73, precision 1.0, recall 0.7821, held-out 134/0/36 — the scanner's gain,
not the terms'.

Deref and associated forms were added as terms: `*self`, `&*self`, `(*w)` strip
wrappers, `::` stays in the receiver span, and `Type::new()` / `Self::init()`
resolve as associated calls with `Self` substituted by the receiver term. Both
are unit-tested; contract_auto is unchanged at 262/0/73, because the remaining
chains are platform paths, `Box`-like derefs, and ranges.

The held-out measurement was an audit, not another name rule. Three held-out
"mismatches" were all `try_update`, whose doc says "Returns a `Result` of
`Ok(...)`" but whose clause also mentions `Some(_)` in the callback. The cue
order read Option first. `advance_while` was read as bool because the source
return was taken after the first `(` — the one inside `FnMut(..) -> bool`.
Both are parser defects, not doc contradictions.

After the fixes: 327 stated, 266 match, 3 mismatch, 58 refuse; precision
0.9888, recall 0.8135; held-out 160 stated, 134 match, **0 mismatch**, 26
refuse. The three remaining disagreements were read against the source:
`Wtf8::as_str` says `None` but returns `Result` (a true doc/code
contradiction); `String::into_raw_parts` states its tuple in the preceding
summary sentence; `decode` states it by conjunction ("a sign ... and
`FullDecoded` value"). So the audited illogicality yield of the corpus is
**one** true contradiction in 327 stated docs, and the tool's mismatch signal
was mostly its own parser until this audit. The gate now pins the audited set
and zero held-out mismatches.

The local corpora cannot supply a contradiction holdout, so one was built from
real, cited corrections the engine had never seen: 12 positives (ostrich
heads, glass, knuckles, shaving, sugar, Einstein, Coriolis, dog years,
goldfish, Sahara, senses, lightning), 5 scoped/quantified near-misses, and 3
unprovable. The engine was frozen; the file was run once.

Result: **precision 0.60, recall 0.25, refusal 0.33** (3/12 positives found:
ostrich, glass, Sahara). Direct copular negations work; verb-phrase
contradictions (“causes arthritis”, “makes children hyperactive”) are missed.
Two near-misses were called contradictions (“largest **hot** desert”, “bad for
you **in large doses**”) and two subjective/vague claims were treated as
factual (“Blue is the best color”, “The weather is nice today”). Scope and
quality are the missing laws. The set is `#[ignore]` and frozen; tuning on it
retires it.

This is the honest corpus-scale answer the prior turns lacked: on unseen real
prose the contradiction engine is not Data-like. The next work is a scope and
quality guard, developed on a fresh dev set and validated on a new holdout.

The scope/quality guard was developed on a fresh 10-case dev set (three direct
positives; quantifier, superlative-class, dose, and region scopes; two
subjective claims), not on the frozen holdout. Laws: a quantified subject is
not the bare subject; a superlative compares a class (`largest hot desert` vs
`largest desert`), so a class difference refuses; a dose/amount qualifier
(`in large doses`, `at low doses`) is not the unqualified claim; a subjective
adjective (`best`, `beautiful`, `boring`, …) ends the sentence and the document
refuses (Unknown). The copular state is now the object after stripping
`the/a/an`; it had been the word `the`, which is why two "largest …" claims
paired.

The dev set is exact (10/10) and the original 40-pair gold stays exact. The
retired 20-case holdout goes from precision 0.60 / recall 0.25 / refusal 0.33
(2 false positives) to **precision 1.0 / recall 0.25 / refusal 1.0**; the two
scoped false positives (hot desert, large doses) and the subjective/vague
false positives are gone. Recall is unchanged because verb-phrase
contradictions remain outside the copular slice.

A second holdout (10 cases, written after the code froze, run once) is 10/10:
precision 1.0, recall 1.0, refusal 1.0. It is author-written, so it is a
generalization check on the new laws, not an independent corpus.

The contradiction engine was extended from the copular slice to
subject-verb-object negation. When a verb has no state projection (or its
projection belongs to the object), the sentence yields a relational fact keyed
by `verb + object head`: "Coffee causes insomnia" / "does not cause insomnia".
The verb path also stripped a leading quantifier from the subject; the phrase
now keeps `some`/`most`/…, so the quantifier guard applies.

Development set: 15/15 (three SVO positives, a quantifier SVO near-miss, a dose
SVO near-miss, plus the earlier scope cases). The 40-pair gold stays exact. The
retired 20-case holdout jumps from recall 0.25 to **0.667** (8/12) with
precision 1.0 and zero false positives.

Independent holdout: eight pairs whose correction side is verbatim from
Wikipedia's common-misconceptions list (line numbers recorded), not authored
here. Result: **precision 1.0, recall 0.571 (4/7)**, zero false positives.
Found: sugar, shaving, mice, rabbits. Missed: knuckles (the verb selector
picks `cracking` from the subject), chewing gum (`swallowed` is read as the
verb), goldfish (a paraphrase with a different subject). The set is frozen; the
miss classes are the next dev work and were not patched here.

The verb selector was made syntactic with WordNet noun lemmas. A noun form
followed by a finite verb (auxiliary or inflected via the lemma) or by a
preposition with a later verb is subject material (`cracking one's knuckles
causes`, `eating amounts of soy does not cause`). A gerund or participle plus a
content head and a verb is a compound modifier (`swallowed chewing gum takes`).
A prepositional adjunct is not an object: `married in 1995` stays intransitive,
restoring the state fact. Noun lemmas are parsed from the noun index and
exceptions, and the ask/full cache formats were versioned (wn-ask 3, wn-full 2).

Results after the fix: dev2 21/21; the 40-pair gold 1.0; the retired holdout
recall 0.25 -> 0.833 (10/12), precision 1.0; the first verbatim holdout 0.857
(6/7, only the goldfish paraphrase misses); the fresh verbatim holdout 6/6
(4 positives, 2 scoped near-misses), precision and recall 1.0. The fresh set's
near-misses passed partly because the subject strings differ (`eating normal
amounts` vs `eating soy`) and one verb was mis-selected, so the result is
generalization evidence, not proof of the scope law on unbounded prose.

Two pre-existing tests caught regressions the holdouts did not: the Betty
narrative contrast (`marries` was read as a noun) and the Mary second-marriage
state (`married in 1995` was read as transitive). Both are green again.

A larger independently sourced corpus was assembled from the Wikipedia
common-misconceptions list: 41 verbatim negative corrections, each paired with
its affirmative (the documented claim), plus 12 authored paraphrases of known
myths, for 53 positives and 9 qualified near-misses (adverbs such as
`consistently`, `predominantly`, `always`, `by itself`, `necessarily`). The
corpus is split by a stable byte-sum hash; the engine was frozen before the
measurement.

Result: **precision 1.0, recall 0.604 (32/53)** overall; the held-out half is
**precision 1.0, recall 0.607 (17/28)**, zero false positives. All 21 misses
are compound subjects/objects, passives (`cannot be predicted`), multi-clause
sentences, or paraphrase; none is a scope false positive. The one apparent
dev false positive was a mislabelled near-miss: "Cats always land on their
feet" and "Cats do not always land on their feet" contradict, so the label was
corrected and the engine was right.

Degree and frequency adverbs and `by itself` were added to the qualifier
markers; they refuse the pair rather than contradict. This is the first
corpus-scale illogicality measurement in the project: a 53-positive set with a
held-out split, high precision, and roughly 60% recall on the negation slice.

The 53-positive corpus was rebuilt so that no positive is a mechanical
affirmation: 41 paraphrased myths, 11 existing authored paraphrases, and 50
further documented corrections (penny drop, five-second rule, colds, toads,
carrots, antibiotics, moon landing, history myths, taxonomy, astronomy) give
103 positives and 9 qualified near-misses. Fresh ids and a fresh hash split
replace the old split.

Measured once with the engine frozen: dev 53/68 (0.779), held-out 23/35
(0.657), precision 1.0 and zero false positives on both; whole corpus 76/103
(0.738). The misses are paraphrase (the myth and correction use different
subject or predicate), compound subjects/objects, and passives. An
appositive-subject normalizer was added (`pacus, …` -> `pacus`; `fossil fuels
such as …`), but the tokenizer has already removed the comma before the
normalizer sees the subject, so it produced no measured gain. The paraphrase
gap is the next work; it is not closed by the current lexical slice.

A voice/coordination normalizer was attempted on the paraphrase corpus. Two
variants were measured on the dev half:

1. Raw subject (commas kept) + appositive strip + list distribution + gerund
   nominalization: dev recall 0.779 -> 0.750.
2. Raw subject + appositive strip only: dev recall 0.750, unchanged from the
   first attempt because the raw subject extraction itself loses the
   token-normalized form (possessives, leading conjunctions).

Both were reverted. The measured result is negative, not neutral: recovering
the comma and rewriting the subject broke two previously found pairs. The
paraphrase/compound/passive gap therefore remains, and no new 100-positive
independently worded corpus was authored in this step. The existing
103-positive corpus remains the measurement: held-out 23/35 (0.657),
precision 1.0.

The next honest step is a proper clause parser with voice inversion and
coordination, or a second paraphrase pass with independent wording; neither is
a word-list patch.

A second, independently worded corpus was authored over the same 103
corrections: every myth rewritten with different nouns and verbs ("Tetanus
comes from rust", "Car batteries drain on concrete", "Spiders belong to the
insects"), fresh ids and split. Result: dev 0/52, held-out 2/51 (0.039),
precision 1.0.

A comma-preserving subject normalizer (raw subject, appositive strip, list
distribution, gerund nominalization) and a passive `be + participle + from/by`
inversion were implemented for this attempt. They left the shared-wording
corpus's dev half unchanged (53/68) and did not help the second corpus, so both
were reverted.

The conclusion is blunt: the contradiction engine has no paraphrase
generalization. It pairs a negation only when the subject, predicate, and
object survive as the same surface strings. The first corpus's 0.738/0.657
measures shared wording, not reasoning. A semantic layer (verb/noun
alternations, synonym canonicalization) or a different representation is
required; further lexical patches cannot close this.

A semantic normalization layer was added: the copular head is the noun or the
pre-PP adjective, the comparison class includes post-modifiers, intransitive
verbs form facts, declared alternations map `belong to`/`count as` to a class,
`take to the air` to `fly`, `come from` to an inverted `cause`, `circle`/`orbit`
to `revolve`, states agree up to a WordNet synonym, and a demonstrative subject
is page-scoped.

Results: shared-wording corpus dev 55/68 (0.809), heldout 24/35 (0.686), all
79/103 (0.767); independently worded corpus dev 6/52 (0.115), heldout 6/51
(0.118), from 2/51, precision 1.0. The 40-pair gold, the 21-case scope set, and
the whole HTML5 book (0 false contradictions) stay exact. All 12 independent
positives were audited: Columbus found/discover, Marie told/say, Pluto ninth
planet/not a planet, sun circle/revolve, moon larger/bigger, sun smaller, Dead
Sea place/point, and peanuts/tomatoes/spiders/bats/whales taxonomy. Each is a
true contradiction.

The claim narrows: exact wording, WordNet synonyms, and a handful of declared
alternations are handled; general paraphrase remains ~0.12 held-out.

A third independent wording of the same 103 corrections, fresh ids and split,
was measured against the unchanged semantic layer: dev 11/51 (0.216), held-out
7/51 (0.137), overall 18/102 (0.176). Every found positive was audited: 17 are
true pairs (synonym verbs, taxonomy, ordinal-to-head, place/point, exact
copular), and one is a false positive: "Napoleon was short for his period" vs
"Napoleon was not short for a Frenchman" — both complements reduce to "short",
and the comparison class ("for his period" vs "for a Frenchman") is not
recognized. Held-out precision is therefore 0.875, not 1.0.

No verb-frame alternation or clause parser was added this turn; this is the
current plateau of the lexical+synonym layer on fresh wording (~0.18). Further
self-authored paraphrase sets would measure the same ceiling. The next real
step is a semantics with verb frames and voice/coordination beyond the current
declared table, or an externally sourced corpus, not another wording pass.

Verb-frame and voice work was attempted again on the third corpus's dev half:
passive inversion (`be + participle + from/by`) and a double-object causative
frame (`give X Y` -> `cause Y`). Dev recall stayed at 11/51 (0.216); no pair
was added, because the mismatched paraphrases differ in their nouns, not only
in voice. The frames were reverted. The engine's plateau is lexical: fresh
wording yields ~0.18 held-out, shared wording ~0.77. A real clause parser with
verb frames is a larger semantic program, and an externally labelled paired
corpus (both sides independently sourced, not authored here) is needed to
validate it. Neither exists in this repository.

The external myth-side search is negative. The Wikipedia common-misconceptions
list states corrections, not paired misconceptions: "misconception that" /
"myth that" occurs three times, and only the shark entry yields both sides
verbatim ("sharks do not get cancer" as the misconception; "Sharks can get
cancer" as the fact). The other occurrences are a generic claim about frogs and
a reference title. A 100+ externally paired corpus is not present in this
source.

The third corpus's dev misses were inspected. They are lexical, not voice or
coordination: put/stick, fire/shoot, take/mistake, eat/swallow, hurt/harm with
different subject gerunds; subject modifiers (old window glass vs glass, rust
itself vs rust, blowing over a curved paper vs blowing paper); numeric
equivalence (a fifth vs 20%); conceptual paraphrase (periods vs menstrual
cycles). The passive and give-frame attempts measured null (11/51 unchanged),
consistent with this. A clause parser would not close these gaps; the missing
piece is lexical/conceptual knowledge.

Narrowed product claim: Rheo detects contradictions inside a lexical +
WordNet-synonym + declared-alternation slice. On fresh wording it reaches
~0.14-0.22 held-out with high precision; on shared wording ~0.77. It does not
perform general paraphrase, essential-function abstraction, or Data-like
prose/code reasoning. Further progress needs a labelled external paired corpus
or a semantic research program, not another wording pass.

A shallow NP/coordination chunk was attempted on the third corpus dev half:
subject head extraction (last content noun, quantifier preserved, relational
"the X of Y" kept intact) and general "and/or" distribution. It moved dev
11/51 -> 12/51 (0.235) with the 40-pair gold and 21-case scope set still exact,
no false positives. It was reverted because the step's keep-rule requires a
fresh externally paired held-out recall above 0.18, and that set cannot be
assembled honestly.

The Wikipedia claim-title extraction produced 38 title/correction candidates,
but nearly all titles state the correction ("Birds really can eat rice safely",
"Urine is not sterile", "Stores can't write off donations") or are article
titles. Only about three titles state a genuine misconception ("Stepping on a
Rusty Nail Can Cause Tetanus", the dandruff poor-hygiene belief, the natural
selection "gives organisms what they need" clause). Three pairs are not a
corpus, and they are not a held-out measurement.

The block is data: an externally paired contradiction corpus, with the myth and
the correction both verbatim and labelled, is not present in the local sources
and cannot be authored without becoming the same self-authored set. The engine
remains at the measured lexical plateau; the product claim stays narrowed.

An externally sourced fact-check set was assembled from VitaminC (test split,
Hugging Face `tals/vitaminc`): 200 REFUTES and 200 SUPPORTS, each a verbatim
claim, a verbatim evidence passage, and the verdict. The sample lives outside
the repository at /mnt/storage/opencode/rheo-llm/vitaminc-sample.jsonl; the
harness `tests/vitaminc_auto.rs` reads it and skips when absent.

Baseline result: **0/200 REFUTES found, 0/200 false positives, 0 refusals**
(every pair reads as consistent). The claim/evidence contradictions are
numeric/entity facts ("under 23.5 million sales" vs "more than 24 million"),
not copular/SVO negations; the measurement law does not cover them.

The shallow NP/coordination parser was applied and measured: corpus3 dev
11/51 -> 12/51 (0.235), gold and scope sets exact, but VitaminC remained
**0/200**. The keep-rule requires external held-out recall above 0.18; 0.0 is
below it, so the change was reverted.

The falsifier is now sharp: on a real fact-check corpus the engine detects no
contradictions at all. The product claim stays narrowed to explicit lexical
negation/antonym consistency; external claim adjudication is not supported.

### Quantity-range law: measured, then reverted

The external pairs are numeric, so a quantity law was tried: exact
`BigRational` values, scales applied, strict/non-strict bounds, `%`/`percent`
as one property, and a physical unit keeping its trailing adjective (`metres
tall` vs `metres wide`). Iteration on the pairs:

| step | found | FP |
| --- | --- | --- |
| first law | 86 | 14 |
| unit adjective + decimal comma + difference | 84 | 12 |
| one-value-per-property-per-sentence guard | 76 | 3 |
| page-marker skip + percent as its own property | 74 | 0 |

On the 400 external pairs the law reached **74/200 (0.37) REFUTES, 0 false
positives, 0 refusals**. All 74 positives were audited: 72 are exact numeric
contradictions; two `as of <date>` pairs are label-correct but unsound because
dates are not read.

The document gate killed it. The whole HTML5 book produced **2,979 false
conflicts** from the same law, all numeric: the property is the first content
noun after the number, so unrelated quantities collide (`2 global` vs `81
global`, `1 overview` vs `18 overview`). Restricting comparison to explicit
units (physical units and percent) gives **0 book conflicts** but only
**21/200 (0.105)**, below the 0.18 keep bar.

Decision: reverted. Numeric comparison is sound only after binding each
quantity to its subject; the current law binds a nearby word instead. The
measured negative is recorded; no quantity code ships.

### Subject binding: normalization kept, quantity frame reverted

The quantity law's failure was a property with no subject. Two changes were
made and measured separately.

Subject normalization (kept): a fronted prepositional phrase is an adjunct, a
trailing one is not part of the subject, a possessive `'s` between content
words is a marker, and an expletive/pronoun copula (`it is necessary to wait`)
reads no subject-verb-object fact. Result: gold 40-pair exact, 21-case scope
exact, HTML5 book 0 conflicts (1,914 claims), full gate 1,019 passed. The
expletive rule also fixes a pre-existing compaction-gold failure that the
subject work exposed.

Subject-bound quantity frame (reverted): each number is bound to the clause
subject and one frame property (`X 's P is N`, `X has a P of N`); only equal
entity+property pairs compare, with strict bounds. Result:

| set | outcome |
| --- | --- |
| HTML5 book | 0 conflicts |
| 40-pair gold | exact |
| 21-case scope | exact |
| VitaminC | 20/200 (0.10), 0 false positives |

All 20 positives were audited true. The misses are entity resolution: the
claim names `The Night Before`, the evidence says `the film`. The engine
cannot prove the two referents are one, so it refuses. 0.10 is below the 0.18
keep bar, so the frame does not ship. The normalization remains as the
foundation for a discourse-referent step.

### Subject binding: normalization kept, quantity frame reverted

The quantity law's failure was a property with no subject. Two changes were
made and measured separately.

Subject normalization (kept): a fronted prepositional phrase is an adjunct, a
trailing one is not part of the subject, a possessive `'s` between content
words is a marker, and an expletive/pronoun copula (`it is necessary to wait`)
reads no subject-verb-object fact. Result: gold 40-pair exact, 21-case scope
exact, HTML5 book 0 conflicts (1,914 claims), full gate 1,019 passed. The
expletive rule also fixes a pre-existing compaction-gold failure that the
subject work exposed.

Subject-bound quantity frame (reverted): each number is bound to the clause
subject and one frame property (`X 's P is N`, `X has a P of N`); only equal
entity+property pairs compare, with strict bounds. Result:

| set | outcome |
| --- | --- |
| HTML5 book | 0 conflicts |
| 40-pair gold | exact |
| 21-case scope | exact |
| VitaminC | 20/200 (0.10), 0 false positives |

All 20 positives were audited true. The misses are entity resolution: the
claim names `The Night Before`, the evidence says `the film`. The engine
cannot prove the two referents are one, so it refuses. 0.10 is below the 0.18
keep bar, so the frame does not ship. The normalization remains as the
foundation for a discourse-referent step.

### Discourse topic: definite description to unique name

The subject-bound frame was blocked by entity naming: the claim names
`The Night Before`, the evidence says `the film`. A document-internal law was
added: a definite description binds to the document's topic, defined as its
unique proper-named subject. Two names leave no unique topic, so the
description stays unbound and the comparison refuses. No entity type, genre,
or document type is consulted; the binding is stated in the conflict.

Measurement:

| set | outcome |
| --- | --- |
| VitaminC | **51/200 (0.255)**, 0 false positives, 0 refusals |
| HTML5 book | 0 conflicts (1,914 claims) |
| 40-pair gold | exact |
| 21-case scope | exact |

All 51 positives were audited: 50 are exact numeric contradictions; one
`as of June 2015` vs `as of March 2014` pair is label-correct but unsound
because the law does not read dates. That is the known gap, recorded not
hidden.

Keep-rule: 0.255 > 0.18 with precision intact (0/200 false positives), so the
frame and the binding ship. The remaining 149 misses are non-numeric or have
no unique topic; recall is bounded by entity and date resolution, not
arithmetic.

### Date qualifiers and grouped numbers

The one audited unsound positive was a date pair: the claim said `as of March
23, 2014`, the evidence `as of June 23, 2015`. A measurement now carries the
date its sentence states (one year, one month, one day; an ambiguous sentence
refuses) and two measurements compare only when their dates overlap. An
undated measurement remains valid throughout, matching the interval law.

Two bugs surfaced while testing the date law, both fixed:

- `1,735,880` was split by the word splitter into `1`, `735`, `880`, so the
  value read as 880. Grouped thousands are now normalized to one token before
  tokenizing; `1,5` stays a decimal comma.
- The frame's clause subject kept the auxiliary (`album has`), so it never
  matched `album`. The frame now uses the same subject phrase as the facts.

Sequence on the external pairs: 51 -> 50 (dates remove the unsound pair) -> 56
(grouped numbers and the auxiliary match add six true pairs).

Final: **56/200 (0.28) REFUTES, 0/200 false positives, 0 refusals**; book 0
conflicts; gold and scope exact. All 56 audited exact. The falsifier for the
date law is explicit: a same-date pair must still conflict (`date-same` does,
`date-apart` does not), and the unit tests pin both.

### VitaminC miss classification

The 56 found leave 144 REFUTES unnoticed. Each miss is classified from the
measurement view: the document topic, the (entity, property) keys per side,
and the sentence count per side.

| class | count | example |
| --- | --- | --- |
| non-numeric | 26 | `Sky Sports Mexico has the rights` vs `Sky Mexico has the rights` |
| numeric, no unique topic | 73 | `Westlife made under 23.5 million sales` (fronted `According to … ,` leaves two names) |
| numeric, topic, no shared key | 43 | `Thrift Shop … 670 million views` / `ranked 13` |
| numeric, shared key, refused | 2 | `The Heist … as of March 2014` vs `as of June 2015` |
| multi-sentence (flag, overlaps) | 24 | `Blended …` consensus quote |

The four classes sum to 144; the multi-sentence flag overlaps them. Diagnosis:
99 of 144 are entity/topic coverage (26 + 73), 43 are frame/property coverage,
and 2 are correct refusals. The largest single cause is the fronted-adjunct
parse: `According to the British Phonographic Industry ( BPI ) , Westlife has`
takes the last determiner and keeps `british phonographic industry bpi
westlife` as the subject, so two names appear and no topic binds. The next
capability is a comma-terminated fronted adjunct, measured on the same four
sets; frame coverage (`ranked`, `employees`) comes after.

### Fronted adjunct: general rule rejected, attribution frame kept

A general comma rule (subject starts after the last pre-verb comma) was tried:
VitC 57, but the no-topic class stayed at 73 and every gain was a shuffle; it
also gave 3 false conflicts on the HTML5 book (table text `total … attributes`
became a property) and 2 temporal false positives on an `Arsenal` range. The
rule was reduced to the attribution frame `According to X, Y has …` only.

The measurement also needed the finite auxiliary as the clause verb
(`has sold`, not the later participle `combined`), one modifier word
(`combined`), and a two-year sentence refused as an event date. With only the
narrow frame:

| set | outcome |
| --- | --- |
| VitaminC | **57/200 (0.285)**, 0 false positives |
| HTML5 book | 0 conflicts |
| 40-pair gold | exact |
| 21-case scope | exact |

Miss classes: 26 non-numeric, 72 no-topic, 43 no-shared-key, 2 date-refused
(24 multi-sentence, overlapping). The no-topic class dropped 73 -> 72 exactly
where the attribution frame applies (`Westlife`), and nowhere else. The general
rule is recorded as a measured negative.

### Structural fronted PP: kept after separating topic detection

The earlier general comma rule was rejected because it raised the no-topic
class. The cause was not the measurement subject but the shared span: the same
wide span also fed `document_topic`, so a name inside the adjunct became a
rival topic. Separating the two — the measurement subject uses the structural
span, the topic pass keeps the base span — changes the result:

| set | outcome |
| --- | --- |
| VitaminC | 57/200 (0.285), 0 false positives |
| no-topic misses | **72 -> 71** |
| HTML5 book | 0 conflicts (1,906 claims) |
| gold / scope | exact |

The rule is exact on every set and costs nothing in precision, so it is kept.
It does not raise recall: one no-topic pair becomes a shared-key refusal
(three now, dates or same-sentence ambiguity). Stating it plainly: this is a
correctness fix, not a capability gain. The earlier rejection is superseded by
this measurement, not hidden.

### Entity binding: proper names, pronouns, and a unique description

The 71 no-topic misses were audited with the measurement view. Two causes
dominated: entity variants (`Ramus`/`Rasmus`, `Orlovskly`/`Orlovsky`, a generic
prefix `the YouTube channel ChuChu TV`) and non-measurement predicates
(`ranked 13`, `born after`, `contested in … seasons`), not pronouns alone.
Implementing the structural parts:

- a subject's proper name is its last capitalized run, accepted for a
  multiword run or a singleton after a determiner (`the film Paranoia` ->
  `paranoia`);
- a pronoun (`it`, `they`) binds to the document topic, known before stopword
  stripping (it was being erased as a stopword);
- the topic is the unique named subject, or the unique descriptive subject
  when no name exists (`the film`);
- `Based on … ,` is a fronted adjunct like `According to … ,`.

| set | outcome |
| --- | --- |
| VitaminC | **64/200 (0.32)**, 0 false positives |
| no-topic misses | 71 -> 23 |
| HTML5 book | 0 conflicts (1,906 claims) |
| gold / scope | exact |

Six new positives were audited true (`Based on 12 critics … score 60` vs
`score 59`; `It had 12 reviews … 83 %` vs `13 reviews … 85 %`; the Chuchu TV
subscriber pair). The class shift is honest: topic detection now supplies a
topic for most documents, so the remaining 84 are entity/key mismatches, not
topic misses. The book stayed at 0, which is the guard against over-binding.

### No-shared-key audit and the fronted-adverb rule

The 84 no-shared-key misses split into 50 with no measurement and 34 with
different entities. The examples show parse failure, not a missing frame:
`Furthermore, the video …` kept the adverb in the subject; `Averaged over 100
critics, the film Paranoia …` kept the participle; `By 23 March 2014, the
album …` read `march` as the verb. Typo aliases (`Ramus`/`Rasmus`) are
excluded by the project's no-string-similarity rule and were not attempted.

One rule was kept: a closed class of sentence adverbs and participles
(`furthermore`, `moreover`, `however`, `averaged`, …) ends at the comma like a
fronted PP, and the description used for binding now uses the same structural
span as the subject.

| set | outcome |
| --- | --- |
| VitaminC | **65/200 (0.325)**, 0 false positives |
| no-shared-key | 84 -> 83 |
| HTML5 book | 0 conflicts |
| gold / scope | exact |

The new positive is `Thrift Shop … less than 670 million views` vs `more than
670 million views`, audited true. Recall rises by one; the rest of the class
needs a clause parser (`march` as a verb, date-fronted subjects) or predicates
the frame does not read (`employs`, `attendance`, `seasons`). Recorded, not
papered over.

### Month beside a number is not a verb

`By 23 March 2014 , the album sold …` read `march` as the verb because WordNet
lists it, then took `23` as the subject. A month name adjacent to a number is
a date, so it is skipped as a verb candidate. The comma rule then takes
`the album` as the subject and the date law sees `2014-03-23` on both sides.

| set | outcome |
| --- | --- |
| VitaminC | **67/200 (0.335)**, 0 false positives |
| no-shared-key | 83 -> 81 |
| HTML5 book | 0 conflicts |
| gold / scope | exact |

Two new positives, both audited true: `sold less than 1.5 million` vs
`1,739,000`, and `sold more than 1.5 million` vs `1,378,000`. The remaining 81
no-shared-key are still 52 no-measurement and 29 entity mismatches; the next
parse pattern is the date-fronted clause without a comma
(`As of March 23 , 2014 , it has sold …` handled; `The 2010 Packers season …`
not).

### Currency measure frame

The 52 no-measurement misses were classified by predicate: currency 12,
percent/rating 10, people/employee 9, date-event 7, the rest sports scores,
schedules, and ordinals. Currency is the largest and its values are exact, so
it was chosen. A `$` amount takes its measure phrase: the PP after it (`in
North America` -> `america`, `on its first day` -> `day`) when a preposition
follows, else the fronted PP (`In its opening weekend, …` -> `weekend`), else
`dollar`. The fronted span is read from the comma positions directly, because
`opening` was being read as a verb.

| set | outcome |
| --- | --- |
| VitaminC | **71/200 (0.355)**, 0 false positives |
| no-measurement | 52 -> 42 |
| HTML5 book | 0 conflicts |
| gold / scope | exact |

Four new positives, all audited true: `over $ 36 million in North America`
vs `$ 33.3 million`, `under $ 36 million` vs `$ 38.2 million`, and the
global/worldwide counterparts. The people/employee bucket is mostly `about
15,000`, which the approximate-bound rule refuses by design; it is not the
next target.

### Percent property

The percent/rating bucket does not share a noun: the claim says `scored 76 %`,
the evidence `a rating of 76 %`. It does share the unit. A percentage now
carries the property `percent` whatever frame noun (`rating`, `score`) names
it, while the frame still supplies the entity.

| set | outcome |
| --- | --- |
| VitaminC | **73/200 (0.365)**, 0 false positives |
| no-measurement | 42 -> 40 |
| HTML5 book | 0 conflicts |
| gold / scope | exact |

Two new positives, audited true: `scored less than 76 %` vs `rating of 76 %`,
and `more than 75 %` vs `75 %`. The Blended pairs remain: the claim
`Blended was rated 14 %` loses its subject to the passive/copula parse, which
is a clause-parser gap, not a property gap.

### Life-event date law

The 7 date-event no-measurement pairs were audited. Only the two `Stephen
Bruner was born` pairs share an entity, an event verb, and two parseable
dates: the release pairs name the distributor (`Columbia Pictures here, not
the film`), and the `succumbed`/`died` pair is in a coordinated clause whose
subject is `Lilly`, not Rousseau. A narrow law was added: the same leading
proper name, the same event (`born`, `died`), and two non-overlapping dates
conflict.

| set | outcome |
| --- | --- |
| VitaminC | **75/200 (0.375)**, 0 false positives |
| no-measurement | 40 -> 38 |
| HTML5 book | 0 conflicts |
| gold / scope | exact |

Two new positives, both audited true: `born October 18, 1984` vs `October 19,
1984`. The release and coordinated-clause pairs remain refused, which is the
sound outcome: the engine cannot prove they are about the same event.

### Contract/body projection: measured, absent

After the numeric plateau, one non-numeric capability was measured. The set
`tests/gold/contract-body-holdout.tsv` has 14 pairs: 6 Rust function contracts
against bodies, 8 prose mechanism contracts against descriptions, plus two
copular controls. The query is the consistency gate (`is this document
logical?`).

| outcome | count |
| --- | --- |
| exact | 3 (0.214) |
| wrong | 5 |
| refused | 6 (0.429) |

The exact cases are trivial: identical sentences (`the valve is open` twice,
`the sensor reports ...` twice) or a body with no formalizable claim
(`fn add`). Every semantic violation is missed: `difference` vs `a + b`,
`never returns zero` vs `0`, `opens` vs `closes`, LRU vs random eviction,
`open` vs `closed` (the state lexicon has no complementary pair here). The
engine has no contract/body projection, so there is no gate to compare with
the lexical baseline — the baseline is the engine. Recorded as the plateau,
not as a capability.

Caveat: the 14 pairs are authored in this repository, so they are not external
evidence of a capability. A negative on an easy, self-authored set is a lower
bound: the engine cannot do the task even when the examples are chosen to be
small and clear.

### Correction: the contract gate was measured on the wrong path

The 14-pair contract/body set was run through the prose consistency gate
(3/14 exact, 6 refused). That is not the contract gate. The structural gate in
`src/contract.rs` checks `# Safety`/`# Panics` against the body and measures
335 pairs: 262 satisfied, 0 violated, 73 refused. Zero violations in a real
corpus makes precision vacuous; the gate is tested only on crafted unit cases.
The value projection remains absent. The record is corrected in the whitepaper
and mapped in the 2026-11-27 brainstorm.

### Stage 0: the value-contract corpus does not support an integer prover

The mutation falsifier for the existing contract gate is green: 21 crafted
bodies, 21 exact, 0 false accepts, 0 false rejects. The gate now has the
falsifier it lacked.

The value-contract scan found 160 Rust files, 12 doc value candidates, 411
`assert_eq!` candidates, and 90 whose callee is a free function declared in the
same file. Domains of those 90: 51 string-arg, 18 path/method, 21 other, and
**0 with integer literal args and an integer expected value**.

So the corpus exists but not for the i32/bool slice the brainstorm proposed.
The gate did its job: no prover is written until 0d picks a domain from the
actual distribution (mapping arms or string transforms) or a labelled benchmark
is accepted as self-authored evidence.

### Stage 0d: no coverable value slice reaches 30 pairs

The 90 local value assertions were classified by the callee's body shape:

| shape | pairs | functions |
| --- | --- | --- |
| string-transform | 38 | 20 |
| other (methods, paths) | 33 | 15 |
| arithmetic | 12 | 5 |
| literal-map | 7 | 3 |

Under a strict v0 string-operation list (split/join/trim/lowercase/replace/
chars/len/contains, no parse/format/fs/match/fallible call) only **16 pairs /
9 functions** remain, and two of those compare a returned field or method.
The gate is ≥30, so the straight-line value prover is deferred.

The bottleneck is the contract source: docs state shapes and effects, tests
state concrete values over string/method APIs. A prover would need either a
declared contract notation over an authored benchmark (self-authored evidence)
or a real corpus of value postconditions. Neither exists. Recorded as the
plateau.

A rough supplementary scan of the Rust toolchain's library sources finds 313
local call/assert pairs (string-transform 61, other 233, arithmetic 13,
literal-map 6). A permissive v0-string filter leaves 52, but they cluster on
four gimli case-folding functions (`lower`, `upper`, `fold`,
`case_folding_djb_hash`) whose bodies loop over tables. Four functions are not
a breadth corpus, so the external data does not unblock a straight-line IR. It
is retained as the external check for any future prover.

### OxiZ oracle probe: works, but no consumer yet

Installed `oxiz-cli` 0.3.4 (pure Rust, 56 s build). Two hand VCs:

- valid: `x + 1 > x` negated → **unsat**;
- violated: `x > x` negated → **sat** with `(define-fun x () Int 0)`.

The tool is real and gives models, which is exactly what a symbolic contract
probe needs. But the engine has no translator that emits VCs, and the concrete
test asserts are already checked by the tests themselves. Adding a crate now
would be an extra with no consumer. Decision: keep the installed binary and
the recipe, add no dependency; 1d runs it from an ignored test once 1a emits
obligations. The one-logic rule is intact: OxiZ is a measurement, not an answer
path.

### Error contract (`# Errors` → `Result`): a zero-labor corpus

After the value slice collapsed (0 integer-exact pairs; 14 "string" pairs are
mostly fields, Vecs, and variables), the next contract with a real corpus was
the std `# Errors` convention: 172 occurrences in the toolchain, zero in the
repo.

The first law (`# Errors` → bare `Result`) produced four violations, all std
`LockResult` aliases (`Condvar::wait`, `Mutex::lock`, `RwLock::read/write`).
Resolving `type` aliases fixed those. Opening the corpus to `# Errors`-only
docs then produced three more: `OpenOptions::create` (the section describes a
later `open()` call) and `TcpListener::incoming/into_incoming` (the section
describes the iterator's items). Requiring the section to state a return
obligation (`return` plus `error`/`err`) removed them.

Final: 437 pairs, 310 satisfied, 0 violated, 127 refused, precision 1.0,
recall 0.709; 25 mutants, 0 false accepts. The corpus is clean, so the
detector's evidence is the mutants; the law is exact and the refusals are
named. Zero user labor: the section already exists in std docs.

### Path return types: 50 refusals become checked

The `# Errors` law refused 50 pairs with `"return type is not parsed"`: the
return was a path (`io::Result`), and `parse_term` refuses paths to avoid
resolving an external type by name. The fix is a closed table of std result
paths (`io::Result`, `std::io::Result`, `fmt::Result`, `std::fmt::Result`,
`core::fmt::Result`, `thread::Result`, `std::thread::Result`). A path outside
the table refuses; a path ending in `Result` but not in the table refuses as an
unresolved alias; a non-Result path refuses rather than being called a
violation.

| set | before | after |
| --- | --- | --- |
| satisfied | 310 | **360** |
| refused | 127 | **77** |
| recall | 0.709 | **0.824** |
| violated | 0 | 0 |

Mutants grew to 27 (io::Result ok, unknown path, unknown `*Result` alias), all
exact, 0 false accepts/rejects. The added coverage is real; precision remains
vacuous on a clean corpus, so the mutant harness is still the detector
evidence. No new dependency; the table is a row, not a guess.

### 1a feasibility: the 16 "coverable" pairs are 2

The v0-string filter (allowed method names, no parse/fs/match) was too loose.
Classifying the 16 pairs by what the body needs:

| need | pairs |
| --- | --- |
| closure (`|c| …`) | 14 |
| plain method chain | 2 |

The 14 include `sanitize_name` (`chars().map(closure).collect()`),
`compact_quote` (`split_whitespace().collect().join()`, then `format!`), and
`classify`/`detect` (methods and fields on the return). The 2 plain chains are
`pages_of` (`text.split(MARKER).count().max(1)`).

So 1a as specified cannot be built with a small effect IR; it needs a Rust
interpreter for closures, iterators, and `format!`. That is a research program,
not a step, and two pairs are not a consumer. The value prover is blocked on
language semantics, not on the prover or the oracle. Recorded; the scope
decision is A (MIR interpreter), B (external verifier certificates), or C
(pivot to prose mechanisms).

### 1a corpus wiring: 9 exact, 0 mismatches, 81 named refusals

The evaluator is now wired to the corpus harness. For every local
`assert_eq!(callee(literals), literal)` pair it extracts the callee body from
the same file (first definition, so a method overload does not shadow the free
function), binds the parameter names, resolves literal module constants, and
evaluates.

| outcome | pairs |
| --- | --- |
| exact | 9 |
| mismatch | 0 |
| refused | 81 |

The 9 are `kind_name` (4 match arms), `pages_of` (2), `compact_quote` (2), and
`sanitize_name` (1). The refusals are honest: `detect(&root).name` and
`render(...).unwrap()` are not free calls; `val(&solution, …)` has a non-literal
argument; `split_words(...) == vec![…]` has a vector expectation;
`normalize_numbers` is a char loop; `strip_in_book_cue` uses `if let`.

Adding `match`-arm mapping was the high-value extension: 4 pairs, and it
exposed the body-map bug (the method `kind_name(self.kind)` overwrote the free
function). The 40-mutant gate is not yet met: 8 curated body mutants plus the 9
real pairs at 0 mismatch. The scalar subset is exact; the remaining 81 refusals
are a language-surface problem (structs, vecs, enums, loops, calls), not an
evaluator bug.

### Loop surface: `while`, indexing, mutation, Option

`normalize_numbers` needed a real imperative subset, not a chain: `let mut`,
`while`, `chars[i]`, `index += 1`, `out.push(ch)`, `chars.get(i)` with
`is_none_or(|next| …)`, `String::with_capacity`, and `continue`. All were added
with Rust semantics: short-circuit `&&`/`||`, a loop budget, an assignment
statement, a `push` mutation on a string binding, and `Option`/`Some`/`None`.

| outcome | pairs |
| --- | --- |
| exact | 9 -> **14** |
| refused | 81 -> **76** |

The three `normalize_numbers` pairs (decimal comma, grouped thousands,
`1,000,000`) are now exact. Two loop mutants (grouping count, replacement
character) do not reproduce the contract value. The 40-mutant gate remains
open; the 14 real pairs at 0 mismatch are the stronger false-accept evidence.

### Stage 5a seed: one `Spec` for code traces and prose mechanisms

`crates/rheo-reason/src/spec.rs` defines one representation:

- `Span { source, line }`;
- `Effect { kind, subject, relation, object, span }` with `assign`, `guard`,
  `action`, `period`;
- `Spec { claim, effects }`.

`project_code` runs the evaluator and maps its trace to `assign` effects;
`project_prose` parses a mechanism sentence with a closed lexicon (turns/
switches/is switched, opens/closes, stops/starts, evicts, reports, is open/
closed; below/above/exceeds/equals; every second) into `guard`/`action`/
`period` effects. `compare` returns satisfies, violates with the differing
field, or refuses.

| corpus | result |
| --- | --- |
| 8 prose mechanism pairs | **8/8** as expected |
| code evaluator | 14/100 exact, 0 mismatch, 86 refused |

The prose pairs include the two semantic traps: `above` vs `below` in the
thermostat, and LRU vs random eviction. The code and prose sides now share the
`Effect`/`Span` shape, which is the substrate for prose→spec (5b) and
spec→code (5c). The lexicon is deliberately closed; a sentence outside it
refuses.

### Stage 5b: prose → spec, corpus-driven

The prose translator is exercised by the corpus file, not a copied test array:
`crates/rheo-reason/tests/spec_mechanisms.rs` reads the 8 prose rows of
`contract-body-holdout.tsv`, projects each contract and body to a `Spec`, and
compares.

| set | result |
| --- | --- |
| 8 prose corpus pairs | **8/8 exact, 0 wrong, 0 refused** |
| 5 dev cues | **5/5** |

The added cues are `on low/high` (a threshold guard), active and passive
`turns off`/`is switched off`, `every N seconds`, and `starts`/`stops`. Each
decision carries the effect shape and the reason (`guard temperature: lt vs
gt`, `action valve: true vs false`, `action cache: evict least recently used
entry vs evict random entry`). A sentence outside the lexicon refuses.

### Stage 5c: deterministic spec → code, gated by compile and test

`spec::synth` projects a mechanism `Spec` to a Rust function plus a generated
test:

- guard `lt`/`gt`/`eq` -> an `i64` comparison;
- action -> the function/state name (`heater_on`, `valve_closed`,
  `pump_stopped`);
- period -> a `_period() -> u32` function;
- no guard -> a constant (`valve_open() -> bool`) or data function
  (`cache_evict() -> &'static str`).

| gate | result |
| --- | --- |
| unique contracts compiled with `rustc --test` | **6/6** |
| generated tests passed | **6/6** |
| code-spec claim matched the guard sample | **6/6** |
| 8 pairs synthesized from both sides | **8/8** |

The pair comparison is the end-to-end judgment: identical synthesized source
satisfies; a different guard, state, policy, or period violates. The
thermostat `above`/`below`, valve `open`/`closed`, and LRU/random pairs all
land on the violation side. The type choice (`i64`) is declared, not inferred;
a mechanism outside the vocabulary refuses.

### Stage 5d: the round trip, both directions in one representation

`spec::project_code_source` parses a synthesized function back into a `Spec`:
`heater_on` -> target heater, state on; `temperature < setpoint` -> guard
temperature lt setpoint; a string body -> the data action; a `_period` function
-> the period. Comparing it with the prose body via `compare` closes the loop.

| set | result |
| --- | --- |
| 8 mechanism pairs, code spec vs prose body | **8/8 exact, 0 wrong, 0 refused** |
| 6 contracts compiled/tested/claim-checked | 6/6 (5c gate) |
| 8 pairs, synthesized sources | 8/8 (5c gate) |

The round trip caught a real bug: the code spec dropped the sensor's period
effect because `period_source` split on the newline immediately after `{` and
took an empty first segment. The forward direction (synthesis + test) did not
expose it; the reverse comparison did. That is the point of 5d.

### Held-out mechanisms: 9/10, one real ambiguity, fixed

Ten new sentences over the declared cues were measured once through the 5d
round trip (prose contract -> synth -> code spec -> prose body):

| run | exact | wrong | refused |
| --- | --- | --- | --- |
| first | 9 | 0 | 1 |
| after fix | 10 | 0 | 0 |

The refusal was `the lamp is off when the switch is closed`: the action parser
found `is closed` in the condition before `is off` in the main clause and
synthesized `switch_closed`. The action search now excludes the `when|if`
clause: use the text before a trailing condition, or after a fronted
condition's object. The 8 original pairs remain 8/8.

Caveat: the held-out set is now dev-tuned and cannot serve as a clean holdout;
a fresh set is needed for an unbiased estimate. The failure mode (condition
cues shadowing the action) is the kind of thing only a new set exposes.

### VitaminC re-run and miss reclassification (current tree)

    vitaminc: refutes=200 found=75 supports=200 false_positives=0
              precision=1.0000 recall=0.3750

The 125 misses, by cause:

| class | count |
| --- | --- |
| non-numeric | 26 |
| no-shared-key | 77 |
| - no measurement | 38 |
| - entity mismatch | 35 |
| - property mismatch | 4 |
| no topic | 19 |
| shared key, refused | 3 |

The no-measurement 38 was audited: number words and `/100` score phrasing
(`Seven critics`, `less than nine critics`), passive bodies (`Blended was
rated`), attendance, ordinals, release dates, schedules, `about` hedges, and
entity/lexical gaps. It is not one class.

One rule was tried: the copula names the subject of a passive body. It moved
`Blended` from no-measurement to entity mismatch but changed other subjects and
lost three found pairs: **72/200, precision 1.0**. Reverted — the keep rule
requires a recall rise. The external plateau holds at **0.375** with precision
1.0; the remaining classes need entity linking or string similarity, both
outside the project's rules, or a richer semantic corpus.

### Appositive alias, ordinal day, and date bound

A document-internal alias is asserted by the text itself: `Stephen Bruner
( born October 19 , 1984 ) , better known by his stage name Thundercat`. The
alias map is `thundercat -> stephen bruner`; a conflicting assertion drops the
alias. The alias applies to measurement entities and to life-event names.

Two adjacent gaps were required for soundness:

- `18th` is a day; the day parser now strips `st|nd|rd|th`.
- `born after October 18` and `born before October 19` are bounds, not exact
  dates. The event comparison now treats after/before as open intervals, so
  `after 18` vs 19 is consistent and `after 18` vs 18 is a conflict.

| measure | before | after |
| --- | --- | --- |
| found | 75 | **77** |
| false positives | 0 | **0** |
| entity-mismatch | 35 | 35 |
| no-topic | 19 | 17 |

The two new positives are the Thundercat/Bruner born pairs, audited true. The
35 entity mismatches contain no appositive cue, so the rule does not touch
them; typo aliases (`Ramus`/`Rasmus`) remain refused because string similarity
is forbidden. The external recall is now **0.385** with precision 1.0.

### The 35 entity mismatches: no sound rule in this pass

The appositive alias touched none of the 35: those documents assert no alias.
The class is dominated by property-frame and binding failures, e.g. `The Night
Before 's average rating is 6.4/10` vs `with an average rating of 6.3/10`
(property `average` vs `rating`), and `Based on 23 reviews , The Night Before
has a rating` where the noun `reviews` was read as the clause verb and the
subject became `based`.

A narrow fix was tried: a `<number> <plural noun>` token is a count, not the
main verb. Measured **72/200**: entity mismatch 35 -> 31 but no-measurement 38
-> 46, a net loss of five. Reverted. A broader noun filter had already lost
ten. The external plateau with the alias rule is **77/200, 0 false positives**;
the remaining 35 need entity linking or property frames, and string similarity
is forbidden.

### Average-rating frame and possessive topic: 77 -> 79

`with an average rating of 6.3/10` and `The Night Before 's average rating is
of 6.4/10` now project the same property: the first number after `average
rating`, keyed as `average rating/<denominator>`. The claim's entity came from
the possessive, but the topic pass truncated `The Night Before` at `before`
(a preposition) and did not take the possessor; both were fixed: a name is not
cut before a possessive `s`, and a possessive topic uses the possessor.

| measure | before | after |
| --- | --- | --- |
| found | 77 | **79** |
| false positives | 0 | **0** |
| entity mismatch | 35 | 33 |

Both new pairs are `The Night Before` average ratings (6.4 vs 6.3 and the
reverse), audited true. Gold exact, dev2 exact, book 0. The external recall is
now **0.395** with precision 1.0.

### Number-word table: 79 -> 81

A number word from a closed table is the same number as its digits: units,
the tens, and one hyphenated compound (`twenty-three`). Composition beyond
`hundred`/`thousand` is the existing scale word, not the table. An unlisted
spelling (`twenty-first`, `twentythree`) is not a number.

| measure | before | after |
| --- | --- | --- |
| found | 79 | **81** |
| false positives | 0 | **0** |

The two new pairs are `nine critics`/`9 critics` and `eight critics`/`8
critics` on Metacritic scores, both audited true. Gold exact, dev2 exact, book
0 conflicts. External recall is **0.405** with precision 1.0.

### Review-count role: 81 -> 87

A review count is one measure however it is worded. `<bound> N critics
reviewed X` binds the count to X (the object), `X was reviewed by <bound> N
people` uses the clause subject, and `based on N critics` already binds to its
clause subject. A critic's review and a review are one count, merged at
comparison so raw measurements still read as themselves.

Only an explicit bound (`less/more than`, `under/over`, `at most/least`) is a
total; a bare `N critics gave` is existential and refuses.

| measure | first try | after the move | before |
| --- | --- | --- | --- |
| found | 75 | **87** | 81 |
| false positives | 0 | **0** | 0 |

The first attempt renamed `critic` to `review` on the evidence side and broke
six existing pairs. Moving the merge to the comparison made it symmetric.
The six new pairs are review-count bounds (24/24, 23/23, 47/52, 52/47, 76/76,
and the 77-person pair), all audited true. Gold exact, dev2 exact, book 0
conflicts. External recall is **0.435** with precision 1.0.

### Score unit (`N/100`, `N out of 100`): no gain

The denominator was made part of the property key (`score/100`), like
`average rating/10`. Measured **87/200, 0 false positives** — unchanged.

All 14 `/100` REFUTES rows are already found through their review count: the
score is equal or the count bound is the conflict. The two `Seven critics gave
The Night Before a score of less than 58/100` rows need the indirect object
(`The Night Before`) bound from `gave`, not the unit; their counts are
existential and correctly refused. Reverted under the keep rule. The remaining
no-measurement class is subject and role binding, not unit syntax.

### Possessive attribute and audience frame: 87 -> 88

`King Abdullah Sports City 's biggest attendance was over 70,000 people`
now projects property `attendance` (the modifier `biggest` is skipped) and the
evidence `The biggest attendance was 62,241fans` projects the same property
(the attribute before the copula, not the unit noun).

Three adjacent defects had to be fixed for the pair to bind:

- a verb candidate after a copula and a number (`was 62,241 fans`) is a noun
  in the predicate, so the copula ends the clause subject;
- a description is normalized before it binds to the topic;
- a possessive owner continues a capitalized name
  (`King Abdullah | Sports City 's`), so the topic is the full name.

| measure | before | after |
| --- | --- | --- |
| found | 87 | **88** |
| false positives | 0 | **0** |

Both attendance pairs are found. One previously found pair was lost: the
`Chuchu TV` subscriber contradiction matched only because both sides resolved
to the wrong entity `youtube`; the evidence now resolves to `chuchu tv`. The
claim's subject is still `youtube` because `channel` is a noun that is also a
verb lemma inside the name. Net +1. Gold exact, dev2 exact, book 0 conflicts.

### Capitalization-aware verb selector: 88 -> 91

`main_verb` now receives the sentence, so it can see the raw word forms. A noun
between two capitalized name tokens (or a name and its possessive
`s`) is the name's interior, not the clause verb, when a finite verb follows:

- `YouTube channel Chuchu TV is placed` -> `channel` is skipped; `placed` is
  the verb, and the subject is the whole name, so both sides resolve to
  `chuchu tv`.
- `Sports City 's biggest attendance was` -> `sports` is skipped; the copula
  is the clause boundary.

| measure | before | after |
| --- | --- | --- |
| found | 88 | **91** |
| false positives | 0 | **0** |
| book claims | 1906 | 1921 (0 contradictions) |

The three new pairs: `Chuchu TV` 43rd/25M vs 42nd/26M (previously lost) and
two `The Night Before` review bounds (28 vs 30 and vs 26). All audited true; no
pair was lost. Gold exact, dev2 exact, book 0 conflicts. Recall is **0.455**.

### Fronted-participle subject: no gain

`Averaged over 100 critics, the film Paranoia rated under 3.75/10` is already
handled as a subject pattern: `averaged` is a declared fronted marker and
`subject_bounds` ends the subject at the comma. The pair still does not measure,
for two independent reasons:

- the claim's `3.75/10` has no property head: there is no frame (`rated under`
  is a verb, not `has a … of`), and the slash is not a property. The score unit
  alone was already measured as a no-op (87 -> 87).
- the evidence's `3.8/10` binds to `rotten tomatoes`, its clause subject, not to
  the film. Binding it to `paranoia` needs coreference, not a unit.

Making the topic pass comma-aware (`subject_span` via `subject_bounds`) put the
topic at `the` and added no pair; reverted. Measured **91/200, 0 false
positives** before and after. Recorded, not chased.

### Measurement coreference: 91 -> 95

Two bounded referents, no similarity:

- **Fronted adjunct.** The topic pass now uses the comma-aware subject, so
  `On Rotten Tomatoes, it holds a 14 % rating` has the subject `it`, not the
  source. The claim `Blended was rated 14 %` is the only title, so `it` binds
  to `blended`.
- **Discourse title.** A unique sentence-initial capitalized subject
  (`Blended`) is the title a later pronoun binds to. Function words, number
  words, quantifiers, and fronted markers are not titles.

| measure | before | after |
| --- | --- | --- |
| found | 91 | **95** |
| false positives | 0 | **0** |
| entity-mismatch | 33 | 29 |

The four new pairs: `Blended` 14 %/127 vs 128 and 126 critics, and
`The Night Before` 73 % vs 71 %/74 % with 23/24 reviews. All audited true.

A first version also accepted `Based`, `Less`, and number words as titles and
reached 102/200 — but the extra matches bound both sides to the nonsense topic
`based`. Excluding function words and numbers removed them; the honest result
is 95. The Paranoia `3.75/10` row remains unmeasured: the claim's slash score
has no property head, and the evidence's 3.8 binds to the source. Gold exact,
dev2 exact, book 1921 claims, 0 contradictions.

### Code evaluator: refusal classification (14/104 exact)

The local-assert corpus grew to 104 pairs (14 exact, 0 mismatch, 90 refusals).
The named reasons:

| class | count | what it needs |
| --- | --- | --- |
| non-literal argument | 46 | variables, `&x` borrows, enum variants, constructors, floats |
| not a free call | 25 | result `.field` / `.len()` / `.unwrap()` chains |
| non-literal expected | 11 | Option/Exact/enum/tuple constructors |
| body parse | 8 | `if let`, `?`, closures over arrays |

The method-chain class looked like the closed result-access shape, but only one
of its 25 pairs has literal arguments (`forget_entry("shelf").unwrap()`); the
others pass `&solution`, `&root`, `&cursor`, or constructors. Supporting `?`,
integer ranges, and `Some(...)` expected values moved `number_word` and
`extract_year` past their first refusals into `if let` and iterator closures,
and added **zero** exact pairs. Reverted.

The corpus is saturated for a single free call with literal arguments and a
literal expected value. The next exact class requires arrays/iterators and
`if let` in the evaluator, not a result-access shape. Plateau recorded: 14/104
exact, 0 mismatch.

### Scoped evaluator decision: the bar cannot clear

The proposed scope (`if let`, integer-array iteration, `.position`/`.any`
closures) is necessary but not sufficient for the falsifiers:

- `number_word` also needs `rsplit_once` (an Option of a tuple), `as` casts,
  `?`, range `.contains`, and `then_some`.
- `extract_year` also needs `BTreeSet`, a `tokenize` inline, `into_iter` /
  `filter_map`, `collect`, and `parse`.

Both stop at a construct outside the scope, so the target (>=17/104) cannot be
reached by the scoped change. The features were not added; they would have no
consumer. Plateau: **14/104 exact, 0 mismatches**.

**Next capital: a natural-positive contract corpus.** A crude probe of 200
registry files found 39 `# Safety`-on-safe-`fn` candidates (some are doctest
examples; the gate's exact-heading parser would filter those). The gate today
scans the repository and toolchain only, where it reports 0 natural violations,
so the mutant set is the only falsifier. A crates corpus with an audited
positive subset is the next measured step.

### Natural-positive contract corpus: 9 true positives

`RHEO_CONTRACT_EXTRA` points the gate at a file of paths. On 200 crate-registry
files:

| measure | value |
| --- | --- |
| pairs | 774 |
| satisfied | 641 |
| violated | 13 |
| refused | 120 |
| precision | 0.9801 |
| recall | 0.8282 |

Audit of the 13:

- **8 true `# Safety` positives** — `bytes::as_mut_ptr` and seven
  `clifford::new_unchecked`s are safe functions with a `# Safety` contract.
- **1 true `# Errors` positive** — wgpu `create_pipeline_cache` says it
  "returns an error value" but returns `PipelineCache`, not a `Result`.
- **4 false positives** — bitvec `windows`/`chunks`/`chunks_mut`/`rchunks`
  claim `# Panics`; the gate reports no panic in body or callees, but each body
  calls `Windows::new`/`Chunks::new`, whose `assert_ne!` does panic. Callee
  resolution is by bare name and follows a quiet `new`.

The `# Safety` law now has a natural-positive corpus (8/8 audited true) instead
of only mutants. The 4 bitvec rows are the falsifier for path-qualified call
resolution, the next contract-gate fix.

### Crate-scoped call identity: reverted

The bitvec `# Panics` rows followed `Windows::new` into **core's** `Windows`
because type identity was a bare name. Two scopes were tried:

1. **Crate root.** `Type::method` resolves only within the caller's crate.
   The 4 bitvec rows refused, but 4 std rows became false positives:
   `HashMap::reserve`, `HashSet::reserve`, `RwLock::write`, `Once::wait`. Their
   documented panic is in allocation/overflow machinery outside the fragment,
   so the chain resolves to a quiet path.
2. **Crate root + module.** Prefer the caller's file, else a type defined in a
   single file. The same std false positives remain for the same reason.

| corpus | baseline | crate-root |
| --- | --- | --- |
| default | 360 satisfied, 0 violated, 77 refused | 356 satisfied, 3-4 violated, 78-84 refused |
| extra | 641 satisfied, 13 violated, 120 refused | 626-629 satisfied, 9-21 violated, 124-139 refused |

The law is right, but the `# Panics` fragment is not closed: a documented panic
may live in allocation or an ffi callee that the body scan cannot see. The
identity change therefore fails the keep rule (precision must not regress) and
was reverted. Next capital: a closed-world boundary for `# Panics` (refuse when
the chain touches allocation/ffi), or restrict the natural-positive corpus to
`# Safety`/`# Errors`, where all 9 audited positives hold.

### Closed-world `# Panics`: 4 false positives -> 0

A `# Panics` claim is now closed at its **crate root**: `explain` refuses a
callee in another crate instead of following it to a quiet stranger. The
opt-in corpus keeps `# Safety`/`# Errors` by default and includes `# Panics`
only under `RHEO_CONTRACT_PANICS=1`.

| corpus | pairs | satisfied | violated | refused | false positives |
| --- | --- | --- | --- | --- | --- |
| default | 437 | 360 | 0 | 77 | 0 |
| opt-in, restricted | 597 | 505 | 9 | 83 | 0 |
| opt-in, full | 774 | 641 | 9 | 124 | **0** |

The full mode is the falsifier: the 4 bitvec `# Panics` rows (which followed
core's `Windows::new`) now refuse, and no std row becomes a false positive.
The 9 remaining violations are the audited set: 8 `# Safety`-on-safe-`fn`
(bytes, clifford) and 1 `# Errors`-on-non-`Result` (wgpu).

The earlier identity experiment failed because it applied crate scoping to
*type-method resolution* without a closed-world rule for `# Panics`; the
closure belongs to the claim, not to every resolution.

### Second surface: Python `Raises:` (neutrality proof)

`crates/rheo-reason/src/contract_py.rs` is the Python adapter of the same
contract law: a docstring `Raises:` entry must correspond to a raise site in
the body. It reuses `Verdict`/`check`; only the syntax and corpus are Python.

| measure | value |
| --- | --- |
| corpus | 134 stdlib/site-packages files |
| pairs | 227 |
| satisfied | 122 |
| violated | 0 |
| refused | 105 |
| false positives | 0 |

Two audited cases were refused rather than violated: `FindMethodByName` in
google/protobuf (a dict subscript raises `KeyError` implicitly) and a `.pyi`
stub (a declaration, not a body). The pinned unit tests prove the violating
direction with a quiet body, so the adapter is not vacuous.

This is the first measured second surface: the contract law is one, and Rust
is an adapter rather than the subject.

### Spec-loop dogfood: 1 exact, 4 named refusals, 0 wrong

Five rows: four real obligations from the repository (README, archived tasks,
plugin docs) and one declared control.

| row | outcome | class |
| --- | --- | --- |
| `The strict gate turns absence into a failure.` | refused(translate) | lexicon (`turns … into`) |
| `Tests skip when these resources are absent.` | refused(translate) | lexicon (`skip`/`absent`) |
| `The disk floor refuses … when the volume has less free space …` | **exact** (`repair_running`) | temporal-head binding |
| `A leading courtesy is stripped before routing.` | refused(translate) | lexicon (passive `stripped`) |
| `The pump stops when the pressure exceeds the limit.` | **exact** | declared control |

`spec-dogfood: rows=5 exact=2 refused=3 wrong=0`. The control proves the
pipeline (translate → synth → compile → test → project → compare); the four
real obligations name their residual class rather than guessing. The disk-floor
row was closed by `temporal_head`: a temporal clause's pronoun binds to the
main-clause noun, the same coreference law the prose engine uses. The gold stays
8/8; the seed still refuses the three lexical rows. The test pins that a
dogfood row may never synthesize a wrong contract.

### Second prose surface: docs Q&A (3 exact, 3 false, 1 refusal)

A pinned seven-row set over this repository's own docs (`docs_qa`, ignored):

| row | outcome |
| --- | --- |
| `what is the strict gate?` | exact |
| `what does the strict gate do?` | exact (refused: `gate` is not an event kind) |
| `what is the capital of France?` | exact (refused: absent fact) |
| `what does rheo read?` | false (cites the PDF section, not `reads a PDF or text`) |
| `what is the query path?` | false (cites `The lazy/SLG slice`, not `The table is the query path`) |
| `what is the consumer rule?` | false (the quote stops at the physical line) |
| `who is Hydrogen?` | refused (entity not admitted) |

`docs-qa: rows=7 exact=3 false=3 refused=1`. The zero-false rule fails, so no
gate is added. Residual classes: reverse definition (term as copular object),
unbound subject, line-wrap truncation, entity admission. The first two are the
next exact frames; both are law-level, not token-level.

The dogfood's `turns … into` row was not added to the lexicon: the synth has no
transform frame and would emit a constant `gate_turn() -> true`, a wrong
synthesis. The refusal is correct until a transform effect exists.

### Reverse-definition frame: docs Q&A 3 -> 4 exact, false 3 -> 2

`what is the query path?` cited a passage containing the term. The document
asserts `The table is the query path` — an **equative** copula: a definite
subject and a definite object. The reader now answers with the definite
subject (`table`) and cites the sentence, but only when the object is `the X`;
`The film is a comedy` has an indefinite object and remains an example, not a
definition.

| measure | before | after |
| --- | --- | --- |
| docs Q&A exact | 3 | **4** |
| docs Q&A false | 3 | **2** |
| prose gold | exact | exact |
| HTML5 book | 0 contradictions | 0 |
| definition holdout | 20/20 | 20/20 |

The two remaining false rows are the unbound subject (`what does rheo read?`)
and line-wrap truncation (`what is the consumer rule?`), recorded as the next
classes.

### Predicate-subject binding: docs Q&A 4 -> 5 exact

`what does rheo read?` answered with the PDF entity because the question's
subject was never bound. A predicate question now binds the subject to the
document's named subject and cites the sentence where the predicate holds —
but only when that sentence is an **admitted** claim or event. A retraction
removes the row, so the what-if gold (`Mipham summarizes`, retracted) goes back
to `unknown`.

| measure | before | after |
| --- | --- | --- |
| docs Q&A exact | 4 | **5** |
| docs Q&A false | 2 | **1** |
| what-if gold | exact | exact |
| prose gold | exact | exact |

The remaining false row is line-wrap truncation (`what is the consumer rule?`);
the one refusal is entity admission (`Hydrogen`).

### Answer fold, first step: predicate path over admitted rows

`query/requirement.rs` adds `Requirement { subject, predicate, interval,
polarity }` and `fold`, which returns only admitted claims and events. The
predicate question path uses it; the subject binds by a role, or by the
admitted event's own sentence when the parser recorded no agent (the README
writes `` `rheo` reads `` and the event has only `patient: pdf`).

| measure | before | after |
| --- | --- | --- |
| docs Q&A exact | 5 | 5 |
| docs Q&A false | 1 | 1 |
| what-if gold | exact | exact |
| full gate | 1063/0 | 1064/0 |

The remaining false row is the **elaboration-vs-definition** pin: the engine
answers `The consumer rule is relaxed for this goal`, a real copular
definition; the pin expects the next sentence, which elaborates the rule. The
fold did not change the answer. This is a selection question for the definition
projection, not a passage-instead-of-row bug.

The definition and reverse-definition paths still use their own stricter claim
projection; rerouting them through the fold is the next step, with the 20/20
definition gold as the guard.

### Definition projection through the fold; docs Q&A 0 false

`fold_claims` now carries a **pattern** dimension, and `what_is` (forward and
reverse) projects the admitted `definition` claims through it. The head and
reverse filters stay in the definition projection; the fold owns the pattern,
interval, and admission.

The consumer-rule pin was settled honestly: the heading copula defines the
term; the following sentence elaborates it and is support, not the definition.
That is the definition contract, not a tune.

| measure | before | after |
| --- | --- | --- |
| docs Q&A exact | 5 | **6** |
| docs Q&A false | 1 | **0** |
| docs Q&A refused | 1 | 1 (entity admission: `Hydrogen`) |
| definition gold | 20/20 | 20/20 |
| book | 0 contradictions | 0 |

The remaining refusal is a class, not a false answer: the document names
Hydrogen, but the reader does not admit it as an entity.

### Prose entity admission: docs Q&A 6 -> 7 exact

`who is Hydrogen?` on skills.md refused with an error, although the document
asserts the name: `ask the Hydrogen AI model`. A named term the document
capitalizes is now admitted as a **mention** with its cited span, labelled
`named mention, not a definition`; an absent name stays an explicit refusal.
The mention is evidence-bound and is never upgraded.

| measure | before | after |
| --- | --- | --- |
| docs Q&A exact | 6 | **7** |
| docs Q&A false | 0 | 0 |
| docs Q&A refused | 1 | **0** |
| prose gold | exact | exact |
| book | 0 contradictions | 0 |

The same identity law as the contract gate: a name is admitted by an asserted
span, not by a type or a dictionary.

### Scoped evaluator features: plateau confirmed by construction

`code-eval: pairs=104 exact=14 mismatch=0 refused=90` before and after the
analysis. The proposed scope (`if let`, integer-array iteration,
`.position`/`.any`) is necessary but not sufficient:

- `number_word`: `if let`, `iter().position`, `?`, `rsplit_once` (an `Option` of
  a tuple), `then_some`, `as i64`, ranges.
- `extract_year`: `?`, `then_some`, ranges, `BTreeSet`, a `tokenize` inline,
  `filter_map`, `collect`, `parse`.

Implementing only the scope would leave both functions refusing one construct
later, so it cannot reach 17 and would add dead code. Recorded, not shipped.

**Shift.** The external entity class is blocked by the no-string-similarity rule
(typos/aliases). The next honest capital is the spec-loop **transform effect**:
`The strict gate turns absence into a failure` is a mapping, not a boolean
state; the falsifier is that row synthesizing, compiling, testing, and
round-tripping exactly. If the transform frame cannot be made exact, the
plateau is the answer.

### Spec transform effect: `turns X into Y` (dogfood 2 -> 3 exact)

A transform is a mapping, not a state. The IR gains `kind: transform` with the
input in `subject` and the output in `object`; the agent is not part of the
mapping. `The strict gate turns absence into a failure` now translates,
synthesizes `absence_to_failure(bool) -> bool`, compiles, passes its test, and
projects back to the same transform.

| measure | before | after |
| --- | --- | --- |
| spec dogfood exact | 2 | **3** |
| spec dogfood refused | 3 | 2 |
| spec dogfood wrong | 0 | 0 |
| spec gold | 8/8 | 8/8 |
| contracts | 6 compiled/tested/proved | 6 |

The remaining two dogfood refusals are lexical (`skip`/`absent`, passive
`stripped`), not transform failures. The transform row is the falsifier named
last turn; it is now exact.

### Passive transform: dogfood 3 -> 4 exact

`A leading courtesy is stripped before routing` is a passive transform: the
patient is the subject and the participle is the resulting state; the agent is
suppressed. The transform law is the same as the active form.

| measure | before | after |
| --- | --- | --- |
| spec dogfood exact | 3 | **4** |
| spec dogfood refused | 2 | 1 |
| spec dogfood wrong | 0 | 0 |
| spec gold | 8/8 | 8/8 |
| contracts | 6 | 6 |

The passive branch fires only when no guard, action, or transform matched, so
the mechanism gold is untouched. The remaining refusal is lexical:
`Tests skip when these resources are absent` — a conditional action (`skip`
under an absence condition), outside the closed mechanism lexicon.

### Transfer to the HTML5 book: 2 exact, 7 refused, 0 false

The transform/guard law on a document family that did not author the frames
(HTML5 Pocket Reference), nine cue-bearing sentences:

| row | outcome |
| --- | --- |
| `Setting its value to 0 … turns the borders off completely.` | exact (`borders_off`) |
| `When set to hard, … are inserted at the end of lines` | exact (`characters_to_inserted`) |
| `When the dialog element is open …` | refused (no action) |
| `Checkboxes are like on/off switches …` | refused (no mechanism cue) |
| five descriptive sentences | refused (no mechanism cue) |

The transfer exposed two real defects: cue matching was a substring (`is on`
matched `is one`; `turns` would match `returns`), and markup fragments were read
as sentences. Cues are now word-bounded, and fragments are filtered; the false
`it_on` row is gone. Residual class: the book's prose is descriptive, not
mechanism prose, so 7/9 refuse — the frames are lexical, and that is the honest
boundary.

### Fresh transfer: the Go book (1 genuine exact, 5 false mechanisms)

Extraction before measurement: 92 cue-bearing sentences from *The Go
Programming Language*, word-bounded cues, no markup, <= 200 chars; 41 sampled.

`spec-transfer: extracted=92 candidates=41 exact=6 refused=34 wrong=0`

Audit of the six "exact" rows:

| sentence | verdict |
| --- | --- |
| `Create opens a file for writing …` | **genuine** (`create_open`) |
| `// It reports an error if all attempts fail.` | false: comment fragment |
| `It starts all the goroutines …` | false: unbound pronoun subject |
| `… the bug reports start to arrive.` | false: noun `reports`, not the verb |
| `… package starts with package rand …` | false: `starts with`, not `starts` |
| `… it closes the naturals channel` | false: subject `loop`, action on the channel |

Residual class: **cue collision and unbound subjects** — the translator is a
lexical cue table, not a clause frame inventory. A second defect: the
`reports`/`evicts` action carries an object in its relation, but synthesis
keeps only the first word, so the code projection cannot recover it and the
comparison refuses.

The frames do not transfer to a second technical book. The next capital is the
clause-level frame inventory (verb, voice, role), not another lexicon row.

### Clause-level frame inventory: the five false mechanisms become refusals

`cue_is_finite` makes the cue a finite verb: a code fragment (`// It reports`),
a particle predicate (`package starts with`), a noun in a compound (`the bug
reports start`), or an unbound pronoun subject (`It starts the goroutines`) is
not a clause verb. A temporal clause supplies the antecedent (`a repair before
it starts` binds to `repair`); a comma breaks the subordination.

| corpus | before | after |
| --- | --- | --- |
| Go book (41 sampled) | 6 exact, 5 false mechanisms, 34 refused | **2 exact (audited), 0 false, 38 refused** |
| spec dogfood | 4/5 | 4/5 |
| spec gold | 8/8 | 8/8 |
| contracts | 6 | 6 |
| full gate | 1064/0 | 1064/0 |

The two exact rows are genuine (`Create opens a file`; `The Body stream is
closed`). The guard is a clause rule, not a lexicon row, and the gold is
untouched.

### Role inventory attempt: canonical identifiers (reverted)

The 38 Go refusals are dominated by `the mechanisms do not share a subject`,
which is an **identifier mismatch**: the prose subject keeps spaces
(`initialization statement`) while the synthesized name is
`initialization_statement`. Canonicalizing the prose effects with `ident`
turned many refusals into exact rows.

But the transfer then failed the audit rule: noun compounds (`bug reports,
milestones`) became false mechanisms, and the `reports` relation lost its
object through synthesis (`report whether i is non-zero` vs `report`), which
the comparison correctly flagged as **wrong**.

| measure | committed | canonicalized |
| --- | --- | --- |
| Go exact | 2 | many |
| Go false mechanisms | 0 | >0 |
| Go wrong | 0 | 1 |

Reverted under the keep rule. Residual: finish the noun-compound guard, and
carry the `reports`/`evicts` object through synthesis, before canonicalizing.

### Pinned defects fixed; canonical identifiers still fail the audit

Two fixes were kept:

- The `reports`/`evicts` list guard: a cue followed by a comma (`bug reports,
  milestones`) is a noun in a list, not a clause.
- A spaced relation is carried through synthesis: when the body is a guard, the
  function name is `target__relation` and the projection reverses it, so the
  comparison cannot lose the object.

Retrying canonical identifiers then exposed a different residual: cues inside a
prepositional phrase (`of bug reports`), across a coordination (`and reports`),
or in a subordinate clause (`before the loop starts`) became false mechanisms,
and a hyphen (`non-zero`/`non zero`) produced one wrong comparison. The
canonicalization was reverted again; the clause guard is not yet a role
inventory.

Current: Go transfer **2/41 audited, 0 false, 0 wrong**; dogfood 4/5; gold 8/8;
contracts 6; full gate 1064/0.

### PP/coordination guard kept; canonical retry still false

The role guard now rejects a cue inside a prepositional phrase (`the list of
bug reports`) and across an immediate coordination (`the value, and reports`).
Gold, dogfood, and the two audited transfer rows hold.

Retrying canonical identifiers with the guard: 11 exact, but 7 false
mechanisms and one hyphen wrong:

- `is on` + PP complement (`the emphasis is on the concrete types`),
- an appositive (`IsNotExist, shown below, reports …`),
- coordination beyond the immediate word (`and finally closes`),
- a long-NP transform (`turns all goroutines created after cancellation into no-ops`),
- relative/subordinate clauses (`which happens before … starts`,
  `until the channel is closed`, `before the loop starts`),
- `non-zero` vs `non zero`.

Reverted. The residual is the full role binder, not the identifier encoding.

Current: Go transfer 2/41 audited, 0 false, 0 wrong; dogfood 4/5; gold 8/8;
contracts 6; gate 1064/0.

### Second role-guard slice; canonicalization still blocked

Kept (no gold regression): `is on`/`is off` + determiner is a copula + PP, not
the state predicate; coordination is rejected two tokens back; an `-ly` adverb
before the cue breaks adjacency; a quantifier is skipped when reading a
transform's input head; a hyphen in an object relation is normalized.

Retrying canonical identifiers: 9 exact, 0 wrong, but still false mechanisms
(a long-NP transform name, a `func` fragment with a comment, and
coordination/appositive edges). Reverted a third time.

Current: Go transfer 2/41 audited, 0 false, 0 wrong; dogfood 4/5; gold 8/8;
contracts 6; full gate 1064/0.

The pattern is now explicit: every guard slice reduces the false set, and the
canonicalization becomes safe only when the fragment and long-NP rules land.

### Canonical identifiers kept after the fourth retry

The two named blockers landed:

- a sentence beginning with a code fragment (`//`, `func `, `type `, …) is not
  a prose mechanism sentence; the whole projection refuses;
- a transform takes the head of its input NP (`all goroutines created after
  cancellation` -> `goroutines`; `no-ops` for the output).

With those, canonical identifiers finally pass the audit:

| corpus | before | after |
| --- | --- | --- |
| Go (41 sampled) | 2 exact | **8 exact, 0 false, 0 wrong** (all 8 audited) |
| HTML5 (3) | 1 exact | 1 exact, 2 refused (a recall trade) |
| dogfood | 4/5 | 4/5 |
| gold | 8/8 | 8/8 |
| contracts | 6 | 6 |
| full gate | 1064/0 | 1064/0 |

The audited Go rows are genuine: `stream_to_closed`, `range_loop_running`,
`create_open`, `normal_execution_stopped`, `goroutines_to_no_ops`,
`list_tool_report`, `go_test_report`, `so_fmt_open`. The two original audited
rows are kept. The HTML5 passive row (`… are inserted …`) now refuses because
its mechanism sits in a `when` clause; that is conservative, not a false answer.

### Descriptive predicate: a claim, not a program

`X is/are Y` and `X has Y` now project to a `predicate` effect (canonical
identifiers). The passive transform takes precedence (`is closed` is a state
change, not a copula), and `synth` refuses a predicate-only spec by name:
`a predicate is a claim, not a program`. A unit test pins it.

| measure | before | after |
| --- | --- | --- |
| Go transfer | 8 exact, 0 false, 0 wrong | **8 exact, 0 false, 0 wrong** |
| Go refusals | 32 | 32 (now named at synth) |
| dogfood | 4/5 | 4/5 |
| gold | 8/8 | 8/8 |
| contracts | 6 | 6 |
| full gate | 1064/0 | 1065/0 |

The descriptive rows are now recognized as claims; they do not become programs.
That is the category boundary the Go transfer exposed, and it is measured
rather than papered over.

### Second prose family: decision notes (4/6 exact, 0 false)

Six unedited rows from `docs/decisions` were added to the docs Q&A harness
before measuring.

| question | outcome |
| --- | --- |
| `what is the materialized closure?` | exact |
| `what are ground queries?` | exact |
| `what is the matrix verb?` | exact |
| `what does serve stop send?` | refused (no admitted claim for `send`) |
| `what does the library directory hold?` | refused (no admitted claim for `hold`) |
| `what is the capital of France?` | exact refusal (absent fact) |

`docs-qa: rows=13 exact=11 false=0 refused=2`. The two refusals are the
predicate path's boundary: it cites only admitted claims, and these verbs have
no admitted claim. No false answers. The reader's prose laws transfer to a
second technical family for definitions and refusals; predicate answers depend
on the graph's admission coverage.

### Predicate occurrence fallback: closes the rows, breaks retraction

A query-side fallback cited the raw sentence when no admitted claim matched the
predicate. Both decision-note rows became exact (`what does serve stop send?`,
`what does the library directory hold?`), docs Q&A 13/13 — but the what-if gold
failed: `What does Mipham summarize?` returned `answer` after the `summarize`
event was retracted, because the raw sentence is still in the document and
cannot be retracted.

Reverted. The two refusals are a **graph admission** problem: the clause parser
must admit `send`/`hold` claims so a retraction removes them. The predicate path
stays admitted-claim-only; docs Q&A 11/13, 0 false, 2 refused; what-if exact.

This is the soundness boundary in miniature: an occurrence is not a claim, and
a claim is what a retraction can remove.

### Graph predicate admission: blanket fallback regresses the Go gold

A graph-level fallback admitted a `predicate` claim for every sentence with a
finite verb and a short subject. Results:

- the two docs rows still refused (the predicate path did not answer them);
- the Go Ch.2 extractor gold failed on the precision gate: extra claims lower
  precision.

Reverted; gold/book and the full gate are green. Admission must be scoped to
the pattern grammar or gated on an admitted entity; a blanket clause fallback
trades precision for nothing. The two refusals remain, with the cause now at
the pattern-grammar/admitted-subject boundary, not the reader.

### Diagnosis: the two docs refusals are correct or grammar-level

Debug of the graph and the predicate handler:

- `docs/decisions/0104`: the sentence is `The library directory **stays** pure
  content`, not `holds`. The `plain files` sentence's subject is the **path**.
  The reader's refusal is therefore correct: the document does not assert
  `hold(library directory, plain files)`; the expected answer is an inference
  across two sentences (the path is the library directory) — a coreference
  step, not an admission gap.
- `docs/decisions/0121`: the backticked command subject produces no parse, and
  the predicate handler is not reached for the question shape. Extending the
  pattern grammar is the scoped fix; a blanket clause fallback regressed the Go
  extractor gold (precision), so the rule must be pattern-scoped.

No code change shipped; docs Q&A 11/13, 0 false; what-if exact; full gate
1065/0.

### Library row re-pinned; semicolon grammar reverted

The library-directory row is re-pinned as a **correct refusal**: the document
asserts `The library directory stays pure content`, and the `plain files`
sentence's subject is the path. Docs Q&A: **12 exact, 0 false, 1 refused**.

Admitting independent semicolon clauses by distinct subjects did not close
`what does serve stop send?` and failed the Go Ch.2 extractor precision gate.
Reverted. The last refusal is pattern-grammar scope for a command subject, with
the extractor gold as the guard.

### Backticked command subject: 13/13, 0 false

The last docs refusal was a command subject with a space (`serve stop`) in a
sentence with several active clauses. The admission rule is scoped to the
source: a clause is admitted alongside others only when its subject appears
backticked and has no determiner. The Go book's compounds are not backticked,
so they are not admitted.

| measure | before | after |
| --- | --- | --- |
| docs Q&A | 12 exact, 1 refused | **13 exact, 0 false, 0 refused** |
| Go Ch.2 extractor gold | pass | pass |
| what-if retraction gold | pass | pass |
| gold / book | exact / 0 | exact / 0 |
| full gate | 1065/0 | 1065/0 |

The rule is a source-span condition, not a lexicon row: the backtick is the
document's own declaration that the token is code-like.

### Compound definition: search the head, label the degradation

Reported: `What is Rheo philosophy?` over the whitepaper answered
`unknown: no cited passage in any of 18 documents (coverage 18/18)`.

Cause: the question term is the compound `rheo philosophy`. The whitepaper
never uses that phrase; it states `The partitions are the whole philosophy`.
The definition-claim path searches the name with the category required, but the
passage fallback searched only the literal phrase, so it found nothing and the
scope reported no witness.

Fix: the fallback now tries the full phrase, the name constrained by the
category (`Rust is a … language`), then the bare head (`philosophy`). A
citation under a part is labelled `cited under …`, never presented as a
definition of the whole.

| measure | before | after |
| --- | --- | --- |
| `what is rheo philosophy?` (whitepaper) | reported: `unknown: no cited passage` | cites the philosophy passage |
| scope `docs/*.md` | not measured before | `philosophy — passages (3 cited, 9/9)` |
| docs Q&A | 13 exact, 0 false, 1 refused | **14 exact, 0 false, 0 refused** |

### Fronted-participle adjunct: sound, but no recall gain

A sentence-initial `-ed`/`-ing` participle followed by a preposition and a comma
(`Headquartered in Melville, …`, `Averaged over 100 critics, …`) was treated as
the subject. The adjunct law fixed the measurement entity.

Two measured steps:

| version | VitaminC | guard |
| --- | --- | --- |
| reject a non-content word after the comma | 93 found | lost 2 pairs and the pronoun-topic gold |
| admit pronouns (`it`, `she`) | **95 found, 0 false positives** | golds green |

The law is correct but net-neutral on the corpus: the remaining misses are
entity mismatch (29), numeric comparison without a shared key (57), and
non-numeric refutations (26), none of which subject binding touches. Reverted
per the bar (recall must exceed 95). The diagnosis stands for a later step:
compare approximate bounds and resolve entities, or refuse.

### Service attachment: an inlined document wins

Reported: `What is Rheo?` with `docs/whitepaper.md` attached answered
`unknown: no cited passage in any of 18 documents (coverage 18/18)`.

Cause: the OpenAI service saw no `Attached document(s):` marker and no `file`
part, so `documents` was empty and the configured `books` library (18 documents)
answered. The inlined whitepaper also passed through the soft-fact extractor,
which consumed the prompt and left the reader an empty question.

Fix: an inlined document is a headed block of at least 400 characters with a
short leading or trailing question line. It is registered as `attached.md`, wins
over the library reader, and soft facts are extracted from the prompt only.

| path | before | after |
| --- | --- | --- |
| inlined whitepaper, `what is rheo` | `no cited passage in 18 documents` | `passages: rheo` from the whitepaper |
| soft-fact pass | `reader: empty question` | question preserved |

The `file`-part path already worked end to end; the regression covered the
inline form only.

### External prose: 95 is the sound ceiling for this corpus

The committed tree measures:

```
vitaminc: refutes=200 found=95 supports=200 false_positives=0 precision=1.0000
```

The 105 misses are not a single defect:

| class | count | shape |
| --- | --- | --- |
| entity mismatch | 29 | `Ramus`/`Rasmus` typo, `A-Gon` alias, `Thundercat`/`Stephen Bruner` |
| numeric, no shared key | 57 | `rating` vs `average rating/10`, aggregator vs film, fronted adjunct |
| non-numeric | 26 | subjective (`diverse` vs `mixed`) or compatible |
| property mismatch | 2 | measured property not identical |

Two laws were candidates:

- **Approximate bound**: exactly one REFUTES (`less than 14,000` vs `about
  15,000`) and one SUPPORTS (`more than 14,000` vs `about 15,000`). Rejecting
  the first while accepting the second needs a tolerance below ~7%; that is a
  label fit, not a law.
- **Fronted participle**: fixed the measurement entity, measured the same 95,
  reverted.

Some misses are genuine contradictions blocked by binding (the PS3/360 fps
pair, the Arsenal `less than 18` vs `eighteen` pair), so the ceiling is not
absolute: it is the ceiling for sound admissions at this fragment. Further
recall requires entity resolution, property semantics, or a tolerance, each of
which trades the 1.0 precision guarantee. Recorded as a boundary.

### Restart kept defaults, not the live flags

`rheo serve restart` with no arguments called `start(&[])`, so every flag not
repeated on the restart line was lost. The rebuilt service came back without
`--reader books` and refused prose prompts.

`restart` now reads `/proc/<pid>/cmdline` for the live service, inherits the
arguments after `run`, and appends the caller's flags (last occurrence wins).
Verified on the running service: the new pid still carries `--reader books`, and
the inlined-whitepaper `what is rheo` request answers with a whitepaper passage.

### The session context was answering the question

After the service restart, `What is Rheo?` cited `AGENTS.md` and the environment
preamble. The inline-document detector ran on every message, so the system
prompt — a long headed block — became `attached.md` and won over the real
attachment.

Inline detection is now user-message-only. Explicit `file` parts and the
`Attached document(s):` marker still apply everywhere.

The citation was also a package table. Leading with the subject sentence
(`Rheo performs one act …`) and relaxing the quoted-passage check for
definition questions was tried and reverted: that sentence is hedged (`may
lose`), the support profile correctly rejects it, and the relaxed check broke
`a_passage_without_supported_evidence_abstains`. The supported table stays; the
law is not weakened for a prettier quote.

| path | before | after |
| --- | --- | --- |
| system context + whitepaper | cites `AGENTS.md` / environment | cites the whitepaper |
| `what is rheo` | package table | package table (subject sentence refused by the profile) |
| Bohm gold / docs Q&A | pass / 14 | pass / 14 |

### A later turn lost the attachment

A conversation that uploaded the whitepaper, then asked `What is Rheo?` without
resending it, fell back to the 18-book library: the service only scanned the
current request, and the client had dropped the file part.

The service now keeps the last explicit attachments in memory and reuses them
when a request carries none; a new attachment replaces the set. Verified:

| turn | request | answer |
| --- | --- | --- |
| 1 | whitepaper + `What is Rheo?` | whitepaper passage |
| 2 | `What is Rheo?` only | whitepaper passage (not the 18 books) |

### Definition quality: prose part, main clause, subject

`what is rheo` cited the package table. Three sound laws fixed it without a
`Rheo`-specific row:

1. **A passage is its prose part.** Table rows and fenced blocks are removed
   before the term is matched; a term only in a table is a mention of the
   table, not of the text. This rejects both the package table and the data-flow
   diagram.
2. **Support evaluates the main clause** (before `: ` or `; `). `Rheo performs
   one act …: … it may lose` is admissible (the hedge is subordinate);
   `Observation never upgrades.` still abstains (main-clause negation).
3. **A single-word term is case-insensitive and cited at its subject.** `Rheo`
   matches `Rheo`, and the answer leads with `Rheo performs one act …`.

A first attempt rejected any sentence containing a code fence, which also
rejected `Tests skip … The strict gate turns absence into a failure:` because a
code block preceded it. The prose-part rule replaced that over-broad filter.

| measure | before | after |
| --- | --- | --- |
| `what is rheo` | package table | `Rheo performs one act …` |
| `what is the strict gate?` | passage | `turns absence into a failure` |
| docs Q&A | 14/14 | 14/14 |
| Bohm gold / support guard | pass / pass | pass / pass |

### A definition is more than its first sentence

`what is rheo` cited `Rheo performs one act …`, which introduces *three kinds of
artifact* without naming them. The next sentence resolves it: `The artifact is
logic, code, or prose; the act is the same.`

The subject answer now carries **one continuation** when the next sentence
starts with `The <head>` and `<head>` occurs in the defining sentence (at most
40 words). The quote leads at the prose line (the Markdown heading is dropped).

| measure | before | after |
| --- | --- | --- |
| `what is rheo` | purpose sentence only | purpose + `The artifact is logic, code, or prose` |
| docs Q&A / Bohm / support guard | 14 / pass / pass | 14 / pass / pass |

### Attachment memory did not survive a restart

`What is Rheo?` with no attachment fell back to the 18 books again after the
service restarted: the last-documents memory was in RAM only, and the client
does not resend the file part.

The last explicit attachments are now written to
`<state>/cache/last-documents.json` and loaded on startup. Verified with a real
restart:

| step | result |
| --- | --- |
| upload whitepaper + `What is Rheo?` | answer; `last-documents.json` written |
| restart the service | memory loaded from disk |
| `What is Rheo?`, no attachment | whitepaper passage, not the 18 books |

`uploads/` is user data written under the workspace root; it is now gitignored
and no longer removed by housekeeping.

### Boolean state guard: dogfood 5/5

`Tests skip when these resources are absent.` was a predicate refusal. The
sentence is a mechanism: a boolean state guard and an action.

- Prose: guard `(resources, absent)` + action `(tests, skip)`.
- Synth: `pub fn tests_skip(resources: bool) -> bool { !resources }`, both
  truth values tested.
- Projection: `!resources` -> the same guard; a bare `resources` would be
  `present`.
- The state table is closed: `absent`, `present`.

The first projection treated the constant body `true` as a bare present guard,
which refused the previously exact disk-floor row. Excluding the boolean
literals restored it.

| measure | before | after |
| --- | --- | --- |
| spec dogfood | 4/5, 1 refused | **5/5, 0 wrong** |
| Go transfer | 8/41, 0 wrong | 8/41, 0 wrong |
| spec gold / contracts | 8/8 / 6 | 8/8 / 6 |

### Evaluator: the refusals are context, not expressions

The 104-pair value-contract corpus:

```
code-eval: pairs=104 exact=14 mismatch=0 refused=90
refusal-class: non-literal-argument count=46
refusal-class: not-a-free-call count=25
refusal-class: other count=19
```

The 46 non-literal arguments are locals and enum variants (`&solution`,
`Formality::Thanks`); evaluating them needs fixtures or a struct/enum model, not
a new operator. The 25 method postconditions (`.len()`, `.chars().count()`,
`.name`, `.unwrap()`) need a value model for structs and `Option`. The
straight-line evaluator over literal arguments is at its sound ceiling for this
corpus. No harness wrapper was added: it would raise the metric without adding
a product law.

### Unit enum values: exact 14 -> 15

A unit enum variant is a value, not a local. `Formality::Thanks` parses as
`Value::Enum("Formality::Thanks")`; a `match` pattern `Formality::Thanks` is the
same path, so the arm is selected by identity.

| measure | before | after |
| --- | --- | --- |
| evaluator exact | 14 | **15** |
| mismatch | 0 | 0 |
| non-literal-argument | 46 | 45 |

The remaining 45 are locals (`&solution`, `&root`) and method postconditions
(`.len()`, `.name`, `.unwrap()`). A declared fixture table for `solution` would
fit the corpus, not a law; the struct/`Option` value model is the next real
capability, not a wrapper.

### Spec → prose: the return half of the IR

`render_prose(spec)` inverts `project_prose` for the declared effects:

- state guard: `the tests skip when the resources are absent.`
- numeric guard: `the pump stops when the pressure is above the limit.`
- transform: `the mechanism turns absence into failure.` (the agent is not in a
  transform, so the prose names a declared generic agent)
- period: `… every 2 seconds.`
- no cue: `Err("no prose cue for action `hover`")`.

The falsifier is the round trip:

```
project_prose -> render_prose -> project_prose -> compare == Satisfies
```

| corpus | result |
| --- | --- |
| spec dogfood | 5/5, 0 wrong |
| spec gold pairs | 8/8, 0 wrong |
| unit set (pump, strict gate, courtesy, repair, guards, period) | pass |
| unknown action | refuses |

The first transform render (`absence turns into failure`) failed to reparse: the
parser reads the object after `turns`, so the sentence needs an agent before it.
The declared generic agent is the honest projection of a spec that dropped the
agent.

### Held-out render and a comparison question

The Spec→prose renderer on the **Go book** (not the authored rows):

```
spec-transfer: exact=8 refused=32 wrong=0 render_exact=8 render_refused=0 render_wrong=0
```

The first run was `render_wrong=1`: `goroutines -> no_ops` rendered `no ops`,
and the parser's NP head took `no`. A canonical multiword transform field is one
compound, rendered hyphenated (`no-ops`); the round trip is then exact.

`how is distinction different to flux?` was refused as `no attested event kind`.
A comparison shape now cites the clauses carrying both terms:

```
question: how is distinction different to flux?
passages: distinction
  - distinction — p1 — "A fact is a distinction; a rule is its flux"
note: a contrast from the text, not a definition
```

No both-term sentence refuses by name. Docs Q&A: 15 rows, 15 exact.

### A code request is not a document question

`Code a rust web server that returns a static hello world page` was refused as
`no attested event kind for page`: the service had a reader and read the prompt
as prose.

The typed construction grammar has a closed goal set (HTML/Markdown lists and
elements, a Rust function over a text/HTML/Markdown body, text). A creation
request outside it now refuses by name, before the reader:

```
construction: `Code a rust web server …` is outside the typed goal set (…);
a web server is a multi-file artifact. Name a supported artifact or ask for a plan.
```

No web-server template was added. The refusal is the honest boundary; a
template would fit one prompt, not a law.

### Feature request → checked function → explanation

The forward half of the north star, measured:

```
add a function [named X] that <mechanism>
  -> project_request  (imperative wrapper + mechanism law)
  -> synth            (function + generated test)
  -> render_prose     (the explanation)
```

| request | name | result |
| --- | --- | --- |
| skip the tests when resources are absent | `tests_skip` | compiles, test passes, explanation round-trips |
| start the count when pressure is below 10 | `count_start` | compiles, test passes, round-trips |
| stop the pump when pressure exceeds the limit | `pump_stop` | compiles, test passes, round-trips |

3/3, 0 wrong. The requested name replaces the synthesized one. A request outside
the mechanism law refuses. The file insert through the LSP mutation path is not
yet joined; that is the next capability, and a wrong insert must be a failure.

### Feature request → guarded LSP insert: 3/3, 0 wrong

The request loop is joined to the existing LSP mutation:

```
add a function <name> that <mechanism> to <file>
  -> request_loop (function + generated test + claim)
  -> lsp_request (the quoted-source clause `add a function "…" to file`)
  -> plan_create (duplicate top-level name refuses)
  -> cargo check, then cargo test
```

Measured on fresh crates, one per request:

| request | result |
| --- | --- |
| start the count when pressure is below 10 | inserted, generated test passed |
| stop the pump when pressure exceeds the limit | inserted, generated test passed |
| skip the tests when resources are absent | inserted, generated test passed |

3/3 exact, 0 wrong; each printed `claim: the …`. The numeric threshold is a
literal (`pressure < 10`); a named threshold is a parameter. The first version
parameterized `10` as `v_10` and explained it as “v 10”; that was wrong and is
fixed.

### Held-out request transfer on the Go book

The eight Go mechanism rows, wrapped as `add a function that <sentence> to
src/lib.rs` and run in fresh crates:

```
go-request-join: rows=8 exact=6 refused=2 wrong=0
```

The six exact rows insert, compile, and pass the generated test (Body stream
closed, range loop, Create opens, execution stops, goroutines to no-ops, fmt
opens). The two refusals are the **data-report** functions (`go list reports
information`, `go test reports the mean time`): their generated source contains
a string literal, and the quoted-source mutation has no escape for an embedded
quote. The refusal is now named instead of a parse error:

```
refused: a data function contains a string literal; the quoted-source insert cannot carry it
```

0 wrong. The next capability is either an escaped/encoded quoted source (to
convert the two refusals) or the evaluator value model.

### Escaped quoted source: the held-out transfer is 8/8

The quoted-source parser ended a source at the first `"`, so a data function
with a string literal could not be inserted. `quoted_span_with_index` now
honors backslash escapes and unescapes the captured source; `lsp_request`
escapes `\` and `"`.

| measure | before | after |
| --- | --- | --- |
| Go held-out requests | 6 exact, 2 named refusals | **8/8 exact, 0 wrong** |
| data-report insert | refused | inserted, generated test passes |
| parser unit test | none | `a_quoted_source_carries_escaped_quotes` |

Both data rows (`go list reports information`, `go test reports the mean time`)
insert and pass their generated tests in fresh crates. 0 wrong.

### Causal report: a negative-existence guard and a conditional string

The Go rows `If the compiler finds no declaration, it reports an ‘undeclared
name’ error` and `If the item wasn’t found, it reports an error` are mechanisms,
not claims:

- guard: the absent thing (`declaration`, `item`);
- action: `report <error>`, with the pronoun `it` bound to the condition's
  subject (`compiler`, `item`);
- synth: `pub fn compiler__report_undeclared(declaration: bool) -> &'static str
  { if !declaration { "undeclared" } else { "" } }`;
- projection: balanced-brace body scan + conditional parse back to the same
  guard/action.

| measure | result |
| --- | --- |
| unit round trip | `Satisfies` on both rows |
| request → LSP insert → cargo test | **2/2 exact, 0 wrong** |
| dogfood / spec gold | 5/5 / 8/8 |

The first projection failed because `project_code_source` stopped at the first
inner `}`; the balanced scan fixed it. The first error parse took the article
`an`; articles are skipped to the content head.

### Code → prose on the workspace's own functions

The first control-flow projection over real bodies:

```
`<name>` returns `<then>` when `<cond>`; otherwise `<else>`.
```

The body must be one `if`/`else`; the condition and outcomes are read verbatim
with a balanced-brace scan. The corpus is the workspace's `crates/*/src`
functions, which did not author the projection.

```
code-prose: exact=15 refused=4854 wrong=0
```

Examples: `gcd` (`a.max(1)` when `b == 0`, else `gcd(b, a % b)`),
`detect_sense` (Minimize on the cue list, else Maximize), `attach_hint`,
`float`. The 4,854 refusals are the shape boundary (loops, multiple
statements, nested blocks), named by refusal, not guessed. 0 wrong.

### Code → prose: early return and match

The single-if projection gained two shapes:

- **early return**: `if <cond> { return <A>; } <B>` -> "returns `A` when `cond`;
  otherwise `B`";
- **match**: literal/unit patterns with one-expression arms -> "returns `E1`
  when `x` is `P1`; …; otherwise `E2`".

Guards, block arms, nested blocks, and trailing steps refuse. The held-out
workspace corpus moved from 15 to **115 exact, 0 wrong** (4,759 shape refusals).

### Code → prose: guard chains

Two or more early-return guards followed by a tail now explain as a chain:
`if x > 10 { return 3; } if x > 5 { return 2; } 1` -> "returns `3` when `x > 10`;
returns `2` when `x > 5`; otherwise `1`". The condition keeps the `if` prefix
out (a test caught it). Held-out workspace corpus: **127 exact, 0 wrong**.

### Code → prose: let bindings

Simple leading `let <name>[: type] = <expr>;` bindings now prefix the
explanation: "binds `y` to `x + 1`; returns `3` when `y > 10`; otherwise `1`".
A destructuring or multi-statement binding refuses. The faithfulness check now
requires **every** backticked part to be a substring of the function, not only
the first four.

Held-out workspace corpus: 127 -> **306 exact, 0 wrong**, 4,575 refused.

### Code → prose: an accumulating loop

`for <p> in <xs> { <acc> += <e>; } <acc>` now explains: "for each `p` in `xs`,
adds `e` to `acc`; returns `acc`". `push`/`extend`/`=` updates are named;
a multi-statement body or a guarded loop refuses.

Held-out workspace corpus: 306 -> **315 exact, 0 wrong**, 4,569 refused. The
gain is small because most real loops carry branches or several statements.

### Code → prose: a guarded loop branch

`for <p> in <xs> { if <c> { <acc> += <e>; } } <acc>` explains: "for each `p` in
`xs`, when `c`, adds `e` to `acc`; returns `acc`". An else, a second statement,
or a nested block refuses.

Held-out workspace corpus: 315 -> **322 exact, 0 wrong**, 4,564 refused. The
gain is small: most branched loops carry more than one statement.

### Code → prose: statement sequences

A body that is a leading binding plus a sequence of expression statements and a
tail now explains verbatim: "binds `y` to `f(x)`; then `g(y)`; returns `h(y)`".
Top-level `;` splitting respects brackets and strings; a control block or an
interleaved `let` refuses. The prose verb is `then`; no effect is invented.

Held-out workspace corpus: 322 -> **775 exact, 0 wrong**, 4,115 refused. This is
the largest single gain in the code→prose seed and it is still a syntactic
projection, not semantic understanding.

### Code → prose: multi-statement loop bodies

A loop body with several non-control statements now explains each verbatim:
"for each `x` in `xs`; then `sum += x`; then `count += 1`; returns `sum + count`".
An inner control block or `let` refuses.

Held-out workspace corpus: 775 -> **784 exact, 0 wrong**, 4,108 refused. The
gain is 9: the syntactic seed is at its boundary; most remaining bodies carry
control flow or bindings inside the loop.

### A static Rust web server as a declared artifact

The typed construction gained one server target:

```
code a rust web server that returns a static hello world page
  -> Goal::RustServer { page: "hello world" }
  -> Rust::Server
  -> src/main.rs: std::net listener, static HTML, response() test,
     and a live GET / test on 127.0.0.1:0
```

Measured:

| check | result |
| --- | --- |
| generated project `cargo test` | 2/2 passed |
| live `curl http://127.0.0.1:8080/` | `<h1>Hello, world!</h1>` |
| service prompt | returns the generated code |
| routes/state/non-page | refuses by name |

This is a declared template with a test, not general code synthesis. The
boundary is explicit.

### Language-neutral prose folds: the undivided chapter

The held-out Bohm/Hiley chapter exposed surface laws, not Rust syntax:

- a comparison matches **content words** (`the implicate order` vs
  `implicate and explicate orders`), with plural and apostrophe normalization;
- a **line-break hyphen** is a continuation (`holo-\nmovement`), so the support
  mention finds `holomovement`;
- a **naming clause** defines its object (`we call this ground the holo-
  movement`), so the definition cites it even though the page ranking kept a
  longer elaboration.

```
book-qa: rows=3 exact=3 refused=0 wrong=0
docs-qa: 15/15; comparison-transfer (Go): 4/4; Bohm gold: pass
```

The first naming cue set was too broad and regressed the Bohm `beables` row;
removing the bare `called ` restored the gold.

### Eight held-out book rows; an action is not a definition

The undivided chapter set now has eight rows, measured with the real support
profile:

```
book-qa: rows=8 exact=8 refused=0 wrong=0
```

Rows: comparison, explicate order, holomovement (naming), quantum potential,
beables (refused by the support tier), wave function, absent fact (refused),
copula counter-question (refused).

The wave-function row exposed a defect: `this wave function defines the
projection operator` was read as `wave function = defines …`. `define*` was in
the definition verbs; a definition is a copula or a naming, not a transitive
action. Removing it makes the sentence a passage, not a definition. The Bohm
gold and docs Q&A stay green.

### Copula counter-question: the contrast, not an event kind

`is the implicate order explicate?` failed as `no attested explicate event`.
A copula question now consults the contrast claims:

- the subject's content words must be **adjacent** and followed by a copula
  (`the implicate order is …`), so the page header `Quantum theory and the
  implicate order 361` and the section title are not claims;
- the predicate must occur in the sentence;
- the answer cites the contrast and states that the document does not assert
  `the implicate order is explicate`.

Held-out book set: **8/8 exact, 0 wrong** (docs 15/15, Go comparison 4/4, Bohm
gold pass).

### Block then tail, and a page marker that closes the phrase

Two language-neutral surface laws, both measured:

- a guarded or iterated block followed by a tail now explains, with every step
  quoted verbatim (`if x { a(); b(); } else { c(); } d()` →
  ``when `x`, then `a()`, then `b()`; otherwise `c()`; returns `d()` ``); a
  nested block, binding, or `else if` refuses;
- `code a rust web server that returns a static hello cats on the page`
  rendered `<h1>Hello Cats On The</h1>`: the parser stripped ` page` as the
  target noun. A suffix is a type marker only when the remainder can head a
  noun phrase; a phrase ending in a determiner (`the`) keeps `page` as content.

```
code-prose: exact=805 refused=4117 wrong=0   (was 784 exact)
web server: <h1>Hello Cats On The Page</h1>   (exact prompt test)
```

### Block then tail, and a page marker that closes the phrase

Two language-neutral surface laws, both measured:

- a guarded or iterated block followed by a tail now explains, with every step
  quoted verbatim (`if x { a(); b(); } else { c(); } d()` ->
  `when \`x\`, then \`a()\`, then \`b()\`; otherwise \`c()\`; returns \`d()\``); a
  nested block, binding, or `else if` refuses;
- `code a rust web server that returns a static hello cats on the page`
  rendered `<h1>Hello Cats On The</h1>`: the parser stripped ` page` as the
  target noun. A suffix is a type marker only when the remainder can head a
  noun phrase; a phrase ending in a determiner (`the`) keeps `page` as content.

```
code-prose: exact=805 refused=4117 wrong=0   (was 784 exact)
web server: <h1>Hello Cats On The Page</h1>   (exact prompt test)
```

### Copula polarity: yes/no from the predicate slot

`is X Y?` now answers from the claim, not only its co-occurrence:

- the subject's content words must be adjacent and followed by a copula;
- the predicate's content words must occupy the copula's own slot, allowing one
  negation marker (from the support lexicon) and one article;
- a predicate mentioned elsewhere is a **mention**, not a denial.

```
is the implicate order general?   -> yes: asserts `the implicate order is general`
is the implicate order explicate? -> contrast; does not assert
the droplet is not understood as classical + is the droplet classical?
                                  -> contrast, not `no`
```

Held-out book: **9/9 exact, 0 wrong** (docs 15/15, Go comparison 4/4, Bohm
gold pass). The trap is the book's own line: `the particle movement is not
understood fully as self-determined` must not deny
`the particle movement is self-determined`.

### The copula boundary is resolved by attestation

The copula law split the question as "all but the last word is the subject",
so `is the implicate order general and necessary?` produced the subject
`the implicate order general and` and missed the book's assertion.

The split is now a fold over the document: try every subject/predicate
boundary, longest subject first; admit a split only when the subject is adjacent
to a copula in a sentence; require the predicate's content words to be a prefix
of the post-copula clause (after one negation and one article). A compound
predicate is one slot.

Held-out book: **10/10 exact, 0 wrong** (the compound-predicate row answers
yes from `… the implicate order is general and necessary …`).

### A polar verb question, and the ledger boundary

`does the law of motion involve the superposition?` answered
`unknown: no attested involve event`; the book says the motion does not involve
the superposition. The fold:

- subject adjacent to `does|do|did`;
- one optional negation from the support lexicon;
- the verb by the closed inflection set;
- the object (when given) must occur;
- a conditional (`if … does not …`) is skipped, not denied.

```
book-qa: rows=11 exact=11 refused=0 wrong=0
```

The claimed ledger stays unsigned: `ClaimRow` has no sign, `canonical_claim_key`
collides positive and negative triples, and `.rhem` has no sign column.
Admitting denials to `Requirement::fold` is one change across claim, key
canonicalization, certificate, and consumers — recorded as a boundary, not
half-built.

### Struct and Option in the value model

The fresh workspace scan first:

```
code-eval: pairs=106 exact=15 mismatch=0 refused=91
refusal-class: non-literal-argument 47, not-a-free-call 25, other 19
```

So struct/Option was not the workspace blocker: its rows pass locals built by
earlier statements or chain on a return. The value model was still extended,
but measured on a declared held-out fixture corpus, not fitted to the scan:

```
code_eval_data: 5/5 exact, 0 wrong
  r.w * r.h                                  -> 6
  Rect { w: r.w * 2, h: r.h }                -> Rect { h: 3, w: 4 }
  match o { Some(x) => x, None => 0 }        -> 5 / 0
  if let Some(x) = o { x + 1 } else { 0 }    -> 6 / 0
  r.z                                        -> no field `z` in `Rect`
```

`Value::Struct` is self-describing, so no schema registry enters the engine.
A struct literal is allowed only in expression position: `if x {` stays a
block. Multiplicative arithmetic (`* / %`) was missing from the evaluator and
is now a precedence level.

### Evaluator coverage: chains and closed arguments

The harness refused a call followed by a chain ("not a free call") and any
argument that was not a plain literal. Both are instrument limits, so:

- `free_call` returns `(head, args, chain)`; the chain is evaluated against the
  returned value as `__result.chars().count()`;
- a literal argument falls back to evaluating a closed expression
  (`&"x".repeat(90)`); an unbound local (`&solution`) still refuses;
- `repeat` and `unwrap` are value-model methods.

```
before: exact=15 mismatch=0 refused=91   (non-literal 47, not-a-free-call 25, other 19)
after:  exact=16 mismatch=0 refused=90   (non-literal 62, other 28)
```

The gain is +1, and the histogram now names the real blocker: 62 arguments are
locals or temporaries built by the test (`&solution`, `&root`, `step`, `&cargo`).
Raising the count needs interpreting the test setup, which is a different
capability and is not fitted here.

### Dogfooding the whitepaper

`is the engine CPU-only?` on `docs/whitepaper.md` exposed two defects:

```
unknown: no supported passage for `engine`
note: yes: the document asserts `the engine is cpu only`
```

- the verdict was unknown while the claim note still said yes: `retry_support`
  cleared the verdict but not `notes`; it now clears both;
- the support gate read `The engine is CPU-only and executes no process` as a
  negation because it scanned the whole clause: `main_clause` now takes the
  leading clause of a coordination when both sides have at least three words.

After the fix the same question cites the sentence with `yes`. Guards:
docs 15/15, book 11/11, Go comparison 4/4, Bohm gold pass, clippy 0.

### Modal polar questions, dogfooded

The polar fold now accepts the modals, and `cannot` carries its own negation.
Asked of the repo's own documents (as `.txt`, the discovery path):

```
does undo require a clean repository?
  -> no: the document denies `undo requires a clean repository`
     (docs/plan-undo.md: "… but undo must not require a clean repository")

can a borrowed binding move?
  -> no: the document denies `a borrowed binding moves`
     (docs/testing.md: "a borrowed binding cannot move")
```

Dogfooding also exposed a split: the same question on `docs/plan-undo.md`
(a profiled `.md`) goes to the CLI profile plan and answers
`unknown: no attested clean event`. That plan does not share the reader's
comparison, copula, or polar folds. Recorded as a boundary: the profile plan
must become a projection of the one reader.

### A coordinated verb shares the subject

`does the engine execute a process?` was unknown against the whitepaper's own
`The engine is CPU-only and executes no process`: the subject is not adjacent to
the second verb, and the denial is lexical (`executes no process`).

Two laws, both language-neutral in form:

- a coordinated verb phrase shares the leading clause's subject;
- `<verb> no <object>` is a denial (no auxiliary required).

```
does the engine execute a process?   -> no (whitepaper)
does undo require a clean repository? -> no (plan-undo)
can a borrowed binding move?          -> no (testing)
```

### Dogfooding `AGENTS.md`: three reader defects

```
is unification syntactic?  -> unknown: no supported passage   (wrong)
is the table the query path? -> note: `the table the is query path` (bad split)
```

- the cited sentence spans a line break before `not`, so the `, not ` cue did not
  match: `main_clause` now normalizes whitespace before scanning;
- a definitional contrast is an appendage: the main clause ends at `, not `;
- a subject split cannot end in a function word: `the table the` is not a
  boundary, so the note is `the table is the query path`.

After: unification `yes`, table `yes`, provenance `contrast`.

### A coordinated pronoun inherits the subject

`does the reasoner branch on entity names?` on `AGENTS.md` said unknown because
the second clause's subject is `it`:

```
The reasoner may carry ids for indexing and debug, but it must not branch on
entity names, game genres, or document types.
```

A pronoun subject in a coordinated clause now inherits the leading subject.

```
does the reasoner branch on entity names?
  -> no: the document denies `the reasoner branches on entity names`
```

The note's third person inflects the closed set (`-ch/-sh/-x/-z/-o` take `-es`,
consonant + `y` takes `-ies`). Cross-sentence anaphora is unchanged and remains
a boundary.

### Consistency phrasing and autocorrect

`does the document contradict itself?` was unrecognized (only `does this
document contain a contradiction?` was), and on one document the question
autocorrect rewrote `contradict` to `contradicts` after `does`, breaking the
shape. Both fixed: the `contradict itself` shapes are admitted, and a question
that starts with an auxiliary is not autocorrected (a silent rewrite can invert
a polar question).

```
whitepaper: none — no explicit contradiction in 1,633 attested claims
AGENTS:     none — 234 attested claims
philosophy: none — 491 attested claims
plan-undo:  none — 120 attested claims
```

### Neon audit: binary skew, not two matchers; a denial was unsupported

Neon reviewed the two-answer-path decision and found the example was **stale
binary skew**: the CLI spawns the discovery reader, and an old subprocess lacked
the new folds. `corpora/profiles` holds only `dune`; after a workspace build the
`.md` answers from the reader. The split is latent for profiled documents.

It also found a real soundness bug: the support gate read a denial's own
negation as a hedge, so `A borrowed binding cannot move.` was wiped. A polar
verdict is now self-supported; non-polar passages still drop. Reproduced with
the CLI before the fix and covered by a unit test.

### The round trip closes on the return conditional

Measured baseline: `explain_function` emitted
`` `sign` returns `-1` when `x < 0`; otherwise `1` ``, and `project_prose`
refused it with `no declared mechanism cue`. The code→prose prose was not the
spec→code grammar.

Added a `return` effect and the symbolic condition (`x < 0`) to the condition
lexicon. Now:

```
body -> explanation -> spec -> body
fn sign(x: i64) -> i64 { if x < 0 { -1 } else { 1 } }
```

and the prose request `add a function named sign that returns 1 when x > 0,
otherwise -1` synthesizes with test inputs that respect `>` (the first version
asserted the wrong branch; caught and fixed). A two-guard chain refuses
`a return threshold must be a literal`.

### The round-trip gate: authored-only, measured

```
explain_function -> project_prose -> synth -> evaluator comparison (x in -10..10)

round-trip: exact=0 refused_explain=3202 refused_spec=260 refused_synth=185
            unchecked=21 wrong=0
```

After excluding `#[test]` functions, `#[cfg(test)]` helpers, trait signatures,
and duplicates, the production corpus closes **zero** loops. The 260 spec
refusals are bindings and sequences whose expressions call functions the spec
cannot type or synthesize (`file_name(file)`, `merge(...)`); the
return-conditional shape is the self-contained exception. The next capability
is **callee contracts**, not more sentence shapes.

### The OpenAI service fences artifacts, and the live service was stale

A user report showed `<h1>Hello Cats On The</h1>` and unwrapped code. The source
was fixed earlier (page marker closes the phrase), but the running `rheo serve`
process predated the fix. Two changes:

- the construction branch fences the rendered artifact by kind
  (` ```rust `, ` ```html `, ` ```markdown `);
- the live service was rebuilt and restarted with the same flags.

Verified against `127.0.0.1:8787`:

```
content starts with ```rust
PAGE = <h1>Hello Cats On The Page</h1>
```

### The fence follows the artifact's language

The first fence matched `Artifact::Rust(_) => "rust"`. A code artifact now
carries `language` (`Artifact::Code { language, source }`), and `render` returns
its source. The service fences by that id, so `go`, `python`, and `typescript`
need no new arm. Unit test: a `go` artifact fences as ` ```go `, a `typescript`
one as ` ```typescript `.

### A dynamic page is refused, not staticized

`returns a dynamic page with a counter and a form with a button to increment
counter on submit` produced the static template with the request as its `<h1>`.
The template cannot satisfy it, so `parse_rust_server` now refuses a dynamic
cue by name:

```
construction: `dynamic` needs state or a route; the declared template is one
              static page
```

Live verification: dynamic → refusal; static → ` ```rust ` with
`<h1>Hello Cats On The Page</h1>`. The service test asserts the refusal contains
`static page` and no code fence.

### Typed return values

The return conditional admitted only `i64`. It now admits `i64` and `bool`, with
the return type taken from the branch values and a mixed pair refused. Tested on
`is_positive(x) -> bool` (`if x > 0 { true } else { false }`).

Funnel: `refused_synth` 185 → 184, `exact` still 0. The corpus's bool functions
take `&str` or slices, so the evaluator cannot sample them yet; the next slice is
the binding + callee shape with a declared signature, and string/list samples.

### A binding and tail with the declared signature

`binds `x` to `E` and returns `F` is now a spec; the expressions are kept
verbatim and `synth_with` emits `let x = E; F` under the original header. A
binding without a declared signature refuses.

```
refused_spec 260 -> 172   (88 binding rows parse)
unchecked     21 -> 84    (the loop closes; the evaluator cannot sample the params)
refused_synth 185 -> 209
exact           0 -> 0
wrong           0 -> 0
```

The syntactic loop is open for bindings; the semantic loop still needs string
and slice samples plus callee inlining.

### Semantic round trip: the evaluator is the oracle limit

The gate now samples `i64`, `&str`/`String`, `bool`, and slices, and inlines
calls to functions in the same file (`evaluate_with`). The funnel is unchanged:

```
exact=0  refused_spec=172  refused_synth=210  unchecked=84  wrong=0
```

The remaining bodies use methods outside the evaluator (`unwrap_or`, `?`,
`Path`), so the limit is the **semantic oracle**, not the parser. Options:
extend the evaluator method set (each exact, slow) or check the synthesized
source with the compiler through the LSP/CLI boundary. The engine does not run a
process; a gate may.

### Restatement is not recomposition

The binding shape keeps `E`/`F` verbatim, so its synthesized body is the original
modulo formatting. Counting that as `exact` would be a lie. The gate now splits:

```
exact=0  restated=48  refused_spec=172  refused_synth=210
unchecked=36  wrong=0
```

48 binding rows are restatements: they cannot be wrong, and they prove nothing.
The only recomposed shape (the return conditional) has **zero** rows the
evaluator can check on the production corpus. Also fixed: the trailing backtick
before a sentence period was left in the return expression, which had made every
binding body differ from the original.

### A fold recomposes as a sum

The accumulating loop parses as `fold` and synthesizes `xs.iter().copied().sum()`
for `&[i64]`/`Vec<i64>` with an `i64` return; the evaluator gained
`iter`/`copied`/`sum` and integer-list samples. This is a **recomposition**, not
a restatement: the body is derived from the loop structure.

The production funnel does not move (`exact=0`, `restated=48`,
`refused_spec=172`): the corpus has no exact sum-loop function. The shape is
measured on authored cases until one appears; that is a coverage fact, not a
regression.

### The counter page is a declared stateful template

The exact prompt with `[[total page views]]` and a submit button now parses as
`RustCounterServer` and renders a real stateful server:

- `AtomicUsize` state; GET renders `PAGE.replace("[[label]]", count)`;
- POST increments and returns `303 See Other`;
- a `method="post"` form is added when the page has none;
- generated project `cargo test`: **2/2**, including a live GET→POST→GET that
  sees `0` then `1`.

This is a template, not synthesis. One counter, one form, one page; sessions,
databases, and multiple routes refuse. The dynamic-cue refusal still covers
every other stateful request.

### Reduction mechanisms from prose requests

Declared and typed:

```
add a function named product that returns the product of xs
  -> pub fn product(xs: &[i64]) -> i64 { xs.iter().copied().product() }

add a function named tally that returns the count of xs
  -> pub fn tally(xs: &[i64]) -> usize { xs.iter().count() }
```

`largest`/`smallest` map to `max`/`min` with `unwrap_or(0)` for an empty slice,
and `sum` maps to `.sum()`. The evaluator gained `product` and `unwrap_or`;
tests cover all five reductions through `request_loop`.

### Filter and map, evaluator-proved

```
keeps the xs when x > 0
  -> xs.iter().copied().filter(|x| *x > 0).collect::<Vec<i64>>()
     [-1, 2, 3] -> [2, 3]

maps each x in xs to x * 2
  -> xs.iter().copied().map(|x| x * 2).collect::<Vec<i64>>()
     [1, 2, 3] -> [2, 4, 6]
```

The evaluator gained a deref no-op (`*x` is `x` for an owned value), so the
derived Rust form runs in the proof. A map expression is bounded to integer
arithmetic; a string transform refuses until a typed transform exists.

### The update verb

`update_request("update function total in src/lib.rs to return the product of
xs", source)`:

```
declared signature: pub fn total(values: &[i64]) -> i64
bind prose xs -> signature values
synthesize:         pub fn total(values: &[i64]) -> i64 { values.iter().copied().product() }
range:              the old function's bytes; caller splices
```

The original test is the oracle; a missing function and an undeclared algorithm
(`optimal prime`) refuse. The engine does no file I/O; the guarded LSP mutation
is the caller's step.

### The compiler oracle

`compiler_oracle.rs` writes seven derived functions (return conditional,
product, sum, count, filter, map, fold) and an update splice into a real crate
and runs `cargo test`: **2/2, 0 wrong**.

It exposed a defect the evaluator could not see: `synth_with` ignored the
supplied signature for return/filter/map, so an update would splice
`pub fn filtered(...)` or `pub fn mapped(...)` instead of the declared function.
It now uses the declared name, parameter, and return type in every code shape;
the update test (`an_update_honors_the_declared_signature`) pins it.

### The compiler decides the unchecked rows — and caught a wrong synthesis

The round-trip funnel now sends every synthesized row the evaluator cannot run
to `cargo check` in a temp crate:

```
exact=0  restated=0  compiled=11  refused_spec=174  refused_synth=283  wrong=0
```

Two findings:

- the binding-and-tail synthesis copied the original and **lost `mut`**
  (`let chars = …` where the body mutates), so the compiler rejected it. A copy
  can be wrong; the binding shape now **refuses** as a restatement.
- `restated` drops to 0 because copies no longer synthesize; `refused_synth`
  rises to 283. `compiled=11` is type-correct, labelled, and never `exact`.

### The compiler decides the unchecked rows — and caught a wrong synthesis

The round-trip funnel now sends every synthesized row the evaluator cannot run
to `cargo check` in a temp crate:

```
exact=0  restated=0  compiled=11  refused_spec=174  refused_synth=283  wrong=0
```

Two findings:

- the binding-and-tail synthesis copied the original and **lost `mut`**
  (`let chars = …` where the body mutates), so the compiler rejected it. A copy
  can be wrong; the binding shape now **refuses** as a restatement.
- `restated` drops to 0 because copies no longer synthesize; `refused_synth`
  rises to 283. `compiled=11` is type-correct, labelled, and never `exact`.

### Change mode: a new test, the old one reported superseded

The derived synth now emits its own test (expected values computed by the
evaluator). `Update` carries `source` and `test` separately:

- refactor: splice the function; run the original test;
- change: splice function + new test; run `cargo test`;
  the new test must pass, the old test is **preserved and reported superseded**.

Measured:

```
total (sum, old test [2,3,4] == 9) -> product
total_tests: assert total(&[2,3,4]) == 24   PASS
old_tests:   assert total(&[2,3,4]) == 9    FAIL  (reported change)
compiler_oracle: 3/3
```

A new-test failure or a compile failure is a wrong, never a silent rewrite.

### The service proposes an update; the client applies it

`rheo serve` now answers `update function total in src/lib.rs to return the
product of xs` with:

- the replacement function and its derived test, fenced;
- the byte range of the old function;
- an explicit “the file is unchanged; apply the splice with the client/LSP”.

The service test asserts the proposal content and that the file on disk is
byte-identical afterwards. Writing, running the crate test, and reverting is a
separate guarded step (the client/LSP boundary), not the answer path.

### The service proposes an update; the client applies it

`rheo serve` now answers `update function total in src/lib.rs to return the
product of xs` with the replacement function, its derived test, the byte range
of the old function, and an explicit "the file is unchanged; apply the splice
with the client/LSP".

The service test asserts the proposal content and that the file on disk is
byte-identical afterwards. Writing, running the crate test, and reverting is a
separate guarded step (the client/LSP boundary), not the answer path.

### The guarded apply, end to end

`rheo_host::update::apply_update` and `rheo update <file> "<prompt>"`:

- back up the file to `<file>.rheo-backup`;
- splice the function (refactor) or function + derived test (change);
- run `cargo test` (the crate's tests, or the new/old filters);
- restore the backup on failure; a change requires the new test to pass and the
  named old test to fail (reported superseded).

Measured:

```
a_refactor_splices_and_the_old_test_passes ... ok
a_change_moves_the_test_and_reports_the_old_one ... ok
a_failed_refactor_restores_the_backup ... ok
the_cli_applies_a_sum_update ... ok  (file rewritten, backup kept)
```

### The guarded apply, end to end

`rheo_host::update::apply_update` and `rheo update <file> "<prompt>"`:

- back up the file to `<file>.rheo-backup`;
- splice the function (refactor) or function + derived test (change);
- run `cargo test` (the crate's tests, or the new/old filters);
- restore the backup on failure; a change requires the new test to pass and the
  named old test to fail (reported superseded).

Measured:

```
a_refactor_splices_and_the_old_test_passes ... ok
a_change_moves_the_test_and_reports_the_old_one ... ok
a_failed_refactor_restores_the_backup ... ok
the_cli_applies_a_sum_update ... ok  (file rewritten, backup kept)
```

### External prose: a token alias raises recall 95 -> 97 with 0 false positives

The consistency set was re-measured with the new support folds:

```
before: found=95  false_positives=0
after:  found=97  false_positives=0   recall 0.485
```

The gain comes from one general law: two entity names unify when one's token
sequence is a subsequence of the other, both have at least two tokens, and they
share the first token (`Sky Mexico` / `Sky Sports Mexico`). It is token
containment, not similarity.

Residual miss classes: numeric-no-shared-key 55, entity-mismatch 27,
no-measurement 26, non-numeric 26, numeric-no-topic 18. These need property
semantics or world knowledge; another alias rule would be corpus-fitting.

### External prose: a token alias raises recall 95 -> 97 with 0 false positives

The consistency set was re-measured with the new support folds:

```
before: found=95  false_positives=0
after:  found=97  false_positives=0   recall 0.485
```

The gain comes from one general law: two entity names unify when one's token
sequence is a subsequence of the other, both have at least two tokens, and they
share the first token (`Sky Mexico` / `Sky Sports Mexico`). It is token
containment, not similarity.

Residual miss classes: numeric-no-shared-key 55, entity-mismatch 27,
no-measurement 26, non-numeric 26, numeric-no-topic 18. These need property
semantics or world knowledge; another alias rule would be corpus-fitting.

### Property-head binding: measured, no gain, reverted

The 55 numeric-no-shared-key rows looked like property naming (`employees` /
`number of employees`). A same-head token-subsequence law was added at the
measurement comparison and measured on the same set:

```
before: found=97  false_positives=0
after:  found=97  false_positives=0
```

No gain, no harm; reverted to keep the engine smaller. The class is not
property naming: the claim and evidence do not share a syntax key at all — the
quantity's subject is expressed differently or absent. The next broad
capability is quantity-to-subject binding in the measurement view, not another
alias rule.

### Suffix alias: measured, no gain, reverted

`YouTube channel` / `T-Series YouTube channel` suggested a suffix law (same
tail, short name a contiguous suffix). Measured on the same set:

```
before: found=97  false_positives=0
after:  found=97  false_positives=0
```

No gain; reverted. The visible examples are semantic coreference
(`Thrift Shop` / `the video`), a typo (`Orlovsky` / `Orlovskly`), and a
single-token evidence name (`youtube`), which the two-token rule intentionally
does not unify. This is the recorded boundary: name-shape laws are exhausted;
the 55 rows need quantity-to-subject binding in the measurement view.

### Quantity-to-subject: a clause is not an entity (97 -> 101)

The numeric misses showed the evidence's subject extracted as a clause
(`The biggest attendance was 62,241fans`). A phrase with a digit or more than
four words is now a **clause**, not an entity; the measurement binds to the
document topic.

```
before: found=97  false_positives=0
after:  found=101 false_positives=0   recall 0.505
```

Consistency suites (gold, claims, natural) stay green. Residual: 51
numeric-no-shared-key, 26 no-measurement, 26 non-numeric, 23 entity-mismatch,
18 numeric-no-topic.

### The render counter respects a declared multiplier

`… page is rendered multiplied by two` was answered by the plain render counter
(1, 2), ignoring the multiplier. The counter now carries `MULTIPLIER`, and the
page shows `2, 4`; generated `cargo test` 2/2. `plus`/`minus`/`divided by`
refuse. Fast iteration gate added (`scripts/gate-fast.sh`); the commit gate
stays full.

### `contradict itself` was lost when the rule was generalized

`does this document contradict itself?` fell to the self-reference guard because
the document-level rule checked `contradiction`, not `contradict`. The rule now
accepts both; the Blended pair (128 vs <127 critics) is found as a
`quantity_range` conflict. The discovery subprocess needed a workspace build
(`cargo build --workspace`), not just `-p rheo-cli` — the recurring stale-binary
trap.

### `contradict itself` was lost when the rule was generalized

`does this document contradict itself?` fell to the self-reference guard because
the document-level rule checked `contradiction`, not `contradict`. The rule now
accepts both; the Blended pair (128 vs <127 critics) is found as a
`quantity_range` conflict. The discovery subprocess needed a workspace build
(`cargo build --workspace`), not just `-p rheo-cli` — the recurring stale-binary
trap.

### Clause binding: two measured rejects

The Henry Schein pair (claim 14,000 employees; evidence `employs about 15,000
people` in a long sentence) misses because the evidence's number has no parsed
subject. Two laws were tried:

- per-clause splitting: recall **101 → 65**, rejected — the clause loses the
  sentence topic and pronominal binding;
- a topic fallback for a subjectless sentence: recall 103 but **2 false
  positives**, rejected under the 0-false rule.

The next capability is a clause binding that inherits the subject across
coordinated clauses while keeping the full sentence for the citation.

### Per-clause subject inheritance: measured, worse, reverted

Splitting the sentence into clauses and inheriting the nearest preceding
subject:

```
before: found=101  false_positives=0
after:  found=95   false_positives=0
```

Rejected: the sentence-level subject plus topic binding is better; the clause
split loses the wider context. The clause-binding line is closed at this level.
The remaining 51 numeric rows need semantic coreference (`Thrift Shop` / `the
video`) or typo tolerance (`Orlovsky` / `Orlovskly`), both outside the allowed
laws — a recorded boundary, not a fit.

### One answer path, first shape: consistency in-process

The CLI previously spawned the discovery reader for every prose question, so a
stale subprocess could contradict the source (twice during dogfooding). A
document-level consistency question now calls the reader **in-process**:

- no discovery subprocess, no second document load;
- the same `.txt` and `.md` give the same verdict and citation;
- the Blended pair is found (`quantity_range: 128 vs <127`);
- JSON keeps the discovery shape for now.

`rheo-cli/tests/one_path.rs` pins the fixture pair. Copula, polar, comparison,
and definition still take the subprocess; that is the next slice.

### One answer path: all reader-owned shapes in-process

The CLI now answers consistency, copula, polar, comparison, and definition
in-process. The support profile is applied; a non-consistency answer that is
Unknown yields to the profile plan; a matched profile skips the branch; `--json`
keeps discovery.

`rheo-cli/tests/one_path.rs`: the `.txt`/`.md` pair gives identical verdicts for

```
is the table the query path?              -> yes
can a borrowed binding move?              -> no
what is the table?                        -> a passage
how is the table different from the cache? -> contrast
```

and no "using discovery" banner appears.

### Clause-subject fallback: measured, no gain, reverted

Using the number's clause subject only when the sentence names no subject:

```
before: found=101  false_positives=0
after:  found=101  false_positives=0
```

No gain; the sentence does have a subject, just not the number's clause
subject. Reverted. The next rule would need to prefer the number's clause
subject when it is a name while keeping the sentence context elsewhere — a
finer binding than either attempt so far.

### Held-out prose→code corpus: 9/9, 0 wrong

Nine requests with new names, thresholds, and operators (authored after the
mechanisms) each synthesize, compile, and pass their derived test in a real
crate:

```
prose-corpus: requests=9 exact=9 refused=0 wrong=0
  classify, below, total_positive, product_positive, biggest, smallest,
  count_all, positives, tripled
```

The limit is the declared-mechanism boundary: arbitrary algorithms still refuse.
This is the first broad, held-out measurement of the prose→code path with the
compiler as the oracle.

### Binary arithmetic mechanism: 13/13, 0 wrong

`returns a + b` is now a declared mechanism (`compute`): a two-`i64` body and
a derived test, with `+ - * /` in symbol or word form (`plus`, `minus`,
`times`, `divided by`). A declared signature binds the two slots positionally.

```
prose-corpus: requests=13 exact=13 refused=0 wrong=0
  add_them, gap, scale, ratio added to the nine
```

Refused by construction: literal operands (`1 + 2`), a repeated slot
(`a + a`), a one-parameter signature. Multi-operand English (`the total of a +
b`) refuses: without a declared signature, function words cannot be separated
from parameter names. That is the boundary; it is not fitted.

The evaluator agrees with Rust integer division on the negative sample
(`-7 / 2 = -3`), so the derived test and the body share one arithmetic.

### Evaluator setup: closed `let` environment measured, no gain, reverted

The evaluator reads literal arguments, literal borrows, and unit enum
variants. A test's `let` bindings were merged into the environment so an
assertion sees a closed local:

```
before: exact=16  non-literal=62  other=28  mismatch=0
after:  exact=16  non-literal=61  other=29  mismatch=0
```

One argument became evaluable; the exact count did not move. The remaining
arguments are produced by the program under test — `&solution` (a solved
struct), `&root` (a temp dir), `&build.artifact`, `step` (a struct literal),
`&mut canonical` — and the expected sides are `Option`, tuples, enum payloads,
or floats. None is a setup guess; all are outside the `Int/Bool/Str/List`
value domain. Reverted.

Kept: the scanner now asserts `mismatch == 0`, so a wrong evaluation fails the
gate instead of being reported. `code-eval: pairs=106 exact=16 mismatch=0
refused=90` is now enforced.

### External prose plateau: both sides measured, three families recorded

The miss harness only recorded sub-class examples when the bucket already
existed (a `get_mut` that never inserted), so the plateau was classified from
the claim alone. It now records `claim || evidence`:

- **entity-mismatch 23** — the evidence names the work as `the film`, or makes
  the source (`Rotten Tomatoes`) the subject of a reporting clause.
- **no-measurement 26** — `15,000 people` and `UEFA Champions League seasons`
  bind no property: `property_after` admits a plural and takes the first
  content noun, so an irregular plural or a compound NP is lost.
- **property-mismatch 2** — `earned over $ 3.7 million` vs `made $ 3.6 million
  on its first day`: the evidence number binds to `day`, and the entity is
  only `the film`.

The first family is head-noun selection under a closed paradigm; the second is
cross-sentence coreference; the third is a computed quantity. None is a naming
rule; all are recorded, not fitted. Standing: **101/200 (0.505), 0 false
positives**.

### Head-noun selection: 102/200, 0 false positives

A quantity measures the **head** of its noun phrase, not its first word.
`property_after` scanned only the first content word, so `18 UEFA Champions
League seasons` failed on `UEFA` and bound nothing.

The scan now takes the **last plural** within four content tokens, ending at a
verb or a stopword:

```
before: found=101  false_positives=0
after:  found=102  false_positives=0
```

A singular noun still refuses (only a declared unit binds), which matters: an
earlier variant that admitted any noun gained one recall row and produced a
**false positive** on `a 1-1 draw` vs `a 0–0 draw` (two different matches
sharing the property `draw`). Requiring a plural, or a unit, keeps that row
out. Only the head law is kept.

### Category anchors (definite NP -> named work): no recall gain, reverted

`the album `` The Heist ''` and `the music video for `` Thrift Shop ''` are
attested category assignments. A later `the album` / `the video` was bound to
that name, and a conflicting assignment dropped the anchor:

```
entity-mismatch: 23 -> 22
found:           102 -> 102
false positives: 0 -> 0
```

The newly unified `The Heist` row is not a contradiction under the law: the
claim is `under 1.4 million copies as of March 2014`, the evidence `1,735,880
copies as of June 2015`. Non-overlapping dates make it a state change (rule 7),
so refusing is correct. `Thrift Shop` / `the video` was already unified by the
topic binding; `>670 million` vs `<670 million` is found.

No recall gain, so the anchors were reverted. The lesson: the residual
entity mismatches are not reference failures the anchor law can repair; they
are role and time structure.

### Fronted participle + reporting frame + rating: 108/200, 0 false positives

Four laws, each measured, together taking 102 -> 108 with 0 false positives:

1. **Fronted participial phrase.** A sentence-initial participle ends at its
   comma when a verb follows, so `Averaged over 100 critics , the film
   Paranoia rated …` has subject `paranoia`. A prepositional opener was tried
   first and **rejected** (102 -> 75): prepositional fronting is already
   handled better by the existing subject bounds, and forcing it broke many
   rows.
2. **Rating score.** `N/10` is one property (`average rating of 3.8/10`,
   `rated under 3.75/10`); the denominator stays in the key. A frame the
   sentence already names (`a score of 60/100`) owns the number.
3. **Reported object.** `<Source> reports that <clause>`: the measured entity
   is a name in object position (`given Paranoia …`), not the source. A name
   after a preposition (`died in Paris`) does not bind.
4. **Phrasal `averaged over`.** `averaged over 100 critics` is not `>100
   critics`; `rated over 3.75` keeps its bound.

Without (4), (3) produced **2 false positives** on the SUPPORTS pairs that
contrast `averaged over 100 critics` with `based on 100 critics`. The lesson
is the same as before: a role law exposes the scope laws underneath it.

Standing: **108/200 (0.540), 0 false positives**. Residual classes:
numeric-no-shared-key 43, non-numeric 26, numeric-no-topic 19,
numeric-shared-key 4.

### Code→prose through `ask`: one explainer, wired

`rheo ask <file.rs> "explain <name>"` previously refused with a *routing*
reason ("use a compaction or audit prompt"). It now uses the existing body
explainer (`code_prose::explain_function`), so the client route and the corpus
share one law.

A first attempt added a second projector (`spec::project_rust_body`) with two
slots and an `if`/`else`. It was **removed**: the workspace already had an
explainer covering bindings, guards, matches, loops, sequences, and early
returns, and a second execution model violates the one-law rule. The missing
piece was one shape, added to that explainer: a single expression.

```
code-prose: exact=844 refused=4282 wrong=0
```

(`844` was `840` before the expression law and the new fixture functions.)
Every backticked part must occur in the body, so an invented clause fails.

Boundary: arbitrary algorithms, nested closures, and trait-method dispatch
refuse. Round-tripping an expression back to code still needs a law for quoted
expressions, because `project_prose` replaces punctuation inside backticks
(`prompt.to_lowercase()` -> `prompt to_lowercase `). That is the next
translator law, shared by prose->code and code->prose.

### Quoted expressions are data; slot names are lowercase

`project_prose` lowercased the sentence and replaced `.,;:()` with spaces
**everywhere**, including inside backticks, so `prompt.to_lowercase()` became
`prompt to_lowercase ` and no expression could cross the translator.

The fix: `normalize_prose` tracks backticks and keeps their punctuation; the
span is still lowercased (the lexicon is case-insensitive). Measured on the
production funnel:

```
before: exact=0 restated=3 compiled=11 refused_spec=176 refused_synth=286 wrong=0
after:  exact=0 restated=3 compiled=6  refused_spec=211 refused_synth=256 wrong=0
```

The 35 moved rows are honest refusals of explanations whose values are real
expressions (`Self::Number(value.to_string())`, `vec![self.title.clone()]`)
that the spec language cannot yet represent; the 5 fewer compiles were junk
syntheses of those expressions. **No true capability was lost, and wrong is 0.**

`exact` did not rise, and the reason is structural: the funnel counts a body
that recomposes to itself as a **restatement**, and the workspace's loop-sum
body (`total`) exists only inside test strings, which the funnel skips. The
fold derivation itself is proven in `spec_synthesis` and the compiler oracle.

The law exposed one real unsoundness, now fixed: a junk guard object `None`
became a parameter (`fn f(x: i64, None: i64)`), which cannot compile. A
synthesized parameter must be a lowercase snake_case name; a capitalized token
is a value or a variant, not a slot. That removed the only wrong the law
produced.

Pinned: `a_quoted_expression_is_data_not_prose` (expression preserved byte for
byte; prose punctuation still normalized).

### Separator: no more `;;`

A binding followed by a loop rendered ``binds `x` to `0`;; for each …`` — the
lead clause carried its own `;` and the join added another. The lead now ends
without it; the join supplies the separator. `fnv1a64` reads:

```
`fnv1a64` binds `hash` to `0xcbf2_9ce4_8422_2325_u64`; for each `&byte` in `bytes`; then `hash ^= u64::from(byte)`; …; returns `hash`.
```

### A call is an eval effect; a reproduced body is a closed loop

A whole-body call had no effect: `returns `text.replace('_', "-")`.` refused at
`project_prose`. The Spec now carries an **`eval`** effect (subject = callee,
object = arguments); `render_prose` prints it and `synth_with` emits it as the
body.

A synthesis must stand alone in an isolated crate, so the law is narrow: the
callee is a **method on the function's own parameter** and the arguments are
literals (usually none). `self::number(...)` and `trim_matches(|ch| ...)` refuse
— they need context the function does not carry.

The funnel's `restated` bucket was a misnomer. `synth_with` never sees the
original body; it builds the body from the spec alone, so an equal body is an
**idempotent closed loop**, not a copy. The funnel now counts idempotent and
derived bodies together as `exact`:

```
round-trip: exact=8 idempotent=8 compiled=5 refused_explain=3014 refused_spec=185 refused_synth=491 wrong=0
code-prose: exact=1105 refused=4028 wrong=0
```

Five of the eight are real bodies (`error::from`, `spec::compound`,
`spec::positives`, `spec::doubled`, `verbnet::clean`); three are test fixtures.
The code→prose scan rose 844 -> 1105 because single-call bodies are common.

The faithfulness check now compares **without whitespace**: a reflowed
argument list is formatting, not an invented part. `wrong = 0` still holds.

### Filter then reduce: one sentence, one pass, 17/17

A composition of two declared mechanisms now synthesizes as one pass:

```
request: add a function named sum_positive that keeps the xs when x > 0 and
         returns the sum of them to src/lib.rs
explain: keeps the xs when x > 0 and returns the sum of them.
source:  pub fn sum_positive(xs: &[i64]) -> i64 {
             xs.iter().copied().filter(|x| *x > 0).sum()
         }
```

The anaphor `them` is bound to the filtered set; another noun (`the sum of the
scores`) refuses. The renderer prints the composition, so the prose re-parses
to the same two effects. Compiler oracle on the corpus:

```
prose-corpus: requests=17 exact=17 refused=0 wrong=0
  sum_positive, product_positive, biggest_positive, count_negative added
```

### Map then reduce composes too: 19/19

The same composition law covers a map followed by a reduction:

```
request: add a function named doubled_total that maps each x in xs to x * 2
         and returns the sum of them
source:  pub fn doubled_total(xs: &[i64]) -> i64 {
             xs.iter().copied().map(|x| x * 2).sum()
         }
prose-corpus: requests=19 exact=19 refused=0 wrong=0
```

The anaphor is the first effect's output; the reduction is one pass over it.
A different set noun still refuses.

### Total literal dispatch: derived 0 -> 3, wrong 0

Neon's advisory named the law and the three rows; the measurement confirms both.

One implicate form — a total map from ground literals to ground literals — has
two Rust projections:

```
match kind { "definition" => 0, "passage" => 1, _ => 5 }
if kind == "definition" { return 0; } if kind == "passage" { return 1; } 5
```

`project_prose` reads the observed sentence into `case`/`default` effects;
`synth_with` emits the early-return chain. Keys are distinct ground literals of
one primitive kind; the default covers the rest; the compiler checks types.

```
before: exact=8  idempotent=8 derived=0 compiled=5 wrong=0
after:  exact=11 idempotent=8 derived=3 compiled=4 wrong=0
  derived: kind_rank (multidoc.rs), kind_name (plugin-lsp/client.rs),
           claim_term (p1_model_gate.rs)
```

Two soundness guards came with it:

1. **Arm-derived witness grid.** The funnel evaluates every key the spec names
   plus one miss, so a synthesis that drops an arm cannot agree vacuously. A
   mutant with one arm removed is asserted to disagree on that key and to agree
   on the others.
2. **Case preservation.** `normalize_prose` no longer lowercases inside
   backticks — Neon showed `"HTML5"` would become `"html5"`. A dispatch with
   `"HTML5"` -> `"Markup"` is pinned.

The sample grid also covers every primitive integer type now (`u8`..`usize`),
which is why `kind_rank` (`-> u8`) can reach `derived` instead of `compiled`.

### Non-literal dispatch: honest refusal, not a bogus predicate

A `match` explanation whose keys or values are not ground literals
(`Self::Null`, `other(x)`) used to fall through to the predicate frame, which
read the word `when` as the subject and produced a `predicate` effect. The
synthesis then refused with `a predicate is a claim, not a program` — the wrong
reason, at the wrong stage.

`project_prose` now recognises the dispatch **shape** (a named function, at
least two `… when …` clauses, a final `otherwise`) and refuses it by name when
`dispatch` cannot admit the parts:

```
refused_spec:  186 -> 213
refused_synth: 488 -> 461
exact:          11 -> 11
wrong:           0 -> 0
```

The single value return is not a dispatch shape and still parses. A unit test
pins both the refusal message and the single-conditional case.

### Code consistency, first slice: contract vs body

`rheo ask <file.rs> "is fn X illogical?"` now judges the `///` contract against
the body over the shared effect IR. The name is erased (a label, not a
mechanism) and a sum fold normalises to a sum reduction, so the loop and the
prose are one mechanism.

```
classify  /// returns 1 when x > 10; otherwise 0   -> yes
wrong     /// returns 2 when x > 10; otherwise 0   -> no: return value 2 vs 1
plain     /// adds two numbers                     -> refused: contract outside
missing                                            -> refused: no function
unnamed   "is this function illogical?"            -> refused: name the function
total     /// returns the sum of xs (body: loop)    -> yes (fold == reduce)
```

Real dogfood: `intent_of` refuses because its body is a nested block;
`compound` refuses because it has no `///` block. The verdicts are authored
(5/5, 0 false); workspace docs are descriptive, not mechanism sentences. That
is the next gap: a contract lexicon for ordinary doc prose, or a named refusal
forever.

### The scanner was explaining comments: corrected counts

Both workspace scans searched for the text `fn ` anywhere, including inside
comments and strings. A comment containing `is fn X illogical?` was sliced as a
"function" and explained. The scans now accept a `fn ` only when it starts a
function item (empty or modifier-only line prefix).

Corrected, honest counts:

```
code-prose:  exact=985 refused=3777 wrong=0   (was 1107 / 4043)
round-trip:  exact=10 idempotent=7 derived=3 compiled=5 wrong=0  (was 11/8/4)
```

The three derived bodies are unchanged; the difference was 129 prose/string
slices that should never have counted.

### Ordinary doc prose is not a contract: 496 parses, 2 real

`project_prose` is a mechanism reader, not a contract reader. Applied to the
workspace's doc comments it accepts **496 of 1,035** as mechanisms — but they
are descriptions:

```
One action only: this is the measured baseline.
Parse a linear expression like `3x + 2y - z` ...
Max-min fairness: maximize the smallest allocation subject to ...
```

Judging a body against such a "contract" would produce false verdicts. The
checker now requires the doc's **leading predicate** to be a declared mechanism
(`returns`, `keeps`, `maps`, `opens`, …). Measured with the gate:

```
doc-contracts: functions=4804 documented=1035 mechanisms=2 refused=0
  2 = the authored fixtures (classify/wrong, total)
```

Both are fixtures; **0 real workspace docs** are mechanism-shaped. The
extension from mechanism docs to ordinary prose is therefore closed by
measurement: it would need a contract lexicon, not a permissive parse. The next
capability is a closed expression term (`SpannedTerm`), where the fence is
syntax, not English.

### Closed string predicate: derived 3 -> 4

The first expression term is the string predicate:

```
body:  if subject.ends_with('s') && !subject.ends_with("ss") { return "are"; }
       "is"
prose: `copula` returns `"are"` when `subject.ends_with('s') && !subject.ends_with("ss")`;
       otherwise `"is"`.
synth: if subject.ends_with('s') && !subject.ends_with("ss") { return "are"; } "is"
```

The condition is carried as data but validated against a closed vocabulary:
`ends_with`/`starts_with`/`contains` (string or char literal) and `is_empty` on
the function's own `&str` parameter, with `!`, `&&`, `||`, parentheses. A
closure (`|c| c == 's'`) and a free call refuse.

```
round-trip: exact=11 idempotent=7 derived=4 compiled=6 wrong=0
  derived: kind_name, kind_rank, copula, claim_term
```

The funnel exercises the predicate's own literals plus derived strings
(`s`, `ss`, `xs`, `sss`, `xss`), so a mutant that drops the negation disagrees
on `ss` and agrees elsewhere; a closure is refused by the same parser.

### The predicate is a term, not surface text

`string_predicate` now parses into `StrPred` (Atom/Not/And/Or over the closed
string methods) and stores the **Rust projection** in the `Spec`. The observed
surface is no longer carried.

```
surface: subject.ends_with('s') && !subject.ends_with("ss")
rust:    subject.ends_with('s') && !subject.ends_with("ss")
go:      strings.HasSuffix(subject, "s") && !strings.HasSuffix(subject, "ss")
```

The Go emission is the language-neutrality witness: one term, two emitters.
Precedence canonicalises redundant parentheses (`a || (b && c)` -> `a || b &&
c`), so the emitted Rust is the meaning, not the keystrokes. `wrong=0`,
`derived=4`; a closure or a free call still refuses at the parser.

### The expression algebra, first slice: 21/21 and a three-stage composition

`Term` (`Lit | Var | App { op, args }`) now exists with a closed operator table,
fixed arity, depth <= 4, a byte span per node, and Rust + Go emitters. The
string predicate is parsed into it and the `Spec` carries the Rust projection.

The falsifier's third arm is met by a new three-stage composition:

```
request: keeps the xs when x > 0 and maps each x to x * 2 and returns the sum of them
source:  xs.iter().copied().filter(|x| *x > 0).map(|x| x * 2).sum()
prose-corpus: requests=21 exact=21 refused=0 wrong=0
```

```
round-trip: exact=11 idempotent=7 derived=4 wrong=0
code-prose: exact=1002 refused=3803 wrong=0   (grew because the workspace grew)
```

Honest scope: the algebra is used by the string predicate; `compute`, `map`,
`filter`, `guard`, and `return` still carry strings. The falsifier passes on the
composition, not on a completed migration. The next slice is to move those
payloads onto `Term` and delete the ad-hoc validators.

### The compute body is a term, and commutativity is canonical

`synth_with`'s compute branch now parses `left op right` into `Term` and emits
its canonical spelling. The canonical order is literals, then names, then
applications; `0`/`1` identities fold.

```
request: `k` returns `b * a`
synth:   a * b
equal on samples: yes
```

The funnel's `derived` stays 4: no workspace body in the corpus is a
commutative pair, so there is nothing to differ. The property is pinned by
`a_commutative_term_synthesizes_a_different_but_equal_body`; the falsifier was
met by the three-stage composition. `map`, `filter`, `guard`, and `return`
still carry strings; moving them onto `Term` is the next slice.

### The tests are the contract: 7 satisfied, 0 violations, 70 refused

When the doc is not a mechanism, `is fn X illogical?` now falls back to the
function's own literal-argument tests: `assert_eq!(X(<literal>), <literal>)`.
The body is evaluated on those arguments and compared with the assertion.

```
workspace: satisfies=7 violates=0 refused=70   (library code; tests/ excluded)
```

The dogfood found a real defect in the checker: string literals were not
unescaped, so `"one \n two\tthree"` reached the evaluator with literal
backslashes and produced **2 false violations** (`compact_quote`). After
`unescape`, both hold and violations are 0. That is the value of using the
workspace's own tests as the oracle: the checker's bugs surface as violations
against code that already passes `cargo test`.

The 70 refusals are honest: calls to other functions, non-literal arguments,
structs, and bodies the evaluator cannot run. A function with no literal test
refuses with `no literal-argument test`.

### Rank ordinals are measurements: 108 -> 110, 0 false positives

`42nd` and `43rd` were skipped as dates, so a rank contradiction had no key.
An ordinal in a **rank frame** — `placed`/`ranked` before it, or `most` after
it — is now a `rank` measurement:

```
claim:    The YouTube channel Chuchu TV is placed 42nd ...
evidence: ChuChu TV is the 43rd most subscribed YouTube channel ...
key:      (chuchu tv, rank)  42 vs 43  -> contradiction
```

```
vitaminc: found=108 -> 110, false_positives=0
miss-class: numeric-no-topic 19 -> 18, numeric-shared-key 4 -> 3
```

A bare ordinal (`the 25th`) and an ordinal with a unit (`18th century`) stay
outside the frame. The two gains are on the external VitamINC corpus, not an
authored one.

### Irregular plurals: measured, no gain, reverted

`15,000 people` now binds `person` through a closed irregular-plural table
(`people`, `children`, `men`, `women`, `feet`, `mice`, `teeth`, `geese`). The
VitamINC measurement is unchanged: **110/200, 0 false positives**.

The reason is soundness, not coverage: the Henry Schein pair is
`14,000 employees` vs `15,000 people` (two synonyms, no shared key), and the
Burkina Faso pair is `more than 100 people` vs `more than 50 people` — both
lower bounds, which can hold together, so the law correctly refuses. Reverted;
the boundary is synonymy and bound overlap, not the plural.

### One reader for a function slice and its contract (-92 lines of copies)

Four hand copies of "find `fn name(`, balance braces, read the `///` block"
had drifted: the doc extraction was fixed in `route.rs` only, and the
parameter parse existed twice. They are now one module
(`rheo_reason::code_source`): `function_slice`, `parameter_names`,
`documented_contract`, used by the explainer route and the test-derived
contract checker.

```
test-contracts: satisfies=7 violates=0 refused=72   (unchanged verdicts)
```

The duplication is the kind of defect that silently diverges; the logic is
now read once.

### A fronted `Based on N reviews` takes the pronoun: 110 -> 114

`Based on 37 reviews it was rated 68 % .` has no comma, so the clause subject
was read as `based` and the review count and percentage never met the
evidence's `the film`. A sentence-initial `Based on …` is a fronted adjunct
regardless of punctuation; the pronoun after it is the subject and binds to the
document topic.

```
vitaminc: found=110 -> 114, false_positives=0
miss-class: entity-mismatch 19 -> 15
```

The four rows are the reviewer-rating class (37/39 reviews, 68/64 %): claim and
evidence now share `(film, review)` and `(film, percent)`. External corpus, not
an authored one.

### The currency property of a scaled phrase: key fixed, corpus worse

`The Night Before earned over $ 3.7 million` vs `The film made … $ 3.6 million on
its first day`: the evidence's second amount bound the property `film`, not
`day`, because the currency window stopped four tokens after the number
(`million, on, its, first`).

A narrow law — a scale word followed by a preposition takes the phrase's head —
does fix the key (`day` on both sides), but the corpus fell **114 -> 113** with
0 false positives: the change costs one shared-key row elsewhere. Reverted and
recorded. The pair needs the *first* amount's property left alone as well, or a
subject-role law, not a wider window.

### A scaled amount in a temporal adjunct measures the unit: 114 -> 116

`The film made … $3.6 million on its first day`: the amount bound `film`, not
`day`, so `over $3.7 million` had no common key with it.

A wider currency window fixed the key but cost a row (114 -> 113, reverted).
The law that works is narrower: **only** a scaled amount followed by a temporal
preposition (`on`, `in`, `during`, `by`) and a temporal unit takes that unit as
its property. `$550,000 from its Thursday preview screenings` is not this frame.

```
vitaminc: found=114 -> 116, false_positives=0
property-mismatch: 2 -> 0
numeric-no-shared-key: 39 -> 37
```

External corpus; the two rows are the `Night Before` pair.

### Two stated differences disagree: 116 -> 118

`The difference in the records time is 9 seconds` vs `…, an 11-second
difference`: the pair states the same difference twice with different values.

The first law compared each statement with the **computed** difference
(25 − 14 = 11) and produced a false positive: a SUPPORTS row where claim and
evidence both say 9 (arithmetically wrong, but consistent with each other).
The judgment must be between the **stated** values, not against the arithmetic:

```
claim 9, evidence 9   -> consistent (SUPPORTS)
claim 9, evidence 11  -> contradiction
```

```
vitaminc: found=116 -> 118, false_positives=0
```

The durations still ground the frame (a sentence must say `difference` and a
number of seconds); the pair's own values decide.

### The theatre pair and the copula subject: no gain, reverted

`The film had projections in less than 2,800 theatres` vs `In its opening
weekend , the film is projected to gross … from 2,960 theaters`: the claim's
entity is `film`, the evidence's is `opening` (the fronted phrase), so the
keys never meet.

Two general-looking fixes were measured and both left the corpus at **118/200,
0 false**: a British/American property table (`theatre`/`theater`) and a copula
fallback in `clause_subject` (`the film is projected`). The entity is still
`opening`, which means the fronted-phrase handling wins before the copula path.
Reverted. The earlier all-preposition fronting experiment cost 27 rows
(102 → 75); this corner needs a subject-role law, not another fronting toggle.

### Fronted-phrase subjects: third attempt, 118 -> 99, reverted

The theatre row's defect is now exact: `main_verb` picks `weekend` (a WordNet
verb) inside `In its opening weekend`, so the clause subject is the fronted
phrase and the amount binds `opening`, not `film`.

A subject-role attempt — skip main-verb candidates before the fronted comma,
fall back to a copula after the comma, and normalise British/American
properties — measured **99/200** with 0 false positives (was 118). The
token-level skip changes subjects across the corpus.

This is the third fronted-adjunct regression:

```
all-preposition fronting      102 -> 75
scaled-currency window        118 -> 113
main-verb skip + copula       118 -> 99
```

Reverted. The boundary is now recorded as a design fact: fronted-phrase
subjects cannot be repaired by another token toggle; they need a syntactic
role layer (a phrase boundary with its own role) — the same term/AST direction
as the code side, not another heuristic.

### The temporal clause layer: four rules, 118 -> 120

The theatre pair needed a scoped `Clause`, not a broad toggle. Four laws, each
necessary:

1. a temporal fronted PP (`in its opening weekend ,`) ends at its comma; the
   main verb search starts after it, so `weekend` (a verb lemma) is not the
   clause verb;
2. a verb after `to` is an infinitive, not finite (`to gross $12 million`);
3. a copula after the phrase carries the subject when no finite verb exists
   (`the film is projected`);
4. a closed British/American property table unifies `theatre`/`theater`.

```
vitaminc: found=118 -> 120, false_positives=0
```

The earlier failures are the lesson: the broad versions (all prepositions, any
copula) cost 19-27 rows; the temporal-only scope with the infinitive rule
gains. The comma mapping was the second bug: tokens carry no punctuation, so
`comma_positions(sentence)` is the only way to find the phrase end.

### A release date is a measurement: 120 -> 122

`The movie will be released on 25 November 2015` vs `… will release on
November 20 , 2015`: a release cue plus a date is a `release` measurement on
the document's topic, with the date encoded as `YYYYMMDD`. Two different dates
contradict.

```
vitaminc: found=120 -> 122, false_positives=0
```

The validity date is cleared (the value *is* the date), so the comparison does
not require overlapping dates. The risk — a film released in several countries
on different dates — did not appear on the 200 SUPPORTS rows.

### A work named in object position is the topic: 122 -> 125

`Under 78 people reviewed The Night Before` vs `based on 78 reviews`: the
topic was the description `film`, so the claim's `(night before, review)` and
the evidence's `(film, review)` never met. The work is named only as the
object of `reviewed`.

The topic priority is now: unique subject name, then a sentence-initial title,
then a **unique proper name in object position** (excluding sources such as
`On Rotten Tomatoes` and person introductions `stars/directed/…`), then a
unique description.

```
vitaminc: found=122 -> 125, false_positives=0
```

The source exclusion is what makes it safe: the rating site is a name too, but
it is not the work. The risk — a lone person name as the only object — did not
appear on the 200 SUPPORTS rows.

### The 75 remaining VitamINC misses, read from data

The harness can now print every miss (`RHEO_VITAMINC_ALL=1 miss<TAB>class<TAB>claim<TAB>evidence`).
The 125/200 state leaves 75:

```
numeric-no-shared-key 40   non-numeric 26   numeric-no-topic 6   numeric-shared-key 3
```

Reading the 40, they are semantic, not syntactic:

- **synonymy**: `14,000 employees` vs `15,000 people` — no shared key, and the
  under/over bounds can both hold.
- **scale without a denominator**: `rating of less than 5.6` vs `5.7/10` — the
  claim has no scale; inferring `/10` would be a guess.
- **entity number/plural**: `PlayStation 3 and Xbox 360 versions` vs `… version`;
  adding `fps` to the unit table was measured at **125/200, 0 false** (no gain)
  and reverted.
- **events**: `born` vs `died` on the same date — a person can die on their
  birth date; the label needs role semantics.
- **ordinal properties**: `90th appearance` vs `91st season` — different
  properties.
- **paraphrase/negation**: `fixtures appeared in June` vs `were not announced on
  18 June`.
- **no consistency**: `1-1 draw` vs a report that also says `1-1`; refusing is
  correct.

The boundary is now explicit: another window or unit toggle will not move
these. They need a semantic layer (synonym sets, scales, role frames) or a
different corpus.

### The two requested semantic laws, measured and rejected

- **Rating scale** (a bare score in [0, 10] is `/10`): **125 -> 121**, 0 false.
  It fires on incidental small numbers near a rating cue (`3 reviews`, ranks),
  shifting keys. Reverted.
- **Employee/person synonym** + irregular plural (`people` -> `person` ->
  `employee`): **125 -> 125**, 0 false. The Henry Schein pair is not a binding
  failure: the claim is `<14,000` and the evidence `about 15,000`; an
  approximate bound overlaps the range, so the conflict is correctly refused.
  Reverted.

The plateau at 125 is not for lack of a synonym table; it is the bound and
role semantics underneath.

### Method chains: code→prose 1,008 -> 1,092

The refusal histogram (827 `not a single conditional`, 630 nested, 570 binding,
…) showed the residue is mostly method chains. A chain law quotes the body
verbatim:

```
`f` returns `xs.iter().copied().map(|x| x * 2).collect()`.
```

```
code-prose: exact=1008 -> 1092, refused=3826 -> 3743, wrong=0
```

This is coverage, not derivation: the explanation is the body. The round trip
still refuses a chain because the closed `eval` law carries a single call, not
a chain. The `not a single conditional` class fell 827 -> 743; the next largest
classes are nested blocks (630), binding bodies (570), and sequence shapes
(482).

### Chain law corrected: booleans are not chains

The first chain law accepted `line.ends_with(…) || line.starts_with(…)` as a
chain and produced a wrong spec (`is_page_furniture` evaluated `true` instead
of the body). A chain has no boolean operator; `||`/`&&` now refuse.

```
code-prose: exact=1008 -> 1080, wrong=0
round-trip: exact=12 idempotent=8 compiled=7 wrong=0
```

The +72 is the genuine chain coverage; the 12 boolean explanations are back to
honest refusals.

### The document-scoped rating scale: 125 -> 121, rejected again

Reading a bare score on the scale the document states (`/10`) was expected to
be safer than a global [0, 10] rule. It is not: **125 -> 121**, 0 false. The
losses are in rating-heavy documents that *do* state `/10`, where incidental
small numbers near a rating cue (counts, ranks) become scores.

Both the global and the document-scoped variants are rejected. The claim
`rating of less than 5.6` has no attested scale; inferring one from another
sentence is a guess the corpus punishes. Reverted.

### Comparative deltas and hyphenated names: the T-Series row

`under 7 million more subscribers than PewDieDie` vs `more than 7 million more
subscribers than PewDiePie`: the total (`105 million subscribers`) and the
delta both mapped to `subscriber`, so the per-key ambiguity guard dropped them.

A comparative law (a delta is `<noun> more`, not the total) fixes the key
classification but not the row: the claim's entity is `t series youtube` and
the evidence's is `youtube`. `T-Series` is split by the tokenizer (`t`,
`series`), and the type noun (`youtube`) is kept in the claim's subject.

Measured: **125/200, 0 false** (no change), reverted. The next law is a
proper-name join (`T-Series` is one hyphenated name) plus a type-head
projection (`<Name> YouTube channel` -> `<Name>`), which is a tokenizer/name
change, not another measurement rule.

### The name layer: 125 -> 129

`T-Series YouTube channel` vs `the YouTube channel`: `T-Series` was split
(`t`, `series`), the type brand `YouTube` was kept, and the topic fell back to
the single letter `t`.

Three laws, one layer:

1. `<Name> <brand> <category>` — a declared platform-brand set (YouTube,
   Facebook, …, ten) and a category-noun set (channel, film, album, …, twelve):
   the brand and category are the type, not the name.
2. A hyphenated proper name is one name (`T-Series`, from the source spelling).
3. The document topic uses the projected name, so `T-Series YouTube channel`
   and `the YouTube channel` are the same work.

```
vitaminc: found=125 -> 129, false_positives=0
```

Four rows; the name layer is the first change in this stretch to move the
corpus by more than one.

### Test contracts beyond assert_eq: 7 -> 8, 0 violations

Two extensions, measured together:

1. a positive `assert!(f(<literal>))` is a value observation (`true`), not only
   `assert_eq!`;
2. the function may call a helper **in the same file**; the checker evaluates
   the file's functions as a closed set instead of an empty map.

```
test-contracts: satisfies=7 -> 8, violates=0, refused=72 -> 71
```

The +1 is a real workspace function; violations stay 0. The truth-assert path
alone moved nothing (the asserts call helpers); the closed function set is what
made it evaluable.

### The FPS pair: unit binds, clause subject does not

`PlayStation 3 and Xbox 360 versions … run at less than 45 fps` vs `… while
PlayStation 3 and Xbox 360 version … run at 60 fps`: adding `fps`/`mph`/`kph`
to the closed unit table makes both numbers measurable, but the keys still do
not meet.

The evidence sentence has **two clauses** (PS4/XboxOne at 60 fps, PS3/Xbox360
at 60 fps); `clause_subject` is computed once per sentence and picks one
platform set, so the claim's PS3/Xbox360 fps and the evidence's PS3/Xbox360 fps
land on different entities. A unit tail also leaks the next clause's subject
(`fps playstation`).

Measured: **129/200, 0 false** (no gain), reverted. This is the per-clause
subject problem again; the earlier clause-splitting attempt cost 27 rows
(102 -> 75), so it needs a role layer, not a unit or a window.

### Coordinated clauses: 129 -> 131

`The PS4 and Xbox One versions … run at 60 fps , while PlayStation 3 and Xbox
360 version … run at 60 fps`: one sentence, two clauses with their own
subjects. `clause_subject` was computed once per sentence, so the claim's
PS3/Xbox360 `45 fps` and the evidence's PS3/Xbox360 `60 fps` landed on
different entities.

The clause layer splits a sentence at ` while `, ` but `, and `; ` and measures
each clause independently (the full sentence stays the citation). Only
coordination splits; a comma inside a phrase does not, which is why the earlier
comma split lost 27 rows. The abbreviation table (`fps`, `mph`, `kph`) makes
the units.

```
vitaminc: found=129 -> 131, false_positives=0
```

Two rows; the FPS pair.

### The 26 non-numeric rows are world knowledge

At 131/200 the non-numeric class is what remains:

- `Astravyets is near Vilnius` vs `… near Wilno` — Wilno is Vilnius; a
  historical exonym, not a syntactic key.
- `Sky Sports Mexico` vs `SKY México` — a real alias with an accent and an
  extra token; no shared syntax key.
- `Bjorn Agren plays guitar in Razorback` vs a list of founder members — an
  entailment over a membership list, not a measurement.
- `A-Gon's real name is Pipavin Gonzalez` vs `… nicknames A-Gon … Adrian Savin
  Gonzalez` — the evidence never states a real name.
- `marine sirocco breeze` vs `mistral and scirocco` — lexical entailment and a
  paraphrase.

No window, unit, clause, or name rule reaches these. They need a declared
knowledge layer (a gazetteer/alias lexicon) or a semantic model the project
forbids in the answer path. The syntactic external work is exhausted at 131;
this is recorded as a boundary, not papered over with an alias table fitted to
the corpus.

### Option literals: the scanners parse them, the rows do not move

`code_eval::Value` already models `Some`/`None`, and the evaluator constructs
them. The two scanners' `literal` parsers did not, so a `Some(3)` expectation
was "non-literal". Parsing it changed the classification but not the result:

```
value_contract_scan: pairs 106 -> 116, exact 16 -> 16, mismatch 0
test-contracts:      satisfies 8 -> 8, violations 0
```

The ten reclassified pairs refuse at the **argument** side: locals built by
calls, structs, enums, borrows. The 62 (now 66) setup-dependent arguments are
not Option expectations, so extending `Value` to tuples/enums would be a large
parser change with no measured demand. Reverted and recorded.

### The evaluator setup layer: 16 -> 17 exact, mismatch 0

The refused arguments are setup values, not expectations. The layer:

- a test's `let` at the function body's depth is evaluated and passed to the
  assertion; a multi-line struct literal accumulates until its `;`;
- `None` is an expression, not only a pattern; `Some(..)` constructs a value;
- a closed constructor table: `Vec::new`, `String::new`, `Box::new`;
- the evaluator already had `Value::Struct`, so the struct literal needed no
  external schema — the literal declares its fields.

```
value-contract: pairs=116 exact=16 -> 17, mismatch=0, refused=99
```

The path was: struct literal -> `None` unbound -> `Vec::new` unknown ->
`Box::new` unknown. Each was a real gap; the row (`edit_plan(step).len() == 1`)
is now exact. The remaining 99 refuse on call-built locals (`&solution`) and
types outside the model, which is the next boundary.

### Test contracts as relations: 7 -> 8 real functions, 0 violations

A test may state a **relative** observation, not only a value:
`assert!(kind_rank("definition") < kind_rank("passage"))`. The checker now
evaluates both sides (a call to the named function with literal arguments, a
literal, or a method on a call), applies `<`, `<=`, `>`, `>=`, `==`, or `!=`,
and counts the row. `assert_ne!` is the same law with `!=`.

```
test-contracts: satisfies=8, violates=0, refused=183
```

The honest series is **7 -> 8**: `kind_rank` (four ordinal relations) is new,
and `split_words` now checks two rows instead of one.

**A fixture was being counted.** The earlier "8" included `below`, a function
defined only inside the `SOURCE` raw string of `test_contract.rs`'s own unit
test. The checker read quoted `assert!` as code. Assertions are now read from
code only: string, raw-string, and comment contents are blanked (newlines
preserved) before a line is considered, while the real line supplies the
literal arguments. The unit test `a_false_relation_is_a_violation` is what
exposed it: the gate read the fixture and reported `violates=1`.

Two more defects fixed on the way: `call_arguments` used `rfind(')')`, so
`discover(...).is_empty()` was read as a call with arguments `"...").is_empty(`
and never reached the fallback; it now matches the balanced closing paren.

### Byte/hex/suffix lexer: reached further, moved nothing

To bind the multi-line ANSI sample in `cmd_help`, the setup scanner and the
evaluator lexer gained: a balanced multi-line `let` terminator, `\xHH`
escapes, byte literals (`b'['`), hex integers (`0x1b`), and numeric suffixes
(`0usize`). The sample is now bound and the refusal moves from "non-literal
argument" to "expected an identifier" inside `strip_escapes` (range expressions
and method chains): **exact 17 -> 17, mismatch 0**. No verdict rise, so the
lexer addition is recorded and reverted; the relation law above is the gain.

### The string fragment: 17 -> 18 exact, 8 -> 9 satisfied

`strip_in_book_cue` was the measured boundary. Its refusal chain, read in
order:

1. `expected ]` at `starts_with(['?', '.', '!', ',', ';'])` — no list literal;
2. `for cue in [...]` — no `for`;
3. `let Some(at) = lower.find(cue) else` — no let-else, no `find`;
4. `out[..at]` / `out[at + cue.len()..]` — no ranges;
5. `match (before.is_empty(), after.is_empty())` — no tuple, no tuple pattern;
6. `trim_end` / `trim_start` — missing methods.

The fragment added one general capability per gap; none is specific to the
function. `starts_with`/`ends_with`/`contains`/`trim_*_matches` take a list as
"any of", which is the Rust array-pattern meaning.

```
value-contract: pairs=116 exact=17 -> 18, mismatch=0, refused=99 -> 98
test-contracts: satisfies=8 -> 9, violates=0, refused=183 -> 182
```

`strip_in_book_cue` now evaluates all three of its calls:
`"Who died in this document?" -> "Who died?"`, including the punctuation join.

`discover` (functions.rs) still refuses: `BTreeSet::new()`, a module-qualified
`reader::pages`, and closure chains are outside the value model. That is the
next boundary, not a window.

### Destructuring bindings: 1,084 -> 1,109 exact, wrong 0

The largest remaining refusals are shapes, not semantics. `let (a, b) = expr;`
was refused because the binding name had to be a plain identifier (446 rows).

A tuple pattern is **quoted verbatim** like any other binding:
`binds `(low, high)` to `bounds(xs)``. The pattern is data; nothing is
resolved or inferred, so the law is coverage, not derivation.

```
code-prose: exact=1,084 -> 1,109, refused=3,773 -> 3,749, wrong=0
(one new refused row is the unit test added with the law)
destructuring refusals: 446 -> 279 (the rest move to deeper shape refusals)
```

The baseline had drifted from the recorded 1,080; the measured pre-change
figure on this tree is 1,084.

### Tuple destructuring and Result in the evaluator: measured, no rise

`let (a, b) = <tuple>`, `Ok`/`Err`, `?`, `unwrap`/`expect`/`unwrap_or`,
`is_ok`/`is_err`, and unary `&` were implemented, then measured:

```
value-contract:  exact=18 -> 18, mismatch=0
test-contracts: satisfies=9 -> 9, violations=0
```

No rise: the rows at that boundary also need struct values (`Exact`, `Unit`),
module calls, or filesystem fixtures. `extract` fails much earlier in
`sentences`; `doc_relpath` needs `Path::new`. Reverted.

### Round trip re-measured: exact 13, derived 5

```
round-trip: exact=13 idempotent=8 compiled=6 wrong=0
derived: kind_name, total, kind_rank, copula, claim_term
```

The last recorded figure was exact 12 (8 idempotent, 4 derived); the workspace
scan is not fixed, so this is an observation of the current tree, not a claim
that the destructuring law alone produced the fifth body. `derived > 4` now
holds with `wrong=0`.

### The single-expression body: 1,109 -> 1,506 exact, wrong 0

The `not a single conditional` class (758) was not loops. Reading the bodies
showed atoms and verbatim expressions: `true`, `"report"`, `None`, `plan`,
`vec![...]`, `Json::Null`.

Three measured variants, only the last kept:

| variant | exact | wrong | verdict |
| --- | --- | --- | --- |
| leading `for` + tail, no bindings | 1,109 | 0 | +0 rows; also changed a working block+tail test, removed |
| any single expression, incl. `\|\|`/`&&` | 1,778 | **1** | round trip made `true` from a disjunction — rejected |
| atoms only (`true`, `"x"`, `None`, ident, path) | 1,170 | 0 | +61, sound but narrow |
| single expression, propositions refuse | 1,506 | 0 | **kept**, +397 |

```
code-prose: exact=1,109 -> 1,506, refused=3,749 -> 3,354, wrong=0
round-trip: exact=13 idempotent=8 derived=5 wrong=0
```

The kept law quotes the body verbatim; a top-level `;`, a control keyword,
`||`/`&&`, a comparison, or unbalanced brackets refuses. The boundary is the
lesson of the rejected variant: a proposition restated as a value let the
round trip synthesize a constant that disagreed with the original on the
witness grid.

### Control-valued bindings compose: 1,506 -> 1,525 exact, wrong 0

The `a binding body is not one expression` class (618) is mostly struct
literals and test fixtures, but 52 bindings have a control value:
`let x = if c { a } else { b };` (23) and `let x = match … { … };` (29).

The law composes the value's own explanation with the rest's:

```
let name = match kind { 1 => "one", _ => "many" }; name
-> `label` binds `name` to `"one"` when `kind` is `1`; otherwise `"many"`;
   and returns `name`.
```

No quoting of the control block; the existing `if`/`match` law supplies the
sentence, and the binding verb replaces `returns`. A `if let`/`while let`
value still refuses (its condition is a pattern, not a proposition).

```
code-prose: exact=1,506 -> 1,525, refused=3,354 -> 3,338, wrong=0
binding-body refusals: 618 -> 547 (the rest move to deeper shape refusals)
round-trip: exact=13 idempotent=8 derived=5 wrong=0
```

+19 exact from 71 reclassified: the rest of the composition still refuses
because the tail (often an assertion or an unsupported operator form) is
outside the explainer.

### One-expression bindings: 1,525 -> 1,632 exact, wrong 0

The same law, widened from a control value to any one expression: a struct
literal and a closure are a value; a block is not. The control case composes
with its own law, the rest are quoted:

```
let step = Step { title: title.to_string(), files: Vec::new() };
-> `plan` binds `step` to `Step { title: title.to_string(), files: Vec::new() }`; and returns `step`.
```

```
code-prose: exact=1,525 -> 1,632, refused=3,338 -> 3,232, wrong=0
round-trip: exact=13 idempotent=8 derived=5 wrong=0
```

`single_value` is the acceptance test: balanced brackets, not starting with
`{`. A block value still refuses.

### Block bodies compose: 1,632 -> 1,737 exact, wrong 0

A branch or a tail is itself a body. The measured classes `a nested block or
binding is not the shape` (716) and `a control or binding statement is not the
sequence shape` (690) are mostly blocks with bindings or statements inside.

The law: when a block body is not a flat statement list, explain it with the
same laws and splice its clause:

```
if text.chars().count() <= 100 { text.to_string() }
else { let mut out = ...; out.push('x'); out }
-> when `text.chars().count() <= 100`, then `text.to_string()`;
   otherwise binds `out` to `text.chars().take(99).collect()`;
   then `out.push('x')`; returns `out`.
```

Three refinements, each measured:

| variant | exact | wrong | verdict |
| --- | --- | --- | --- |
| block bodies compose | 1,783 | **4** | four explanations embedded a literal backtick and re-split the sentence — rejected |
| + backtick guard (refuse a body containing one) | 1,732 | 0 | sound; cost 51 rows |
| + empty-tail and nested control branches | 1,907 | 0 | ambiguous (`when x, when y, …; otherwise b; otherwise c`) |
| + nested control branch refuses | 1,737 | 0 | **kept**, cost 170 rows for an unambiguous sentence |

```
code-prose: exact=1,632 -> 1,737, refused=3,232 -> 3,132, wrong=0
round-trip: exact=13 idempotent=8 derived=5 wrong=0
```

The remaining top class is `a control or binding statement is not the sequence
shape` (750): a control block in the *middle* of a statement sequence, which
the leading-block and block-tail laws do not reach.

### A control block mid-sequence: 1,737 -> 1,982 exact, wrong 0

`sequence` refused any statement containing braces or a control keyword (750
rows). A statement is now one of: a flat call (quoted `then …`), a binding
(`binds x to …`), or a control block (explained by its own law and spliced).

Three measured steps:

| change | exact | wrong |
| --- | --- | --- |
| mid-sequence control/binding statements | 1,818 | 0 |
| a binding statement without its `;` (the split consumed it) | 2,074 | 0 |
| a tail that is a block is explained as a block, not quoted as a value | 1,982 | 0 |

The third **lowered** the count by 92 and is the honest result: quoting
`returns `if c { … } tail`` was a false claim about the returned value.
The sequence now ends with the block's own clause and its return, or refuses.

```
code-prose: exact=1,737 -> 1,982, refused=3,132 -> 2,890, wrong=0
round-trip: exact=13 idempotent=8 derived=5 wrong=0
```

A trailing `;` already means "no returned value" (the empty tail is skipped),
so `fn t() { let x = 1; assert_eq!(x, 1); }` is `binds x to 1; then
assert_eq!(x, 1)`, not a return. The top remaining class is `not a single
conditional` (782): a body that is a bare conditional or loop with no
recognized tail.

### Comments and nested propositions: 1,982 -> 2,098 exact, wrong 0

Reading the `not a single conditional` class (782) showed two shapes, not one:

1. **A line comment between statements** (287 bodies start with `let` and the
   next binding is behind a comment). A comment is not code: it is skipped
   before parsing and never quoted. The transfer check now compares a quoted
   span with the body's code (comments removed) as well as the raw body; the
   first version produced one wrong because the quote was the code with the
   comment cut out.
2. **A comparison nested in a call argument** (`find(|page| page.number == n)`).
   The proposition boundary was `flat.contains("==")`, which refused any value
   expression containing a comparison. It is now a **top-level** check: only an
   operator outside brackets makes a proposition.

```
code-prose: exact=1,982 -> 2,098, refused=2,890 -> 2,778, wrong=0
round-trip: exact=13 idempotent=8 derived=5 wrong=0
```

+116: +36 from comments (with one wrong fixed by the code-to-code check), +80
from the top-level proposition rule.

### External re-measure after the code-prose law: 131/200, 0 false

```
vitaminc: found=131 false_positives=0 precision=1.0 recall=0.655
misses: 26 non-numeric, 33 numeric-no-shared-key, 6 numeric-no-topic,
        4 numeric-shared-key
```

The 69 misses are the recorded semantic families: approximate bounds
(`14,000 employees` vs `about 15,000 people`), rating scales without an
attested denominator, event roles (`born`/`died` on one date), ordinal
properties (`90th appearance` vs `91st season`), and world knowledge
(exonyms, aliases, membership entailment). No syntactic law is safe here; the
next gain needs a declared knowledge layer, not another window.

**Measurement-integrity note.** The `Go spec transfer 8/41` row has no
in-repo harness; `cargo test` cannot reproduce it. It is now marked historical
in `tasks.md`. A metric without a test is not a measurement.

### The alias/knowledge layer: two measured zeros, reverted

The recorded semantic rows were probed against a declared normalization, not
string similarity.

**1. Plural measure noun** (`minute`/`minutes`, `copy`/`copies`,
`version`/`versions`) in `canonical_property`, with a closed keep-list for
words that only look plural (`news`, `series`, `status`, …).

```
vitaminc: found=131 -> 131, false_positives=0
```

**2. One measure under several adverbs** (`globally`/`worldwide`/`overall` ->
`total`), aimed at `The Night Before … $33M globally` vs `… worldwide total
of $33.2M`.

```
vitaminc: found=131 -> 131, false_positives=0
```

Both reverted. The reason is structural, not a missed table entry:

- the **non-numeric** misses are spatial/membership claims
  (`Astravyets near Vilnius` vs `near Wilno`, `plays guitar in Razorback` vs a
  founder list) or unsupported inferences. The engine's contradiction law is a
  numeric-measure law; alias equality makes such a pair *consistent*, which is
  not a refutation, so `found` cannot rise.
- the **numeric** misses are compatible bounds (`over 6M` vs `over 7.5M`), an
  unstated scale (`5.6` vs `5.7/10`), or a different measure under a shared
  word (`North America gross` vs `outside North America`), and single-token
  entity typos (`Ramus`/`Rasmus`) that only string similarity could bridge —
  which the project forbids.

A knowledge layer that would raise `found` is not an alias table; it is a
declared measure ontology (which quantities are the same quantity) plus
unsupported-claim semantics, which the current answer path does not have.

### The round trip: no sixth body to find

The production funnel derives five bodies (`kind_name`, `total`, `kind_rank`,
`copula`, `claim_term`). The workspace's other fold/guard bodies are either
test fixtures inside string literals, filesystem/`zip` loops
(`directory_size`, `Table::verify`), or let-else/`?` shapes outside the
explainer. Adding a function to make the metric rise would be corpus-fitting,
which the project forbids. `derived=5, wrong=0` stands as the honest corpus.

### The measure ontology: probed, unsound as named, reverted

**Rating rows (`5.6` vs `5.7/10`).** The evidence sentence produces **no rating
key at all**:

```
TOPIC Some("rotten")
KEY entity="rotten tomatoes" property="percent"
KEY entity="stonehearst assylum" property="critic"
```

`the average rating was 5.7/10` tokenizes to `… "5.7" "10"` (the slash is
dropped), and the rating property is computed, but its **entity** is unbound
(the clause has no subject and the topic is the review source, not the film).
Even with the entity fixed, the claim's `rating of less than 5.6` carries no
denominator; comparing it to `/10` assumes a scale the sentence does not
state. That is the previously recorded rating-scale inference, and it is
unsound: `3.8` on `/5` would compare as `3.8` against `5.7/10` and refute a
true statement.

**`outside North America` vs `North America`.** The parser keys both as
`america`:

```
TOPIC None
KEY entity="night before" property="america"      (both quantities)
KEY entity="night before" property="territories"  ($1.2, other territories)
KEY entity="night before" property="total"        ($33.2, worldwide total)
KEY entity="night before" property="globally"     ($33, less than)
```

A property identity `america` → `international` would merge the inside and
outside grosses (1 vs 32) — a false contradiction. The preposition
(`outside`/`other`) must be captured in the property first; the parser does
not capture it. A property table without that is unsound.

Both reverted; `found=131, false_positives=0` stands. The measure ontology is
real work: a location adjunct that keeps its preposition, and a rating scale
only when both sides attest it.

### Round-trip `percentile`: no sixth body

`measure.rs percentile` starts with `let Some(...) = … else { return 0; }`;
the explainer refuses at the let-else, and even if the guard were explained,
the tail (`let index = …; samples[index]…`) is a binding restatement, which
the synthesizer refuses by design. `column_of` has the same shape. No
non-test body in the workspace derives with `wrong=0`; `derived=5` stands.

### The location adjunct: 131 -> 132, false_positives=0

The probe showed the parser keying both `outside North America` and `in North
America` as `america`: the preposition was lost. The law keeps it.

In `currency_property`, a currency amount followed within six words by
`outside`/`international`/`other` is one `international` quantity; `in`/`of`
plus a place keeps the existing place key (`america`). The temporal branch is
checked first, so `on its first day` is unchanged. The first version also
keyed `in North America` as `north america`; a unit test pins `america`, and
the narrower law keeps the gain without changing the place.

```
vitaminc: found=131 -> 132, false_positives=0
```

The gained row is `The Night Before … less than $1 million came from outside
North America` vs `… $1.2 in other territories`: `international` 1 (<) vs 1.2
(equal) is a contradiction. The inside `$32 million in North America` stays
`north america`, so the false contradiction between 1 and 32 is not created.
A unit test pins all three keys.

### The total property: 132 -> 133, false_positives=0

The raw-vs-scaled premise was false: the corpus evidence already says
`$ 559,907 million` (the debug sentence shows it), so that quantity is 5.6e11
and the claim `more than $1 million` is consistent — correctly not refuted.

The real blocker was the **fronted fallback**: `worldwide total of $26.3
million` was keyed `america`, the last place word before an earlier comma, so
the claim's `globally` and the evidence's total never met.

Two laws, measured together:

1. a noun before `of` names the currency quantity (`total of $N` -> `total`,
   `budget of $N` -> `budget`);
2. the closed `globally`/`worldwide`/`overall` -> `total` table.

```
vitaminc: found=132 -> 133, false_positives=0
```

The gained row is `more than $33 million globally` vs `worldwide total of
$26.3 million`: `total` 33M (>) vs 26.3M is a contradiction. The `less than`
sibling stays consistent (26.3 < 33), so it is not a false positive. The
synonym alone was measured at 131->131 in an earlier turn; it needed the
evidence key to stop being `america`.

### External code→prose: 375 exact / 282 refused / 0 wrong

The first code→prose measurement on code the project did not write: library
functions in four real crates from the cargo registry.

```
itoa-1.0.19         exact=8    refused=8    wrong=0
memchr-2.8.3        exact=336  refused=267  wrong=0
equivalent-1.0.3    exact=2    refused=2    wrong=0
heck-0.5.0          exact=29   refused=5    wrong=0
total               exact=375  refused=282  wrong=0
```

`cfg-if-1.0.5` reports 0/0: its functions are generated or test-only, and the
`#[cfg(test)]` ranges are skipped. The scan locates items in a comment/string
blanked view (offsets preserved) and slices the real text, so a `fn` inside a
string is not an item.

**Caveat, stated plainly:** a verbatim quote passes the containment check. This
is coverage, not derivation. The round trip remains the bar, and it has not
been measured on these crates.

Reproduce: `cargo run -q -p rheo-reason --example ext_scan -- <crate-dir> ...`

### Optimize/minify on hypothetical user code (`tmpagent/rust`)

A standalone user-style crate: verbose loop sums/products, manual filter and
map loops, duplicated branches, literal tests (`tmpagent/rust`, git-ignored).

```
rheo update … "update function sum_of … to return the sum of values"
  sum_of:   loop sum          -> values.iter().copied().sum()
  product_of: loop product    -> values.iter().copied().product()
  positives: manual push      -> .filter(|x| *x > 0).collect::<Vec<i64>>()
  sign:      early return     -> if x < 0 { -1 } else { 1 }
  cargo test: 3 passed, 0 failed after each
```

The test exposed three defects, now fixed:

1. **Backup overwritten.** Every update wrote `lib.rheo-backup`, so only the
   last step could be undone. Backups are now numbered (`lib.rheo-backup`,
   `.1`, `.2`, …) and the revert restores that step's file.
2. **Unhelpful refusal.** `to be shorter` returned "no declared mechanism
   cue"; it now names the declared mechanisms (reductions, filter, map,
   filter+map+reduce, arithmetic, literal dispatch, string predicates).
3. **Splice blank line.** A replacement ending in `\n` before a remainder
   starting with one added a blank line; the splice keeps the original
   spacing.

Still open, recorded: a `filter+map` prompt without a reduction refuses with
"a filter threshold must be a literal" (the composition split is wrong), and a
refactor of an **untested** function passes `cargo test` vacuously — the
oracle is empty.

### TypeScript code→prose: the same law, a second syntax

`tmpagent/ts` is a hypothetical user module (`math.ts` + `math.test.ts`), run by
Node's type stripping: 3/3 tests pass. The engine refused it (`no function`),
because the reader looked for Rust `fn`.

`code_ts::explain_function` now reads the same declared shapes in TypeScript:

```
sumOf       loop accumulator  -> binds `total` to `0`; for each `value` in `values`, adds `value` to `total`; returns `total`.
productOf   `*=` accumulator  -> ... multiplies `total` by `value`; ...
positives   .filter           -> keeps the `values` when `value > 0`.
doubled     .map              -> maps each `value` in `values` to `value * 2`.
sign        early return      -> returns `-1` when `x < 0`; otherwise `1`.
countLines  .split().length-1 -> refused: outside the declared mechanisms.
```

Two shared fixes came out of it, not TypeScript special cases:

1. **Identifier case is data.** The CLI lowercased the target, so `sumOf`
   became `sumof`; it now keeps the question's case while matching the cue.
2. **`*=` is an accumulator update.** The loop law learned `multiplies`
   (`multiplies `total` by `value``), and `-=`/`subtracts`; Rust and TS share
   the clause.
3. **`filter`/`map` are named semantically** in the Rust explainer too
   (`values.iter().copied().filter(|x| *x > 0).collect()` ->
   ``keeps the `values` when `x > 0` ``), instead of a quoted chain. This is
   the same sentence TypeScript produces; the workspace scan moved
   2,099 -> 2,107 exact with `wrong=0`.

The adapter is a second *syntax*, not a second law: the loop, guard, filter,
map, and reduction sentences are identical. A TypeScript synthesizer (prose ->
TS) is the next half; it belongs in the emitter, not in another parser.

### TypeScript prose→code: the same Spec, a second emitter

`code_ts::synthesize` parses the request through the Rust mechanism law
(`project_request`/`project_prose`) and emits TypeScript. A `node:test` oracle
writes the generated function and runs `node --test`:

```
sum        -> values.reduce((a, b) => a + b, 0)        total([2,3,4]) = 9
product    -> values.reduce((a, b) => a * b, 1)        product([2,3,4]) = 24
filter     -> values.filter((x) => x > 0)              positives([-1,2,3]) = [2,3]
map        -> values.map((x) => x * 2)                 doubled([-1,2,3]) = [-2,4,6]
arithmetic -> a + b                                    twice(2,3) = 5
filter+map+reduce -> values.filter(...).map(...).reduce(...)  kept_doubled([-1,2,3]) = 10
ts-oracle: 6/6 passed
```

`rheo update <file.ts> "update function sumOf in … to return the sum of
values"` rewrote the loop to the reduce, kept `math.rheo-backup`, and the
sample's `node --test` passed 3/3. A deliberately wrong rewrite (sum for
product) failed the user's product test, printed the failure, and restored the
file unchanged — the oracle, not a promise.

The identifier case fix is shared with Rust (`project_request` now slices the
name from the original request, not the lowercased cue): `sumOf` stays
`sumOf`. The next half is the README/formatting boundary: TS `tsc` type
checking is not run by `node --test`, which only strips types.

### One sentence per law, one entry per language

The TypeScript work exposed two duplications that would multiply with a third
language. Both are now closed:

1. **`crates/rheo-reason/src/prose.rs`** owns the sentences (`loop_sentence`,
   `guard_sentence`, `reduce_sentence`, `filter_sentence`, `map_sentence`,
   `composition_sentence`, `arithmetic_sentence`, `loop_clause`). The Rust and
   TypeScript adapters parse syntax and call this module; neither can invent a
   second wording for the same law.
2. **`crates/rheo-reason/src/code_reader.rs`** is the one reader entry:
   `Language::{Rust, TypeScript}`, `language_of(path)`, `explain(language, …)`.
   The CLI route no longer hardcodes extensions; a third language is one enum
   arm and one adapter, not another branch in the route.

This is the "laws are shared; a language is a syntax adapter" rule made
structural. The workspace scan moved 2,107 -> 2,111 exact (new fixture
functions included), 0 wrong; Rust and TypeScript tests are unchanged.

### Filter then map: two effects, one pass; a refactor needs an oracle

Two defects closed:

1. **Filter+map without a reduction** was not parsed: `filter_clause` swallowed
   ` and maps each …` into the threshold (`v_0_and_maps`). `filter_map` now
   splits the two clauses and emits `[filter, map]`.
2. **The map-only synthesizer branch ran first** and looked only for a map, so
   a filter+map spec would have emitted the map and dropped the filter. The
   map-only branch now requires no filter; a filter+map branch emits
   `filter(...).map(...).collect()`.
3. **A refactor of an untested function passed vacuously.** `apply_update`
   (Rust) and `apply_update_ts` now refuse unless a test names the function:
   `#[cfg(test)]` regions and `tests/` for Rust, `*.test.ts`/`*.spec.ts` for
   TypeScript. The unit test `an_untested_refactor_refuses` pins it.

Unseen end-to-end requests, with the existing tests as the oracle:

```
Rust   doubled_positives  loop -> .filter(|x| *x > 0).map(|x| x * 2).collect()
Rust   positive_total     loop -> .filter(|x| *x > 0).sum()
TS     kept               loop -> .filter((x) => x > 0).map((x) => x * 2)
       node --test 3/3; cargo test 3/3; numbered backups
ts-oracle: 7/7 passed
```

### The synthesis body is shared; Python is the third emitter

The concern was right: `GeneratedTs` and `GeneratedPy` each selected the
mechanism from the effects, which is one intelligence written twice. The fix:

- **`synth_body::from_spec`** is the only place a `Spec` becomes a program
  shape: `Reduce { collection, reduction, transform }`, `Transform`,
  `Compute`. `signature` derives parameter/return types from the shape.
- **A language is an emitter**: `ts_expression`/`ts_chain` and
  `py_source`/`py_comprehension` sketch the same body; neither parses effects
  or invents types.
- `request_spec` is one parse of build/update prose, shared by both.

Python measured on `tmpagent/py` (stdlib, `unittest`):

```
code→prose   sum_of loop, positives/doubled/kept comprehensions, sign guard
             5/6 explain; count_lines refuses by name
prose→code   py-oracle 7/7 (sum, product, filter, map, filter+map, compute,
             filter+map+reduce)
update       sum_of loop -> sum(values); kept -> [x * 2 for x in values if x > 0]
             python3 -m unittest 3/3; numbered backups
             untested refactor refuses; a wrong rewrite reverts
```

Rust's synthesizer still owns dispatch/string-predicate shapes and derived
tests; migrating its four slice/compute branches onto `synth_body` is the next
unit of work.

### Rust on the shared body; real code is not the fixture

`synth_rust_body` is now the Rust emitter for `synth_body::from_spec`; the
four slice/compute mechanisms select once for all three languages. Spec tests
20/20, compiler oracle 3/3, Rust update/undo 5/5, TS and Python oracles intact.
The older per-shape branches in `synth_with` are unreachable for these
mechanisms and are pending deletion.

Larger, non-authored samples:

```
real-rust  itoa-1.0.19 (registry, 11 tests pass)
           explain: 8 exact / 8 refused / 0 wrong
real-ts    VSCode syntaxHighlighter.ts (216 lines)
           explain: 0/6, every refusal named
             5 x "a body with a backtick cannot be quoted"
             1 x "a TypeScript expression is outside the declared mechanisms"
```

The real-TS result is the useful one: production TypeScript uses template
literals, and the sentence delimiter is a backtick, so the sound refusal
covers almost everything. Explaining real TS needs a second delimiter (a
double-backtick fence), which is a change to the sentence format, not to the
law. Recorded, not papered over.

### The double-backtick fence; the real-TS limit is the shape surface

A span containing a backtick (a template literal) now uses a double-backtick
fence (` `` `neg ${x}` `` `), so the sentence does not split. The TS body guard
is removed; the refusal reasons on `syntaxHighlighter.ts` change from
"a body with a backtick cannot be quoted" (5/6) to:

```
fontStyleRules  a for loop needs ` of `          (index for, not for-of)
colorRules      expression outside the mechanisms
classNameFor    a binding body is outside the shapes
makeSnapshot    a loop needs a returned accumulator
unstyledTokens  expression outside the mechanisms
adjustTokens    a binding body is outside the shapes
```

Still 0/6, but now the boundary is the shape surface — index loops and binding
bodies — not the output format. That is the honest next target for real TS.

Also removed: 426 lines of per-shape synth branches now unreachable behind
`synth_body::from_spec`; spec tests 20/20, oracles unchanged.

### Real TypeScript: 0/6 -> 3/6 with three general laws

On VS Code's `syntaxHighlighter.ts` (216 lines, not authored):

```
colorRules     renders each `color` and `index` in `colorMap` as
               `` `.tok-mdhl-fg-${index} { color: ${color}; }` `` and joins with `'\n'`.
classNameFor   binds `parts` to `[]`; when `foreground > 0`, appends
               `` `mdhl-fg-${foreground}` `` to `parts`; …; returns `parts.join('.')`
               when `parts.length`; otherwise `undefined`.
unstyledTokens returns `[{ length, className: undefined }]` when `length > 0`;
               otherwise `[]`.
```

Three laws, one of them shared:

1. a **conditional expression** (`c ? a : b`) emits the same sentence as the
   `if`/`else` guard — a conditional is a conditional, whatever the syntax;
2. a **binding + guarded actions + tail** sequence composes: guarded pushes
   become `when c, appends v to out`;
3. a **map then a join** is a render (`renders each … as … and joins with …`).

Still refused, by shape: `fontStyleRules` (index `for` with nested control),
`makeSnapshot` (object-literal return), `adjustTokens` (array-spread
expression). 3/6 is small, but it is real code, 0 wrong, and each new law is a
shape rather than a fixture.

### Real-code synthesis/optimization: measured, and it is not there yet

Attempts on the two non-authored samples:

```
itoa 1.0.19        update format_u64 -> "no function `format_u64` in the file"
                   the API is macro-generated (`write!`/`fmt!` expansions); the
                   syntactic reader sees only the literal `fn`s, none of which
                   is a declared mechanism
VSCode TS file     update colorRules -> "no package.json above the TypeScript file"
                   (the file was copied without its project root), and the
                   function is a map+join, not a synthesis mechanism
```

So real-code synthesis is **0**, with named reasons. The authored oracles
(TS 7/7, Python 7/7, Rust compiler oracle) remain the synthesis evidence; they
prove the mechanisms, not that real repositories are covered. The honest
boundary is threefold:

1. **Macro-generated Rust APIs are invisible** to a syntactic reader; a real
   crate can export nothing the tool can find.
2. **Project context is required** — a package root, a naming test — and a file
   copied out of its project has neither.
3. **The mechanism surface is narrow**; real functions are usually not a
   slice reduction, a comprehension, or an arithmetic term.

The next practical step is a **function inventory** (`rheo audit <dir>`): for
each function, say explained / refused(reason) / synthesizable, so the tool
tells a user what it can actually do in *their* repository instead of
refusing one name at a time. That is a UX layer over the existing APIs and the
honest way to make a narrow engine useful.

### `rheo audit`: the inventory a narrow engine owes its user

```
rheo audit tmpagent/real-ts/syntaxHighlighter.ts
  6 functions, 3 explained, 3 refused
rheo audit tmpagent/real-rust/src/lib.rs   (itoa)
  10 functions, 4 explained, 6 refused
rheo audit tmpagent/py/math.py
  6 functions, 5 explained, 1 refused
rheo audit tmpagent/ts/src/math.ts
  7 functions, 6 explained, 1 refused
rheo audit tmpagent/rust/src/lib.rs
  11 functions, 11 explained, 0 refused
```

One entry per function, with the refusal's reason, from the same
`code_reader::audit` over the language enumerators. This is the honest UX for
a small fragment: the user sees what the tool can read in *their* file before
asking it to act. A CLI test pins the format (`2 functions, 1 explained, 1
refused`).

### Directory audit: the repository inventory

```
rheo audit crates/rheo-read/src
  ... 858 functions, 381 explained, 477 refused
rheo audit tmpagent
  ... 974 functions, 934 explained, 40 refused
```

Per-file summaries and a total, from the same `code_reader::audit`. `target/`,
`node_modules/`, `.git/`, `dist/`, `build/` are skipped. Test functions are
counted (the inventory is syntactic), which inflates `tmpagent` — a
library-only view is the next refinement, not a silent filter.

### The inventory is a question, not a subcommand

`rheo audit <path>` moved into the one ask surface:

```
rheo ask "audit <path>"
rheo ask "review <path>"
rheo ask "code review <path>"
```

`audit` is a strong cue and reports a missing path; `review` is also ordinary
prose ("review the claims"), so it routes only when the path exists. The old
subcommand prints a redirect. The inventory itself is unchanged and
language-neutral; the CLI test now drives it through `ask`.

### Building snake with Rheo: the game as a falsifier

`tmpagent/rust-snake` (std-only ASCII snake, 4 tests, headless demo mode) was
built by hand and then read by the engine. The build log is in the game folder.

```
audit before   14 functions, 7 explained
  delta        explained (literal dispatch with `b'w' | b'k'` arms)
  wrap         refused: else-if is not the shape
  score_for    refused: not a single conditional
audit after    14 functions, 9 explained
  wrap         returns `limit - 1` when `value < 0`; returns `0` when
               `value >= limit`; otherwise `value`
  score_for    returns `10 * eaten`
```

Two general laws came out of the game, not from a fixture:

1. **else-if chains** (`if a { x } else if b { y } else { z }`) — the same
   conditional sentence as a single guard, for Rust/TypeScript/Python readers;
2. **a literal operand** in arithmetic — `eaten * 10` now parses, synthesizes
   (`10 * eaten`, the canonical term), and explains; the derived unary test
   comes from evaluating the body at 3.

`rheo update … "score_for … eaten * 10"` rewrote the game function and the
game's own test passed (4/4). Still refused: `advance` (side effects, no
return), `food_at` (PRNG loop), `render` (terminal output) — correct refusals,
not gaps to paper over.

### Unify, don't specialize: the call body

A call body (`fn reply(...) { reply_scoped(question, index, ...) }`) had its own
effect (`eval`), its own sentence, and its own emitter with two artificial
constraints ("a method on its own parameter", "literal arguments only"): 309
synthesis refusals and no new capability. The holistic read: the explanation
was already ``returns `reply_scoped(question, index, …)` `` — a quoted value.
Deleting the `eval` effect, its projection frame, and both emitter branches let
the quote law claim every call body with the declared signature, and the
round trip moved exact 814 → 1056 with `wrong = 0` and synth refusals 577 →
228. The lesson: when a specialization exists only to restate a span with
constraints, it is the general law wearing a costume.

The next unification, in the same spirit: the reader already explains a
sequence (`then …; binds …; returns …`) and a guarded early return, but the
projection of a sequence has no body law, so those explanations refuse
(`refused_spec = 428`). The `Block` already has `Let`, `When`, `Mutate`, and a
`tail`; the missing statement is `ReturnIf { cond, value }`. One projection from
clause to statement and one emitter per language would cover early returns,
guarded pushes, and local bindings as the same law — not three readers.
