# 0199 — The library caches text, not reasons; the key must name the lexicon

**Status:** accepted, 2026-12-06.
**Scope:** the global library catalog, the reader ledger, and the `.rheom`
certificate.

## What is persisted

- **PDF text**: `~/.cache/rheo-llm/<stem>-<fnv(path+size)>.txt`, keyed by path +
  size, not content (`rheo-host/src/documents.rs:57-60`).
- **Library BM25 ledger**: `ledger.json` beside the library; per record pages,
  tokens, embedding, size, mtime (`rheo-library/src/ledger.rs:84-91`). No claims.
- **Reader ledger** (`--ask`): `ledger-{doc_hash}-{roster_hash}-l{lexicon}-v27`
  with `index.manifest.tsv` and `graph.manifest.tsv` claims/events
  (`rheo-read/src/bin/rheo-read.rs:1093`, `index.rs:421`, `graph.rs:45`).
- **Not persisted**: entailments, `class_closure`, contradiction pairs, sentence
  classes, numbers. `--compact` rebuilds all of them every run
  (`ops.rs:4382-4416`, `query/consistency.rs:104`).
- **`.rheom`** is written only for `--branch --cert` and carries **event ground
  facts only** (`branch.rs:41`, `rheom.rs:61`); `ask --cert` writes a discovery
  receipt, not a `.rheom`.

## Reuse today

- `--ask` loads the ledger on a hit and skips index/graph construction; plain
  prose shapes (copula, polar, comparison, consistency, non-JSON) answer
  in-process with a fresh index/graph (`rheo-cli/src/ask.rs:1640-1659`).
- `--compact` never reads the ledger (`rheo-read.rs:1795`).
- Measured (cited in `docs/brainstorming/2026-11-21-cache.md`): 670-page ledger
  cold 47.8 s, warm 1.24-1.36 s; corrected quiet index 4.8 s, warm 295 ms.

So a second **question** can reuse claims/events, but the **reasoning**
(entailment, closure, contradictions, numbers) is recomputed every time.

## The key hazard (fixed)

The reader ledger key omitted the **lexicon digest**: a changed WordNet could
silently reuse claims derived under the old dictionary unless `READER_VERSION`
was hand-bumped. The key now includes
`lexicon_digest(data.noun, data.verb, data.adj, data.adv)` for the `--ask`
ledger (`wordnet.rs::lexicon_digest`; test
`the_lexicon_digest_changes_with_the_data`). The multi-document
`scope-ledger` key is a **remaining gap** with the same shape.

## Proposal: a derived-knowledge sidecar

Persist the **derived section only**, beside the ask ledger:

- admitted claim/event/number rows with their page/sentence spans;
- the `Entailment` edges (`premise, rule_id, conclusion, page, interval,
  witness`);
- the `class_closure` and its reduction/redundant pairs;
- the contradiction/revision receipts.

Do not cache rendered answers (decision 0067); the library stays pure content
(decision 0104). Key:

```
knowledge-{doc_hash}-{roster_hash}-l{lexicon_digest}-r{READER_VERSION}
          -c{ENVELOPE_CONTRACT}-k{KNOWLEDGE_VERSION}
```

Rows keep their `Observed` tier and span; derived edges are `Derived` /
`Hypothetical`, never `Observed`. The sidecar stores the `.rheom` state/proof
hashes and `check` replays them.

## Gates

1. A second run prints `ledger: cached` and makes **zero**
   `index::build_filtered` / `entailments_with_wordnet` calls.
2. A changed WordNet file changes the digest: `ledger: rebuild (lexicon
   changed)` and the edges re-derive.
3. A tampered row/edge/hash fails `read_rheom`/`verify`.
4. An absent or unreadable cache rebuilds, or returns `Unknown`; it never
   answers `Observed`.
