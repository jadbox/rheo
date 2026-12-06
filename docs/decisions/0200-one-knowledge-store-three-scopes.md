# 0200 — One knowledge store, three scopes; the service defaults its cache

**Status:** accepted, 2026-12-06.
**Scope:** `rheo serve`, the global library, chat attachments, and soft facts.
**Builds on:** decision 0199 (the derived-knowledge sidecar) and the graph-v2
sidecar (C7.515).

## A. The service cache is a default, not a flag

`rheo serve`'s chat compact now passes `--cache <state>/cache/reader` to
`rheo-read` (`Server::reader_cache`). The graph and the derived body survive
across turns; `serve clear cache` already removes that directory. The service's
`reader_lock` serialises the two render invocations, so one process never races
its own sidecar.

Where it lives:

- **Library content** is `$RHEO_LIBRARY_DIR` > `$XDG_CONFIG_HOME/rheo-llm/library`
  > `~/.config/rheo-llm/library` (`rheo-library/src/dir.rs`). The library's BM25
  ledger is its sibling (`~/.config/rheo-llm/ledger.json`).
- **The service cache** is `$XDG_STATE_HOME/rheo/cache/reader` >
  `~/.local/state/rheo/cache/reader` (`default_state_dir`). `--state-dir` moves
  both the attachment cache and the reader cache.

A derived sidecar is disposable and rebuilds, so XDG state/cache is the correct
default; the library remains content in `.config`. An operator who wants the
sidecar beside the library runs `--state-dir ~/.config/rheo-llm`. A future
`RHEO_KNOWLEDGE_DIR` can name the sidecar root without moving the attachment
state.

## B. One store, three scopes; a soft fact is `Declared`

The cache is not "the session cache plus the global cache". It is **one
content-addressed store** with three scopes:

| Scope | Contents | Key | Tier |
|---|---|---|---|
| `Global` | library books | document + roster + lexicon + reader + envelope + version | `Observed` spans, `Derived` edges |
| `Session` | uploaded/attached documents | the same key; a session manifest lists the keys in play | `Observed` spans, `Derived` edges |
| `Declared` | user assertions ("a FLIPFLIP is a yellow horse") | session + turn, no document hash | `Declared` only |

- An uploaded PDF is extracted, parsed once into a sidecar, and its content key
  is added to the **session manifest**. A later turn in the session queries the
  same sidecar; a later session with the same file hits the same content key.
  The upload does **not** enter the library catalog; `rheo add` remains the
  explicit library action.
- A soft fact is conversation memory, not a document claim. It is
  `Declared { turn }`, never `Observed`, and it is not written into a book's
  sidecar. It joins the query pack with its tier.
- A conflict between an `Observed` document claim and a `Declared` soft fact is
  a **two-tier receipt** (document span vs session turn), not an overwrite. The
  answer cites both, and the soft fact cannot silently outrank a source.
- A query scope is the union of the session's document keys (plus a selected
  library entry). The reader emits the same clause shape; the tier and the
  citation are the only difference.

This is the one-order rule: the store is content-addressed and the scope is a
manifest, so the global and session views cannot drift into two parsers.

## First slice (landed)

- `Server::reader_cache` is the one root; `reader_command` (`--ask`) and
  `compact_command` (`--compact`) both pass it. Tests:
  `the_chat_compact_cache_is_the_service_reader_cache`,
  `the_reader_commands_carry_the_service_cache`.
- **Measured ask:** the Undivided book **6.21 s -> 0.62 s** on the second
  question (`ledger: cached`), same answer.
- **Session manifest:** `session-{id}.json` in `cache/sessions`, selected by the
  request body's `session_id` or OpenAI `user` (default `default`). Each entry
  carries the document and its full **knowledge key**
  (`knowledge-{doc}-0-l{lexicon}-r{reader}-c{envelope}-k{knowledge}`).
  `save_session_documents`/`load_session_documents`; a named session is loaded
  on a later turn that names one of its documents; `clear` removes it. The
  content hash, `READER_VERSION`, `KNOWLEDGE_VERSION`, and `lexicon_digest` are
  one definition in `rheo-effect`, shared with the reader.
- **Declared tier:** a matched soft fact answers with `"tier": "Declared"`,
  `"turn": N`, and `declared by you (session turn N)`; the test asserts the
  answer never says `Observed`. Test:
  `a_soft_assertion_survives_turns_and_answers_a_related_question`.
- The graph-v2 and derived sidecar (C7.514/C7.515) are the store's format.

**Declared pack clause (C7.518).** `ComplexProgram::add_declared_claim` adds
`declared(claim, subject, predicate, polarity, modality, condition, turn)`; the
two `declared-contradiction` rules pair it with an observed `signed` claim under
the same subject, predicate, condition, and modality. `declared_contradictions`
returns `DeclaredContradiction { observed, declared }`; its `receipt()` names
both citations. Test:
`an_observed_claim_and_a_declared_claim_make_a_two_citation_receipt` (a
different modality refuses).

The service projects the same shape: `SoftAssertion.turn` is the message turn;
`soft::conflict` returns the source sentence and whether it is a denial. A
denial answers

```
declared: The door is red (session turn 1)
observed: "The door is not red." (document door.txt)
contradiction: declared vs observed
```

