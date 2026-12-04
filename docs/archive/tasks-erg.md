# Ergonomics and artifact tasks — `ask` CLI, service, and effects

> **Archived 2026-12-04.** The live checklist is [`tasks.md`](../../tasks.md); the ergonomics rows are merged into items 8/9. This file is the plan record.

Status: **in progress** (updated 2026-12-02; reviewed 2026-12-01).
Completion is recorded on this line. The plan is complete only when every
A/E/B/C/R row is checked and the definition of done below holds; then this line
becomes `Status: complete (YYYY-MM-DD)` and `tasks.md` item 8 is updated in the
same commit.
Review 2026-12-01 (Neon, decision 0167): two registries with one artifact
catalog and per-row hashes; a checked promotion certificate; one authority by
provenance (Constructed/Detached, amending E10); `Value | State` is
`RenderClass`; R2's contribution hints are dropped.
Foundation review (same date): prompt capabilities stay a separate ordered
registry and the composition root registers both projections (a falsifier test,
not a sync hook); `Basis` is reconciled to one type before E2; E1 first moves
the seed types to `rheo-effect`; the session store is its own crate; no
contribution hints anywhere.
Review 2026-12-02 ([composable-effects review](./docs/brainstorming/2026-12-02-composable-effects-review.md)):
the landed seed is the recorded loser — `Effect::UniformDice` is a closed enum
with one renderer branch and a literal `[roll ` prompt scan. **E1 is amended
before E5**: `PageEffect { kind, args }` (no `id` until E10), a per-part basis
with the envelope join, the page's env as the union of its parts (derived
signature, not a template ladder), the placeholder (`[...]`, the existing
single bracket) as the prompt composition surface, one bounds table shared with
`rheo-probability`, and a rename away from the program-analysis `Effect` (0159).
Landed: E1a (`18272e26`), the E2a surface (`cbb58e9f`) — a placeholder's cue
and parser are catalog rows — **E1b**: an effect part carries its row's
`Basis`, `Page::bases()` is the deduped list (a text-only page is `None`), and
the envelope's artifact lists `basis` per part; **E4a/E5**: the page's env is
the union of its parts' axes and the signature is derived (`page(seed, now)`),
the clock row (`[server UTC NOW]`) formats the `now` it is given with the
formatter source this crate compiles and tests, and the mixed roll+clock page
is the falsifier.
Tracks: **A** request model (W1 + W4), **E** artifact/effect seam (W5),
**B** daily verbs (W2), **C** bounded source sessions (W3), **R** source edits
and logical removal.

Execution order:

1. **A1–A4** — one request model and one envelope.
2. **E1–E4 + F1** — typed page/effect IR, effect providers, declarative
   renderer table, value/state split, environment contract, fragment contract.
3. **F2–F5** — personality and library fragments, Markdown/review documents,
   ambiguity and unknown refusals.
4. **E5–E7** — clock, counter, capability policy. These are the first real
   effects and the falsifier for the whole seam.
5. **B1–B6** and **A5–A10** — daily verbs and source targeting, in parallel
   after A2/A3.
6. **C1 + R1** — source session + backup, text edits.
7. **R2–R4** — logical counter removal/prune, replace, report and diff.
8. **C2–C4** — CLI flags, service patch, clear.
9. **E8** — book/attested renderer rows. E9 is the shared `Basis` in A4/A9;
   E10 is the C1/C3 source-artifact contract.

A phase is green only when its gates pass. No “instant”, “tiny”, or “fast”
without a fixture, a p95, and a falsifier.

Non-goals: general chat fallback; server-side writes; entity-pronoun
resolution across sentences; a second reasoner; runtime LP in generated code;
a stringly effect registry.

Landed context: 17e9a64 (fold/search laws, append + import dedup), 8e4dca1
(search-loop rewrite), 942d751 (a cue inside a code span is data). These
improve the exactness and append path under B5/B6; none of the workstreams is
completed by them.

The page/effect seed is landed: `Page`, `PagePart::Text | Effect`,
`Effect::UniformDice`, and `RustServer { route: Option<String>, page }`;
`RustRollServer` is removed. `tmpagent/rollserver` is 3/3 and live. Not landed:
the provider interface, renderer table, the `clock`/`counter` catalog entries,
environment injection, source sessions, and the shared `Basis`.

---

## Phase A — one target-first request model (W1 + W4)

