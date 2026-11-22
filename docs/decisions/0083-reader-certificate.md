# 0083 — Reader certificates

**Status:** Accepted (2026-11-22).
**Context:** the brainstorming meeting
[`2026-11-22-proof-carrying-reader.md`](../brainstorming/2026-11-22-proof-carrying-reader.md)
found `proof: null` on profile and discovery answers and a readable trace that
`check` could not verify. This note records the implementation.

## Format

`reader 1` is line-oriented and deterministic:

```text
reader 1
config discovery|profile
text <fnv1a64 of the extracted text>
entity <id> <display>
fact <id> <kind> <page> observed <role=id,...> <quote>
hash <fnv1a64 of every line above>
```

Every fact is **observed**: a page, a quote, and the gate that admitted the
event. There are no rule steps; a derived fact belongs in `.rheom` (`0006`).
The quote is checked against its page; the role must name an entity in the
certificate. The text hash binds the certificate to the exact extracted text.

Occurrences that are not events (a passage, an entity mention, a definition
claim) carry a source proof `src:pN:<fnv1a64 of the quote>`; the answer row
also carries the quote, so the pair is checkable without dumping the source
into the certificate.

## Commands

```text
rheo ask <document> "<question>" --cert answer.cert
rheo ask <document> "<question>" --discover --cert answer.cert
rheo-read --ask --text <text> --question "<question>" --cert answer.cert
rheo check-reader answer.cert --text <same extracted text>
rheo check-reader answer.cert --text <text> --rebuild --wordnet <dict>
rheo check-reader answer.cert --text <doc> --rebuild --profile <profile-dir>
```

The profile path writes the certificate from its admitted event table; the
discovery path writes it from the reader ledger. `--cert` on a profile that
falls back to discovery is passed through.

## JSON

Every answer row carries a non-null `proof`:

- an event row: the event id, which is a `fact` id in the certificate;
- a passage, mention, or definition: `src:pN:<quote hash>`;
- `unknown`/`refused`: no rows, so no proof.

The readable trace (`kill(e), event_page(...), agent(...)`) is retired: it was
a claim, not a check.

## Gate

`src/reader_cert.rs` tests: round-trip, text hash, certificate hash, and a
tampered quote, page, role, and hash each fail. `tests/ask.rs` writes a profile
certificate, checks it with `check-reader`, and checks a tampered copy fails.
`rheo-read/tests/query.rs` does the same for the discovery path.

Measured:

| corpus | facts | certificate | events.tsv | check p95 |
|---|---|---|---|---|
| Children of Dune, 191 pp | 1,094 | 166,599 B | 231,903 B | 204 ms |
| The Undivided Universe, 670 pp | 130 | 40,167 B | 53,516 B | 52 ms |

Five runs each on the i9-13950HX; the check includes loading and parsing the
text (888,540 B Dune; 931,907 B Bohm); p95 is the max of five. The certificate
is 0.72–0.75× the event table and the check is below 250 ms on Dune.

Full gate: **372 tests**, daily 25/25, agent 33/33 citations, 0 false
confirmations.

## Residual

Closed by `0084`: `--rebuild` re-runs the profile/reader extraction and
compares every fact, so a resealed role swap fails. The certificate without
`--rebuild` remains integrity only; the fast source check is the default. The
rebuild uses the same roster/lexicon/profile settings; the `config` line stores
the kind, not a hash of those settings.

The certificate also does not include every entity mention; mentions and
passages use `src:` proofs, not a source dump.

## Falsifiers

- A tampered quote, page, role (without a recomputed hash), or hash passes.
- An answer row has `proof: null`.
- A proof-checked answer differs from the uncertified answer.
- The certificate cannot be checked without the ledger.
- A certificate exceeds 2× `events.tsv` or the check exceeds 500 ms on Dune /
  250 ms on Bohm.

## Losers

- `proof: null` as acceptable evidence.
- The readable trace string as a certificate.
- A full `.rheom` for observed facts; `.rheom` stays for derived facts.
- A source dump of every mention and passage.