and JSON carries `tier: Declared`, `turn`, `observed { document, sentence }`,
`verdict: contradiction`. Test:
`a_declared_fact_that_contradicts_the_document_is_a_two_citation_receipt`.
A positive source match still falls through to the document's own answer.

**Reader pack union (C7.520).** The reader now builds the one pack:
`prose::DeclaredInput` and `prose::claim_pack_with_declared` add the session
claims to `claim_pack`; `declared_contradictions()` proves the pair and
`DeclaredContradiction::receipt()` names the observed `source:line:order` and
the session turn. The CLI exposes it as
`rheo-read --pack --text <file> --declare "subject|predicate|polarity|modality|turn"`
(library test `a_declared_turn_contradicts_the_document_in_one_pack`). The
service's `reader_pack` writes the document, calls the reader's `--pack`, and
returns the reader's receipt; the chat test asserts
`declared `door is red` at session turn 1` and `(document door.txt)`. The former
receipt bug — the observed slot printed the declared claim identifier — is
fixed and pinned by the engine test.

**Scope union and declared polarity (C7.521).** `prose::ScopeEntry` and
`prose::claim_pack_scope` build one `ComplexProgram` over a manifest; entries
with the same content key enter once, and the first label is the retained
citation. Test `a_shared_content_key_enters_one_scope_pack_once` (two scopes,
one signed claim; a different key yields two). The CLI accepts
`--pack [--text] [--scope-text …] --declare …`; the service passes the session
documents and the configured library source as `--scope-text` to that same
pack. Test `the_service_reader_pack_is_live`.

`SoftAssertion` now carries `polarity`; `parse_assertion` strips a leading
`not ` into the negative polarity. `match_question` returns `SoftMatch { agrees
}`, so a positive question against a negative declaration answers `no`; the
conflict test is `source_negated != (assertion.polarity == "negative")`.
Measured: `rheo-read --pack --scope-text door-positive.txt --declare
door|red|negative|is|2` prints
`declared `door is not red` at session turn 2 contradicts observed
`…/door-positive.txt:1:0``. Tests:
`a_negative_assertion_keeps_its_polarity_and_answers_the_opposite_question`,
`a_negative_declaration_answers_no_to_the_positive_question`.

**Automatic library scope (C7.522).** `Server::library_scope` selects the same
ranked entry the CLI selects: `rheo_library::resolve_question(question, 5)` when
the request carries no attachment, no `--reader` source, and the host library
is enabled. The soft-fact scan reads that entry’s text for the conflict, and its
path is one `--scope-text` entry in the same pack. `PackReport` reports `scopes`
and `signed`; the service test
`a_shared_content_key_enters_the_service_pack_once` passes a session document
and the library entry with the same text and asserts **2 scopes, 1 signed
claim**. Test `an_automatic_library_entry_is_the_pack_scope` sends a chat turn
with no attachment and asserts the receipt cites `door.md`.

**Automatic library answer (C7.523).** After the configured `--reader` branch,
a prose question with no attachment and no explicit target selects the ranked
library entry and answers from it through the reader. The text answer is
prefixed `source: library {entry}`. Test
`a_plain_question_answers_from_the_automatic_library_entry` measures the source
line and `definition: door = open` for the library entry `door.md`. The shared
content key test (`a_shared_content_key_enters_the_service_pack_once`) remains
**2 scopes, 1 signed**.

**JSON library attribution (C7.524).** `reader_command` sets
`RHEO_LIBRARY_ENTRY=<entry>` for the automatic library answer. The reader’s
`--json` envelope therefore carries
`source: {"kind":"library","entry":"door.md"}`. Test
`the_json_automatic_library_answer_names_the_entry_in_its_basis` parses the
envelope content and asserts both fields. The text path keeps the
`source: library door.md` line. The command test asserts the environment
variable. The pack remains the consumer for the declared contradiction; the
answer path is the reader’s own answer. The pack is per-document; the global-library scope and the
session scope are both content-addressed but the union is the service's current
document set, not yet a pack-level manifest merge. The session knowledge key assumes no roster; a `--roster` token changes
the reader's key, so the manifest label is advisory for that case. The global
library scope and the session scope are both content-addressed but the union is
the service's current document set, not yet a pack-level manifest merge.

## Next

1. A **session manifest** (`session-{id}.tsv`) of knowledge keys; a chat turn
   adds an attached document's key and a query reads the union.
2. Parse an upload into the sidecar **once**, before the first question, and
   report `knowledge: rebuilt|cached` in the turn.
3. A `Declared` claim tier in the pack: a soft fact carries its turn citation;
   a contradiction against `Observed` is a two-citation receipt.
4. A service-level `RHEO_KNOWLEDGE_DIR` / `--knowledge-dir` override for
   operators who want the store beside the library.

## Gates

1. A second chat compact on the same attachment prints `ledger: cached` /
   `knowledge: cached` and re-parses nothing.
2. A changed lexicon changes the key and rebuilds both the graph and the
   derived body.
3. A soft fact is answered with `Declared` and a turn citation; it is never
   `Observed`.
4. An upload is not listed by `rheo ls` unless the user adds it.
5. A tampered sidecar is a refusal, not a silent rebuild; an absent one is a
   rebuild.
6. The global and session stores use the same sidecar format; a shared content
   key is the same derived body.

**Falsifier:** a second session query re-parses the PDF, a soft fact is served
as an observed source, an upload silently enters the library, or the service
cache changes an answer.