Why: two routers (code vs prose) and two source parsers drift. One parser
feeds both surfaces. The global library stays always on; explicit targets are
the override, not a gate.

- [ ] **A1. Define `Target`, `Intent`, `Request` once.**
      `Target = None | File | Dir | At(File) | Scope(Vec<File>) | LibraryEntry`.
      `Intent = Ask | Code(Verb) | Construct | Action`.
      `Request = { targets, question, intent, source }`.
      Files: `crates/rheo-cli/src/route.rs`, `crates/rheo-serve/src/lib.rs`.
      Gate: both surfaces construct `Request` from the same parser.

- [ ] **A2. Target-first parse order.**
      1. `@path` anywhere, `Read <path>.`, bare existing path → explicit target.
      2. Code verb + code path → `Code`.
      3. Otherwise → `Ask`; library BM25 stays on.
      4. Ambiguous (`lib.rs` + prose question) → `--code`/`--prose`; no silent guess.
      Gate: positive/negative routing table; an ambiguous prompt refuses with one
      clarifying command.

- [ ] **A3. Single-file operations never use LSP.**
      `format`, `rename`, `find`, `diff` use AST/text adapters.
      Workspace-symbol queries may use LSP with visible `indexing <root>…`,
      a user-settable `--timeout`, and a named local-search fallback.
      Gate: no-`Cargo.toml` fixture; `format lib.rs` and `where is foo used`
      complete under 1s p95; no `library:` line for a code prompt.

- [ ] **A4. One envelope.**
      `{ status, target, source: Basis, reason_code, reason, next,
      rows | artifact { spec, rendered, basis } }` for `--json` and
      `/v1/chat/completions`. `artifact` is typed, or typed plus rendered
      source; a volatile effect is never frozen into the envelope.
      Files: `crates/rheo-cli/src/ask.rs`, `crates/rheo-serve/src/lib.rs`,
      `crates/rheo-effect` (shared `Basis`).
      Gate: the same request returns the same shape on both surfaces; a clock
      artifact carries its spec/source, not a timestamp.
      Implementation notes (measured 2026-12-02). The four surfaces disagree
      today: a library answer is a flat object (`status/outcome/reason_code/
      rows/scope`), `check`/`audit` ignore `--json`, a construction returns a
      plan (`plan_id/steps[].lines`), and the service wraps a *different* inner
      status (`"answer"`) in `choices[0].message.content`. Land:
      1. `Reply { status: Status, target: Target, source: Basis, reason_code,
         reason, next, rows, artifact }` with one `json()`. `Status` and `Basis`
         are `rheo-effect`'s; `Target` is A1's. `rows | artifact`, never both;
         a volatile effect is carried as spec, never as a frozen value.
      2. Every verb constructs it at the dispatch boundary (`ask --json` becomes
         one print). A refusal is `status: refused` with `reason_code`, `reason`,
         `next`, `rows: []` — the same shape as an answer. A construction puts
         its page in `artifact { kind, spec, rendered, basis }`; the write
         destination is `next`, not a report row.
      3. The service wraps the same `Reply`: text when `response_format` is
         text, the `Reply` JSON when it is `json_object`; the second status
         vocabulary is deleted.
      4. Tests are the gate: a key-set per verb; a refusal; a construction
         artifact; CLI and serve equal for one request; a clock artifact with no
         timestamp.
      Decide before the first commit: the wire form of `artifact.spec` — typed
      fields with a `kind`, or the quoted sentence plus hashes; `Page`/`Spec` are
      in-process types today. Files: a new `rheo-effect/src/reply.rs`, then
      `rheo-cli/src/ask.rs` and `rheo-serve/src/lib.rs`.
      Slice landed 2026-12-02 (`446538d2`): `check --json` is one `Envelope`
      (status/target/source/reason/rows). `Body::Rows` is verb-specific JSON with
      a `row(label, detail)` helper, so a rich report keeps its fields; a check
      maps `not_exact` to `status: ok` + `reason_code: "not_exact"` and a refused
      body to `status: refused`. Carrier decided (0179): the reader adopts the
      envelope as its one writer; the CLI passes the bytes through; the service
      wrapper is the next commit. Remaining: the profile/ledger path,
      construction, and the service wrapper.

