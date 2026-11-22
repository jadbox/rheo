# 0084 — Reader certificate authenticity

**Status:** Accepted (2026-11-22).
**Context:** `0083` left one falsifier open. The certificate is integrity, not
authenticity: a role swapped to another admitted entity *and the hash
recomputed* passed. This note closes it.

## Kind

`reader 1` now carries a `config` line:

```text
reader 1
config discovery
text <fnv1a64 of the extracted text>
...
```

`discovery` certificates come from the reader ledger; `profile` certificates
come from a profile’s `events.tsv`/`roles.tsv`.

## Rebuild check

```text
# profile
rheo ask <doc> "<q>" --cert answer.cert
rheo check-reader answer.cert --text <doc> --rebuild --profile <profile-dir>

# discovery
rheo ask <doc> "<q>" --discover --cert answer.cert
rheo check-reader answer.cert --text <text> --wordnet <dict> --rebuild
# or directly:
rheo-read --check-cert answer.cert --text <text> --wordnet <dict> [--roster TSV]
```

- **Profile:** `--rebuild --profile` reloads the profile’s events and roles and
  compares every certificate fact (`id`, `kind`, `page`, `quote`, `roles`) and
  entity. A resealed role swap fails.
- **Discovery:** the reader rebuilds the index and graph with the **ask**
  lexicon (the same one the answer used) and compares every fact and entity. A
  resealed role swap fails.
- The fast source check stays the default: text hash, certificate hash, quote
  on page, role entity. `--rebuild` is the opt-in authenticity path.

## Gate

`tests/ask.rs` writes a profile certificate, checks it with
`--rebuild --profile`, then reseals a role (`hash` recomputed) and checks it
fails. `rheo-read/tests/query.rs` does the same for the discovery certificate
with `--check-cert`. The module tests cover quote/page/role/hash/text tamper.

Measured:

| path | facts | certificate | fast check | rebuild |
|---|---|---|---|---|
| Dune profile | 7 | 1,108 B | — | 31–33 ms |
| Dune discovery, 191 pp | 1,094 | 166,599 B | 204 ms | 4.49 s |

The discovery rebuild includes the extractor run (the graph build); the
certificate is 0.72× the 231,903 B `events.tsv`. Full gate: **361 tests**,
daily 25/25, agent 32/32 citations, 0 false confirmations.

## Residual

- The rebuild uses the same roster/wordnet/profile the certificate was built
  with. The `config` line stores the kind, not a hash of those settings; a
  different roster or lexicon rebuilds different facts and is the caller’s
  responsibility.
- The profile certificate records the curated `events.tsv` attestations; a
  pattern-only candidate that the profile gate admitted is not in the
  certificate. No current answer row relies on one.
- There is no signature. The check detects a tampered certificate and a
  resealed role swap against the ledger; it does not authenticate the author.

## Falsifiers

- A resealed role swap passes the rebuild.
- The rebuild compares a cache instead of re-running the extractor/profile.
- A correct certificate fails the rebuild.
- The fast source check and the rebuild disagree on a valid certificate.

## Losers

- **Integrity as the whole story.** It was not enough.
- **Comparing the cache ledger instead of rebuilding.** The rebuild is the
  check; the cache is not a second source.
- **A signature.** Not needed for the local tamper model; it is a separate
  authenticity boundary.
