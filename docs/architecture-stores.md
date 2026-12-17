# Store taxonomy

One distinction decides whether a file is evidence or derived state:

| Class | Authority | Examples |
| --- | --- | --- |
| **Evidence / learning ledger** | Authoritative history; verified, append-only or hash-chained; a proof or receipt cites rows | reasoner evidence ledger (`.rhl` + `--cert`), host learning ledger (`learning-ledger.rheom`), shape/domain models and manifests, form admissions |
| **Derived cache / index** | Disposable; rebuilds from evidence; never cited as proof | reader ask/index/graph/knowledge caches, library `ledger.json` index, witness/cut certificates, compiled projections |
| **Session / log** | Ephemeral conversation or diagnostic history; never an answer source | clarify JSONL, trace logs, service upload/state cache, soft facts (in-memory only) |

Rules:

- A cache may be deleted at any time; an answer that cited it must rebuild or refuse.
- A learning ledger records admissions with digests; projections into models may be rebuilt and verified from it.
- A session log never upgrades to `Observed`. Soft facts are `Declared` for the session and never persisted.
- New stores must land in this table before they are used as an answer authority.