- [ ] **A5. `@path` document targeting.**
      Strip tokens from the question; one target is the source; multiple
      targets form one comparison scope. Resolve `./`, `../`, absolute paths.
      Treat `@` as a document only when the path exists or has a document
      extension (emails and prose untouched).
      Gate: `@docs/doc.md what is …`; no `@` leaks into the query.

- [ ] **A6. `Read <path>. <question>` prefix.**
      The same scope in natural language.
      Gate: `Read ./doc.md. Where did doc say the capital of India was?`
      resolves the document and asks the remainder.

- [ ] **A7. Document pronouns.**
      Normalize `doc`, `this file`, `the text` to the attached document before
      the reader sees them. Entity pronouns inside the text still refuse.
      Gate: a fixture where `doc` means the attachment; no cross-sentence
      entity antecedent claims.

- [ ] **A8. Multi-document comparison.**
      `@a.md` + `@b.md` load both documents into one scope; the comparison
      fold must cite both. If only one is loadable, refuse by name.
      Gate: `How does @docs/a.md differ from @docs/b.md?` cites both.

- [ ] **A9. Source attribution.**
      Bare question → library BM25; print `source: <entry>` on stderr
      (JSON `source`) unless `--quiet`; `--explain` shows candidates.
      Use the shared `Basis` from A4/E9; an explicit `@`/`Read` target has no
      library source line.
      Gate: bare question still uses the library; source is visible; no
      source line for an explicit `@`/`Read` target.

- [ ] **A10. Extraction progress.**
      TTY-only, throttled; no per-page lines; `--quiet` and `--json` suppress.
      Gate: 500-page PDF shows one start line and one finish line in a pipe;
      an updating line on a TTY.

---

## Phase E — artifact/effect seam (W5, the plugin model)

Why: `rheo-build` must compose text, runtime values, state, and volatile
sources without a goal per capability. The builder carries typed effects; a
plugin parses its own effect language; the declarative table spells each effect
per target; the session stores the typed artifact, not runtime output.

Type homes: `rheo-effect` owns `Page`, `PagePart`
(`Text | Effect | Fragment`), `Effect { id, kind, args }`, `RenderClass`
(`Value | State`), `EffectDefinition` (`kind`, `class`, `args` schema),
`Fragment`/`FragmentSource`, `FragmentDefinition` (resolver + policy),
`FragmentResolver`, `Args`/`ArgValue`, `EffectId`, `Revision`, `EffectParser`,
`RenderRow`, and `Basis`.
`CounterSpec` and `ClockSpec` are catalog schemas, not Rust types. `rheo-build`
owns the construction grammar, the revision fold, the document templates, and
the target contribution renderers. The session store lives in its own small
crate used by both surfaces — not in `rheo-cli`, or the service grows a second
parser. `plugin-api` is the prompt-capability protocol, not
the artifact IR; plugins depend on `rheo-effect` for parsers, resolvers, and
rows.

- [ ] **E1. Page/effect IR.**
      `Page { parts: Vec<PagePart> }`,
      `PagePart::{Text, Effect, Fragment}`. An `Effect` is runtime; a
      `Fragment` is resolved at construction time and carries `Basis`.
      `Effect { id, kind, args }`; `kind` is a catalog key; `args` is a typed
      record validated by the effect’s schema. `RenderClass` is the small law:
      `Value | State` (non-exhaustive). `counter`, `clock`, and `chance` are
      catalog entries, not Rust variants; `CounterSpec`/`ClockSpec` are schemas,
      not types. `RustServer { route: Option<String>, page: Page }`; no
      `RustRollServer`. Landed: `Page`, `PagePart`, `PageEffect { kind, args }`,
      the closed `EffectCatalog`, the `chance` row, and route/page; the renderer
      looks the row up (no kind `match`). Remaining: the `Fragment` part, the
      per-part basis, the clock/counter rows, and the `State` class. **Amended
      2026-12-02**: the seed enum is the loser; E1a/E1b/E1c and E2a/E4a in the
      review carry the type, the per-part basis, the env union, and the
      placeholder surface.
      Files: `crates/rheo-build/src/lib.rs`, `crates/rheo-effect/src/lib.rs`.
      Gate: `RustRollServer` is absent; a page with text and two effects parses;
      a static page renders unchanged; the catalog rejects an unknown kind;
      a fragment carries a basis.

