# Store taxonomy

One distinction decides whether a file is evidence or derived state:

| Class | Authority | Examples |
| --- | --- | --- |
| **Evidence / learning ledger** | Authoritative history; verified, append-only or hash-chained; a proof or receipt cites rows | reasoner evidence ledger (`.rhl` + `--cert`), host learning ledger (`learning-ledger.rheom`), shape/domain models and manifests, form admissions |
| **Derived cache / index** | Disposable; rebuilds from evidence; never cited as proof | reader ask/index/graph/knowledge caches, library `ledger.json` index, witness/cut certificates, compiled projections, `lattice-cache.json` |
| **Session / log** | Ephemeral conversation or diagnostic history; never an answer source | clarify JSONL, trace logs, service upload/state cache, soft facts (in-memory only), party-scoped private episode store (`.rheo/private/<party-digest>/episodes.json`), blinded `shape-staging.rheom` and `episodes.jsonl` |

Rules:

- A cache may be deleted at any time; an answer that cited it must rebuild or refuse.
- A learning ledger records admissions with digests; projections into models may be rebuilt and verified from it.
- A session log never upgrades to `Observed`. Soft facts are `Declared` for the session and never persisted.
- Private prompts, paths, symbols, quotes, and single-party episodes stay in `Scope::Session` and never enter shared models or the ledger; shared promotion requires a blinded abstraction, allowlisted surfaces, blind HMAC provenance, and `k >= 2` independent parties (or a public corpus).
- New stores must land in this table before they are used as an answer authority.
