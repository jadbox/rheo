# 0206 — The silent class is the boolean-return boundary; value and effect laws are refused until a positive control

## Decision

**The 1,176 silent ledger rows are not a missing reader. They are the contract
fragment's boundary, measured.** The fragment judges a proposition about a
*boolean* return. Most functions return a value, and most docs state a job, not
a proposition. Two wider laws — a **value-contract** law and a
**description→effect** law — are named and refused **now**, each with the
falsifier that would admit it. No phrase table is added to buy coverage.

## Context

The contract report over `./crates` (`report_with_pack`, 2026-12-10) locates
public docs and reports them as proved, refused, or disengaged with a cause:

```
proofs 119 · refusals 10 · findings 0 · disengaged 1,198
  plain_description 1,179
  nonboolean_return    13
  prose_condition       6
```

The partition's 1,176 silent rows are the same mass: 1,066 contain **no return
word at all** ("Parse a feasibility or preference prompt", "Append answers to
the ledger … Returns the count"), 91 state a non-boolean return, 14 a
return-guard shape, and 4 have no doc. A doc is engaged only when it contains a
boolean return cue (`returns \`true\`|the value when/if`); a plain description
is correctly disengaged, not refused.

Every conversion to date (all-field, split-all, last-segment, digest, mixed
disjunction) widened the **boolean** atom table. Each is a distinct mechanism
with a writer/reader inverse. The silent mass offers no such atom: it offers
values and jobs.

## Candidate laws and their refusals

### Value contract

A doc states the returned value: `Returns the merged source.`,
`Returns the count.`, `Returns \`(rewritten, count)\`.` The body is a term
(`self.rewrite(...)`, `self.answers.len()`, `(out, count)`).

**Landed as a bounded law, 2026-12-10: `bound_value_proof`.** A doc that states
`returns the <prose>` proves when the pack declares `<prose> -> <symbol>` and the
body's tail is exactly the bound call. The two sides are independent: the
binding is domain data with a span, so the engine never guesses the noun.
Precision is explicit:

```
doc "Returns the canonical name." + body canonical_name(token)       proves
doc "Returns the canonical name and the token."                      refuses
body canonical_name(token).to_string() / canonical_name(token) + "!" refuses
without the pack / with a different symbol                           refuses
```

The *general* value contract (a doc noun with no declared binding) stays
refused: `Spec`/`CoreIR` carry effects and a boolean predicate, and matching
prose to a body expression would be a similarity guess (rule 2, rule 13). A
value equality also needs a term theory the fragment does not have
(function-free v0.1, rule 6).

**Reach:** the workspace declares **0 value bindings** (8 class bindings, no
production pack), so the ledger is unchanged: `part-66` = judged 61 ·
independent 20 · echo 43 · contradicted 0 · refused 12 · silent 1,177 ·
1,313 rows. The law is proven on a fixture; its prevalence is refused until a
real corpus declares a value binding with a covering test.

### Result condition (landed for the guard-exit class, 2026-12-10)

A `Result` body states its Ok condition as the negation of its guard exits. The
176 `result_reader_missing` docs (loop- and match-free, after the C7 loop
heal) split by body shape:

```
no_ok_tail           122
question_tail_ok      23   (?-propagation, then Ok(..))
question_and_guard    14
guard_err_tail_ok      8   (if C { return Err(..) } .. Ok(..))
tail_ok_only           5   (Ok(expr), no condition)
guard_err_no_ok        4
```

**Landed.** `body_return_predicate` reads a `Result` body whose guards exit
`return Err(..)` and whose tail is `Ok(..)`, as the conjunction of the negated
guards — the same law as `Option`, with the `Ok`/`Err` markers. A `?` body
refuses (it would need an `is_ok()` condition, not `is_some()`), and the cue
list gains `returns `Ok` when` so the doc and the body speak one form.

Falsifier, met:

```
two method guards + Ok(..)   derived sentence wordifies, non-echo, Satisfied
? body                       no contract (the propagation is a second law)
one guard                    the sentence is the body's own expression -> echo, no write
```

Reach on `./crates`: `derived_contract` now reads **87** Result conditions
(was 0; 81 still `result_no_readable_guard`), and the writer's proof gate admits
**2** of them; the rest are single-atom echoes. The contract report is unchanged
(proofs 119, refusals 10, no Result doc exists in the tree), so the ledger stays
61 · 20 · 43 · 0 · 12 · 1,177 · 1,313.

**The `?` slice landed, 2026-12-10.** A `let x = EXPR?;` line is an `Err` exit,
so it contributes `EXPR.is_ok()` (not `is_some()`) to the Ok condition; the
presence atoms gain `is ok`/`is err` so the writer and the checker share one
spelling. An `Ok(expr?)` tail is a value, not a condition, and refuses
(`value_is_not_a_condition`). Falsifier, met:

```
let n = text.parse::<i32>()?; if limit < 0 { return Err(..) } Ok(..)
    -> "Returns `Ok` when `text.parse::<i32>()` is ok; it is not the case that limit is less than 0."  proves
single `?` body        one atom -> the body's own expression -> echo, no write
Ok(expr?) tail         value_is_not_a_condition
```

Reach on `./crates`: `derived_contract` reads **151** conditions (was 109;
`result` 129), the proof-gated writer admits **16**, and the contract report is
unchanged (proofs 119, refusals 10). The remaining Result/unread classes:
`not_option_bool_or_result` 610, `loop_body` 202, `body_dump` 93,
`value_is_not_a_condition` 80, `match_body` 74, `no_readable_guard` 3.

### Variant-set membership (landed, 2026-12-10)

The one real `body_dump` predicate is `contradicts`:
`self.findings.iter().any(|f| matches!(f, Finding::Overrun(_) |
Finding::DimensionError { .. }))`. The atom is a set, not a call:
"some element of `X` is one of `P`, `Q`" ↔ `X.iter().any(|b|
matches!(b, P | Q))`. Both sides are parsed from the body (the return-predicate
join truncates a multi-line closure at its `{`), the variants compare as a
sorted set, and a guard, a leading `_`, or a non-path alternative refuses.

Measured: `contradicts` proves with two citations (`prose.rs:312` doc,
`:314` body), the contract report rises **119 -> 120 proofs** and
`plain_description` falls 1,180 -> 1,179. It has a production caller
(`rheo-cli`) and a direct test (`one_subject_with_two_counts_contradicts`);
corpus **w41** substitutes the second variant and the test is red (a `trap`:
the search refuses). The remaining 92 `body_dump` rows are dispatch/validation
bodies (`body_from_ast`, `synth_with`, `update_request`), not boolean tails with
`let`s; the existing let-expanded conjunction law already covers that shape.

### The refused writer artifacts (measured, 2026-12-10)

Four of the twelve refused docs are lines the *old* writer emitted
(`Returns the value when `…`, or `None` otherwise.`) for bodies the current
writer refuses: `lone_loop` (`loop_body`), `apply_followup` (`match_body`),
`request` (`value_is_not_a_condition`), `compound_place_clause` (`match_body`).
They cannot be regenerated, and the proof gate added to `derived_doc_insertions`
prevents new ones. They stay `refused` — a contract the engine will not read —
rather than deleting the warning.

The `?`-presence reader defect is **fixed** (2026-12-10): `guard_form` now
accepts a condition that starts with `EXPR.is_some()`/`EXPR.is_ok()` while still
refusing a tail value containing `Some(`/`Ok(`. A two-atom fixture
(`let x = values.first()?;` + `if name.is_empty() { return None }`) proves; a
`Some(expr)` tail and a wrong presence refuse. Reach: `derived_contract` **152**
(option 4), `value_is_not_a_condition` 80 -> 79; the contract report is
unchanged (120 proofs), because `request`'s guard is an `any` over a cue list
whose worded form is the cue-list organ, not the conjunction writer, so its
stale line still refuses.`


### Value mechanism terms (landed, 2026-12-10)

The first slice of the value term algebra: a doc states a **declared value
mechanism** of a collection — "Returns the sum of `X`" (sum, count, product,
minimum, maximum) — and the body's tail is the corresponding chain
(`X.iter().sum()`, …). Both sides are parsed into a term `(mechanism,
collection)` and compared; a different mechanism, a different collection, a
compound object, or a non-mechanism phrase refuses. The cue is capitalized: a
lowercase `returns the sum of them` on a continuation line is an example inside
a doc, not the function's contract (measured on `prose.rs`'s sentence writers).

Positive control: `pub fn total(values: &[i64]) -> i64 { values.iter().sum() }`
proves "Returns the sum of `values`", non-echo.

A **field sum** is a term too: "the sum of the <field> of `X`" is
`X.iter().map(|b| b.<field>).sum()`. The first production conversion is
`rheo-host::docdrift::Summary::attestation_rows`
(`self.operations.iter().map(|op| op.attestations).sum()`, proven at
`docdrift.rs:472/474`); the report rises **123 -> 124 proofs**, and corpus
**w44** (sum -> count) is red, a `trap`. A wrong field, collection, or mechanism
refuses.

Two more chains are real terms (2026-12-10): `X.values().sum()` is "the sum of
`X`" (a map's per-key counts) and `X.len()` is "the count of `X`". Their first
production conversions are `rheo-rust::census::Summary::operation_count`
(`self.operations.values().sum()`, proven at `census.rs:190/192`) and
`distinct_keys` (`self.operation_keys.len()`, `:196/198`); the contract report
rises **121 -> 123 proofs** and corpus **w43** (sum -> count) is red, a `trap`.

A **composition** extends the term: "Returns the sum of the squares of `X`"
is `sum ∘ square` over `X`, proved against `X.iter().map(|b| b * b).sum()`.
A different outer mechanism, collection, a missing map, or a cube body refuses.
The real-pair search found no production doc (only `.copied().map(|v| v * v)`
chains, which the exact term refuses), so this slice is a capability with its
fixture, delta 0.

The term is an **order**, not a spelling, in Bohm's sense (*The Undivided
Universe* §15.6: order is "similar differences and different similarities", and
an "order of orders" forms a structure at its points of contact). `(sum,
collection)` is a similar difference over a collection; the next slices are
compositions (`map ∘ sum`, `filter ∘ sum`) and products (a tuple of terms),
each with a projection to words and an inverse to the body. The ledger
publishes the explicate spelling; the term keeps the implicate operation.

**First real conversion:** `rheo-probability::Roll::total` gains the line
"Returns the sum of `self.faces`." and proves with two citations
(`roll.rs:26` doc, `:28` body); it has callers (`roll.rs`, `plugin.rs`,
`lib.rs`) and tests, so the row is judged. The contract report rises
**120 -> 121 proofs**, refusals stay 10.

The conversion exposed a **weak covering test**: the seeded sample happened to
have `sum == product`, so a `sum -> product` mutant survived
(`a_seed_reproduces_the_same_faces`, `not-red`). A concrete non-degenerate
sample (`[2, 3, 4]`, total 9) was added (`a_total_is_the_sum_not_the_product`);
corpus **w42** is now red, and the search refuses it (a `trap`). This is rule
22 in action: a test that names a function is not a live oracle until it kills
a break.

### Description → effect

A doc states the job: `Parse a feasibility or preference prompt.`,
`Execute a routed simplify/condense or code-audit request.` The body's calls are
the effect (`resource_quantities`, `task_quantities`, `whatif_answer`).

Refused because mapping the doc's verb to the body is a per-word table until
the shared clause grammar carries the verb as an operation class. The
guide-composition control measures the ceiling: 1 law of 13 compositions on the
whitepaper (rule 190), 0 claim laws / 1 finding on the real guide (rule 189). A
code-doc version has **no positive control** at all, so it would be a guess.

**Falsifier:** one code doc whose leading verb is an operation class the reader
already names, and whose body's composed operations are exactly that class,
proved with two citations; plus a near-miss (same verb, different operations)
that refuses. Until then the drift reader (5 proven / 1 finding / 1,612
skipped) is the measured frontier, not a law.

## The empty-pair search (2026-12-10)

### Product-scale re-search (2026-12-10)

The same search was run over the **49 value-worded docs** among the 610
`not_option_bool_or_result` rows (docs whose prose contains a return word).
None names the symbol its body returns:

```
percentile          "Empty samples return 0."            tail samples[index].as_nanos() as u64
replace_word_ci     "Returns `(rewritten, count)`."      tail (out, count)
with_states         "Returns the lexicon, so a caller…"  tail self
panics_when_negative "Returns the doubled count."        tail count(x) * 2
query_ranked        "Returns `(relpath, score)` …"       tail scored
```

Each states a **value description or an expression**, not a noun that names the
returned symbol. A pack-bound value law therefore has **0 real pairs** in this
workspace, even at product scale: the binding would have to be authored by a
human who knows the intent (the domain pack's role), and no such pack exists.
The next lever is the **value term algebra** (a term for `count(x) * 2`,
`(out, count)`, `self`), not a glossary. The pack-bound law remains the
bounded positive control.

The value-contract falsifier was searched for in this workspace, not assumed
absent. Every `Binding` literal (prose -> symbol) was enumerated:

```
identifier   -> is_ident / is_identifier
pronoun      -> PRONOUNS / DETERMINERS
auxiliary    -> AUXILIARIES
interrogative-> INTERROGATIVES
determiner   -> DETERMINERS
preposition  -> PREPOSITIONS
wash my car  -> wash_car
```

All of them bind a **class** term to a boolean membership predicate (or, for
`wash my car`, an action symbol). None binds a value noun. No production pack
compiles a binding at all: every `bindings:` site is a test fixture
(`domain_pack.rs`, `contract.rs`, `contracts.rs`, `pack_symbols.rs`,
`inquiry.rs`). The pair the law needs — a doc whose *returned value* is a
declared binding and a body that returns that symbol — is therefore **empty**.

The refusal stands. The falsifier is reachable only with a user/product corpus
that declares a value binding, and the law lands then, with its near-miss.

## The fulfil lever is proof-gated and nearly empty (2026-12-10)

`derived_contract_cause` over the same **1,213 plain docs** (every located doc
with no return cue) measures what the writer can state:

```
not_option_bool_or_result 610   loop_body            202
result_reader_missing     176   match_body            73
value_is_not_a_condition   69   body_dump             58
no_readable_guard           3
writable (engaged + proved)  1   (docdrift::complete)
```

The writer now emits a sentence only when `check_in_file_with_pack` returns
`Satisfied`. Before that gate, 4 sentences passed the engagement filter; one did
not prove, and two were mis-derived garbage (`differential_reference`,
`contains_outside_fences`) because `body_return_predicate` read a loop's early
return as the function's condition. The loop/dispatch check now runs **before**
the condition read, which reclassifies **202 loop** and **73 match** bodies (and
removes the garbage at the source). Reach falls to **1 of 1,213 (0.08%)**.

That is the honest "fulfil a missing doc" capability: sound, cited, and small,
because a doc contract needs a boolean condition, and the tree mostly returns
values. The value/effect laws remain the lever; the writer is not.

## The value-gap shapes (measured, 2026-12-10)

The 612 `not_option_bool_or_result` rows by returned shape:

```
aggregate 20 · call 136 · chain 78 · tuple 27 · field 3
conditional 2 · literal 1 · other 345
multi-statement bodies 506 of 612
```

The four landed terms (`sum`, `len`/count, map-values sum, field sum) are the
sound **aggregate** subset. The rest are refused **for now**:

- **field (3):** getters; a doc naming the field ("Returns the status.") is a
  worded restatement of the body, which `is_echo` cannot catch. Admitting it
  would be a false lift.
- **tuple (27):** each part needs a noun-to-place binding; the workspace
  declares none.
- **conditional (2):** a value conditional needs a per-arm value term; the
  contract fragment's condition is boolean.
- **let-bound / sequence (506 multi-statement, 345 other):** the real lever, but
  the scan found **0** production functions whose tail is a chain bound by a
  simple `let`, so there is no positive pair to land.

The next real lever is the value identity — a term for a sequence tail or a
tuple with a declared binding — not a fifth phrase.

**The sequence-tail scan is empty (2026-12-10).** A resolver for
`let <name>[: T] = <chain>; <name>` would be the natural next term, but a scan
of every `pub fn` in `crates/` finds **0** functions whose tail is a bare
identifier bound by a simple let to an aggregate chain (`.sum()`, `.count()`,
`.len()`, `.min()`, `.max()`). The 506 multi-statement bodies return locals bound
to non-aggregate expressions, where a doc noun would need a binding. The term is
a design step with its falsifier: a production function whose tail is a simple
let-bound chain and whose doc words it.

**The product target is absent.** No product with a redundant feature and a
green suite exists in the scanned set (canonical public crates are minimal;
`tmpagent` has no redundant feature), and `../dzog3d` is read-only. The 25–50%
code-core claim therefore waits on a user-named product; the synthetic fixture
is the bounded control, never a prevalence claim.

## The bohm answer-selection trade (measured, 2026-12-10)

`bohm_gold` is the one published corpus refusal: exact **8/21 -> 9/21**, **0
false citations**, after definition evidence becomes **page-diverse** (one best
sentence per page, 30 pages, `rank_passages_diverse`). The remaining misses are
passages outside the 30-row width; widening to 50 reached 17/21 but added 31
false citations (rule 354), so the cap is the sound distance. The gold is not
fitted. A ranking law that raises recall with 0 false citations is the next
falsifier; a page count is not a proof.

## The local class binding (next law, recorded not landed)

The five closed-class predicates (`is_interrogative`, `is_determiner`,
`is_preposition`, `is_auxiliary`, `is_pronoun`) are `prose_condition` rows only
because the workspace declares **no pack binding** from the class noun to its
set. The source carries the binding: a `fn is_<noun>` whose body is
`SET.contains(&token)`, where `SET` is the noun's plural (`DETERMINERS`,
`AUXILIARIES`, …). A **lexical binding generator** — the function name's noun
plus the set constant, morphology-checked — would let the existing
`bound_membership_proof` prove them, with no new checker law and no hand-written
pack. The `is_pronoun` doc already names its set (`PRONOUNS contains the token`),
so it is the first witness.

Falsifier: a function named for one class but testing another set, a doc noun
that is not the function's noun, or a set with no morphological relation to the
noun must refuse. The generator is a **derived** binding (source-attested), not
a guess; a wrong pair is an `Unknown`, never a proof.

**Landed (2026-12-10).** `local_class_doc` + `plural_noun` prove
`fn is_<noun>` over `SET.contains(&token)` when `SET` is the noun's plural; the
engagement gate is now source-aware (`has_judgeable_doc_in(doc, text, name)`),
because the doc alone cannot show the function's name. Five closure predicates
prove in the report (`is_interrogative`, `is_determiner`, `is_preposition`,
`is_auxiliary`, `is_pronoun`), the report rises **128 -> 132**, and
`prose_condition` falls 6 -> 2 (the remaining two are `is_function_word`'s
disjunction and `complex.rs`). **Ledger correction (part-77):** the five closure
rows were already `judged` by the drift path; the law moved the *contract
report*'s classification, not the ledger. Its only ledger effect is the new
public helper `has_judgeable_doc_in`, which is **silent** (rows 1,315 -> 1,316,
silent 1,170 -> 1,171). The law is a report-level proof and a better worded doc,
not a new judgment. Refusals tested: a different doc noun, a set not derived from the
noun (`STOPWORDS`), and a name/set mismatch. The pack tests' fixture is renamed
`mentions_pronoun` so the pack law still has a non-local witness.

## The sequence tail: a declared binding is the chain

A value sentence needs the body's *chain*, but the source often binds it:
`let total = entries.iter().map(|e| e.cents).sum(); total`. The tail is the
local's name, so the value law saw no chain. `body_return_predicate` now
resolves a tail that is a single simple `let` binding and returns the bound
expression; `let mut`, a second binding, or a later assignment refuses (a
mutable name is not a fixed value). Measured on the sanctioned
`tmpagent/value-tail` pair (green suite): the doc proves, and a wrong field,
a wrong collection, and a count body each refuse. A mutated tail
(`…sum(); total += 1; total`) was previously `Satisfied` by the fact
fallback; the value branch is now authoritative for a recognized value
shape and refuses it. Falsifier: a mut/moved/shadowed local proves, or a
sequence tail with no binding is read as the chain.

## The return-type law: a boolean sentence requires a boolean return

Measured 2026-12-10 on `./crates`: the derived-contract pass (`02a82f62`)
wrote **20** doc sentences of the form `Returns `true` when …` onto
**non-boolean** returns (`Vec<Derivation>`, `Document`, `ComplexProgram`,
`PathBuf`). The doc's expression was the body's own default (`Vec::new()`,
`Document::default()`), so the loose comparator matched the two sides and
counted **19** as proofs. They are not judgments: the sentence claims a
boolean the signature cannot return.

`return_guard` now reads the declared return and, when a literal boolean cue
(`Returns `true`/`false` when/if/iff`) meets a non-`bool` return, returns a
two-citation `return-type` **finding** — never a proof. `declared_return_type`
matches the parameter list, so an arrow inside a closure return
(`impl Fn() -> bool`) is not the function's return. The 20 false sentences
were removed after the finding: report findings **20 -> 0**, proofs **132 ->
113**, `plain_description` **+20**. The discernment gold's `read_document`
row was one of the false labels and is corrected to the proved
`is_interrogative` (a found mistake, not a fitted label).

**Measured (part-78, binary 11:36:52, HEAD `2982de23`).** The partition moves
**20 rows, all false proofs removed**: independent -> silent 11, echo -> silent
7, refused -> silent 1, judged -> silent 1; 1,316 rows, contradicted 0. The
honest line is `67 judged / 11 independent / 36 echo / 11 refused / 1,191
silent`. The standalone report is 113 proofs / 0 findings / 9 refusals after
the 20 sentences are deleted. Falsifier: a `bool` function with a boolean
sentence must still prove, and a non-boolean return must never prove a
boolean sentence.

## The effect law is refused by measurement

The largest silent cause is a doc that states a job or an effect
(`plain_description` **1,195**). A description→effect law was the candidate
next lever. Measured over all 1,195 on `./crates` (2026-12-10), classifying
the doc's effect verb against the body's **direct** effects:

| class | docs | direct effect in body | delegated to a call | refutable leaf |
|---|---|---|---|---|
| write | 76 | 18 | 58 | 0 |
| read | 136 | 9 | 127 | 0 |
| render | 15 | 11 | 4 | 0 |

**0 refutable leaves.** Every doc whose body has no direct effect makes a
call, and the callee may carry the effect; 13 bodies did not parse at all.
So a class-level law would be a **prover only** (≈38 rows), never a finding —
and it would be unsound: "Writes the report" is proved by a body that writes
*something*, including a different file. The doc's object is not checked.
The law is refused until an **interprocedural effect summary** attributes the
target through the callee chain; a class-only proof risks the same false-proof
class as the boolean docs.

**The interprocedural prototype measured (2026-12-10).** A file-local fixpoint
over callees (direct `fs::write`/`File::create`/`println!` targets,
`fs::read`/`File::open`, `.write`/`.read` receivers; the callee name added as a
target when its own summary carries the class) was run over the 1,195 plain
docs. **207** docs have an effect class and a summary; **17** name-match a
target, **190** have the class but no target match. Hand review of the 17:
~6 plausible (`join_files` -> `document`, `knowledge::save` -> `manifest`,
`read` -> `path`), ~11 spurious — generic nouns (`file`, `path`, `dir`) and
test-helper names leaked through local calls because the prototype did not
exclude `#[cfg(test)]`. Precision is under 50%, not the 0 false proofs the
reopening required. A summary is a **prover**, and the object identity it would
need ("the sidecar" -> `dir.join("knowledge.manifest.tsv")`) is a semantic
lexicon, not a call graph. The effect class stays refused; the reopening
trigger is a closed doc-noun→target-path lexicon with test-module exclusion,
measured at 0 false proofs on a held-out sample, not another summary.

**Strict re-measurement (test modules excluded, generic nouns rejected):**
**5** name matches, all plausible on hand review — `join_files` (document,
constants), `apply_to_path` (`plan.path`), `knowledge::save` (the manifest),
`load_cached`/`load_default` (a `load` callee). 5 of 1,195 is **0.4%**, not a
class reopening. The honest outcome is to stop building the summary; the
delegated docs need the semantic lexicon, and that is a translator project,
not an effect primitive.

## The value sentence writer: 22 undocumented value bodies, proved before written

Measured on `./crates` (2026-12-10): **26** production functions have a body whose
tail is one of the value shapes the law reads (`iter().sum()`, `iter().count()`,
`iter().product()`, `iter().min/max()`, `len()`, `values().sum()`, the square
sum, the field sum). **4** carry a sentence; **22** are undocumented
(`complex::len`, `retrieval::len`, `egraph::len`, `arm_table::arms`,
`bm25::token_count`, `rheo-ts::census::operation_count`, …). This is the largest
measured incompleteness the value fragment can close without a new mechanism.

The writer law is `derived_value_sentence(source, name)`: it reads the tail's
shape, builds the sentence (`Returns the count of `self.facts`.`), and returns
it **only when `check_in_file_with_pack` proves it** — a candidate that cannot
be proved is `None`, never written. The false-doc class (rule above) is why the
gate is the checker, not the shape alone.

**Measured reach (2026-12-10):** the 22 undocumented bodies are 20 unique
`(file, name)` pairs (two `len` names repeat). **15 prove, 5 refuse**
(`bm25::token_count` — a call is not a place; `ops::predicates`,
`complex::remove_inferred_predicates`, `compaction::subsume_rules` — a sum or
difference is not one mechanism; `factoring::is_lossless` — a boolean
expression, not a value chain). Of the 15, **8 are `len` methods** whose doc
restates the method name (`count of self.facts`), 7 name a value the method
name does not (`arms`, `arity`, `proof_len`, `params`, `signed_claims`,
`operation_count`). The 4 documented controls prove, so the law is consistent
with the published value contracts.

The mass write is **not applied**: writing 15 docs would raise the ledger but 8
are name-restatements the `echo` category exists to catch, and the decision to
write derived docs is the user's. The law is the capability and its proof; the
write is a separate, gated edit.

Falsifier: a written sentence the checker does not prove, a shape whose
collection is a call/composite (not a place), or an existing sentence
overwritten. The write itself is a separate, user-gated mass edit; this law
produces the sentence and its proof first.

## Neon's advice, integrated and partly refuted (2026-12-10)

Neon's diagnosis is accepted: over existing unconstrained doc comments the
fragment is **at its boundary**, and a doc generated from the body and checked
against the same body has **one independent witness** — a drift-pin, not a
judgment of the current body. That refutes the recommendation to write the 7
derived value sentences as *judged*; they may only be labelled `derived`
(drift-pins) or not written. The 4 existing value contracts are human sentences
and keep their status.

Neon's proposed primitive — a three-valued interprocedural effect + anchor
closure with a universal-absence law — is **refuted on reach** by the corpus:
a strict function-effect reading of the negative cues (`Read-only`,
`Does not write`, `Writes nothing`, `Never panics`, …) yields **3** docs
(`code_simplify`, `proposal::parse`, `assess_receipt`), of which
`code_simplify` is a policy ("read-only by default … written with `--write`")
and `assess_receipt` names the receipt, not the function. At most **1–2** are
soundly checkable, not the 20–30 Neon estimated. The interprocedural closure is
not warranted; the 5 anchored positive matches (strict) point the same way.

Neon's prose advice is accepted in principle: publish the expository-book floor
(0% derived, `0193-prose-floor.md`), reject a bare `X is A, therefore X is B`
as a cut (the author's inference is not a bridge), and target normative/argument
prose. The engine already normalizes tense for modus tollens (rule 330); the
measurable gap is **surface-exact `stated` conclusion matching**, not a new
derivation rule. That is the next prose measurement, not a new cut law.

## Consequences

- The silent count is stable and honest. It is reported beside its causes, not
  hidden in a score.
- Per-row atoms continue only on the boolean-return frontier. A conversion that
  merely renames a call (`is_code_request` → "is a code request") is not
  admitted: it adds no distinction.
- The next lever is a value or effect theory with a positive control, not
  another phrase list. The author of such a law must land it with a refusal, a
  mutant kill, and a measured partition delta, as every other atom did.