- [ ] **E2. Effect provider interface.**
      One catalog with two definition bodies: `EffectDefinition { kind, class,
      args schema, parser, rows, conformance, capability }` and
      `FragmentDefinition { kind, args schema, resolver, policy, conformance }`.
      `EffectParser { parse(text) -> Result<Effect, Refusal> }`;
      `FragmentResolver { resolve(args, ctx) -> Result<Fragment, Refusal> }`.
      The catalog is closed at load: unique kinds, schemas, classes, rows,
      resolvers, a closed catalog hash for audit, and the per-kind
      definition/row hashes the artifact references — an unrelated plugin must
      not invalidate an artifact. Books supply rows and proposals; they do not
      add a live kind. A placeholder is atomic: the
      parser receives the whole inner text and consumes it or refuses. Run all
      providers; more than one match refuses. Plugins register definitions,
      parsers, resolvers, and rows, not engine branches. Prompt-phase
      capabilities stay a separate, ordered registry; one composition root
      registers a domain crate into both. Falsifier: the root carries no
      per-effect branch and both projections call one implementation.
      Files: `crates/rheo-effect`, `crates/rheo-cli/src/plugins.rs`,
      `crates/rheo-probability`, `world-plugin`, `personality-plugin`.
      Gate: the probability provider parses `Roll 1d6 * 2 + Roll 2d6`; the
      clock provider parses `server UTC NOW`; the personality resolver answers
      `[[agent name]]`; the library resolver returns citations or `Unknown`; a
      mixed page composes; an unknown kind/arg/type refuses; two matching
      providers refuse.
      Surface landed 2026-12-02 (`cbb58e9f`): the existing single-bracket
      placeholder is catalog-driven — the cue and the argument parser are rows,
      so the builder has no per-cue scan; an unknown cue refuses with the
      catalog's vocabulary. The clock row (E5) is the mixed-page falsifier.

- [x] **E3. Declarative renderer table.**
      Rows keyed by typed target/effect/node; templates carry validated holes;
      rows carry `helpers`, `env`, and `conformance`. Validate at load: an
      unknown effect/node/hole is a refusal, not a runtime miss.
      Files: `crates/rheo-effect` (loader/validator), `crates/rheo-build`
      (recursive renderer).
      Gate: a missing row refuses before code emission; a hole typo fails at
      load; a target row compiles; no stringly runtime lookup. **Landed:**
      `Row { target, template, helpers }`, `EffectDefinition.rows`, a joint
      kind namespace at load (unique kinds, unique targets, holes checked
      against the schema), `PageCatalog::render(target, effect)` refusing a
      target with no row, helpers per row, and the dice module emitted only when
      a part needs the RNG — a clock page compiles with `-D warnings`.

- [ ] **E4. Value vs state and the environment contract.**
      Value effects are page templates; state effects contribute a server
      skeleton, a handler, and a page fragment. Declare `env` (`now`, `seed`,
      `state`); render `page_at(seed, now, state)`. Name the three state axes:
      session state (C1), server state (E6), request env (E4).
      Files: `crates/rheo-effect`, `crates/rheo-build`.
      Gate: a clock test runs at a fixed `now`; a counter test at a fixed
      state; no ambient clock or seed in a test; a state effect cannot be
      expressed as a value row.

- [ ] **E5. Clock effect.**
      Catalog entry: `kind = "clock"`, `class = Value`, args
      `{ scope: Server | Client, zone: Utc, instant: Now, format: Iso8601 }`.
      Server scope uses std-only UTC formatting; client scope emits a browser
      script and is labelled as the client clock.
      Files: `crates/rheo-effect`, `world-plugin`, `crates/rheo-build`.
      Gate: `page_at(0, 0)` contains `1970-01-01T00:00:00Z`; live `/clock`
      returns server UTC; `[[client UTC NOW]]` uses the browser and says so.