5. The cached `CompactReport` equals a fresh one (decision 0067's condition).

**Falsifier:** a cache hit changes an answer, or a cached and fresh report differ
for a reason other than a key component. **Risk:** a stale cache is a false
answer with a checkable-looking citation; the lexicon digest is mandatory.

## Next

1. Include the lexicon digest in the `scope-ledger` key (the same function).
2. Add the sidecar for the `--ask` graph first (claims/events are already on
   disk; the win is entailments/closure).
3. Only then the `--compact` knowledge cache; its cost is now 21.8 s warm and its
   phases are measured, so the cache must beat a measured phase, not a guess.

## Landed (2026-12-06): the entailment, closure, and weed sidecar

- `rheo_read::knowledge` persists the **derived body** only: `entailments.tsv`,
  `closure.tsv`, `weed.tsv`. It never stores a rendered answer. A
  `knowledge.manifest.tsv` carries the key and a body digest.
- Key: `knowledge-{document}-{roster}-l{lexicon}-r{reader}-c{envelope}-k{version}`.
  The roster is a **content** digest (`Roster::digest`, sorted aliases and
  displays), not its path; the lexicon is `lexicon_digest`; the envelope is
  `rheo_effect::ENVELOPE_CONTRACT`; `KNOWLEDGE_VERSION = 1`.
- `ops::compact_prose_with_knowledge` reuses the cached entailments, closure,
  and weed; a pack is refused with a cache (a pack is a premise source). The
  graph is the second sidecar (below); the index, sentence ledger, and render
  still run.
- `rheo-read --compact --cache <dir>`: a full document caches; a
  `--chapter`/`--pages` slice rebuilds (its graph is a slice). Prints
  `knowledge: cached` or `knowledge: rebuilt`.
- Read outcomes are `Hit`, `Missing`, `Invalid`; `Invalid` is a refusal (a
  tampered body is never hidden by a rebuild). Tests:
  `the_sidecar_round_trips_and_reuses_the_derived_body`,
  `a_tampered_body_is_a_refusal_not_a_rebuild`,
  `a_changed_component_is_a_different_key`, `an_absent_sidecar_is_a_miss`,
  `a_cached_derived_body_is_used_without_reasoning`.

### Measured (The Undivided Universe, 932,190-char render)

| Run | Wall | Profile |
|---|---|---|
| fresh | **23.16 s** | graph 4.37 s, entailments 1.63 s, weed 4.00 s, render 15.5 s |
| cached | **17.41 s** | entailments **0 ms (cached)**, weed **0 ms**, render 11.7 s |

The full 20-key JSON is **byte-identical** (`cmp -s` 0): 4,087 claims,
`compacted_text` FNV **207a99d1183d037b**, 932,190 chars. The render is not
cached; the remaining 17 s is the index/graph, sentence ledger, and the
invariance render.

Gates: `rheo-read` lib **194**, `compact_render` **47**, bin **4**; the
pre-existing `bohm_gold` input loss is unchanged.

### Graph sidecar (2026-12-06): the ask ledger was lossy for the render

The full graph is the second measured phase (**4.37 s**). The first attempt
reused the `--ask` ledger's `graph.manifest.tsv`/`claims.tsv`/`events.tsv`
directly. It failed its own gate: `GraphReport::write` used `clean`, which
flattens tabs and newlines, so the cached render changed
(`candidate 1497 -> 583`, 187 claim diffs, `sound=false`). The ledger is a
query view, not the render's graph.

- `GraphReport` is now **graph-v2**: every string cell is
  `encode_cell`/`decode_cell`, so tabs, newlines, and backslashes round-trip.
  A v1 ledger refuses by name and rebuilds (`a_multiline_graph_round_trips`).
- The compact caches only the **graph**, not the index. The index is 0.36 s and
  its TSV is a query view; rebuilding it avoids a latent lossy cache. The
  `--ask` ledger remains index+graph.
- `rheo-read --compact --cache` loads the graph when `graph-v2` and the document
  hash match; a `--chapter`/`--pages` slice rebuilds (its graph is a slice).
- `CliProseRunner` now passes `--cache` with `knowledge::default_cache_dir()`
  (`RHEO_ASK_CACHE` or `~/.cache/rheo-llm/ask`) when the user gives no flag, so
  the global library condense is a cache hit on the second render. Test:
  `a_library_condense_uses_the_reader_cache_without_a_flag`.

| Run | Wall | Graph | Entailments | Weed |
|---|---|---|---|---|
| fresh | **23.75 s** | build **4.37 s** | 1.65 s | 4.21 s |
| cached | **13.42 s** | **load 0.6 s** | 0 ms | 0 ms |

The full 20-key JSON is again **byte-identical** (`equal True`): 4,087 claims,
FNV **207a99d1183d037b**. Gates: `rheo-read` lib **196**, `compact_render`
**47**, `scope` **8**, `consistency` **27+1**, `docs` **7**; the pre-existing
`bohm_gold` input loss is unchanged. The render (~11.5–16.5 s) remains the next
measured phase and is still not cached.
