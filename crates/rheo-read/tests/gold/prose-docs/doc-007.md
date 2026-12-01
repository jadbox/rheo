# 0136 — The form oracle is offline, not a service

**Status:** accepted (2026-11-24)

## Context

The code path has a live oracle: rust-analyzer, a long-running language server
that must track an evolving workspace and answer `documentSymbol` requests over
a scratch crate. The form path (`tell me a Rumi poem`) also needs structure —
which titles are stories, which source name attests which form, which instance a
subject names. The question is whether that structure needs a process too.

## Decision

The form oracle is **offline and in-process**. It is a pure function of the
source text plus the request:

- `request(prompt)` parses the cue, the form noun, and the subject words.
- `attests(source_name, form)` is morphology over the source's own name.
- `toc_titles(text)` / `story(text, title)` read the book's own index and body.
- `select(text, subject)` scores title then body and abstains when nothing
  matches.

No daemon, no socket, no state between requests. A request reads the one source
document and answers. This is the same provenance discipline as the rest of the
engine: the book is the authority, and the answer is a quote with a title.

## Why not a service

A process is justified when the oracle must observe a changing external system.
The language server must; a published book does not. A form request is a lookup
over immutable text, and an offline function is easier to test, reproduce, and
gate. The current cost is one file read and a linear scan per request: median
**927 ms** over 5 requests for the Rumi book (1.2 MB), measured on the local
service. That is the price of no cache, not of a process.

## If the oracle grows

Verse detection, grammar, or a richer form taxonomy would still be an offline
index. Build it once at `add` / `ledger` time, content-address it by the text
hash, and load it on demand — a sidecar, not a daemon. A live process remains
reserved for the language server, which is the only oracle with an external
state to follow.

## Falsifier

A form answer fails when no service is running, or requires a warm process to
be correct. The form path must answer from the text alone.