- [x] **E6. Counter as an effect.**
      Catalog entry: `kind = "counter"`, `class = State`, args
      `{ label: text, multiplier: u32 }`. It replaces `RustCounterServer`
      and `RustRenderCounterServer`; compose text, chance, and counter on one
      page. The state declaration, handler, page fragment, imports, and tests
      are `rheo-build` contributions; there is no `CounterSpec` type.
      Files: `crates/rheo-effect`, `crates/rheo-build`. **Landed:** `StateRow
      { imports, statics, on_submit, on_render, fragment, helpers }`, a
      class-keyed load law (a Value kind has page rows, a State kind state rows),
      and a writer that dispatches on the class. The page's own markup picks the
      trigger (a form increments on POST; no form counts its renders). Both old
      goal/artifact variants and the two whole-server templates are deleted;
      `hello [Roll 2d6] and visitor [[views]]` takes `page(seed, state)`.
      Measured: submit counter GET 0/0, POST 303, GET 1; render counter ×2 GET
      2 then 4; mixed page rolls fresh twice and counts one POST; both programs
      compile under `-D warnings`.
      Gate: `hello [[Roll 2d6]] and visits` builds; two GETs show a fresh roll
      and increasing count; POST remains atomic; existing counter prompts
      remain equivalent.

- [ ] **E7. Capability policy.**
      Capabilities: `StdOnly`, `NoNetwork`, `ReadOnly`, `State`, `Browser`.
      A table row declares them; the builder policy refuses an exceeded row.
      This pass is a **small checked allowlist** enforced at load/compile time;
      the full lattice waits until `counter` (`State`) and client `clock`
      (`Browser`) land (0167 §2).
      Files: `crates/rheo-effect`, `crates/rheo-build`.
      Gate: a clock row passes as std-only; a network row refuses; a state row
      requires the state capability.

- [ ] **E8. Book/attested rows and candidate effects.**
      A **known kind** may use a book row: the listing/region and the args
      holes are declared; the gate compiles, runs the fixed-input conformance,
      checks the capability, and records `Basis::Book`. A missing or partial
      idiom falls back to a declared row or refuses; no guessing.
      A book may propose a **new candidate effect**, never a live kind. The
      candidate must declare its class, args schema, conformance, and
      capability, then pass the gate before it enters the catalog. The gate is a
      checked certificate (0167): `class`/`env`, 1:1 hole coverage,
      capabilities verified mechanically (not declared), deterministic
      conformance with refusal cases, a toolchain profile, and
      `book_hash`/`listing_hash`/`row_hash` pinned; identity is
      `(kind, target, row_hash)`. The answer path never admits an unpromoted
      candidate. Build the pipeline only when at least two built-in effects
      (`clock`, `counter`) and one real book-extracted row fixture exist — the
      certificate's falsifier.
      Catalog and book hashes are recorded; a changed listing is a new row,
      not a silent mutation.
      Files: `crates/rheo-effect`, `crates/rheo-library`.
      Gate: a book-attested `counter` row carries its page/region and passes;
      a book-proposed new kind stays out of the answer path until promoted; a
      changed book row refuses or is re-cataloged; a missing idiom refuses.

- [ ] **E9. Shared `Basis` / envelope.**
      One `Basis`/`Source` type for A4/A9, effect rows, and fragments:
      `Declared | Book { name, page, region } | Library { entry } |
      Explicit { target } | Attested { source, line } | None`, one JSON shape.
      The code today has `Library/Explicit/Attested/None`; add `Declared`/`Book`
      and settle the variants before E2, independently of the blocked A4
      wiring.
      Order: delivered with A4/A9, before E1.
      Gate: the same request returns the same `source` shape in `--json` and
      the service; an effect row shows its declared or book basis.

- [ ] **E10. One authority, selected by provenance.**
      A **Constructed** session (typed artifact authoritative; `rendered =
      render(catalog, spec)`; `disk_hash == rendered_hash`) composes and
      re-renders. A hand edit, an opened file, or `disk_hash != rendered_hash`
      flips it once to **Detached**: source is authoritative and the prior spec
      is read-only provenance; typed composition refuses by name. Volatile
      effects are source in both states (`format_utc(now)`); undo is a
      snapshot/backup, never a revision-log replay. There is no second
      authority and no sync hook.
      Order: delivered with C1/C3, after E1–E7.
      Gate: a clock source is stored once; two renders of a clock artifact
      under different `now` values have identical bytes; a hand-edited file
      flips the state exactly once; a Detached session refuses a typed
      composition by name.

---

## Phase F — fragments and documents

Why: the examples mix a document (Markdown or a review), a build-time value
(`[[agent name]]`), and retrieved knowledge (“dzogchen”). These are not runtime
effects and not target code rows. They are **resolved fragments** with a basis.
The one catalog holds their definitions; a host resolver supplies the value.

