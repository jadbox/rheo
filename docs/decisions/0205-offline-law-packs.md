# 0205 — Memory rejected; offline law packs are the only learning

## Decision

**Persistent provable memory (P5.3) is rejected, not deferred.** So are
persistent dialogue packs (L4.7) and the ledger layout split that enabled them.
The engine keeps its session-local inference and its append-only clarification
ledger; nothing survives a process to be consumed as evidence.

The only learning is **offline law modelling**: a law pack — a hashed,
read-only set of `(law, obligations, evidence, measured reach)` entries — built
from corpora and applied to any code project. A pack carries *form*
(reason, logic, laws), never content.

## Context

The project is single-user and local. The privacy argument for runtime memory
(one principal's facts must not travel to another) has no second principal to
protect at k=1, and the taint argument is answered by the gates rather than by
scoping. What memory would buy — adaptation to one user's idiom — is bought
more cheaply by rebuilding the pack offline from the corpora the user names.
Nothing in the engine's answer path needs a store: the facts it uses are
re-derived from the document it is given, and a clarification answer is
`user_attested` for that session.

Rheo's premise is the opposite of an LLM's compression: an LLM quantises common
patterns into continuous weights and answers by similarity; Rheo quantises
reason, logic, and laws into inspectable symbolic form and answers by proof. A
weight cannot be cited, disputed, or revoked; a law can. A runtime store would
smuggle the first premise back in.

## Consequences

- No bundle identity (`Folder`/`Session`/`Tenant`), no epochs, no LRU, no
  promotion daemon. The earlier design is withdrawn with this decision.
- A law pack is a build artifact: a deterministic text with a digest header,
  loaded and verified read-only. A tampered pack refuses by digest. `rheo`
  never writes a project file outside an explicit apply path.
- The engine's shipped laws are the first pack: the obligation names, the cut
  laws, and their measured reach from the pinned corpus.
- Revisit only on a second principal or a demonstrated cross-session need; the
  answer then is a pack revision, not a store.
