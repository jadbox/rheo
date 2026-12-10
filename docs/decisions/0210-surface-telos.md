# 0210 — The surface is the program's telos

Status: design note and first projection. The CLI promise/realization binder
is landed (`rheo-code::surface`, gate `crates/rheo-cli/tests/surface.rs`).

## The organism at program scale

A function's membrane is a special case of the program's **surface**. The
surface is the interaction grammar the environment can invoke:

- **CLI** — verbs, flags, arguments, outputs, exit codes.
- **Service** — methods, paths, request/response shapes, status codes.
- **Public API** — signatures, invariants, errors.
- **Game** — input bindings, state transitions, feedback.

The **promise** is the declared grammar (help text, route table, docs, input
map). The **realization** is the dispatch and its handlers. The interior is
everything the realizations depend on. The environment is the user, the OS,
the network, the game player — not just in-tree callers.

LSP answers *is this public?* and *is this name referenced?*. It cannot answer
*does this promise have a behavior?*, *is this flag consumed into an effect?*,
*do two surfaces realize one operation?*, or *is this interior component
essential to a promise?* That is the telos layer.

## The promise graph

Nodes are `Promise { key, cite, kind }` and `Realization { key, cite, kind }`.
A realization whose body is only a refusal is a **tombstone**: maintained
surface, not a hidden command. Binding by key yields:

- `coherent` — promised and realized.
- `promised-only` — a promise with no behavior (a gap).
- `hidden` — a behavior with no promise (a leak).
- `contradicted` — promised and realized, but the effect differs (the existing
  contract law, lifted to the surface).
- `inert` — a realization parses a promise's input but no effect observes it
  (the morphology law, lifted).
- `duplicate` — two realizations for one promise (an alias, or drift).

## Condensation and healing

The interior is minimized by **semantic reachability from the promises**, not
by name reachability. LSP dead code is the floor (unreferenced); the semantic
inert set is the ceiling (referenced but unobserved). A duplicate realization
collapses to one core with the alias kept as a named surface wrapper.

Healing a `promised-only` or `contradicted` promise is a **membrane change**:
it needs the authored contract, a test, or the human. Healing a `hidden`
promise is a surface re-authoring: document it or remove it. Healing an
`inert` promise is an interior change under a stable promise: wire the input
into the effect, or delete the input. The engine proposes; the authority signs.

## First measurement (2026-12-10)

`rheo` CLI, read from the real `src/main.rs`:

- 11 promised verbs (`ask`, `tool`, `add`, `ls`, `rm`, `ledger`, `receipt`,
  `serve`, `undo`, `help`, `version`).
- **3 hidden commands**: `clarify`, `doctor`, `update` are dispatched but absent
  from `--help`, and `rheo help <cmd>` refuses them.
- **2 tombstones**: `audit` and `suggest` are explicit refusals, not hidden
  commands.

The gate `the_cli_help_and_dispatch_are_one_surface` fails on a new hidden
command or a new unimplemented promise. The hidden set is a ratchet until the
surface is healed.

A reference-reachability probe over `rheo-cli` (LSP, 1,292 functions) found
126 surface (public + `main`) against 659 interior. Its 164 "orphans" are
mostly trait impls and tests — the measured proof that reference reachability
is not purpose, and why the semantic binder is the next layer.

## Falsifiers

- A promised verb with no dispatch arm passes the gate.
- A hidden command is not named.
- A tombstone is counted as a hidden command.
- A surface is judged only by reference counts, with no semantic binding.
- A "condensation" removes an interior component whose effect a promise
  observes.