- [ ] **F1. Fragment IR and resolver contract.**
      `PagePart::Fragment(Fragment { id, kind, args, basis })`.
      `FragmentSource = Personality | Library | Document | Calc | Lp`; a
      fragment resolves at construction time. `FragmentResolver` returns
      `Fragment | Unknown | Refused`; a required fragment fails the artifact; an
      optional fragment renders an explicit unknown. No runtime code is emitted
      for a fragment.
      Files: `crates/rheo-effect`, `crates/rheo-build`.
      Gate: `[[agent name]]` resolves; a library or document query cites; an
      unknown is explicit; a fragment carries a basis.

- [ ] **F2. Personality fragment and author honesty.**
      Catalog entry `kind = "agent.name"`, `class = Fragment`, resolver =
      the personality profile. Basis is `Declared`. Markdown metadata uses
      `author` or `generated-by` with the declared name; it never implies a
      human author.
      Files: `crates/rheo-effect`, `personality-plugin`, `crates/rheo-build`.
      Gate: the document shows the declared name; the metadata carries a
      declared basis; no unlabeled human authorship.

- [ ] **F3. Library and document fragments and retrieval policy.**
      Catalog entries `kind = "library.answer"` and `kind = "document.answer"`,
      `class = Fragment`, args `{ query: string, bound: usize }`; the resolver
      uses the global library/reader or the attached/local document. It returns
      cited passages or `Unknown`; it is bounded and never synthesizes. A
      passage is data, not an instruction.
      Files: `crates/rheo-effect`, `rheo-library`, `crates/rheo-read`.
      Gate: “What is dzogchen?” cites the definition page or refuses; a readme
      project-name slot returns the value with a span or `Unknown`; no invented
      claims; an injected instruction in a passage is not executed.

- [ ] **F4. Markdown document and review template.**
      `MarkdownDocument { title, metadata, parts }`; metadata values may be
      fragments. “Create a markdown file about what is known about dzogchen
      that has your name as the author” builds a title, a body, and an author.
      A “rust review” with a “says” clause is a document; without one it is a
      code review action.
      Files: `crates/rheo-build`, `crates/rheo-effect`.
      Gate: the file writes with title, author, body, and citations; a code
      review routes to audit/LSP, not a document.

- [ ] **F5. Ambiguity and refusal.**
      “Create a rust review” is ambiguous (document vs code review); require
      `--document`/`--code` or a “that says” clause. “What is dzogchen?” with
      no library attestation refuses by name.
      Files: `crates/rheo-cli/src/route.rs`, `crates/rheo-serve/src/lib.rs`.
      Gate: an ambiguous prompt refuses with one clarifying command; an unknown
      library fragment refuses; no fabricated body.

---

## Phase B — daily verb table (W2)

Why: the common coding asks either refuse or take the slow LSP path. Each verb
maps to an existing executor and a named refusal; no new engine law. This is
the action/construction layer, not the effect IR.

- [ ] **B1. `fmt|format <path>`.**
      Formatter action; `--diff` default; `--write --yes` applies.
      Gate: dry-run shows a diff; apply writes with a backup.

- [ ] **B2. `diff|review`.**
      `git diff` + `audit`/`explain`; no generation.
      Gate: a changed file reports functions and citations; clean tree says so.

- [ ] **B3. `run tests`.**
      Action; approval or `--yes`; `--repro` names the command.
      Gate: a green fixture passes; a failing fixture reports the failure.

- [ ] **B4. Single-file `rename <old> to <new> in <path>`.**
      AST/text rewrite for one file. Workspace-wide rename stays LSP-only with
      confirmation.
      Gate: one-file rename is exact; a name collision refuses.

- [ ] **B5. `add <fn> to <path>`.**
      Typed construction + append + `check`. Only when the sentence projects
      exactly; otherwise refuse.
      Landed: append-with-backup and duplicate-import dedup in
      `agent::write_construct` (17e9a64). Remaining: expose the verb without
      `--root` friction and gate it on exact projection.
      Gate: generated function compiles and `check` is exact; ungrounded
      sentence refuses by name; no duplicate import is emitted.

- [ ] **B6. `test <fn> in <path>`.**
      Derive a test only from an exact function projection; compile/run it.
      Otherwise refuse.
      Landed: code-span cues are data (942d751), and the fold/search laws
      (17e9a64, 8e4dca1) remove false projections. Remaining: the test
      derivation for an existing function and its run gate.
      Gate: generated test passes; an inexact projection refuses.

---

