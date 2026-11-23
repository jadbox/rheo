# 0103 — Ledger-grounded `suggest` (S1 + S2)

**Status:** Accepted (2026-11-22, measured).
**Update (2026-11-23):** the standalone `rheo suggest` subcommand is removed.
Use `ask <document> --suggest`; suggestion-intent prompts still turn it on
automatically. S1, S2, and the `--suggest` flag are unchanged.
**Context:** `ask` answers only what the document attests (`0102`, `0082`). A
user exploring an unfamiliar book, or asking a how-to question with their own
payload (`"hello cat"`), benefits from opt-in suggestions — provided every
suggestion is derived deterministically from the ledger, carries its `basis`
(`src:p…` / event id), labels itself `suggested, not observed`, and names every
unattested substitution.

## Law (`rheo-read/src/query/suggest.rs`)

Two deterministic projections of one rule, both opt-in (`ask --suggest`;
default `ask` is unchanged):

1. **S1 — Verified ledger queries (`suggest::queries`, `suggest::for_unknown`).**
   - Interleaves candidates from `FieldReport` definitions (`What is <term>?`),
     `IndexReport` entities (`Who is <display>?`), `GraphReport` kinds
     (`How many <kind> events?`), and structure scopes (`in chapter N`).
   - Every candidate is executed through `reply_with_text` and kept **only** if
     `status == "answer"` and `rows` is non-empty, recording those rows as its
     `basis`.
   - On `unknown` / `refused` with `--suggest`, candidates are ranked by
     non-stopword, non-interrogative token overlap with the failed question.
2. **S2 — Instantiated how-to templates (`suggest::for_reply`).**
   - Inspects only the cited `Verdict::Passages` pages for attested command/code
     lines (`$ ...`, `cat > ...`, `chmod ...`, `<...>`, `vec![...]`, single-line
     redirections).
   - When the prompt carries an unattested quoted literal (`"hello cat"`),
     instantiates redirection/stdin slots (`cat > file <<'EOF'\nhello cat\nEOF`
     or `printf '%s\n' "hello cat" > file`), prioritizes instantiated templates,
     and records `substitutions: ["hello cat"]` plus `basis: [src:p…]`.
   - Never invents a template when no cited passage has a code line; never
     drops `basis` or `suggested, not observed`.

Phase S3 (model proposer) is permanently on hold.

## Measurement

| check | result |
|---|---|
| `rheo ask <bash book> --suggest --limit 4` | 4 verified queries (`What is shell?`, `Who is UNIX?`, `How many mean events?`, `What is shells?`), all with `src:p…` / event-id `basis` |
| `rheo -p 'How do I create a file with "hello cat" in bash?' <bash> --suggest` | `p254`/`p537`/`p638` passages + `[template] cat > file <<'EOF'\nhello cat\nEOF` (`basis: p537`, `substitutions: hello cat`) |
| `rheo -p 'How do I fly to Mars?' <bash> --suggest` | `unknown` + verified `query` suggestions (0 fabricated templates) |
| `rheo -p 'How do I use canvas?' <HTML5 Cookbook> --suggest` | `p134`/`p194`/`p198`/`p217` + `[template] <canvas id="mycanvas"></canvas>` (`basis: p194`) |
| `rheo-read/tests/query.rs` (`how_to_questions_return_cited_passages_or_abstain`) | S1 self-check + S2 instantiation + S1-on-unknown pass |
| workspace suite | **425 tests**, strict-green, 0 clippy warnings |
| daily / agent trials | 25/25; 36/36 citations, 0 false confirmations |

## Boundary and falsifiers

- Opt-in only (`ask --suggest`). Default `ask` never emits
  suggestions.
- Every suggestion carries `suggested, not observed` (JSON
  `suggested_not_observed: true`), `basis`, and explicit `substitutions`.

**Falsifiers:** a suggested query returns `unknown`; a template lacks a cited
`src:p…` basis; an unattested literal is substituted without listing it in
`substitutions`; default `ask` output changes on any existing gold.

## Losers

- **Phase S3 (LLM proposer for suggestions).** Permanently on hold; deterministic
  template extraction + ledger self-verification already covers S1 and S2 with
  zero confabulation risk.
- **Unverified query suggestions.** Emitting `What is X?` without running
  `reply_with_text` suggests dead prompts.

## Sources

- `rheo-read/src/query/suggest.rs`.
- `rheo-read/src/query/mod.rs` (`pub mod suggest;`).
- `rheo-read/src/bin/rheo-read.rs` (`--suggest`, `--limit`).
- `src/bin/rheo-llm.rs`, `src/bin/rheo-llm/ask.rs` (`suggest` subcommand,
  `--suggest`).
- `rheo-read/tests/query.rs`.
