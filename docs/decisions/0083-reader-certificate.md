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
| Children of Dune, 191 pp | 1,056 | 158,485 B | 219,912 B | 231 ms |
| The Undivided Universe, 670 pp | 130 | 40,167 B | 53,516 B | 52 ms |

Five runs each on the i9-13950HX; the check includes loading and parsing the
text (888,540 B Dune; 931,907 B Bohm); p95 is the max of five. The certificate
is 0.72–0.75× the event table and the check is below 250 ms on Dune.

Full gate: **361 tests**, daily 25/25, agent 31/31 citations, 0 false
confirmations.

## Residual

The certificate is **integrity, not authenticity**. An attacker who edits a
role to another admitted entity *and recomputes the hash* passes; the source
quote does not encode the role binding. The role is attested by the reader’s
gate, not re-derived by `check-reader`. A `--rebuild` mode that re-runs the
extraction and compares facts would close this; it is not in this phase. The
`.rheom` has the same hash-integrity assumption; its rule steps are checked,
but its observed facts are not re-derived either.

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