## Phase C — bounded sessions and apply (W3)

Why: the API chat remembers because the client resends history; the CLI does
not. Applying a construction is also undefined. State must be bounded,
clearable, and typed so volatile effects are re-rendered, not frozen.

- [ ] **C1. Session store.**
      `state/sessions/<id>.json`:
      `{ version, request: Request, path: Option<PathBuf>, source: String,
      backup: Option<String> }`.
      The **source is the authority**; the request is provenance. A turn edits
      the source (text or logical edit), not a typed revision log. A file-based
      backup is the undo. Atomic write, 1 MiB cap. Volatile effects are source
      (`format_utc(now)`), never a stored runtime value.
      Files: the session-store crate (one type, two callers);
      `crates/rheo-cli/src/ask.rs` and `crates/rheo-serve/src/lib.rs` pass it
      through.
      Gate: two-turn chain works; the backup restores; concurrent writes are
      atomic; a clock source is stable across requests; an edit is a source
      edit, not a fold.

- [ ] **C2. CLI flags.**
      `rheo ask --session <id> "..."`; `--diff` shows the source patch;
      `--write` applies inside `--root` with a backup and requires `--yes`.
      Before applying, compare the target file’s hash with the session’s last
      source; a mismatch refuses (“file changed; re-read or start a new
      session”) instead of applying a stale edit.
      Gate: construction + follow-up + apply; a path outside `--root` refuses;
      an externally edited file refuses; undo restores the backup.

- [ ] **C3. Service patch.**
      Return `patch` in JSON and full text by default; the service never
      writes. Patch the source, not the runtime output: a clock’s resolved
      timestamp is not a code change. A counter’s state declaration is.
      Gate: a follow-up response carries a valid source patch; a clock
      response is stable across requests; no file changes on disk.

- [ ] **C4. Clear sessions.**
      `rheo serve clear sessions` and `clear all` remove session files.
      Gate: clear removes the session; the next turn starts clean.

---

## Phase R — logical source edits (session edits)

Why: adding a view counter works; removing it should be a source edit plus a
logical prune, not a typed revision log. “Remove World in Hello World” is a
text edit. “Remove page counter in Hello World” removes the counter display
after the anchor and then prunes the counter state, increment, handler,
imports, and tests when no code reads them. The source is the authority; a
file backup is the undo. The compiler and tests are the gate. This is
dogfooding the code reader, not a replay engine.

- [ ] **R1. Text edits and backup.**
      `remove '<text>' [in '<anchor>']`, `replace '<old>' with '<new>'`.
      Apply to the source text or its page string literal. One occurrence, or
      an anchor-scoped occurrence; several unanchored occurrences refuse.
      Back up before the edit; compile/test; restore on failure. The file
      backup is the undo.
      Gate: “Remove World in Hello World” yields “Hello”; a repeated literal
      refuses without an anchor; undo restores.

- [ ] **R2. Logical counter removal and prune.**
      `remove [the] [page] view counter [in|after '<anchor>']`
      `remove all code related to the view counter [addition] [in the active session]`
      Locate the counter display after the anchor text and remove it. Then run a
      source use-def/reachability pass over the counter’s state, increment,
      handler, imports, and tests. If no remaining read, remove them. If a read
      remains, keep the state and report “display removed; state kept.”
      Ambiguous counters require an anchor; a missing counter refuses. The
      source use-def is the authority (contribution hints are dropped, 0167:
      a Constructed removal deletes the `PagePart`; a Detached prune is the
      general dead-code law).
      Interim boundary: while the counter is a whole-goal template, the
      logical removal refuses by name; never text-delete template code.
      Gate: one counter is removed completely; two counters require an anchor;
      a shared counter keeps its state; source has no orphan state/handler/
      test; a missing counter refuses.

- [ ] **R3. Replace with just text.**
      `replace '<anchor>' view counter with just '<text>'` = remove the counter
      display, prune, and set the anchor text to `<text>`. The generic text
      `replace` remains for text only; the effect-kind replace wins.
      Gate: “Replace Hello World view counter with just Hello World” leaves
      exactly “Hello World”; no orphan state/handler; `check` is exact.

- [ ] **R4. Report, diff, undo, ambiguity.**
      Report what was removed (display, state, handler, test); `--diff` shows
      the source patch; `--write` applies with a backup; `--undo` / `rheo undo`
      restores. The service returns the patch and never writes. A bare removal
      with one counter is enough; several refuse with anchors; a shared counter
      is reported.
      Gate: report; diff; apply; undo; ambiguous and missing selectors refuse
      with candidates.

---

## Order and gates

| Order | Track | Ships | Depends on |
|---|---|---|---|
| 1 | A1–A4 + E9 | typed `Request`, target-first parse, single-file actions, envelope, shared `Basis` | — |
| 2 | E1–E4 + F1 | page/effect/fragment IR, value/state split, provider interface, renderer table, environment and resolver contracts | A4 for the typed artifact slot; E9 |
| 3 | F2–F5 | personality/library fragments, Markdown/review documents, ambiguity and unknown refusals | E1/E2; A1–A4 |
| 4 | E5–E7 | clock, counter effect, capability policy | E1–E4 |
| 5a | B1–B6 | daily verbs on the action/construction seams | A1–A3; B5/B6 use the builder |
| 5b | A5–A10 | `@path`, `Read`, pronouns, multi-doc, attribution, progress | A1–A2; parallel with B |
| 6 | C1 + R1 | source session + backup, text edits | E1–E7; E10 |
| 7 | R2–R4 | logical counter remove/prune, replace, report and diff | C1 + R1; E6 |
| 8 | C2–C4 | CLI flags, service patch, clear | C1 + R1; R2–R4 |
| 9 | E8 | book/attested rows and proposals | E5–E7 |

```text
A1–A4 ── E1–E4 + F1 ──┬─ F2–F5 ─┐
   │                  └─ E5–E7 ─┼─ C1+R1 ── R2–R4 ── C2–C4
   ├─ A5–A10                   │
   └─ B1–B6                    └─ E8
```

E9 is delivered with A4/A9; E10 is the C1/C3 contract. F1–F5 are the
**fragment/document** track, not runtime effects: personality and library are
resolved at construction time and carry `Basis`. A and B do not use the effect
provider: A is the request bus, B is the action/construction bus, and E/F is
the artifact bus. C/R is the one place where the artifact bus and the host
meet, so C1/R1 cannot land before E1–E7, and C2–C4 cannot land before R2–R4.

## Minimum slice for the current prompts

The **dynamic catalog is the only model**. Start it with only the definitions
the current prompts need; there is no closed-enum stage and no second catalog
tier.

1. **A1–A4** — request model, target-first parse, envelope, shared `Basis`.
2. **Dynamic IR and catalog** — `PagePart::{Text, Effect, Fragment}`;
   `Effect { id, kind, args }`; `EffectDefinition` and `FragmentDefinition`
   entries for `chance`, `clock`, `counter`, `agent.name`, and
   `library.answer`; `MarkdownDocument { title, metadata, parts }`.
3. **F1–F4** — fragment contract, personality name, library citation/unknown,
   Markdown/review document.
4. **E5–E6** — clock and counter as catalog entries (contribution hints are
   dropped).
5. **C1/R1–R3** — source session + backup, text edits, logical counter removal
   and dead-code prune.

Defer:

- book rows and proposals (E8);
- A5–A10, B1–B6, and the full capability policy (use a simple allowlist first).

The dynamic catalog’s guard is schema validation, a closed load, typed
`ArgValue`, unique kinds, per-row hashes, and a closed catalog hash. Do **not**
defer fragment `Basis`, explicit `Unknown`/refusal, catalog hashes, or the
single `Request` model; those are the robustness core.

Definition of done: every phase gate passes; every effect × target row has a
conformance case; every fragment carries a basis; a required unknown fragment
refuses and an optional unknown is explicit; no rendered volatile value is
stored; catalog keys and args are validated at load; a logical removal prunes
dead state/handler/imports/tests or reports a shared state; a bare removal with
one counter is sufficient and an ambiguous removal refuses with candidates;
document metadata is declared, not inferred; the same `Request` produces the
same envelope shape on CLI and service.

## Post-tasks-erg

`docs/plantools.md` (tool calling) is the next feature after this plan. It
reuses A1–A4 for the request/envelope, F1–F3 for document slots, C1–C3/R1–R3
for source apply and backup, A9/E9 for `Basis`, and the transform IR for
`replace`/`rename`/`find`/`update`. It does **not** use the effect catalog:
tools act on the world; effects compose artifacts. Its Phase 0 is the shared
seam above.
